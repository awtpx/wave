use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Audio,
    Video,
    Image,
    Unknown,
}

impl MediaKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Image => "Image",
            Self::Unknown => "File",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatCategory {
    Unpack,
    Audio,
    Video,
    Image,
}

impl FormatCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unpack => "Unpack",
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Image => "Image",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DetectedMedia {
    pub kind: MediaKind,
    pub container_label: String,
    pub audio_codec: Option<String>,
    pub video_codec: Option<String>,
    pub sample_rate_hz: Option<u32>,
    pub channels: Option<u8>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_secs: Option<f64>,
    pub decodable_by_engine: bool,
}

impl DetectedMedia {
    pub fn summary_badge(&self) -> String {
        let mut parts = vec![format!("{} ({})", self.kind.label(), self.container_label)];
        if let Some(ac) = &self.audio_codec {
            parts.push(format!("Audio: {}", ac.to_uppercase()));
        }
        if let Some(vc) = &self.video_codec {
            parts.push(format!("Video: {}", vc.to_uppercase()));
        }
        if let (Some(w), Some(h)) = (self.width, self.height) {
            if w > 0 && h > 0 {
                parts.push(format!("{w}x{h}"));
            }
        }
        if let Some(sr) = self.sample_rate_hz {
            parts.push(format!("{:.1} kHz", sr as f64 / 1000.0));
        }
        if let Some(dur) = self.duration_secs {
            if dur > 0.0 {
                let mins = (dur as u64) / 60;
                let secs = (dur as u64) % 60;
                parts.push(format!("{mins}:{secs:02}"));
            }
        }
        parts.join(" • ")
    }

    pub fn compatible_targets(&self) -> Vec<TargetFormat> {
        match self.kind {
            MediaKind::Audio => TargetFormat::ALL
                .iter()
                .copied()
                .filter(|f| {
                    matches!(
                        f.category(),
                        FormatCategory::Audio | FormatCategory::Unpack
                    )
                })
                .collect(),
            MediaKind::Video => TargetFormat::ALL.to_vec(),
            MediaKind::Image => TargetFormat::ALL
                .iter()
                .copied()
                .filter(|f| {
                    matches!(
                        f.category(),
                        FormatCategory::Image | FormatCategory::Video
                    )
                })
                .collect(),
            MediaKind::Unknown => TargetFormat::ALL.to_vec(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceView {
    Converter,
    BatchQueue,
    ConversionHistory,
    SavedPresets,
    Support,
}

impl WorkspaceView {
    pub fn label(self) -> &'static str {
        match self {
            Self::Converter => "Converter",
            Self::BatchQueue => "Batch Queue",
            Self::ConversionHistory => "Conversion History",
            Self::SavedPresets => "Saved Presets",
            Self::Support => "Support",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetFormat {
    UnpackCopy,
    // Audio formats
    Mp3,
    Wav,
    Wav24,
    Flac,
    Aac,
    M4a,
    Alac,
    Ogg,
    Opus,
    Wma,
    Aiff,
    Ac3,
    Eac3,
    Dts,
    Mp2,
    Amr,
    Caf,
    Au,
    Tta,
    WavPack,
    Speex,
    Mka,
    // Video formats
    Mp4,
    Mkv,
    Webm,
    Mov,
    Avi,
    Ts,
    Flv,
    Wmv,
    Ogv,
    ThreeGp,
    Gif,
    // Image formats
    Png,
    Jpg,
    Webp,
    Bmp,
    Tiff,
    Tga,
    Avif,
    Jxl,
    Ico,
    Apng,
}

impl TargetFormat {
    pub const ALL: &'static [Self] = &[
        Self::UnpackCopy,
        // Audio
        Self::Mp3,
        Self::Wav,
        Self::Wav24,
        Self::Flac,
        Self::Aac,
        Self::M4a,
        Self::Alac,
        Self::Ogg,
        Self::Opus,
        Self::Wma,
        Self::Aiff,
        Self::Ac3,
        Self::Eac3,
        Self::Dts,
        Self::Mp2,
        Self::Amr,
        Self::Caf,
        Self::Au,
        Self::Tta,
        Self::WavPack,
        Self::Speex,
        Self::Mka,
        // Video
        Self::Mp4,
        Self::Mkv,
        Self::Webm,
        Self::Mov,
        Self::Avi,
        Self::Ts,
        Self::Flv,
        Self::Wmv,
        Self::Ogv,
        Self::ThreeGp,
        Self::Gif,
        // Image
        Self::Png,
        Self::Jpg,
        Self::Webp,
        Self::Bmp,
        Self::Tiff,
        Self::Tga,
        Self::Avif,
        Self::Jxl,
        Self::Ico,
        Self::Apng,
    ];

    pub fn category(self) -> FormatCategory {
        match self {
            Self::UnpackCopy => FormatCategory::Unpack,
            Self::Mp3
            | Self::Wav
            | Self::Wav24
            | Self::Flac
            | Self::Aac
            | Self::M4a
            | Self::Alac
            | Self::Ogg
            | Self::Opus
            | Self::Wma
            | Self::Aiff
            | Self::Ac3
            | Self::Eac3
            | Self::Dts
            | Self::Mp2
            | Self::Amr
            | Self::Caf
            | Self::Au
            | Self::Tta
            | Self::WavPack
            | Self::Speex
            | Self::Mka => FormatCategory::Audio,
            Self::Mp4
            | Self::Mkv
            | Self::Webm
            | Self::Mov
            | Self::Avi
            | Self::Ts
            | Self::Flv
            | Self::Wmv
            | Self::Ogv
            | Self::ThreeGp
            | Self::Gif => FormatCategory::Video,
            Self::Png
            | Self::Jpg
            | Self::Webp
            | Self::Bmp
            | Self::Tiff
            | Self::Tga
            | Self::Avif
            | Self::Jxl
            | Self::Ico
            | Self::Apng => FormatCategory::Image,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::UnpackCopy => "UNPACK",
            Self::Mp3 => "MP3",
            Self::Wav => "WAV",
            Self::Wav24 => "WAV 24",
            Self::Flac => "FLAC",
            Self::Aac => "AAC",
            Self::M4a => "M4A",
            Self::Alac => "ALAC",
            Self::Ogg => "OGG",
            Self::Opus => "OPUS",
            Self::Wma => "WMA",
            Self::Aiff => "AIFF",
            Self::Ac3 => "AC3",
            Self::Eac3 => "EAC3",
            Self::Dts => "DTS",
            Self::Mp2 => "MP2",
            Self::Amr => "AMR",
            Self::Caf => "CAF",
            Self::Au => "AU",
            Self::Tta => "TTA",
            Self::WavPack => "WV",
            Self::Speex => "SPX",
            Self::Mka => "MKA",
            Self::Mp4 => "MP4",
            Self::Mkv => "MKV",
            Self::Webm => "WEBM",
            Self::Mov => "MOV",
            Self::Avi => "AVI",
            Self::Ts => "TS",
            Self::Flv => "FLV",
            Self::Wmv => "WMV",
            Self::Ogv => "OGV",
            Self::ThreeGp => "3GP",
            Self::Gif => "GIF",
            Self::Png => "PNG",
            Self::Jpg => "JPG",
            Self::Webp => "WEBP",
            Self::Bmp => "BMP",
            Self::Tiff => "TIFF",
            Self::Tga => "TGA",
            Self::Avif => "AVIF",
            Self::Jxl => "JXL",
            Self::Ico => "ICO",
            Self::Apng => "APNG",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::UnpackCopy => "m4a",
            Self::Mp3 => "mp3",
            Self::Wav | Self::Wav24 => "wav",
            Self::Flac => "flac",
            Self::Aac => "aac",
            Self::M4a | Self::Alac => "m4a",
            Self::Ogg => "ogg",
            Self::Opus => "opus",
            Self::Wma => "wma",
            Self::Aiff => "aiff",
            Self::Ac3 => "ac3",
            Self::Eac3 => "eac3",
            Self::Dts => "dts",
            Self::Mp2 => "mp2",
            Self::Amr => "amr",
            Self::Caf => "caf",
            Self::Au => "au",
            Self::Tta => "tta",
            Self::WavPack => "wv",
            Self::Speex => "spx",
            Self::Mka => "mka",
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Webm => "webm",
            Self::Mov => "mov",
            Self::Avi => "avi",
            Self::Ts => "ts",
            Self::Flv => "flv",
            Self::Wmv => "wmv",
            Self::Ogv => "ogv",
            Self::ThreeGp => "3gp",
            Self::Gif => "gif",
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Webp => "webp",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
            Self::Tga => "tga",
            Self::Avif => "avif",
            Self::Jxl => "jxl",
            Self::Ico => "ico",
            Self::Apng => "apng",
        }
    }

    pub fn is_audio_only(self) -> bool {
        matches!(
            self.category(),
            FormatCategory::Audio | FormatCategory::Unpack
        )
    }

    pub fn is_lossless_or_copy(self) -> bool {
        matches!(
            self,
            Self::UnpackCopy
                | Self::Wav
                | Self::Wav24
                | Self::Flac
                | Self::Alac
                | Self::Aiff
                | Self::Tta
                | Self::WavPack
                | Self::Png
                | Self::Bmp
                | Self::Tiff
        )
    }

    pub fn default_codec_label(self) -> &'static str {
        match self {
            Self::UnpackCopy => "Stream Copy (No Re-encode)",
            Self::Mp3 => "MPEG-1 Layer 3 (LAME)",
            Self::Wav => "PCM 16-bit Uncompressed",
            Self::Wav24 => "PCM 24-bit Studio WAV",
            Self::Flac => "FLAC Lossless Audio",
            Self::Aac => "AAC-LC Raw ADTS",
            Self::M4a => "MPEG-4 Audio (AAC)",
            Self::Alac => "Apple Lossless (ALAC)",
            Self::Ogg => "Ogg Vorbis Audio",
            Self::Opus => "Opus High-Efficiency",
            Self::Wma => "Windows Media Audio v2",
            Self::Aiff => "Apple AIFF Uncompressed",
            Self::Ac3 => "Dolby Digital (AC-3)",
            Self::Eac3 => "Dolby Digital Plus (E-AC-3)",
            Self::Dts => "DTS Coherent Acoustics",
            Self::Mp2 => "MPEG-1 Audio Layer II",
            Self::Amr => "AMR Narrowband Voice",
            Self::Caf => "Core Audio Format (CAF)",
            Self::Au => "Sun/NeXT AU Audio",
            Self::Tta => "True Audio Lossless (TTA)",
            Self::WavPack => "WavPack Hybrid Lossless",
            Self::Speex => "Speex Voice Codec",
            Self::Mka => "Matroska Audio Container",
            Self::Mp4 => "H.264 / AAC MP4",
            Self::Mkv => "Matroska Universal Video",
            Self::Webm => "VP9 / Opus WebM",
            Self::Mov => "QuickTime MOV (H.264/AAC)",
            Self::Avi => "MPEG-4 / MP3 AVI",
            Self::Ts => "MPEG Transport Stream",
            Self::Flv => "Flash Video (H.264/AAC)",
            Self::Wmv => "Windows Media Video",
            Self::Ogv => "Ogg Theora / Vorbis",
            Self::ThreeGp => "3GPP Mobile Video",
            Self::Gif => "Animated GIF",
            Self::Png => "Lossless PNG",
            Self::Jpg => "JPEG High Quality",
            Self::Webp => "Google WebP Image",
            Self::Bmp => "Windows Bitmap (BMP)",
            Self::Tiff => "TIFF Lossless Image",
            Self::Tga => "Truevision TGA",
            Self::Avif => "AV1 Image (AVIF)",
            Self::Jxl => "JPEG XL Image",
            Self::Ico => "Windows Icon (ICO)",
            Self::Apng => "Animated PNG",
        }
    }

    pub fn search_keywords(self) -> &'static str {
        match self {
            Self::UnpackCopy => "unpack extract copy lossless stream demux",
            Self::Mp3 => "mp3 audio mpeg lame",
            Self::Wav => "wav wave pcm uncompressed audio",
            Self::Wav24 => "wav24 24bit studio pcm audio",
            Self::Flac => "flac lossless audio",
            Self::Aac => "aac adts mpeg audio",
            Self::M4a => "m4a mp4 audio aac apple itunes",
            Self::Alac => "alac apple lossless m4a audio",
            Self::Ogg => "ogg vorbis audio",
            Self::Opus => "opus whatsapp voice audio",
            Self::Wma => "wma windows media audio",
            Self::Aiff => "aiff aif apple pcm audio",
            Self::Ac3 => "ac3 dolby digital surround audio",
            Self::Eac3 => "eac3 dolby digital plus audio",
            Self::Dts => "dts dca surround audio",
            Self::Mp2 => "mp2 mpeg layer 2 audio",
            Self::Amr => "amr voice mobile audio",
            Self::Caf => "caf apple core audio",
            Self::Au => "au sun audio",
            Self::Tta => "tta true audio lossless",
            Self::WavPack => "wv wavpack lossless audio",
            Self::Speex => "spx speex voice audio",
            Self::Mka => "mka matroska audio",
            Self::Mp4 => "mp4 h264 video",
            Self::Mkv => "mkv matroska video",
            Self::Webm => "webm vp9 opus video",
            Self::Mov => "mov quicktime apple video",
            Self::Avi => "avi divx xvid video",
            Self::Ts => "ts mpegts transport stream video",
            Self::Flv => "flv flash video",
            Self::Wmv => "wmv windows media video",
            Self::Ogv => "ogv ogg theora video",
            Self::ThreeGp => "3gp mobile video",
            Self::Gif => "gif animated image video",
            Self::Png => "png lossless image",
            Self::Jpg => "jpg jpeg photo image",
            Self::Webp => "webp google image",
            Self::Bmp => "bmp bitmap image",
            Self::Tiff => "tiff tif image",
            Self::Tga => "tga targa image",
            Self::Avif => "avif av1 image",
            Self::Jxl => "jxl jpeg xl image",
            Self::Ico => "ico icon windows image",
            Self::Apng => "apng animated png image",
        }
    }

    pub fn quick_audio_picks() -> &'static [Self] {
        &[
            Self::Mp3,
            Self::Wav,
            Self::Flac,
            Self::M4a,
            Self::Opus,
            Self::UnpackCopy,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitrateOption {
    Kbps320,
    Kbps256,
    Kbps192,
    Kbps128,
    Lossless,
}

impl BitrateOption {
    pub const ALL: &'static [Self] = &[
        Self::Kbps320,
        Self::Kbps256,
        Self::Kbps192,
        Self::Kbps128,
        Self::Lossless,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Kbps320 => "320 kbps (High Quality)",
            Self::Kbps256 => "256 kbps (Balanced)",
            Self::Kbps192 => "192 kbps (Standard)",
            Self::Kbps128 => "128 kbps (Compact)",
            Self::Lossless => "Uncompressed / Lossless",
        }
    }

    pub fn ffmpeg_arg(self) -> &'static str {
        match self {
            Self::Kbps320 => "320k",
            Self::Kbps256 => "256k",
            Self::Kbps192 => "192k",
            Self::Kbps128 => "128k",
            Self::Lossless => "320k",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRateOption {
    Hz44100,
    Hz48000,
    Hz96000,
    KeepSource,
}

impl SampleRateOption {
    pub const ALL: &'static [Self] = &[
        Self::Hz44100,
        Self::Hz48000,
        Self::Hz96000,
        Self::KeepSource,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Hz44100 => "44.1 kHz (CD Quality)",
            Self::Hz48000 => "48.0 kHz (Studio / Video)",
            Self::Hz96000 => "96.0 kHz (Hi-Res Audio)",
            Self::KeepSource => "Match Source Rate",
        }
    }

    pub fn ffmpeg_hz(self) -> Option<&'static str> {
        match self {
            Self::Hz44100 => Some("44100"),
            Self::Hz48000 => Some("48000"),
            Self::Hz96000 => Some("96000"),
            Self::KeepSource => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelOption {
    Stereo,
    Mono,
    KeepSource,
}

impl ChannelOption {
    pub const ALL: &'static [Self] = &[Self::Stereo, Self::Mono, Self::KeepSource];

    pub fn label(self) -> &'static str {
        match self {
            Self::Stereo => "Stereo (2.0)",
            Self::Mono => "Mono (1.0)",
            Self::KeepSource => "Original Layout",
        }
    }

    pub fn ffmpeg_channels(self) -> Option<&'static str> {
        match self {
            Self::Stereo => Some("2"),
            Self::Mono => Some("1"),
            Self::KeepSource => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizerOption {
    AutoLufs14,
    BroadcastLufs16,
    PeakZeroDb,
    Disabled,
}

impl NormalizerOption {
    pub const ALL: &'static [Self] = &[
        Self::AutoLufs14,
        Self::BroadcastLufs16,
        Self::PeakZeroDb,
        Self::Disabled,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::AutoLufs14 => "Auto (-14 LUFS)",
            Self::BroadcastLufs16 => "Podcast (-16 LUFS)",
            Self::PeakZeroDb => "Peak Normalize (0 dB)",
            Self::Disabled => "Disabled (Original)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetadataOption {
    PreserveId3,
    PreserveAll,
    StripAll,
}

impl MetadataOption {
    pub const ALL: &'static [Self] = &[Self::PreserveId3, Self::PreserveAll, Self::StripAll];

    pub fn label(self) -> &'static str {
        match self {
            Self::PreserveId3 => "Preserve ID3 Tags",
            Self::PreserveAll => "Copy All Metadata & Art",
            Self::StripAll => "Strip Metadata (Private)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerformanceProfile {
    Eco,
    Balanced,
    MaxSpeed,
}

impl PerformanceProfile {
    pub const ALL: &'static [Self] = &[Self::Eco, Self::Balanced, Self::MaxSpeed];

    pub fn label(self) -> &'static str {
        match self {
            Self::Eco => "Eco (1 Worker • <90 MB RAM)",
            Self::Balanced => "Balanced (2 Workers • <150 MB RAM)",
            Self::MaxSpeed => "Fast (3 Workers • <200 MB Cap)",
        }
    }

    pub fn max_threads(self) -> &'static str {
        match self {
            Self::Eco => "1",
            Self::Balanced => "2",
            Self::MaxSpeed => "4",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConversionOptions {
    pub target_format: TargetFormat,
    pub bitrate: BitrateOption,
    pub sample_rate: SampleRateOption,
    pub channels: ChannelOption,
    pub normalizer: NormalizerOption,
    pub metadata: MetadataOption,
    pub output_dir: PathBuf,
    pub performance: PerformanceProfile,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        let output_dir = dirs_next::download_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Converted");
        Self {
            target_format: TargetFormat::Mp3,
            bitrate: BitrateOption::Kbps320,
            sample_rate: SampleRateOption::Hz44100,
            channels: ChannelOption::Stereo,
            normalizer: NormalizerOption::AutoLufs14,
            metadata: MetadataOption::PreserveId3,
            output_dir,
            performance: PerformanceProfile::Balanced,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobStatus {
    Pending,
    Converting { progress_pct: u8 },
    Completed,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct QueueItem {
    pub id: u64,
    pub file_name: String,
    pub source_path: PathBuf,
    pub size_mb: f32,
    pub detected: DetectedMedia,
    pub status: JobStatus,
}

#[derive(Debug, Clone)]
pub struct HistoryItem {
    pub source_name: String,
    pub output_summary: String,
    pub output_path: Option<PathBuf>,
    pub duration_label: String,
}

#[derive(Debug, Clone)]
pub struct QuickPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub format: TargetFormat,
    pub bitrate: BitrateOption,
    pub sample_rate: SampleRateOption,
    pub channels: ChannelOption,
    pub normalizer: NormalizerOption,
}

#[derive(Debug, Clone)]
pub struct NotificationItem {
    pub title: String,
    pub detail: String,
    pub unread: bool,
}
