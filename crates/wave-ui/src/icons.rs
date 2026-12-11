use eframe::egui::{self, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::theme;

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    Search,
    Bell,
    User,
    AudioBars,
    VideoAudio,
    ListQueue,
    HistoryClock,
    StarPreset,
    SupportHelp,
    MicPodcast,
    Upload,
    Gear,
    Info,
    Share,
    BitrateBars,
    SamplePulse,
    ChannelsSliders,
    CodecSpeaker,
    TagMetadata,
    FolderSave,
    ConvertRefresh,
    ClockPending,
    CheckFilled,
    ChevronDown,
}

pub fn paint_icon(ui: &mut egui::Ui, kind: IconKind, size: f32, color: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    draw_icon_in_rect(ui.painter(), rect, kind, color);
    response
}

pub fn draw_icon_in_rect(painter: &Painter, rect: Rect, kind: IconKind, color: Color32) {
    let c = rect.center();
    let w = rect.width();
    let h = rect.height();
    let stroke = Stroke::new((w * 0.1).clamp(1.2, 2.0), color);

    match kind {
        IconKind::AudioBars | IconKind::BitrateBars => {
            let heights = [0.32, 0.72, 0.96, 0.54, 0.38];
            let bar_w = (w * 0.11).max(1.5);
            let gap = w * 0.17;
            let start_x = c.x - gap * 2.0;
            for (i, frac) in heights.iter().enumerate() {
                let x = start_x + i as f32 * gap;
                let bh = h * frac * 0.78;
                let bar = Rect::from_center_size(Pos2::new(x, c.y), Vec2::new(bar_w, bh));
                painter.rect_filled(bar, CornerRadius::same(2), color);
            }
        }
        IconKind::Search => {
            let r = w * 0.27;
            let center = Pos2::new(c.x - w * 0.08, c.y - h * 0.08);
            painter.circle_stroke(center, r, stroke);
            let handle_start = Pos2::new(center.x + r * 0.72, center.y + r * 0.72);
            let handle_end = Pos2::new(c.x + w * 0.34, c.y + h * 0.34);
            painter.line_segment([handle_start, handle_end], stroke);
        }
        IconKind::Bell => {
            let top = Pos2::new(c.x, c.y - h * 0.34);
            let left = Pos2::new(c.x - w * 0.28, c.y + h * 0.18);
            let right = Pos2::new(c.x + w * 0.28, c.y + h * 0.18);
            painter.line_segment([top, Pos2::new(c.x - w * 0.2, c.y - h * 0.16)], stroke);
            painter.line_segment([top, Pos2::new(c.x + w * 0.2, c.y - h * 0.16)], stroke);
            painter.line_segment([Pos2::new(c.x - w * 0.2, c.y - h * 0.16), left], stroke);
            painter.line_segment([Pos2::new(c.x + w * 0.2, c.y - h * 0.16), right], stroke);
            painter.line_segment(
                [Pos2::new(c.x - w * 0.34, c.y + h * 0.2), Pos2::new(c.x + w * 0.34, c.y + h * 0.2)],
                stroke,
            );
            painter.circle_filled(Pos2::new(c.x, c.y + h * 0.33), w * 0.08, color);
        }
        IconKind::User => {
            painter.circle_stroke(Pos2::new(c.x, c.y - h * 0.16), w * 0.17, stroke);
            let arc_rect = Rect::from_center_size(
                Pos2::new(c.x, c.y + h * 0.25),
                Vec2::new(w * 0.56, h * 0.34),
            );
            painter.rect_stroke(arc_rect, CornerRadius::same(6), stroke, egui::StrokeKind::Inside);
        }
        IconKind::VideoAudio => {
            let doc = Rect::from_center_size(c, Vec2::new(w * 0.62, h * 0.74));
            painter.rect_stroke(doc, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            let tri = vec![
                Pos2::new(c.x - w * 0.08, c.y - h * 0.14),
                Pos2::new(c.x + w * 0.15, c.y),
                Pos2::new(c.x - w * 0.08, c.y + h * 0.14),
            ];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        IconKind::ListQueue => {
            for i in 0..3 {
                let y = c.y + (i as f32 - 1.0) * (h * 0.24);
                painter.circle_filled(Pos2::new(c.x - w * 0.28, y), w * 0.06, color);
                painter.line_segment(
                    [Pos2::new(c.x - w * 0.12, y), Pos2::new(c.x + w * 0.34, y)],
                    stroke,
                );
            }
        }
        IconKind::HistoryClock | IconKind::ClockPending => {
            painter.circle_stroke(c, w * 0.36, stroke);
            painter.line_segment([c, Pos2::new(c.x, c.y - h * 0.2)], stroke);
            painter.line_segment([c, Pos2::new(c.x + w * 0.16, c.y + h * 0.08)], stroke);
        }
        IconKind::StarPreset => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { w * 0.38 } else { w * 0.17 };
                pts.push(Pos2::new(c.x + r * angle.cos(), c.y + r * angle.sin()));
            }
            painter.add(Shape::closed_line(pts, stroke));
        }
        IconKind::SupportHelp => {
            painter.circle_stroke(c, w * 0.36, stroke);
            painter.circle_filled(Pos2::new(c.x, c.y + h * 0.18), w * 0.055, color);
            painter.line_segment(
                [Pos2::new(c.x, c.y - h * 0.12), Pos2::new(c.x, c.y + h * 0.04)],
                stroke,
            );
        }
        IconKind::MicPodcast => {
            let capsule = Rect::from_center_size(
                Pos2::new(c.x, c.y - h * 0.08),
                Vec2::new(w * 0.28, h * 0.44),
            );
            painter.rect_stroke(capsule, CornerRadius::same(5), stroke, egui::StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(c.x, c.y + h * 0.18), Pos2::new(c.x, c.y + h * 0.34)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - w * 0.18, c.y + h * 0.34), Pos2::new(c.x + w * 0.18, c.y + h * 0.34)],
                stroke,
            );
        }
        IconKind::Upload => {
            painter.line_segment([Pos2::new(c.x, c.y + h * 0.12), Pos2::new(c.x, c.y - h * 0.28)], stroke);
            painter.line_segment(
                [Pos2::new(c.x, c.y - h * 0.28), Pos2::new(c.x - w * 0.18, c.y - h * 0.1)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - h * 0.28), Pos2::new(c.x + w * 0.18, c.y - h * 0.1)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - w * 0.3, c.y + h * 0.14), Pos2::new(c.x - w * 0.3, c.y + h * 0.3)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - w * 0.3, c.y + h * 0.3), Pos2::new(c.x + w * 0.3, c.y + h * 0.3)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + w * 0.3, c.y + h * 0.3), Pos2::new(c.x + w * 0.3, c.y + h * 0.14)],
                stroke,
            );
        }
        IconKind::Gear => {
            painter.circle_stroke(c, w * 0.2, stroke);
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::FRAC_PI_3;
                let p1 = Pos2::new(c.x + w * 0.26 * a.cos(), c.y + h * 0.26 * a.sin());
                let p2 = Pos2::new(c.x + w * 0.38 * a.cos(), c.y + h * 0.38 * a.sin());
                painter.line_segment([p1, p2], stroke);
            }
        }
        IconKind::Info => {
            painter.circle_stroke(c, w * 0.36, stroke);
            painter.circle_filled(Pos2::new(c.x, c.y - h * 0.16), w * 0.055, color);
            painter.line_segment(
                [Pos2::new(c.x, c.y - h * 0.02), Pos2::new(c.x, c.y + h * 0.2)],
                stroke,
            );
        }
        IconKind::Share => {
            let p_l = Pos2::new(c.x - w * 0.25, c.y);
            let p_tr = Pos2::new(c.x + w * 0.22, c.y - h * 0.24);
            let p_br = Pos2::new(c.x + w * 0.22, c.y + h * 0.24);
            painter.line_segment([p_l, p_tr], stroke);
            painter.line_segment([p_l, p_br], stroke);
            painter.circle_filled(p_l, w * 0.1, color);
            painter.circle_filled(p_tr, w * 0.1, color);
            painter.circle_filled(p_br, w * 0.1, color);
        }
        IconKind::SamplePulse => {
            let pts = vec![
                Pos2::new(c.x - w * 0.38, c.y),
                Pos2::new(c.x - w * 0.18, c.y),
                Pos2::new(c.x - w * 0.08, c.y - h * 0.28),
                Pos2::new(c.x + w * 0.06, c.y + h * 0.28),
                Pos2::new(c.x + w * 0.18, c.y),
                Pos2::new(c.x + w * 0.38, c.y),
            ];
            painter.add(Shape::line(pts, stroke));
        }
        IconKind::ChannelsSliders => {
            let x1 = c.x - w * 0.16;
            let x2 = c.x + w * 0.16;
            painter.line_segment([Pos2::new(x1, c.y - h * 0.32), Pos2::new(x1, c.y + h * 0.32)], stroke);
            painter.line_segment([Pos2::new(x2, c.y - h * 0.32), Pos2::new(x2, c.y + h * 0.32)], stroke);
            painter.circle_filled(Pos2::new(x1, c.y - h * 0.1), w * 0.09, color);
            painter.circle_filled(Pos2::new(x2, c.y + h * 0.12), w * 0.09, color);
        }
        IconKind::CodecSpeaker => {
            let box_r = Rect::from_center_size(Pos2::new(c.x - w * 0.14, c.y), Vec2::new(w * 0.32, h * 0.44));
            painter.rect_stroke(box_r, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x + w * 0.12, c.y - h * 0.16), Pos2::new(c.x + w * 0.24, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x + w * 0.24, c.y), Pos2::new(c.x + w * 0.12, c.y + h * 0.16)], stroke);
        }
        IconKind::TagMetadata => {
            let pts = vec![
                Pos2::new(c.x - w * 0.3, c.y - h * 0.24),
                Pos2::new(c.x + w * 0.04, c.y - h * 0.24),
                Pos2::new(c.x + w * 0.32, c.y + h * 0.04),
                Pos2::new(c.x + w * 0.02, c.y + h * 0.34),
                Pos2::new(c.x - w * 0.3, c.y + h * 0.04),
            ];
            painter.add(Shape::closed_line(pts, stroke));
            painter.circle_filled(Pos2::new(c.x - w * 0.14, c.y - h * 0.08), w * 0.06, color);
        }
        IconKind::FolderSave => {
            let folder = Rect::from_center_size(
                Pos2::new(c.x, c.y + h * 0.05),
                Vec2::new(w * 0.72, h * 0.52),
            );
            painter.rect_stroke(folder, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(folder.left(), folder.top()),
                    Pos2::new(folder.left() + w * 0.28, folder.top() - h * 0.12),
                ],
                stroke,
            );
        }
        IconKind::ConvertRefresh => {
            painter.circle_stroke(c, w * 0.32, stroke);
            painter.line_segment([Pos2::new(c.x + w * 0.18, c.y - h * 0.22), Pos2::new(c.x + w * 0.34, c.y - h * 0.08)], stroke);
            painter.line_segment([Pos2::new(c.x - w * 0.18, c.y + h * 0.22), Pos2::new(c.x - w * 0.34, c.y + h * 0.08)], stroke);
        }
        IconKind::CheckFilled => {
            painter.circle_filled(c, w * 0.42, theme::GREEN_OK);
            let chk_stroke = Stroke::new((w * 0.11).max(1.5), Color32::from_rgb(13, 24, 16));
            painter.line_segment(
                [Pos2::new(c.x - w * 0.18, c.y + h * 0.02), Pos2::new(c.x - w * 0.04, c.y + h * 0.16)],
                chk_stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - w * 0.04, c.y + h * 0.16), Pos2::new(c.x + w * 0.2, c.y - h * 0.14)],
                chk_stroke,
            );
        }
        IconKind::ChevronDown => {
            painter.line_segment([Pos2::new(c.x - w * 0.24, c.y - h * 0.1), Pos2::new(c.x, c.y + h * 0.14)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y + h * 0.14), Pos2::new(c.x + w * 0.24, c.y - h * 0.1)], stroke);
        }
    }
}

/// Builds subtle grid + glowing amber waveform shapes strictly contained inside `hero_rect`.
pub fn build_hero_backdrop_shapes(hero_rect: Rect) -> Vec<Shape> {
    let mut shapes = Vec::new();
    let safe_rect = hero_rect.shrink(2.0);
    if safe_rect.width() < 260.0 || safe_rect.height() < 120.0 {
        return shapes;
    }

    // Keep backdrop strictly on the right half and above the bottom Target Format pill row
    let grid_left = safe_rect.left() + safe_rect.width() * 0.48;
    let grid_right = safe_rect.right() - 8.0;
    let grid_top = safe_rect.top() + 8.0;
    let grid_bottom = (safe_rect.bottom() - 52.0).max(grid_top + 40.0);

    // Subtle dark grid lines (unmultiplied alpha so they stay faint & clean, never bright white)
    let grid_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 9));
    let step = 22.0_f32;

    let mut x = grid_left;
    while x <= grid_right {
        shapes.push(Shape::line_segment(
            [Pos2::new(x, grid_top), Pos2::new(x, grid_bottom)],
            grid_stroke,
        ));
        x += step;
    }
    let mut y = grid_top;
    while y <= grid_bottom {
        shapes.push(Shape::line_segment(
            [Pos2::new(grid_left, y), Pos2::new(grid_right, y)],
            grid_stroke,
        ));
        y += step;
    }

    // Waveform positioned in the right upper region with zero overlap on text or pills
    let wave_left = safe_rect.left() + safe_rect.width() * 0.56;
    let wave_right = safe_rect.right() - 22.0;
    let wave_center_y = (grid_top + grid_bottom) * 0.50;
    let max_h = ((grid_bottom - grid_top) * 0.80).clamp(40.0, 110.0);

    if wave_right <= wave_left + 40.0 {
        return shapes;
    }

    // Soft atmospheric amber glow (very low unmultiplied alpha so it never forms a harsh disk)
    let glow_center = Pos2::new((wave_left + wave_right) * 0.54, wave_center_y);
    shapes.push(Shape::circle_filled(
        glow_center,
        68.0,
        Color32::from_rgba_unmultiplied(245, 184, 28, 10),
    ));
    shapes.push(Shape::circle_filled(
        glow_center,
        40.0,
        Color32::from_rgba_unmultiplied(245, 184, 28, 14),
    ));

    let num_bars = 36;
    let span = wave_right - wave_left;
    let spacing = span / num_bars as f32;
    let bar_w = (spacing * 0.54).clamp(2.0, 3.6);

    for i in 0..num_bars {
        let t = i as f32 / (num_bars - 1) as f32;
        let p1 = (-((t - 0.34) / 0.14).powi(2)).exp();
        let p2 = (-((t - 0.69) / 0.15).powi(2)).exp() * 0.94;
        let p3 = (-((t - 0.10) / 0.08).powi(2)).exp() * 0.42;
        let ripple = 0.66 + 0.34 * ((i as f32 * 1.65).sin().abs());
        let amp = (0.08 + (p1 + p2 + p3).min(1.0) * 0.92) * ripple;

        let bx = wave_left + i as f32 * spacing;
        let bh = (max_h * amp).max(5.0);

        let bloom_rect = Rect::from_center_size(
            Pos2::new(bx, wave_center_y),
            Vec2::new(bar_w + 3.0, bh + 5.0),
        );
        shapes.push(Shape::rect_filled(
            bloom_rect,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(245, 184, 28, 22),
        ));

        let alpha = (115.0 + 140.0 * amp).min(255.0) as u8;
        let bar_rect = Rect::from_center_size(
            Pos2::new(bx, wave_center_y),
            Vec2::new(bar_w, bh),
        );
        shapes.push(Shape::rect_filled(
            bar_rect,
            CornerRadius::same(2),
            Color32::from_rgba_unmultiplied(245, 184, 28, alpha),
        ));
    }

    shapes
}
