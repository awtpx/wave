use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Visuals};

pub const BG_APP: Color32 = Color32::from_rgb(17, 18, 21);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(20, 21, 24);
pub const BG_CARD: Color32 = Color32::from_rgb(26, 28, 32);
pub const BG_CARD_ELEVATED: Color32 = Color32::from_rgb(31, 34, 39);
pub const BG_HERO: Color32 = Color32::from_rgb(25, 27, 31);
pub const BG_INPUT: Color32 = Color32::from_rgb(22, 24, 28);
pub const BG_ACTIVE_NAV: Color32 = Color32::from_rgba_premultiplied(54, 43, 18, 255);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(44, 47, 54);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(56, 60, 69);

pub const GOLD: Color32 = Color32::from_rgb(245, 184, 28);
pub const GOLD_HOVER: Color32 = Color32::from_rgb(252, 198, 52);
pub const GOLD_TEXT_DARK: Color32 = Color32::from_rgb(20, 17, 10);

pub const GREEN_OK: Color32 = Color32::from_rgb(34, 197, 94);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(242, 244, 247);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(156, 163, 175);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(110, 117, 130);

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG_APP;
    visuals.window_fill = BG_CARD_ELEVATED;
    visuals.extreme_bg_color = BG_INPUT;
    visuals.faint_bg_color = BG_CARD;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SOFT);
    visuals.window_corner_radius = CornerRadius::same(12);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = BG_CARD_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = BG_CARD_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(40, 44, 51);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(40, 44, 51);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, GOLD);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = Color32::from_rgb(48, 52, 60);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, GOLD);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, GOLD);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = Color32::from_rgba_premultiplied(245, 184, 28, 55);
    visuals.selection.stroke = Stroke::new(1.0_f32, GOLD);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.window_margin = Margin::same(12);
    ctx.set_style(style);
}
