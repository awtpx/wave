use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense,
    Shape, Stroke, UiBuilder, Vec2,
};
use wave_core::engine::{run_batch_jobs, WorkerEvent};
use wave_core::probe::{detect_media, find_binary};
use wave_core::{
    default_quick_presets, sample_notifications, BitrateOption, ChannelOption, ConversionOptions,
    FormatCategory, HistoryItem, JobStatus, MediaKind, MetadataOption, NormalizerOption,
    NotificationItem, PerformanceProfile, QueueItem, QuickPreset, SampleRateOption, TargetFormat,
    WorkspaceView,
};

use crate::icons::{build_hero_backdrop_shapes, paint_icon, IconKind};
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FormatFilterTab {
    All,
    Audio,
    Video,
    Image,
    Unpack,
}

impl FormatFilterTab {
    const ALL: &'static [Self] = &[
        Self::All,
        Self::Audio,
        Self::Video,
        Self::Image,
        Self::Unpack,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Image => "Image",
            Self::Unpack => "Unpack",
        }
    }

    fn matches(self, fmt: TargetFormat) -> bool {
        match self {
            Self::All => true,
            Self::Audio => fmt.category() == FormatCategory::Audio,
            Self::Video => fmt.category() == FormatCategory::Video,
            Self::Image => fmt.category() == FormatCategory::Image,
            Self::Unpack => fmt.category() == FormatCategory::Unpack,
        }
    }
}

pub struct WaveApp {
    active_view: WorkspaceView,
    search_query: String,
    format_search_query: String,
    format_filter_tab: FormatFilterTab,
    focus_format_search: bool,
    options: ConversionOptions,
    queue: Vec<QueueItem>,
    history: Vec<HistoryItem>,
    presets: Vec<QuickPreset>,
    notifications: Vec<NotificationItem>,
    next_job_id: u64,
    is_converting: bool,
    worker_rx: Option<Receiver<WorkerEvent>>,
    show_notifications: bool,
    show_profile_menu: bool,
    show_info_banner: bool,
    status_toast: Option<(String, Instant)>,
    ffmpeg_available: bool,
    logo_texture: Option<egui::TextureHandle>,
}

fn load_header_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let bytes = include_bytes!("../assets/wave_logo_ui.png");
    let icon = eframe::icon_data::from_png_bytes(bytes).ok()?;
    let color_img = egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    );
    Some(ctx.load_texture("wave_brand_logo", color_img, egui::TextureOptions::LINEAR))
}

impl WaveApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_theme(&cc.egui_ctx);
        let ffmpeg_available = find_binary("ffmpeg").is_some();
        let logo_texture = load_header_logo_texture(&cc.egui_ctx);
        Self {
            active_view: WorkspaceView::Converter,
            search_query: String::new(),
            format_search_query: String::new(),
            format_filter_tab: FormatFilterTab::All,
            focus_format_search: false,
            options: ConversionOptions::default(),
            queue: Vec::new(),
            history: Vec::new(),
            presets: default_quick_presets(),
            notifications: sample_notifications(),
            next_job_id: 1,
            is_converting: false,
            worker_rx: None,
            show_notifications: false,
            show_profile_menu: false,
            show_info_banner: false,
            status_toast: None,
            ffmpeg_available,
            logo_texture,
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), Instant::now()));
    }

    fn current_target_menu(&self) -> Vec<TargetFormat> {
        if let Some(first) = self.queue.first() {
            first.detected.compatible_targets()
        } else {
            TargetFormat::ALL.to_vec()
        }
    }

    fn ensure_compatible_target(&mut self) {
        let valid = self.current_target_menu();
        if !valid.contains(&self.options.target_format) {
            if let Some(&first_valid) = valid.first() {
                self.options.target_format = first_valid;
            }
        }
        if let Some(first) = self.queue.first() {
            let src_ext = first
                .source_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if first.detected.kind == MediaKind::Audio
                && src_ext == self.options.target_format.extension()
            {
                let fallback = if src_ext == "mp3" {
                    TargetFormat::Wav
                } else {
                    TargetFormat::Mp3
                };
                if valid.contains(&fallback) {
                    self.options.target_format = fallback;
                }
            } else if first.detected.kind == MediaKind::Image
                && !matches!(
                    self.options.target_format.category(),
                    FormatCategory::Image | FormatCategory::Video
                )
            {
                self.options.target_format = if src_ext == "png" {
                    TargetFormat::Jpg
                } else {
                    TargetFormat::Png
                };
            }
        }
    }

    fn add_files(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let added = paths.len();
        for path in paths {
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown_media")
                .to_string();
            let size_mb = std::fs::metadata(&path)
                .map(|m| (m.len() as f32) / (1024.0 * 1024.0))
                .unwrap_or(0.0);
            let detected = detect_media(&path);
            let id = self.next_job_id;
            self.next_job_id += 1;
            self.queue.push(QueueItem {
                id,
                file_name,
                source_path: path,
                size_mb: size_mb.max(0.01),
                detected,
                status: JobStatus::Pending,
            });
        }
        self.ensure_compatible_target();
        self.active_view = WorkspaceView::Converter;
        self.set_toast(format!("Detected & queued {added} file(s)"));
    }

    fn pick_upload_files(&mut self) {
        // Default to "All Files (*.*)" FIRST so every file in the folder is visible and uploadable
        let dialog = rfd::FileDialog::new()
            .set_title("Upload Any File")
            .add_filter("All Files (*.*)", &["*"])
            .add_filter(
                "Common Media Files",
                &[
                    "wav", "mp3", "flac", "aac", "ogg", "opus", "m4a", "wma", "aiff", "alac",
                    "ac3", "dts", "amr", "wv", "mp4", "mkv", "webm", "mov", "avi", "ts", "flv",
                    "wmv", "3gp", "png", "jpg", "jpeg", "webp", "bmp", "avif", "gif", "tiff",
                ],
            );
        if let Some(files) = dialog.pick_files() {
            self.add_files(files);
        }
    }

    fn pick_output_folder(&mut self) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Select Output Folder")
            .pick_folder()
        {
            self.options.output_dir = folder;
            self.set_toast("Updated output folder");
        }
    }

    fn apply_preset(&mut self, preset: &QuickPreset) {
        self.active_view = WorkspaceView::Converter;
        self.options.target_format = preset.format;
        self.options.bitrate = preset.bitrate;
        self.options.sample_rate = preset.sample_rate;
        self.options.channels = preset.channels;
        self.options.normalizer = preset.normalizer;
        self.set_toast(format!("Applied preset: {}", preset.name));
    }

    fn start_conversion(&mut self) {
        if self.is_converting {
            return;
        }
        let pending_jobs: Vec<QueueItem> = self
            .queue
            .iter()
            .filter(|q| matches!(q.status, JobStatus::Pending | JobStatus::Failed(_)))
            .cloned()
            .collect();
        if pending_jobs.is_empty() {
            self.set_toast("Drop or upload a file first");
            return;
        }
        if !self.ffmpeg_available {
            self.ffmpeg_available = find_binary("ffmpeg").is_some();
        }
        if !self.ffmpeg_available {
            self.set_toast("FFmpeg not found — install Gyan.FFmpeg first");
            return;
        }

        for item in &mut self.queue {
            if matches!(item.status, JobStatus::Failed(_)) {
                item.status = JobStatus::Pending;
            }
        }

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);
        self.is_converting = true;

        let options = self.options.clone();
        std::thread::spawn(move || {
            run_batch_jobs(pending_jobs, options, tx);
        });
        self.set_toast("Converting...");
    }

    fn poll_worker_events(&mut self, ctx: &egui::Context) {
        let mut finished = false;
        if let Some(rx) = self.worker_rx.take() {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    WorkerEvent::Progress { job_id, pct } => {
                        if let Some(item) = self.queue.iter_mut().find(|q| q.id == job_id) {
                            item.status = JobStatus::Converting { progress_pct: pct };
                        }
                    }
                    WorkerEvent::Completed {
                        job_id,
                        output_path,
                        output_summary,
                        elapsed_secs,
                    } => {
                        if let Some(pos) = self.queue.iter().position(|q| q.id == job_id) {
                            let done = self.queue.remove(pos);
                            self.history.insert(
                                0,
                                HistoryItem {
                                    source_name: done.file_name,
                                    output_summary,
                                    output_path: Some(output_path),
                                    duration_label: format!("{elapsed_secs}s"),
                                },
                            );
                            if self.history.len() > 30 {
                                self.history.truncate(30);
                            }
                        }
                    }
                    WorkerEvent::Failed { job_id, error } => {
                        if let Some(item) = self.queue.iter_mut().find(|q| q.id == job_id) {
                            item.status = JobStatus::Failed(error.clone());
                        }
                        self.set_toast(format!("Error: {error}"));
                    }
                    WorkerEvent::AllDone => {
                        self.is_converting = false;
                        finished = true;
                        let failed = self
                            .queue
                            .iter()
                            .filter(|q| matches!(q.status, JobStatus::Failed(_)))
                            .count();
                        if failed == 0 {
                            self.set_toast("Conversion complete!");
                        }
                    }
                }
            }
            if !finished {
                self.worker_rx = Some(rx);
            }
        }
        if self.is_converting {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            self.add_files(dropped);
        }
    }

    fn render_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_header")
            .exact_height(56.0)
            .frame(
                Frame::new()
                    .fill(theme::BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if let Some(tex) = &self.logo_texture {
                            ui.add(
                                egui::Image::new(tex)
                                    .fit_to_exact_size(Vec2::new(40.0, 22.0))
                                    .bg_fill(Color32::TRANSPARENT),
                            );
                        }
                        ui.label(
                            RichText::new("Wave")
                                .size(18.0)
                                .strong()
                                .color(theme::TEXT_PRIMARY),
                        );
                    });

                    ui.add_space(48.0);

                    let search_box_resp = Frame::new()
                        .fill(theme::BG_INPUT)
                        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            ui.set_width(310.0);
                            ui.horizontal(|ui| {
                                paint_icon(ui, IconKind::Search, 15.0, theme::TEXT_MUTED);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.search_query)
                                        .desired_width(275.0)
                                        .frame(false)
                                        .hint_text(
                                            RichText::new("Search formats, presets, history...")
                                                .color(theme::TEXT_MUTED)
                                                .size(13.0),
                                        ),
                                );
                            });
                        });

                    // Live quick-search popup for formats and presets when typing in top search bar
                    let q = self.search_query.trim().to_lowercase();
                    if !q.is_empty() && self.active_view == WorkspaceView::Converter {
                        let popup_id = ui.make_persistent_id("top_search_popup");
                        ui.memory_mut(|m| m.open_popup(popup_id));
                        let available = self.current_target_menu();
                        let presets = self.presets.clone();
                        egui::popup_below_widget(
                            ui,
                            popup_id,
                            &search_box_resp.response,
                            egui::PopupCloseBehavior::CloseOnClickOutside,
                            |ui| {
                                ui.set_min_width(310.0);
                                ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                                    let mut any = false;
                                    for preset in &presets {
                                        if preset.name.to_lowercase().contains(&q)
                                            || preset.subtitle.to_lowercase().contains(&q)
                                        {
                                            any = true;
                                            if ui
                                                .selectable_label(
                                                    false,
                                                    format!("Preset: {} ({})", preset.name, preset.subtitle),
                                                )
                                                .clicked()
                                            {
                                                self.apply_preset(preset);
                                                self.search_query.clear();
                                                ui.close_menu();
                                            }
                                        }
                                    }
                                    for fmt in available {
                                        if fmt.label().to_lowercase().contains(&q)
                                            || fmt.search_keywords().contains(&q)
                                            || fmt.default_codec_label().to_lowercase().contains(&q)
                                        {
                                            any = true;
                                            if ui
                                                .selectable_label(
                                                    self.options.target_format == fmt,
                                                    format!(
                                                        "{} (.{}) — {}",
                                                        fmt.label(),
                                                        fmt.extension(),
                                                        fmt.default_codec_label()
                                                    ),
                                                )
                                                .clicked()
                                            {
                                                self.options.target_format = fmt;
                                                self.search_query.clear();
                                                ui.close_menu();
                                            }
                                        }
                                    }
                                    if !any {
                                        ui.label(
                                            RichText::new("No matching format or preset")
                                                .size(12.0)
                                                .color(theme::TEXT_MUTED),
                                        );
                                    }
                                });
                            },
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;

                        let profile_btn = Frame::new()
                            .fill(theme::BG_CARD_ELEVATED)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(16))
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    paint_icon(ui, IconKind::User, 16.0, theme::GOLD);
                                    paint_icon(
                                        ui,
                                        IconKind::ChevronDown,
                                        12.0,
                                        theme::TEXT_SECONDARY,
                                    );
                                })
                            });
                        if profile_btn
                            .response
                            .interact(Sense::click())
                            .on_hover_text("Performance & Memory Budget")
                            .clicked()
                        {
                            self.show_profile_menu = !self.show_profile_menu;
                            self.show_notifications = false;
                        }

                        let unread_count =
                            self.notifications.iter().filter(|n| n.unread).count();
                        let bell_resp = ui.allocate_ui(Vec2::new(32.0, 32.0), |ui| {
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(32.0, 32.0), Sense::click());
                            let icon_col = if resp.hovered() {
                                theme::TEXT_PRIMARY
                            } else {
                                theme::TEXT_SECONDARY
                            };
                            crate::icons::draw_icon_in_rect(
                                ui.painter(),
                                rect.shrink(6.0),
                                IconKind::Bell,
                                icon_col,
                            );
                            if unread_count > 0 {
                                let badge_center =
                                    egui::pos2(rect.right() - 7.0, rect.top() + 8.0);
                                ui.painter().circle_filled(badge_center, 7.5, theme::GOLD);
                                ui.painter().text(
                                    badge_center,
                                    egui::Align2::CENTER_CENTER,
                                    unread_count.to_string(),
                                    egui::FontId::proportional(10.0),
                                    theme::GOLD_TEXT_DARK,
                                );
                            }
                            resp
                        });
                        if bell_resp
                            .inner
                            .on_hover_text("Notifications")
                            .clicked()
                        {
                            self.show_notifications = !self.show_notifications;
                            self.show_profile_menu = false;
                        }

                        if let Some((msg, when)) = &self.status_toast {
                            if when.elapsed() < Duration::from_secs(4) {
                                Frame::new()
                                    .fill(theme::BG_ACTIVE_NAV)
                                    .stroke(Stroke::new(1.0_f32, theme::GOLD))
                                    .corner_radius(CornerRadius::same(12))
                                    .inner_margin(Margin::symmetric(10, 4))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(msg).size(11.5).color(theme::GOLD),
                                        );
                                    });
                            }
                        }
                    });
                });
            });
    }

    fn render_left_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("left_sidebar")
            .exact_width(215.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme::BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(12, 16)),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    self.sidebar_section_header(ui, "WORKSPACE");
                    self.sidebar_nav_item(
                        ui,
                        IconKind::AudioBars,
                        WorkspaceView::Converter.label(),
                        self.active_view == WorkspaceView::Converter,
                        WorkspaceView::Converter,
                    );
                    self.sidebar_nav_item(
                        ui,
                        IconKind::ListQueue,
                        WorkspaceView::BatchQueue.label(),
                        self.active_view == WorkspaceView::BatchQueue,
                        WorkspaceView::BatchQueue,
                    );
                    self.sidebar_nav_item(
                        ui,
                        IconKind::HistoryClock,
                        WorkspaceView::ConversionHistory.label(),
                        self.active_view == WorkspaceView::ConversionHistory,
                        WorkspaceView::ConversionHistory,
                    );
                    self.sidebar_nav_item(
                        ui,
                        IconKind::StarPreset,
                        WorkspaceView::SavedPresets.label(),
                        self.active_view == WorkspaceView::SavedPresets,
                        WorkspaceView::SavedPresets,
                    );
                    self.sidebar_nav_item(
                        ui,
                        IconKind::SupportHelp,
                        WorkspaceView::Support.label(),
                        self.active_view == WorkspaceView::Support,
                        WorkspaceView::Support,
                    );

                    ui.add_space(20.0);
                    self.sidebar_section_header(ui, "QUICK PRESETS");
                    let presets = self.presets.clone();
                    for (idx, preset) in presets.iter().enumerate() {
                        let icon = match idx {
                            0 => IconKind::VideoAudio,
                            1 => IconKind::AudioBars,
                            _ => IconKind::MicPodcast,
                        };
                        if self.sidebar_action_row(ui, icon, preset.name) {
                            self.apply_preset(preset);
                        }
                    }
                });
            });
    }

    fn sidebar_section_header(&self, ui: &mut egui::Ui, title: &str) {
        ui.add_space(2.0);
        ui.label(
            RichText::new(title)
                .size(10.5)
                .strong()
                .color(theme::TEXT_MUTED),
        );
        ui.add_space(6.0);
    }

    fn sidebar_nav_item(
        &mut self,
        ui: &mut egui::Ui,
        icon: IconKind,
        label: &str,
        selected: bool,
        target: WorkspaceView,
    ) {
        let width = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::click());
        let bg = if selected {
            theme::BG_ACTIVE_NAV
        } else if resp.hovered() {
            theme::BG_CARD
        } else {
            Color32::TRANSPARENT
        };
        let border = if selected {
            Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(245, 184, 28, 70),
            )
        } else {
            Stroke::NONE
        };
        ui.painter()
            .rect(rect, CornerRadius::same(8), bg, border, egui::StrokeKind::Inside);

        if selected {
            let accent = Rect::from_min_size(
                egui::pos2(rect.left() + 1.0, rect.top() + 6.0),
                Vec2::new(3.0, rect.height() - 12.0),
            );
            ui.painter()
                .rect_filled(accent, CornerRadius::same(2), theme::GOLD);
        }

        let fg = if selected {
            theme::GOLD
        } else if resp.hovered() {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_SECONDARY
        };
        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.left() + 20.0, rect.center().y),
            Vec2::splat(16.0),
        );
        crate::icons::draw_icon_in_rect(ui.painter(), icon_rect, icon, fg);
        ui.painter().text(
            egui::pos2(rect.left() + 36.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.5),
            if selected { theme::TEXT_PRIMARY } else { fg },
        );

        if resp.clicked() {
            self.active_view = target;
        }
    }

    fn sidebar_action_row(&self, ui: &mut egui::Ui, icon: IconKind, label: &str) -> bool {
        let width = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(8), theme::BG_CARD);
        }
        let fg = if resp.hovered() {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_SECONDARY
        };
        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.left() + 20.0, rect.center().y),
            Vec2::splat(15.0),
        );
        crate::icons::draw_icon_in_rect(ui.painter(), icon_rect, icon, fg);
        ui.painter().text(
            egui::pos2(rect.left() + 36.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.0),
            fg,
        );
        resp.clicked()
    }

    fn render_right_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("right_queue_panel")
            .exact_width(305.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme::BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(14, 16)),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Conversion Queue")
                                .size(14.5)
                                .strong()
                                .color(theme::TEXT_PRIMARY),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Label::new(
                                        RichText::new("See all").size(12.0).color(theme::GOLD),
                                    )
                                    .sense(Sense::click()),
                                )
                                .clicked()
                            {
                                self.active_view = WorkspaceView::BatchQueue;
                            }
                        });
                    });
                    ui.add_space(10.0);

                    if self.queue.is_empty() {
                        Frame::new()
                            .fill(theme::BG_CARD)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(14))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("Queue is empty.\nDrop any file or click Upload.")
                                        .size(12.5)
                                        .color(theme::TEXT_MUTED),
                                );
                            });
                    } else {
                        let mut remove_idx = None;
                        for (idx, item) in self.queue.iter().take(4).enumerate() {
                            let is_active = matches!(item.status, JobStatus::Converting { .. });
                            let (bg, border, title_col, sub_col) = if is_active {
                                (
                                    theme::GOLD,
                                    Stroke::NONE,
                                    theme::GOLD_TEXT_DARK,
                                    Color32::from_rgb(56, 44, 14),
                                )
                            } else {
                                (
                                    theme::BG_CARD,
                                    Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
                                    theme::TEXT_PRIMARY,
                                    theme::TEXT_MUTED,
                                )
                            };

                            let card = Frame::new()
                                .fill(bg)
                                .stroke(border)
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("{}", idx + 1))
                                                .size(13.0)
                                                .strong()
                                                .color(if is_active {
                                                    theme::GOLD_TEXT_DARK
                                                } else {
                                                    theme::TEXT_MUTED
                                                }),
                                        );
                                        ui.add_space(6.0);
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&item.file_name)
                                                        .size(13.0)
                                                        .strong()
                                                        .color(title_col),
                                                )
                                                .truncate(),
                                            );
                                            let status_str = match &item.status {
                                                JobStatus::Pending => format!(
                                                    "{:.1} MB • {} • Pending",
                                                    item.size_mb, item.detected.container_label
                                                ),
                                                JobStatus::Converting { progress_pct } => {
                                                    format!(
                                                        "{:.1} MB • Converting... {}%",
                                                        item.size_mb, progress_pct
                                                    )
                                                }
                                                JobStatus::Completed => {
                                                    format!("{:.1} MB • Completed", item.size_mb)
                                                }
                                                JobStatus::Failed(e) => format!("Failed: {e}"),
                                            };
                                            ui.label(
                                                RichText::new(status_str).size(11.5).color(sub_col),
                                            );
                                        });
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if is_active {
                                                    paint_icon(
                                                        ui,
                                                        IconKind::AudioBars,
                                                        16.0,
                                                        theme::GOLD_TEXT_DARK,
                                                    );
                                                } else {
                                                    paint_icon(
                                                        ui,
                                                        IconKind::ClockPending,
                                                        16.0,
                                                        theme::TEXT_MUTED,
                                                    );
                                                }
                                            },
                                        );
                                    });
                                });

                            if card
                                .response
                                .interact(Sense::click())
                                .on_hover_text("Right-click to remove from queue")
                                .secondary_clicked()
                            {
                                remove_idx = Some(idx);
                            }
                            ui.add_space(6.0);
                        }
                        if let Some(i) = remove_idx {
                            self.queue.remove(i);
                            self.ensure_compatible_target();
                        }
                    }

                    ui.add_space(18.0);

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Recent Conversions")
                                .size(14.5)
                                .strong()
                                .color(theme::TEXT_PRIMARY),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Label::new(
                                        RichText::new("See all").size(12.0).color(theme::GOLD),
                                    )
                                    .sense(Sense::click()),
                                )
                                .clicked()
                            {
                                self.active_view = WorkspaceView::ConversionHistory;
                            }
                        });
                    });
                    ui.add_space(10.0);

                    if self.history.is_empty() {
                        Frame::new()
                            .fill(theme::BG_CARD)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("Completed files will appear here.")
                                        .size(12.0)
                                        .color(theme::TEXT_MUTED),
                                );
                            });
                    } else {
                        for item in self.history.iter().take(5) {
                            let row = Frame::new()
                                .fill(theme::BG_CARD)
                                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(12, 9))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        paint_icon(
                                            ui,
                                            IconKind::CheckFilled,
                                            16.0,
                                            theme::GREEN_OK,
                                        );
                                        ui.add_space(6.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(format!(
                                                    "{} -> {}",
                                                    item.source_name, item.output_summary
                                                ))
                                                .size(12.2)
                                                .color(theme::TEXT_PRIMARY),
                                            )
                                            .truncate(),
                                        );
                                    });
                                });
                            if let Some(out_path) = &item.output_path {
                                if row
                                    .response
                                    .interact(Sense::click())
                                    .on_hover_text("Click to open output folder")
                                    .clicked()
                                {
                                    if let Some(parent) = out_path.parent() {
                                        let _ = std::process::Command::new("explorer")
                                            .arg(parent)
                                            .spawn();
                                    }
                                }
                            }
                            ui.add_space(6.0);
                        }
                    }
                });
            });
    }

    fn render_center_workspace(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(theme::BG_APP)
                    .inner_margin(Margin::symmetric(20, 16)),
            )
            .show(ctx, |ui| match self.active_view {
                WorkspaceView::Converter => self.render_converter_main(ui),
                other => self.render_workspace_view(ui, other),
            });
    }

    fn render_converter_main(&mut self, ui: &mut egui::Ui) {
        let total_height = ui.available_height();
        let footer_h = 56.0;
        let available_formats = self.current_target_menu();

        let (hero_title, hero_subtitle, detected_badge) = if let Some(first) = self.queue.first() {
            let title = match first.detected.kind {
                MediaKind::Audio => "Universal Audio Converter",
                MediaKind::Video => "Video to Audio & Media Converter",
                MediaKind::Image => "Image Format Converter",
                MediaKind::Unknown => "Universal File Converter",
            };
            let sub = if first.detected.decodable_by_engine {
                "Detected media stream. Search or select any compatible target format below."
            } else {
                "File inspected — no audio, video, or image media stream was detected in this file."
            };
            (title, sub, Some(first.detected.summary_badge()))
        } else {
            (
                "Universal Media Converter",
                "Upload or drop any file — Wave auto-detects its real format and offers all compatible targets.",
                None,
            )
        };

        ScrollArea::vertical()
            .max_height((total_height - footer_h - 8.0).max(220.0))
            .show(ui, |ui| {
                // 1. HERO BANNER CARD
                let mut bg_slot = None;
                let hero_resp = Frame::new()
                    .fill(theme::BG_HERO)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(22, 20))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        bg_slot = Some(ui.painter().add(Shape::Noop));

                        let max_text_w = (ui.available_width() * 0.56).max(320.0);
                        ui.vertical(|ui| {
                            ui.set_max_width(max_text_w);
                            ui.label(
                                RichText::new(hero_title)
                                    .size(23.0)
                                    .strong()
                                    .color(theme::TEXT_PRIMARY),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(hero_subtitle)
                                    .size(12.8)
                                    .color(theme::TEXT_SECONDARY),
                            );

                            if let Some(badge) = &detected_badge {
                                ui.add_space(8.0);
                                Frame::new()
                                    .fill(theme::BG_ACTIVE_NAV)
                                    .stroke(Stroke::new(1.0_f32, theme::GOLD))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(10, 4))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(format!("Detected: {badge}"))
                                                .size(11.5)
                                                .color(theme::GOLD),
                                        );
                                    });
                            }

                            ui.add_space(16.0);

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                let upload_btn = ui.add_sized(
                                    Vec2::new(166.0, 40.0),
                                    egui::Button::new("")
                                        .fill(theme::GOLD)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(10)),
                                );
                                let ur = upload_btn.rect;
                                if upload_btn.hovered() {
                                    ui.painter().rect_filled(
                                        ur,
                                        CornerRadius::same(10),
                                        theme::GOLD_HOVER,
                                    );
                                }
                                let icon_r = Rect::from_center_size(
                                    egui::pos2(ur.left() + 26.0, ur.center().y),
                                    Vec2::splat(17.0),
                                );
                                crate::icons::draw_icon_in_rect(
                                    ui.painter(),
                                    icon_r,
                                    IconKind::Upload,
                                    theme::GOLD_TEXT_DARK,
                                );
                                ui.painter().text(
                                    egui::pos2(ur.left() + 44.0, ur.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    "UPLOAD FILE",
                                    egui::FontId::proportional(13.0),
                                    theme::GOLD_TEXT_DARK,
                                );
                                if upload_btn.clicked() {
                                    self.pick_upload_files();
                                }

                                if self
                                    .circular_icon_button(
                                        ui,
                                        IconKind::Gear,
                                        "Performance & Memory Settings",
                                    )
                                    .clicked()
                                {
                                    self.show_profile_menu = !self.show_profile_menu;
                                }
                                if self
                                    .circular_icon_button(
                                        ui,
                                        IconKind::Info,
                                        "Auto-Detection & Unpack Info",
                                    )
                                    .clicked()
                                {
                                    self.show_info_banner = !self.show_info_banner;
                                }
                                if self
                                    .circular_icon_button(
                                        ui,
                                        IconKind::Share,
                                        "Show Current Target Summary",
                                    )
                                    .clicked()
                                {
                                    self.set_toast(format!(
                                        "Target: {} • {}",
                                        self.options.target_format.label(),
                                        self.options.bitrate.label()
                                    ));
                                }
                            });

                            if self.show_info_banner {
                                ui.add_space(10.0);
                                Frame::new()
                                    .fill(theme::BG_INPUT)
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SOFT))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(12, 8))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(
                                                "Upload any file (*.*): Wave inspects file signatures and stream headers automatically and unlocks 40+ audio, video, image, and lossless UNPACK targets.",
                                            )
                                            .size(11.8)
                                            .color(theme::TEXT_SECONDARY),
                                        );
                                    });
                            }
                        });

                        ui.add_space(16.0);

                        // TARGET FORMAT SEARCHABLE DROPDOWN + QUICK PICKS
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                            ui.label(
                                RichText::new("Target Format:")
                                    .size(12.8)
                                    .color(theme::TEXT_SECONDARY),
                            );

                            self.render_target_format_dropdown(ui, &available_formats);

                            // Compact quick-pick pills for the top few relevant formats
                            let quick: Vec<TargetFormat> = available_formats
                                .iter()
                                .copied()
                                .filter(|f| TargetFormat::quick_audio_picks().contains(f))
                                .take(4)
                                .collect();
                            for fmt in quick {
                                let active = self.options.target_format == fmt;
                                if self.format_pill(ui, fmt.label(), active) {
                                    self.options.target_format = fmt;
                                }
                            }
                        });
                    });

                if let Some(slot) = bg_slot {
                    let shapes = build_hero_backdrop_shapes(hero_resp.response.rect);
                    ui.painter().set(slot, Shape::Vec(shapes));
                }

                ui.add_space(20.0);

                // 2. CONVERSION OPTIONS HEADER
                ui.label(
                    RichText::new("Conversion Options")
                        .size(16.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new("Configure output parameters & destination")
                        .size(12.5)
                        .color(theme::TEXT_MUTED),
                );
                ui.add_space(12.0);

                // Exact pixel-aligned 4-column grid
                let avail_w = ui.available_width();
                let gap = 10.0_f32;
                let col_w = ((avail_w - gap * 3.0) / 4.0).floor().max(120.0);
                let save_w = col_w * 2.0 + gap;
                let card_h = 74.0_f32;
                let is_copy_or_image = self.options.target_format == TargetFormat::UnpackCopy
                    || !self.options.target_format.is_audio_only();

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;

                    option_dropdown_card(
                        ui,
                        "opt_bitrate",
                        col_w,
                        card_h,
                        IconKind::BitrateBars,
                        "Bitrate",
                        if is_copy_or_image {
                            "Not modified"
                        } else {
                            self.options.bitrate.label()
                        },
                        |ui| {
                            for &opt in BitrateOption::ALL {
                                if ui
                                    .selectable_label(self.options.bitrate == opt, opt.label())
                                    .clicked()
                                {
                                    self.options.bitrate = opt;
                                    ui.close_menu();
                                }
                            }
                        },
                    );

                    option_dropdown_card(
                        ui,
                        "opt_sample_rate",
                        col_w,
                        card_h,
                        IconKind::SamplePulse,
                        "Sample Rate",
                        if is_copy_or_image {
                            "Match Source"
                        } else {
                            self.options.sample_rate.label()
                        },
                        |ui| {
                            for &opt in SampleRateOption::ALL {
                                if ui
                                    .selectable_label(
                                        self.options.sample_rate == opt,
                                        opt.label(),
                                    )
                                    .clicked()
                                {
                                    self.options.sample_rate = opt;
                                    ui.close_menu();
                                }
                            }
                        },
                    );

                    option_dropdown_card(
                        ui,
                        "opt_channels",
                        col_w,
                        card_h,
                        IconKind::ChannelsSliders,
                        "Channels",
                        if is_copy_or_image {
                            "Original Layout"
                        } else {
                            self.options.channels.label()
                        },
                        |ui| {
                            for &opt in ChannelOption::ALL {
                                if ui
                                    .selectable_label(self.options.channels == opt, opt.label())
                                    .clicked()
                                {
                                    self.options.channels = opt;
                                    ui.close_menu();
                                }
                            }
                        },
                    );

                    let codec_label = self.options.target_format.default_codec_label();
                    option_dropdown_card(
                        ui,
                        "opt_codec",
                        col_w,
                        card_h,
                        IconKind::CodecSpeaker,
                        "Codec",
                        codec_label,
                        |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} (.{})",
                                    self.options.target_format.label(),
                                    self.options.target_format.extension()
                                ))
                                .size(12.0)
                                .strong()
                                .color(theme::GOLD),
                            );
                            ui.label(
                                RichText::new("Use Target Format dropdown above to search all 40+ formats.")
                                    .size(11.5)
                                    .color(theme::TEXT_MUTED),
                            );
                        },
                    );
                });

                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;

                    option_dropdown_card(
                        ui,
                        "opt_norm",
                        col_w,
                        card_h,
                        IconKind::AudioBars,
                        "Normalizer",
                        if is_copy_or_image {
                            "Disabled"
                        } else {
                            self.options.normalizer.label()
                        },
                        |ui| {
                            for &opt in NormalizerOption::ALL {
                                if ui
                                    .selectable_label(self.options.normalizer == opt, opt.label())
                                    .clicked()
                                {
                                    self.options.normalizer = opt;
                                    ui.close_menu();
                                }
                            }
                        },
                    );

                    option_dropdown_card(
                        ui,
                        "opt_meta",
                        col_w,
                        card_h,
                        IconKind::TagMetadata,
                        "Metadata",
                        self.options.metadata.label(),
                        |ui| {
                            for &opt in MetadataOption::ALL {
                                if ui
                                    .selectable_label(self.options.metadata == opt, opt.label())
                                    .clicked()
                                {
                                    self.options.metadata = opt;
                                    ui.close_menu();
                                }
                            }
                        },
                    );

                    if self.save_to_card(ui, save_w, card_h) {
                        self.pick_output_folder();
                    }
                });
            });

        // 3. BOTTOM STATUS + CONVERT BAR
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(2.0);
            Frame::new()
                .fill(theme::BG_APP)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let pending_count = self.queue.len();
                        let total_mb: f32 = self.queue.iter().map(|q| q.size_mb).sum();
                        let est_secs = ((total_mb * 0.30).round() as u32).max(1);
                        let summary = if self.is_converting {
                            format!(
                                "Converting {} file(s) ({:.1} MB) • {} • Peak RAM cap < 200 MB",
                                pending_count,
                                total_mb,
                                self.options.performance.label()
                            )
                        } else if pending_count == 0 {
                            if self.ffmpeg_available {
                                "Ready • Upload or drop any file to auto-detect & convert".to_string()
                            } else {
                                "FFmpeg not found • Install Gyan.FFmpeg to enable conversion".to_string()
                            }
                        } else {
                            format!(
                                "Ready to convert {} file{} ({:.1} MB) -> {} (.{}) • Est: ~{}s",
                                pending_count,
                                if pending_count == 1 { "" } else { "s" },
                                total_mb,
                                self.options.target_format.label(),
                                self.options.target_format.extension(),
                                est_secs
                            )
                        };
                        ui.label(
                            RichText::new(summary)
                                .size(12.5)
                                .color(theme::TEXT_SECONDARY),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let label = if self.is_converting {
                                "WORKING..."
                            } else {
                                "CONVERT"
                            };
                            let btn = ui.add_sized(
                                Vec2::new(136.0, 40.0),
                                egui::Button::new("")
                                    .fill(theme::GOLD)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(10)),
                            );
                            let br = btn.rect;
                            if btn.hovered() && !self.is_converting {
                                ui.painter().rect_filled(
                                    br,
                                    CornerRadius::same(10),
                                    theme::GOLD_HOVER,
                                );
                            }
                            let icon_r = Rect::from_center_size(
                                egui::pos2(br.left() + 26.0, br.center().y),
                                Vec2::splat(16.0),
                            );
                            crate::icons::draw_icon_in_rect(
                                ui.painter(),
                                icon_r,
                                IconKind::ConvertRefresh,
                                theme::GOLD_TEXT_DARK,
                            );
                            ui.painter().text(
                                egui::pos2(br.left() + 44.0, br.center().y),
                                egui::Align2::LEFT_CENTER,
                                label,
                                egui::FontId::proportional(13.5),
                                theme::GOLD_TEXT_DARK,
                            );
                            if btn.clicked() && !self.is_converting {
                                self.start_conversion();
                            }
                        });
                    });
                });
        });
    }

    fn render_target_format_dropdown(&mut self, ui: &mut egui::Ui, available: &[TargetFormat]) {
        let cur = self.options.target_format;
        let btn_w = 248.0_f32;
        let btn_h = 30.0_f32;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, btn_h), Sense::click());
        let border = if resp.hovered() {
            Stroke::new(1.2_f32, theme::GOLD)
        } else {
            Stroke::new(1.0_f32, theme::GOLD)
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(8),
            theme::BG_ACTIVE_NAV,
            border,
            egui::StrokeKind::Inside,
        );
        ui.painter().circle_filled(
            egui::pos2(rect.left() + 13.0, rect.center().y),
            3.2,
            theme::GOLD,
        );
        let summary = format!("{}  •  {}", cur.label(), cur.default_codec_label());
        let max_c = 28;
        let shown = if summary.chars().count() > max_c {
            let s: String = summary.chars().take(max_c - 1).collect();
            format!("{s}...")
        } else {
            summary
        };
        ui.painter().text(
            egui::pos2(rect.left() + 24.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            shown,
            egui::FontId::proportional(12.0),
            theme::TEXT_PRIMARY,
        );
        let chev_rect = Rect::from_center_size(
            egui::pos2(rect.right() - 15.0, rect.center().y),
            Vec2::splat(10.0),
        );
        crate::icons::draw_icon_in_rect(
            ui.painter(),
            chev_rect,
            IconKind::ChevronDown,
            theme::GOLD,
        );

        let popup_id = ui.make_persistent_id("target_format_searchable_dropdown");
        if resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
            self.focus_format_search = true;
        }

        egui::popup_below_widget(
            ui,
            popup_id,
            &resp,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_width(350.0);
                // Search input
                Frame::new()
                    .fill(theme::BG_INPUT)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SOFT))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            paint_icon(ui, IconKind::Search, 14.0, theme::TEXT_MUTED);
                            let search_edit = ui.add(
                                egui::TextEdit::singleline(&mut self.format_search_query)
                                    .desired_width(295.0)
                                    .frame(false)
                                    .hint_text(
                                        RichText::new("Search format (mp3, opus, flac, mp4, webp...)")
                                            .size(12.0)
                                            .color(theme::TEXT_MUTED),
                                    ),
                            );
                            if self.focus_format_search {
                                search_edit.request_focus();
                                self.focus_format_search = false;
                            }
                        });
                    });

                ui.add_space(6.0);

                // Category filter tabs
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    for &tab in FormatFilterTab::ALL {
                        let active = self.format_filter_tab == tab;
                        if ui
                            .selectable_label(
                                active,
                                RichText::new(tab.label()).size(11.5).color(if active {
                                    theme::GOLD
                                } else {
                                    theme::TEXT_SECONDARY
                                }),
                            )
                            .clicked()
                        {
                            self.format_filter_tab = tab;
                        }
                    }
                });

                ui.add_space(4.0);
                ui.separator();

                let q = self.format_search_query.trim().to_lowercase();
                ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    let mut count = 0;
                    for &fmt in available {
                        if !self.format_filter_tab.matches(fmt) {
                            continue;
                        }
                        if !q.is_empty()
                            && !fmt.label().to_lowercase().contains(&q)
                            && !fmt.extension().contains(&q)
                            && !fmt.default_codec_label().to_lowercase().contains(&q)
                            && !fmt.search_keywords().contains(&q)
                        {
                            continue;
                        }
                        count += 1;
                        let selected = self.options.target_format == fmt;
                        let row_resp = ui.selectable_label(
                            selected,
                            format!(
                                "{:<7} (.{})  —  {}  [{}]",
                                fmt.label(),
                                fmt.extension(),
                                fmt.default_codec_label(),
                                fmt.category().label()
                            ),
                        );
                        if row_resp.clicked() {
                            self.options.target_format = fmt;
                            self.format_search_query.clear();
                            ui.close_menu();
                        }
                    }
                    if count == 0 {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("No matching format in this category. Try 'All'.")
                                .size(12.0)
                                .color(theme::TEXT_MUTED),
                        );
                    }
                });
            },
        );
    }

    fn save_to_card(&self, ui: &mut egui::Ui, width: f32, height: f32) -> bool {
        let (rect, _resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        ui.painter().rect(
            rect,
            CornerRadius::same(10),
            theme::BG_CARD,
            Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
            egui::StrokeKind::Inside,
        );

        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.left() + 22.0, rect.top() + 24.0),
            Vec2::splat(15.0),
        );
        crate::icons::draw_icon_in_rect(ui.painter(), icon_rect, IconKind::FolderSave, theme::GOLD);

        ui.painter().text(
            egui::pos2(rect.left() + 36.0, rect.top() + 24.0),
            egui::Align2::LEFT_CENTER,
            "Save To",
            egui::FontId::proportional(13.0),
            theme::TEXT_PRIMARY,
        );
        let chev_rect = Rect::from_center_size(
            egui::pos2(rect.left() + 92.0, rect.top() + 24.5),
            Vec2::splat(10.0),
        );
        crate::icons::draw_icon_in_rect(
            ui.painter(),
            chev_rect,
            IconKind::ChevronDown,
            theme::TEXT_MUTED,
        );

        let path_str = self.options.output_dir.to_string_lossy();
        let max_chars = ((width - 122.0) / 6.7).max(12.0) as usize;
        let display_path = if path_str.chars().count() > max_chars {
            let tail: String = path_str
                .chars()
                .rev()
                .take(max_chars.saturating_sub(3))
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            format!("...{tail}")
        } else {
            path_str.to_string()
        };
        ui.painter().text(
            egui::pos2(rect.left() + 14.0, rect.top() + 49.0),
            egui::Align2::LEFT_CENTER,
            display_path,
            egui::FontId::proportional(12.0),
            theme::TEXT_MUTED,
        );

        let btn_rect = Rect::from_center_size(
            egui::pos2(rect.right() - 55.0, rect.center().y),
            Vec2::new(82.0, 30.0),
        );
        let mut clicked = false;
        ui.allocate_new_ui(UiBuilder::new().max_rect(btn_rect), |ui| {
            let browse_btn = ui.add_sized(
                Vec2::new(82.0, 30.0),
                egui::Button::new(
                    RichText::new("Browse...")
                        .size(12.0)
                        .color(theme::TEXT_PRIMARY),
                )
                .fill(theme::BG_CARD_ELEVATED)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SOFT))
                .corner_radius(CornerRadius::same(7)),
            );
            clicked = browse_btn.clicked();
        });
        clicked
    }

    fn circular_icon_button(
        &self,
        ui: &mut egui::Ui,
        icon: IconKind,
        tooltip: &str,
    ) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
        let bg = if resp.hovered() {
            Color32::from_rgb(46, 50, 58)
        } else {
            theme::BG_CARD_ELEVATED
        };
        let border = if resp.hovered() {
            theme::GOLD
        } else {
            theme::BORDER_SOFT
        };
        ui.painter()
            .circle(rect.center(), 18.0, bg, Stroke::new(1.0_f32, border));
        crate::icons::draw_icon_in_rect(
            ui.painter(),
            rect.shrink(10.0),
            icon,
            theme::TEXT_SECONDARY,
        );
        resp.on_hover_text(tooltip)
    }

    fn format_pill(&self, ui: &mut egui::Ui, label: &str, active: bool) -> bool {
        let text_w = label.len() as f32 * 6.8 + 25.0;
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(text_w.max(54.0), 30.0), Sense::click());
        let bg = if active {
            theme::BG_ACTIVE_NAV
        } else if resp.hovered() {
            theme::BG_CARD_ELEVATED
        } else {
            theme::BG_INPUT
        };
        let border = if active {
            Stroke::new(1.3_f32, theme::GOLD)
        } else if resp.hovered() {
            Stroke::new(1.0_f32, theme::BORDER_SOFT)
        } else {
            Stroke::new(1.0_f32, theme::BORDER_SUBTLE)
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(15),
            bg,
            border,
            egui::StrokeKind::Inside,
        );

        let dot_col = if active {
            theme::GOLD
        } else {
            theme::TEXT_MUTED
        };
        ui.painter()
            .circle_filled(egui::pos2(rect.left() + 11.0, rect.center().y), 2.6, dot_col);
        ui.painter().text(
            egui::pos2(rect.left() + 19.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(11.5),
            if active {
                theme::GOLD
            } else {
                theme::TEXT_SECONDARY
            },
        );
        resp.clicked()
    }

    fn render_workspace_view(&mut self, ui: &mut egui::Ui, view: WorkspaceView) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(view.label())
                        .size(22.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Back to Converter").clicked() {
                        self.active_view = WorkspaceView::Converter;
                    }
                });
            });
            ui.add_space(14.0);

            match view {
                WorkspaceView::Converter => {}
                WorkspaceView::BatchQueue => {
                    ui.horizontal(|ui| {
                        if ui.button("Upload File...").clicked() {
                            self.pick_upload_files();
                        }
                        if ui.button("Clear Queue").clicked() && !self.is_converting {
                            self.queue.clear();
                        }
                        if ui.button("Convert All").clicked() && !self.is_converting {
                            self.start_conversion();
                        }
                    });
                    ui.add_space(12.0);
                    let mut remove_idx = None;
                    for (idx, item) in self.queue.iter().enumerate() {
                        Frame::new()
                            .fill(theme::BG_CARD)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("#{}", idx + 1))
                                            .strong()
                                            .color(theme::GOLD),
                                    );
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(&item.file_name)
                                                .strong()
                                                .color(theme::TEXT_PRIMARY),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{:.1} MB • {}",
                                                item.size_mb,
                                                item.detected.summary_badge()
                                            ))
                                            .size(11.5)
                                            .color(theme::TEXT_MUTED),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if !self.is_converting && ui.button("Remove").clicked() {
                                            remove_idx = Some(idx);
                                        }
                                    });
                                });
                            });
                        ui.add_space(6.0);
                    }
                    if let Some(i) = remove_idx {
                        self.queue.remove(i);
                        self.ensure_compatible_target();
                    }
                }
                WorkspaceView::ConversionHistory => {
                    if ui.button("Clear History").clicked() {
                        self.history.clear();
                    }
                    ui.add_space(10.0);
                    let query = self.search_query.to_lowercase();
                    for item in &self.history {
                        if !query.is_empty()
                            && !item.source_name.to_lowercase().contains(&query)
                            && !item.output_summary.to_lowercase().contains(&query)
                        {
                            continue;
                        }
                        Frame::new()
                            .fill(theme::BG_CARD)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    paint_icon(ui, IconKind::CheckFilled, 16.0, theme::GREEN_OK);
                                    ui.label(
                                        RichText::new(format!(
                                            "{}  ->  {}",
                                            item.source_name, item.output_summary
                                        ))
                                        .color(theme::TEXT_PRIMARY),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(&item.duration_label)
                                                .color(theme::TEXT_MUTED),
                                        );
                                    });
                                });
                            });
                        ui.add_space(6.0);
                    }
                }
                WorkspaceView::SavedPresets => {
                    let presets = self.presets.clone();
                    for preset in presets {
                        Frame::new()
                            .fill(theme::BG_CARD)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(preset.name)
                                                .size(15.0)
                                                .strong()
                                                .color(theme::TEXT_PRIMARY),
                                        );
                                        ui.label(
                                            RichText::new(preset.subtitle)
                                                .size(12.5)
                                                .color(theme::TEXT_MUTED),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.button("Apply Preset").clicked() {
                                            self.apply_preset(&preset);
                                        }
                                    });
                                });
                            });
                        ui.add_space(8.0);
                    }
                }
                WorkspaceView::Support => {
                    Frame::new()
                        .fill(theme::BG_CARD)
                        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(18))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new("Wave Engine & Format Detection Status")
                                    .size(16.0)
                                    .strong()
                                    .color(theme::GOLD),
                            );
                            ui.add_space(8.0);
                            let ff_status = if self.ffmpeg_available {
                                "Detected & Ready"
                            } else {
                                "Not found on PATH or WinGet"
                            };
                            ui.label(format!("• FFmpeg Media Engine: {ff_status}"));
                            ui.label(format!("• Supported Target Formats: {} formats (Audio, Video, Image, Unpack)", TargetFormat::ALL.len()));
                            ui.label("• Upload Filter: All Files (*.*) enabled by default.");
                            ui.label("• Memory Guard: Bounded streaming worker mode keeps peak RAM under 200 MB.");
                        });
                }
            }
        });
    }

    fn render_popovers(&mut self, ctx: &egui::Context) {
        if self.show_notifications {
            egui::Window::new("Notifications")
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-16.0, 62.0))
                .collapsible(false)
                .resizable(false)
                .fixed_size(Vec2::new(290.0, 200.0))
                .show(ctx, |ui| {
                    for n in &mut self.notifications {
                        Frame::new()
                            .fill(theme::BG_CARD)
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(RichText::new(&n.title).strong().color(theme::GOLD));
                                ui.label(
                                    RichText::new(&n.detail)
                                        .size(11.5)
                                        .color(theme::TEXT_SECONDARY),
                                );
                            });
                        ui.add_space(4.0);
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Mark all read").clicked() {
                            for n in &mut self.notifications {
                                n.unread = false;
                            }
                        }
                        if ui.button("Close").clicked() {
                            self.show_notifications = false;
                        }
                    });
                });
        }

        if self.show_profile_menu {
            egui::Window::new("Performance & Memory Budget")
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-16.0, 62.0))
                .collapsible(false)
                .resizable(false)
                .fixed_size(Vec2::new(280.0, 170.0))
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Worker & RAM Ceiling")
                            .size(12.5)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.add_space(6.0);
                    for &prof in PerformanceProfile::ALL {
                        if ui
                            .radio_value(&mut self.options.performance, prof, prof.label())
                            .clicked()
                        {
                            self.set_toast(format!("Profile: {}", prof.label()));
                        }
                    }
                    ui.add_space(8.0);
                    if ui.button("Close").clicked() {
                        self.show_profile_menu = false;
                    }
                });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn option_dropdown_card<F>(
    ui: &mut egui::Ui,
    id_salt: &str,
    width: f32,
    height: f32,
    icon: IconKind,
    title: &str,
    value: &str,
    menu_body: F,
) where
    F: FnOnce(&mut egui::Ui),
{
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let border = if resp.hovered() {
        Stroke::new(1.0_f32, theme::GOLD)
    } else {
        Stroke::new(1.0_f32, theme::BORDER_SUBTLE)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        theme::BG_CARD,
        border,
        egui::StrokeKind::Inside,
    );

    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 22.0, rect.top() + 24.0),
        Vec2::splat(15.0),
    );
    crate::icons::draw_icon_in_rect(ui.painter(), icon_rect, icon, theme::GOLD);

    ui.painter().text(
        egui::pos2(rect.left() + 36.0, rect.top() + 24.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(13.0),
        theme::TEXT_PRIMARY,
    );

    let chev_x = (rect.left() + 36.0 + title.len() as f32 * 7.5 + 10.0).min(rect.right() - 18.0);
    let chev_rect = Rect::from_center_size(
        egui::pos2(chev_x, rect.top() + 24.5),
        Vec2::splat(10.0),
    );
    crate::icons::draw_icon_in_rect(
        ui.painter(),
        chev_rect,
        IconKind::ChevronDown,
        theme::TEXT_MUTED,
    );

    let max_chars = ((width - 28.0) / 6.7).max(10.0) as usize;
    let display_val = if value.chars().count() > max_chars {
        let cut: String = value.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{cut}...")
    } else {
        value.to_string()
    };
    ui.painter().text(
        egui::pos2(rect.left() + 14.0, rect.top() + 49.0),
        egui::Align2::LEFT_CENTER,
        display_val,
        egui::FontId::proportional(12.0),
        theme::TEXT_MUTED,
    );

    let popup_id = ui.make_persistent_id(id_salt);
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(width.max(190.0));
            menu_body(ui);
        },
    );
}

impl eframe::App for WaveApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_dropped_files(ctx);
        self.poll_worker_events(ctx);

        self.render_top_bar(ctx);
        self.render_left_sidebar(ctx);
        self.render_right_panel(ctx);
        self.render_center_workspace(ctx);
        self.render_popovers(ctx);
    }
}
