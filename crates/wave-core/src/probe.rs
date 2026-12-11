use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::{DetectedMedia, MediaKind};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Locates ffmpeg.exe or ffprobe.exe next to the app, on PATH, or inside WinGet packages.
pub fn find_binary(name: &str) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };

    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            let candidate = dir.join(&exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for entry in std::env::split_paths(&path_var) {
            let candidate = entry.join(&exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    #[cfg(windows)]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            let links = PathBuf::from(&local_app_data)
                .join("Microsoft")
                .join("WinGet")
                .join("Links")
                .join(&exe_name);
            if links.is_file() {
                return Some(links);
            }

            let pkg_root = PathBuf::from(&local_app_data)
                .join("Microsoft")
                .join("WinGet")
                .join("Packages");
            if let Ok(entries) = std::fs::read_dir(pkg_root) {
                for entry in entries.flatten() {
                    let fname = entry.file_name();
                    if fname.to_string_lossy().to_ascii_lowercase().contains("ffmpeg") {
                        if let Some(found) = find_file_recursive(&entry.path(), &exe_name, 3) {
                            return Some(found);
                        }
                    }
                }
            }
        }
    }

    None
}

#[cfg(windows)]
fn find_file_recursive(dir: &Path, target_name: &str, depth: u8) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(target_name))
        {
            return Some(path);
        }
        if path.is_dir() {
            if let Some(found) = find_file_recursive(&path, target_name, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

/// Detects the true format & streams of any file using magic bytes + full ffprobe inspection.
pub fn detect_media(path: &Path) -> DetectedMedia {
    let mut detected = detect_from_magic_and_ext(path);

    if let Some(ffprobe) = find_binary("ffprobe") {
        if let Some(probed) = probe_with_ffprobe(&ffprobe, path) {
            if probed.kind != MediaKind::Unknown {
                detected.kind = probed.kind;
            }
            if !probed.container_label.is_empty() {
                detected.container_label = probed.container_label;
            }
            if probed.audio_codec.is_some() {
                detected.audio_codec = probed.audio_codec;
            }
            if probed.video_codec.is_some() {
                detected.video_codec = probed.video_codec;
            }
            if probed.sample_rate_hz.is_some() {
                detected.sample_rate_hz = probed.sample_rate_hz;
            }
            if probed.channels.is_some() {
                detected.channels = probed.channels;
            }
            if probed.width.is_some() {
                detected.width = probed.width;
            }
            if probed.height.is_some() {
                detected.height = probed.height;
            }
            if probed.duration_secs.is_some() {
                detected.duration_secs = probed.duration_secs;
            }
            detected.decodable_by_engine = probed.decodable_by_engine;
        }
    }

    detected
}

fn detect_from_magic_and_ext(path: &Path) -> DetectedMedia {
    let mut buf = [0u8; 64];
    let n = File::open(path)
        .and_then(|mut f| f.read(&mut buf))
        .unwrap_or(0);
    let head = &buf[..n];

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Magic bytes first so misnamed or extensionless internet files are still detected accurately
    if head.starts_with(b"RIFF") && head.len() >= 12 {
        let sub = &head[8..12];
        if sub == b"WAVE" {
            return basic(MediaKind::Audio, "WAV / RIFF", Some("pcm"));
        }
        if sub == b"AVI " {
            return basic(MediaKind::Video, "AVI / RIFF", None);
        }
        if sub == b"WEBP" {
            return basic(MediaKind::Image, "WebP", None);
        }
    }
    if head.starts_with(b"FORM") && head.len() >= 12 && (&head[8..12] == b"AIFF" || &head[8..12] == b"AIFC") {
        return basic(MediaKind::Audio, "AIFF", Some("pcm"));
    }
    if head.starts_with(b".snd") {
        return basic(MediaKind::Audio, "AU / NeXT", Some("pcm"));
    }
    if head.starts_with(b"caff") {
        return basic(MediaKind::Audio, "Core Audio (CAF)", None);
    }
    if head.starts_with(b"MAC ") {
        return basic(MediaKind::Audio, "Monkey's Audio (APE)", Some("ape"));
    }
    if head.starts_with(b"wvpk") {
        return basic(MediaKind::Audio, "WavPack", Some("wavpack"));
    }
    if head.starts_with(b"TTA1") {
        return basic(MediaKind::Audio, "True Audio (TTA)", Some("tta"));
    }
    if head.starts_with(b"fLaC") {
        return basic(MediaKind::Audio, "FLAC", Some("flac"));
    }
    if head.starts_with(b"#!AMR") {
        return basic(MediaKind::Audio, "AMR Voice", Some("amr"));
    }
    if head.starts_with(b"OggS") {
        let codec = if head.windows(8).any(|w| w == b"OpusHead") {
            "opus"
        } else if head.windows(6).any(|w| w == b"Speex ") {
            "speex"
        } else if head.windows(7).any(|w| w == b"\x80theora") {
            return basic(MediaKind::Video, "Ogg Theora", Some("vorbis"));
        } else {
            "vorbis"
        };
        return basic(MediaKind::Audio, "OGG Container", Some(codec));
    }
    if head.starts_with(b"ID3")
        || (head.len() >= 2 && head[0] == 0xFF && (head[1] & 0xE0) == 0xE0)
    {
        if matches!(ext.as_str(), "aac" | "adts") {
            return basic(MediaKind::Audio, "AAC ADTS", Some("aac"));
        }
        return basic(MediaKind::Audio, "MP3", Some("mp3"));
    }
    if head.len() >= 12 && &head[4..8] == b"ftyp" {
        let brand = &head[8..12];
        if brand == b"avif" || brand == b"avis" {
            return basic(MediaKind::Image, "AVIF Image", None);
        }
        if brand == b"M4A " || brand == b"M4B " || ext == "m4a" || ext == "m4b" {
            return basic(MediaKind::Audio, "M4A / MP4 Audio", Some("aac"));
        }
        if brand == b"qt  " || ext == "mov" {
            return basic(MediaKind::Video, "QuickTime MOV", None);
        }
        if brand.starts_with(b"3gp") || ext == "3gp" || ext == "3g2" {
            return basic(MediaKind::Video, "3GPP Media", None);
        }
        return basic(MediaKind::Video, "MP4 Container", None);
    }
    if head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        if ext == "webm" {
            return basic(MediaKind::Video, "WebM", None);
        }
        if ext == "mka" {
            return basic(MediaKind::Audio, "Matroska Audio (MKA)", None);
        }
        return basic(MediaKind::Video, "Matroska (MKV)", None);
    }
    if head.starts_with(&[0x30, 0x26, 0xB2, 0x75]) {
        if ext == "wmv" {
            return basic(MediaKind::Video, "WMV / ASF", None);
        }
        return basic(MediaKind::Audio, "WMA / ASF", Some("wma"));
    }
    if head.starts_with(b"FLV\x01") {
        return basic(MediaKind::Video, "Flash Video (FLV)", None);
    }
    if head.starts_with(&[0x00, 0x00, 0x01, 0xBA]) {
        return basic(MediaKind::Video, "MPEG-PS / VOB", None);
    }
    if head.starts_with(&[0x89, b'P', b'N', b'G']) {
        return basic(MediaKind::Image, "PNG Image", None);
    }
    if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return basic(MediaKind::Image, "JPEG Image", None);
    }
    if head.starts_with(b"BM") {
        return basic(MediaKind::Image, "BMP Image", None);
    }
    if head.starts_with(b"GIF8") {
        return basic(MediaKind::Image, "GIF Image", None);
    }
    if head.starts_with(b"II*\x00") || head.starts_with(b"MM\x00*") {
        return basic(MediaKind::Image, "TIFF Image", None);
    }
    if head.starts_with(&[0x00, 0x00, 0x01, 0x00]) && ext == "ico" {
        return basic(MediaKind::Image, "Windows Icon (ICO)", None);
    }

    // Extension fallback
    match ext.as_str() {
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "opus" | "m4a" | "m4b" | "wma" | "aiff"
        | "aif" | "alac" | "ac3" | "eac3" | "dts" | "mp2" | "amr" | "caf" | "au" | "tta"
        | "wv" | "ape" | "spx" | "mka" | "ra" | "mpc" | "tak" | "dsf" | "dff" => {
            basic(MediaKind::Audio, &ext.to_uppercase(), Some(&ext))
        }
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "ts" | "mts" | "m2ts" | "flv"
        | "wmv" | "ogv" | "3gp" | "3g2" | "vob" | "mpg" | "mpeg" | "rm" | "rmvb" | "asf"
        | "divx" => basic(MediaKind::Video, &ext.to_uppercase(), None),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "avif" | "gif" | "tiff" | "tif" | "tga"
        | "jxl" | "ico" | "apng" | "psd" | "dds" | "exr" | "hdr" | "heic" => {
            basic(MediaKind::Image, &ext.to_uppercase(), None)
        }
        _ => DetectedMedia {
            kind: MediaKind::Unknown,
            container_label: if ext.is_empty() {
                "Unknown File".to_string()
            } else {
                format!(".{} File", ext.to_uppercase())
            },
            audio_codec: None,
            video_codec: None,
            sample_rate_hz: None,
            channels: None,
            width: None,
            height: None,
            duration_secs: None,
            decodable_by_engine: false,
        },
    }
}

fn basic(kind: MediaKind, container: &str, audio_codec: Option<&str>) -> DetectedMedia {
    DetectedMedia {
        kind,
        container_label: container.to_string(),
        audio_codec: audio_codec.map(str::to_string),
        video_codec: None,
        sample_rate_hz: None,
        channels: None,
        width: None,
        height: None,
        duration_secs: None,
        decodable_by_engine: kind != MediaKind::Unknown,
    }
}

fn probe_with_ffprobe(ffprobe: &Path, input: &Path) -> Option<DetectedMedia> {
    let mut cmd = Command::new(ffprobe);
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "format=format_name,duration:stream=codec_type,codec_name,sample_rate,channels,width,height",
        "-of",
        "default=noprint_wrappers=1",
    ])
    .arg(input);

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);

    let mut format_name = String::new();
    let mut duration_secs = None;
    let mut audio_codec = None;
    let mut video_codec = None;
    let mut sample_rate_hz = None;
    let mut channels = None;
    let mut width = None;
    let mut height = None;

    let mut cur_type = String::new();
    let mut cur_codec = String::new();
    let mut cur_sr: Option<u32> = None;
    let mut cur_ch: Option<u8> = None;
    let mut cur_w: Option<u32> = None;
    let mut cur_h: Option<u32> = None;

    let flush_stream = |stype: &str,
                        scodec: &str,
                        ssr: Option<u32>,
                        sch: Option<u8>,
                        sw: Option<u32>,
                        sh: Option<u32>,
                        ac: &mut Option<String>,
                        vc: &mut Option<String>,
                        sr: &mut Option<u32>,
                        ch: &mut Option<u8>,
                        w: &mut Option<u32>,
                        h: &mut Option<u32>| {
        if stype == "audio" && ac.is_none() && !scodec.is_empty() {
            *ac = Some(scodec.to_string());
            *sr = ssr;
            *ch = sch;
        } else if stype == "video" && vc.is_none() && !scodec.is_empty() {
            *vc = Some(scodec.to_string());
            *w = sw;
            *h = sh;
        }
    };

    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let v = v.trim();
        match k.trim() {
            "codec_name" => {
                if !cur_type.is_empty() && !cur_codec.is_empty() {
                    flush_stream(
                        &cur_type,
                        &cur_codec,
                        cur_sr,
                        cur_ch,
                        cur_w,
                        cur_h,
                        &mut audio_codec,
                        &mut video_codec,
                        &mut sample_rate_hz,
                        &mut channels,
                        &mut width,
                        &mut height,
                    );
                    cur_type.clear();
                    cur_sr = None;
                    cur_ch = None;
                    cur_w = None;
                    cur_h = None;
                }
                cur_codec = v.to_string();
            }
            "codec_type" => cur_type = v.to_string(),
            "sample_rate" => cur_sr = v.parse().ok(),
            "channels" => cur_ch = v.parse().ok(),
            "width" => cur_w = v.parse().ok(),
            "height" => cur_h = v.parse().ok(),
            "format_name" => format_name = v.to_string(),
            "duration" => duration_secs = v.parse().ok(),
            _ => {}
        }
    }
    flush_stream(
        &cur_type,
        &cur_codec,
        cur_sr,
        cur_ch,
        cur_w,
        cur_h,
        &mut audio_codec,
        &mut video_codec,
        &mut sample_rate_hz,
        &mut channels,
        &mut width,
        &mut height,
    );

    let is_image_fmt = format_name.contains("_pipe")
        || matches!(
            format_name.as_str(),
            "image2" | "gif" | "apng" | "ico"
        );
    let is_cover_art_only = audio_codec.is_some()
        && matches!(video_codec.as_deref(), Some("mjpeg") | Some("png") | Some("bmp"));

    let kind = if is_image_fmt && audio_codec.is_none() {
        MediaKind::Image
    } else if video_codec.is_some() && !is_cover_art_only {
        MediaKind::Video
    } else if audio_codec.is_some() {
        if is_cover_art_only {
            video_codec = None;
        }
        MediaKind::Audio
    } else if video_codec.is_some() {
        MediaKind::Image
    } else {
        MediaKind::Unknown
    };

    let container_label = if format_name.is_empty() {
        String::new()
    } else {
        format_name
            .split(',')
            .next()
            .unwrap_or(&format_name)
            .to_uppercase()
    };

    Some(DetectedMedia {
        kind,
        container_label,
        audio_codec,
        video_codec,
        sample_rate_hz,
        channels,
        width,
        height,
        duration_secs,
        decodable_by_engine: kind != MediaKind::Unknown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn detects_magic_signatures_without_relying_on_extension() {
        let dir = std::env::temp_dir();

        let wav_path = dir.join("wave_test_magic.bin");
        let mut f = File::create(&wav_path).unwrap();
        f.write_all(b"RIFF\x24\x00\x00\x00WAVEfmt ").unwrap();
        let det = detect_from_magic_and_ext(&wav_path);
        assert_eq!(det.kind, MediaKind::Audio);
        assert_eq!(det.audio_codec.as_deref(), Some("pcm"));
        let _ = std::fs::remove_file(&wav_path);

        let ogg_path = dir.join("wave_test_opus.dat");
        let mut f2 = File::create(&ogg_path).unwrap();
        let mut payload = b"OggS\x00\x02\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x13OpusHead".to_vec();
        payload.resize(48, 0);
        f2.write_all(&payload).unwrap();
        let det2 = detect_from_magic_and_ext(&ogg_path);
        assert_eq!(det2.kind, MediaKind::Audio);
        assert_eq!(det2.audio_codec.as_deref(), Some("opus"));
        let _ = std::fs::remove_file(&ogg_path);

        let mkv_path = dir.join("wave_test_mkv.unknown");
        let mut f3 = File::create(&mkv_path).unwrap();
        f3.write_all(&[0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42, 0x86, 0x81]).unwrap();
        let det3 = detect_from_magic_and_ext(&mkv_path);
        assert_eq!(det3.kind, MediaKind::Video);
        let _ = std::fs::remove_file(&mkv_path);
    }
}
