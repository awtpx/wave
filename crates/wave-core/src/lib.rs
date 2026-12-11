pub mod engine;
pub mod models;
pub mod probe;

pub use models::*;

/// Returns the built-in quick presets shown in the left sidebar and Saved Presets view.
pub fn default_quick_presets() -> Vec<QuickPreset> {
    vec![
        QuickPreset {
            id: "320kbps-mp3",
            name: "320kbps MP3",
            subtitle: "44.1 kHz • Stereo • -14 LUFS",
            format: TargetFormat::Mp3,
            bitrate: BitrateOption::Kbps320,
            sample_rate: SampleRateOption::Hz44100,
            channels: ChannelOption::Stereo,
            normalizer: NormalizerOption::AutoLufs14,
        },
        QuickPreset {
            id: "lossless-wav",
            name: "Lossless WAV",
            subtitle: "48.0 kHz • PCM Uncompressed",
            format: TargetFormat::Wav,
            bitrate: BitrateOption::Lossless,
            sample_rate: SampleRateOption::Hz48000,
            channels: ChannelOption::KeepSource,
            normalizer: NormalizerOption::Disabled,
        },
        QuickPreset {
            id: "podcast-audio",
            name: "Podcast Audio",
            subtitle: "192 kbps MP3 • Mono • -16 LUFS",
            format: TargetFormat::Mp3,
            bitrate: BitrateOption::Kbps192,
            sample_rate: SampleRateOption::Hz44100,
            channels: ChannelOption::Mono,
            normalizer: NormalizerOption::BroadcastLufs16,
        },
    ]
}

pub fn sample_notifications() -> Vec<NotificationItem> {
    let ffmpeg_ready = probe::find_binary("ffmpeg").is_some();
    vec![
        NotificationItem {
            title: if ffmpeg_ready {
                "Media Engine Ready".to_string()
            } else {
                "FFmpeg Missing".to_string()
            },
            detail: if ffmpeg_ready {
                "Auto-detection, unpacking, and transcoding are active.".to_string()
            } else {
                "Install Gyan.FFmpeg to enable encoding.".to_string()
            },
            unread: true,
        },
        NotificationItem {
            title: "Memory Budget Guard".to_string(),
            detail: "Bounded worker mode keeps peak RAM under 200 MB.".to_string(),
            unread: true,
        },
        NotificationItem {
            title: "Smart Format Detection".to_string(),
            detail: "Drop any audio, video, or image file to auto-detect formats.".to_string(),
            unread: true,
        },
    ]
}
