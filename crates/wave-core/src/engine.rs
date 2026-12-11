use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::probe::find_binary;
use crate::{
    ConversionOptions, DetectedMedia, FormatCategory, MetadataOption, NormalizerOption, QueueItem,
    SampleRateOption, TargetFormat,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub enum WorkerEvent {
    Progress { job_id: u64, pct: u8 },
    Completed {
        job_id: u64,
        output_path: PathBuf,
        output_summary: String,
        elapsed_secs: u64,
    },
    Failed { job_id: u64, error: String },
    AllDone,
}

/// Chooses the proper container extension when unpacking an audio stream without re-encoding.
pub fn unpack_extension(detected: &DetectedMedia) -> &'static str {
    match detected.audio_codec.as_deref() {
        Some("aac") => "m4a",
        Some("alac") => "m4a",
        Some("mp3") => "mp3",
        Some("mp2") => "mp2",
        Some("opus") => "opus",
        Some("vorbis") => "ogg",
        Some("speex") => "spx",
        Some("flac") => "flac",
        Some("ac3") => "ac3",
        Some("eac3") => "eac3",
        Some("dts") => "dts",
        Some(c) if c.starts_with("pcm_") => "wav",
        Some("wmav2") | Some("wmav1") => "wma",
        _ => "mka",
    }
}

pub fn build_unique_output_path(output_dir: &Path, source_path: &Path, ext: &str) -> PathBuf {
    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("converted");
    let mut candidate = output_dir.join(format!("{stem}.{ext}"));
    if !candidate.exists() && candidate != source_path {
        return candidate;
    }
    for n in 1..1000 {
        let next = output_dir.join(format!("{stem}_converted_{n}.{ext}"));
        if !next.exists() && next != source_path {
            candidate = next;
            break;
        }
    }
    candidate
}

pub fn run_batch_jobs(jobs: Vec<QueueItem>, options: ConversionOptions, tx: Sender<WorkerEvent>) {
    let Some(ffmpeg) = find_binary("ffmpeg") else {
        for job in jobs {
            let _ = tx.send(WorkerEvent::Failed {
                job_id: job.id,
                error: "FFmpeg not found. Install Gyan.FFmpeg or place ffmpeg.exe next to wave.exe."
                    .to_string(),
            });
        }
        let _ = tx.send(WorkerEvent::AllDone);
        return;
    };

    if let Err(e) = std::fs::create_dir_all(&options.output_dir) {
        for job in jobs {
            let _ = tx.send(WorkerEvent::Failed {
                job_id: job.id,
                error: format!("Cannot create output folder: {e}"),
            });
        }
        let _ = tx.send(WorkerEvent::AllDone);
        return;
    }

    for job in jobs {
        if !job.detected.decodable_by_engine {
            let _ = tx.send(WorkerEvent::Failed {
                job_id: job.id,
                error: format!(
                    "{} is not a decodable audio, video, or image media file.",
                    job.detected.container_label
                ),
            });
            continue;
        }

        let start = std::time::Instant::now();
        let _ = tx.send(WorkerEvent::Progress {
            job_id: job.id,
            pct: 2,
        });

        let ext = if options.target_format == TargetFormat::UnpackCopy {
            unpack_extension(&job.detected)
        } else {
            options.target_format.extension()
        };
        let final_out = build_unique_output_path(&options.output_dir, &job.source_path, ext);
        let temp_out = options.output_dir.join(format!(".wave_tmp_{}.{ext}", job.id));

        let mut cmd = Command::new(&ffmpeg);
        cmd.arg("-y")
            .arg("-hide_banner")
            .arg("-loglevel")
            .arg("error")
            .arg("-threads")
            .arg(options.performance.max_threads())
            .arg("-i")
            .arg(&job.source_path);

        if options.target_format.is_audio_only() {
            cmd.arg("-vn");
        }

        match options.target_format {
            TargetFormat::UnpackCopy => {
                cmd.args(["-c:a", "copy"]);
            }
            TargetFormat::Mp3 => {
                cmd.args(["-c:a", "libmp3lame", "-b:a", options.bitrate.ffmpeg_arg()]);
            }
            TargetFormat::Wav => {
                cmd.args(["-c:a", "pcm_s16le"]);
            }
            TargetFormat::Wav24 => {
                cmd.args(["-c:a", "pcm_s24le"]);
            }
            TargetFormat::Flac => {
                cmd.args(["-c:a", "flac"]);
            }
            TargetFormat::Aac => {
                cmd.args(["-c:a", "aac", "-b:a", options.bitrate.ffmpeg_arg()]);
            }
            TargetFormat::M4a => {
                cmd.args([
                    "-c:a",
                    "aac",
                    "-b:a",
                    options.bitrate.ffmpeg_arg(),
                    "-movflags",
                    "+faststart",
                ]);
            }
            TargetFormat::Alac => {
                cmd.args(["-c:a", "alac", "-movflags", "+faststart"]);
            }
            TargetFormat::Ogg => {
                cmd.args(["-c:a", "libvorbis", "-b:a", options.bitrate.ffmpeg_arg()]);
            }
            TargetFormat::Opus => {
                cmd.args(["-c:a", "libopus", "-b:a", options.bitrate.ffmpeg_arg()]);
            }
            TargetFormat::Wma => {
                cmd.args(["-c:a", "wmav2", "-b:a", options.bitrate.ffmpeg_arg()]);
            }
            TargetFormat::Aiff => {
                cmd.args(["-c:a", "pcm_s16be"]);
            }
            TargetFormat::Ac3 => {
                cmd.args(["-c:a", "ac3", "-b:a", options.bitrate.ffmpeg_arg()]);
            }
            TargetFormat::Eac3 => {
                cmd.args(["-c:a", "eac3", "-b:a", options.bitrate.ffmpeg_arg()]);
            }
            TargetFormat::Dts => {
                cmd.args(["-strict", "-2", "-c:a", "dca", "-b:a", "768k"]);
            }
            TargetFormat::Mp2 => {
                cmd.args(["-c:a", "libtwolame", "-b:a", options.bitrate.ffmpeg_arg()]);
            }
            TargetFormat::Amr => {
                cmd.args(["-c:a", "libopencore_amrnb", "-b:a", "12.2k"]);
            }
            TargetFormat::Caf => {
                cmd.args(["-c:a", "pcm_s16be"]);
            }
            TargetFormat::Au => {
                cmd.args(["-c:a", "pcm_s16be"]);
            }
            TargetFormat::Tta => {
                cmd.args(["-c:a", "tta"]);
            }
            TargetFormat::WavPack => {
                cmd.args(["-c:a", "wavpack"]);
            }
            TargetFormat::Speex => {
                cmd.args(["-c:a", "libspeex"]);
            }
            TargetFormat::Mka => {
                cmd.args(["-c:a", "flac"]);
            }
            // Video containers — ensure even dimensions and broadly compatible codecs
            TargetFormat::Mp4 | TargetFormat::Mov | TargetFormat::Ts => {
                cmd.args([
                    "-vf",
                    "scale=trunc(iw/2)*2:trunc(ih/2)*2",
                    "-c:v",
                    "libx264",
                    "-preset",
                    "fast",
                    "-pix_fmt",
                    "yuv420p",
                    "-c:a",
                    "aac",
                    "-b:a",
                    options.bitrate.ffmpeg_arg(),
                ]);
                if matches!(options.target_format, TargetFormat::Mp4 | TargetFormat::Mov) {
                    cmd.args(["-movflags", "+faststart"]);
                }
            }
            TargetFormat::Mkv => {
                cmd.args([
                    "-vf",
                    "scale=trunc(iw/2)*2:trunc(ih/2)*2",
                    "-c:v",
                    "libx264",
                    "-preset",
                    "fast",
                    "-pix_fmt",
                    "yuv420p",
                    "-c:a",
                    "aac",
                ]);
            }
            TargetFormat::Webm => {
                cmd.args(["-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-c:a", "libopus"]);
            }
            TargetFormat::Avi => {
                cmd.args(["-c:v", "mpeg4", "-q:v", "4", "-c:a", "libmp3lame", "-b:a", "192k"]);
            }
            TargetFormat::Flv => {
                cmd.args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-ar", "44100"]);
            }
            TargetFormat::Wmv => {
                cmd.args(["-c:v", "wmv2", "-q:v", "4", "-c:a", "wmav2", "-b:a", "192k"]);
            }
            TargetFormat::Ogv => {
                cmd.args(["-c:v", "libtheora", "-q:v", "7", "-c:a", "libvorbis"]);
            }
            TargetFormat::ThreeGp => {
                cmd.args([
                    "-vf",
                    "scale=352:288",
                    "-c:v",
                    "h263",
                    "-c:a",
                    "aac",
                    "-ar",
                    "44100",
                    "-ac",
                    "1",
                ]);
            }
            TargetFormat::Gif => {
                cmd.args(["-vf", "fps=15,scale=640:-1:flags=lanczos"]);
            }
            // Image formats
            TargetFormat::Png => {
                cmd.args(["-frames:v", "1", "-c:v", "png"]);
            }
            TargetFormat::Jpg => {
                cmd.args(["-frames:v", "1", "-q:v", "2"]);
            }
            TargetFormat::Webp => {
                cmd.args(["-frames:v", "1", "-c:v", "libwebp", "-quality", "90"]);
            }
            TargetFormat::Bmp => {
                cmd.args(["-frames:v", "1", "-c:v", "bmp"]);
            }
            TargetFormat::Tiff => {
                cmd.args(["-frames:v", "1", "-c:v", "tiff"]);
            }
            TargetFormat::Tga => {
                cmd.args(["-frames:v", "1", "-c:v", "targa"]);
            }
            TargetFormat::Avif => {
                cmd.args(["-frames:v", "1", "-c:v", "libaom-av1", "-still-picture", "1"]);
            }
            TargetFormat::Jxl => {
                cmd.args(["-frames:v", "1", "-c:v", "libjxl"]);
            }
            TargetFormat::Ico => {
                cmd.args([
                    "-frames:v",
                    "1",
                    "-vf",
                    "scale='min(256,iw)':'min(256,ih)':force_original_aspect_ratio=decrease",
                ]);
            }
            TargetFormat::Apng => {
                cmd.args(["-c:v", "apng", "-plays", "0"]);
            }
        }

        // Apply audio sample rate, channel & normalization safely with codec-specific guardrails
        if options.target_format.category() == FormatCategory::Audio {
            let effective_sr = safe_sample_rate(options.target_format, options.sample_rate);
            if let Some(hz) = effective_sr {
                cmd.args(["-ar", hz]);
            }
            let effective_ch = safe_channels(options.target_format, options.channels);
            if let Some(ch) = effective_ch {
                cmd.args(["-ac", ch]);
            }
            match options.normalizer {
                NormalizerOption::AutoLufs14 => {
                    cmd.args(["-af", "loudnorm=I=-14:TP=-1.5:LRA=11"]);
                }
                NormalizerOption::BroadcastLufs16 => {
                    cmd.args(["-af", "loudnorm=I=-16:TP=-1.5:LRA=11"]);
                }
                NormalizerOption::PeakZeroDb => {
                    cmd.args(["-af", "dynaudnorm=p=0.98"]);
                }
                NormalizerOption::Disabled => {}
            }
        }

        match options.metadata {
            MetadataOption::PreserveId3 | MetadataOption::PreserveAll => {
                cmd.args(["-map_metadata", "0"]);
            }
            MetadataOption::StripAll => {
                cmd.args(["-map_metadata", "-1"]);
            }
        }

        cmd.args(["-progress", "pipe:1", "-nostats"]).arg(&temp_out);
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(WorkerEvent::Failed {
                    job_id: job.id,
                    error: format!("Failed to start FFmpeg: {e}"),
                });
                continue;
            }
        };

        let duration_us = job.detected.duration_secs.map(|d| (d * 1_000_000.0).max(1.0));
        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(val) = line.strip_prefix("out_time_us=") {
                    if let (Ok(us), Some(total_us)) = (val.trim().parse::<f64>(), duration_us) {
                        let pct = ((us / total_us) * 100.0).clamp(5.0, 98.0) as u8;
                        let _ = tx.send(WorkerEvent::Progress {
                            job_id: job.id,
                            pct,
                        });
                    }
                }
            }
        }

        let status = child.wait_with_output();
        match status {
            Ok(out) if out.status.success() => {
                if let Err(e) = std::fs::rename(&temp_out, &final_out) {
                    let _ = std::fs::remove_file(&temp_out);
                    let _ = tx.send(WorkerEvent::Failed {
                        job_id: job.id,
                        error: format!("Could not finalize output file: {e}"),
                    });
                } else {
                    let summary = if options.target_format == TargetFormat::UnpackCopy {
                        format!("UNPACK (.{})", ext.to_uppercase())
                    } else if options.target_format.is_lossless_or_copy()
                        || !options.target_format.is_audio_only()
                    {
                        options.target_format.label().to_string()
                    } else {
                        format!(
                            "{} ({})",
                            options.target_format.label(),
                            options.bitrate.ffmpeg_arg()
                        )
                    };
                    let _ = tx.send(WorkerEvent::Completed {
                        job_id: job.id,
                        output_path: final_out,
                        output_summary: summary,
                        elapsed_secs: start.elapsed().as_secs().max(1),
                    });
                }
            }
            Ok(out) => {
                let _ = std::fs::remove_file(&temp_out);
                let err_msg = String::from_utf8_lossy(&out.stderr)
                    .lines()
                    .last()
                    .unwrap_or("Conversion error")
                    .to_string();
                let _ = tx.send(WorkerEvent::Failed {
                    job_id: job.id,
                    error: err_msg,
                });
            }
            Err(e) => {
                let _ = std::fs::remove_file(&temp_out);
                let _ = tx.send(WorkerEvent::Failed {
                    job_id: job.id,
                    error: format!("Process error: {e}"),
                });
            }
        }
    }

    let _ = tx.send(WorkerEvent::AllDone);
}

fn safe_sample_rate(fmt: TargetFormat, chosen: SampleRateOption) -> Option<&'static str> {
    match fmt {
        TargetFormat::Amr => Some("8000"),
        TargetFormat::Opus => Some(match chosen {
            SampleRateOption::Hz44100 | SampleRateOption::Hz48000 | SampleRateOption::Hz96000 => {
                "48000"
            }
            SampleRateOption::KeepSource => "48000",
        }),
        TargetFormat::Speex => Some("16000"),
        TargetFormat::Ac3 | TargetFormat::Eac3 | TargetFormat::Dts | TargetFormat::Mp2 | TargetFormat::Wma => {
            match chosen {
                SampleRateOption::Hz96000 => Some("48000"),
                other => other.ffmpeg_hz(),
            }
        }
        _ => chosen.ffmpeg_hz(),
    }
}

fn safe_channels(fmt: TargetFormat, chosen: crate::ChannelOption) -> Option<&'static str> {
    match fmt {
        TargetFormat::Amr => Some("1"),
        _ => chosen.ffmpeg_channels(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChannelOption, SampleRateOption};

    #[test]
    fn all_target_formats_have_valid_metadata_and_guardrails() {
        assert!(TargetFormat::ALL.len() >= 40);
        for &fmt in TargetFormat::ALL {
            assert!(!fmt.label().is_empty());
            assert!(!fmt.extension().is_empty());
            assert!(!fmt.default_codec_label().is_empty());
            assert!(!fmt.search_keywords().is_empty());
        }
        assert_eq!(safe_sample_rate(TargetFormat::Opus, SampleRateOption::Hz44100), Some("48000"));
        assert_eq!(safe_sample_rate(TargetFormat::Amr, SampleRateOption::Hz96000), Some("8000"));
        assert_eq!(safe_channels(TargetFormat::Amr, ChannelOption::Stereo), Some("1"));
    }
}
