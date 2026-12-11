# Wave — Universal Media Converter & Audio Unpacker

**Wave** is a lightweight, native desktop media converter for **Windows 10 and Windows 11**, written in **Rust**. It is designed to auto-detect uploaded media files, extract or unpack audio streams losslessly, and convert between audio, video, and image formats while staying fast and within a low memory footprint (`< 200 MB` peak RAM ceiling).

---

## Key Features

* **Automatic File & Stream Detection (`wave-core::probe`)**
  * Upload or drag-and-drop any file (`All Files (*.*)` enabled by default).
  * Inspects magic-byte signatures and `ffprobe` stream headers to detect true container formats, audio/video codecs, sample rates, channel layouts, dimensions, and duration—even when extensions are missing or mismatched.
* **44 Supported Output Formats (`wave-core::models`, `wave-core::engine`)**
  * **Lossless Unpack (`UNPACK`):** Extracts audio streams directly from video containers (`-vn -c:a copy`) with automatic container matching (`.m4a`, `.opus`, `.mp3`, `.flac`, `.ogg`, `.wav`, etc.) and zero re-encoding.
  * **Audio (22 formats):** `MP3`, `WAV` (16-bit), `WAV 24` (24-bit), `FLAC`, `AAC`, `M4A`, `ALAC`, `OGG`, `OPUS`, `WMA`, `AIFF`, `AC3`, `EAC3`, `DTS`, `MP2`, `AMR`, `CAF`, `AU`, `TTA`, `WV` (WavPack), `SPX` (Speex), `MKA`.
  * **Video (11 formats):** `MP4`, `MKV`, `WEBM`, `MOV`, `AVI`, `TS`, `FLV`, `WMV`, `OGV`, `3GP`, `GIF`.
  * **Image (10 formats):** `PNG`, `JPG`, `WEBP`, `BMP`, `TIFF`, `TGA`, `AVIF`, `JXL`, `ICO`, `APNG`.
* **Searchable Format Picker & Quick Presets (`wave-ui`)**
  * Search target formats by name, extension, or codec, and filter by category (`All`, `Audio`, `Video`, `Image`, `Unpack`).
  * Built-in quick presets (`320kbps MP3`, `Lossless WAV`, `Podcast Audio`), LUFS/peak loudness normalization, metadata tag preservation/stripping, and native Windows file/folder dialogs.
* **Low Resource & Thermal Guard**
  * Pure native Rust GUI (`eframe` / `egui`) with event-driven repainting (`~0%` idle CPU/GPU).
  * Bounded worker thread profiles (`Eco`, `Balanced`, `MaxSpeed`), `CREATE_NO_WINDOW` background execution on Windows, and atomic `.wave_tmp_*` writes.
* **Standalone Windows 10/11 Installer (`installer/`)**
  * Inno Setup 6 script (`installer/WaveSetup.iss`) that packages `wave.exe`, `ffmpeg.exe`, `ffprobe.exe`, and `wave_logo.ico` with a Desktop shortcut, Start Menu entry, and clean uninstaller.

---

## Project Structure

```text
Wave/
├── Cargo.toml                 # Rust workspace definition
├── crates/
│   ├── wave-core/             # Core detection, format catalog, and FFmpeg worker engine
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── models.rs      # TargetFormat catalog, options, presets, queue/history types
│   │       ├── probe.rs       # Magic-byte + ffprobe file inspection
│   │       └── engine.rs      # Bounded FFmpeg execution, unpack logic, codec guardrails
│   └── wave-ui/               # Native desktop UI (eframe / egui + rfd + winresource)
│       ├── assets/            # Transparent PNG & multi-size Windows ICO logo
│       ├── build.rs           # Embeds wave_logo.ico into Windows PE executable resources
│       └── src/
│           ├── main.rs        # Window/taskbar icon & native app entrypoint
│           ├── app.rs         # Main layout, searchable format picker, queue & history views
│           ├── icons.rs       # Vector UI icons & hero waveform backdrop
│           └── theme.rs       # Dark obsidian & amber-gold color theme
└── installer/
    ├── WaveSetup.iss          # Inno Setup 6 script for Windows 10 & 11
    └── build_installer.ps1    # Automated release build + FFmpeg staging + installer compile
```

---

## Building & Running from Source (Windows 10/11)

### Prerequisites
* **Rust toolchain** (`stable-x86_64-pc-windows-msvc`) with **Visual Studio C++ Build Tools** and **Windows 10/11 SDK** (`rc.exe` & `link.exe`).
* **FFmpeg & FFprobe** (`ffmpeg.exe` and `ffprobe.exe`) on `PATH`, installed via `winget install Gyan.FFmpeg`, or placed alongside `wave.exe`.
* *(Optional, for building the installer)* **Inno Setup 6** (`winget install JRSoftware.InnoSetup`).

### Commands

```powershell
# Run unit tests
cargo test --workspace

# Build and run the desktop app (release)
cargo run --release -p wave-ui

# Build standalone Windows 10/11 installer (outputs dist\WaveSetup-0.1.0.exe)
.\installer\build_installer.ps1
```
