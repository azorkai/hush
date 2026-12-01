//! Small drawn pieces: icons, avatars, pills and round buttons.

use egui::epaint::PathStroke;
use egui::{Align2, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

use super::theme::{self, Palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    ArrowUp,
    Refresh,
    Search,
    Settings,
    Minimize,
    Maximize,
    Restore,
    Close,
    Lock,
}

/// Draws `icon` centered on `c`, `s` points wide, with a thin round stroke.
pub fn paint_icon(p: &Painter, icon: Icon, c: Pos2, s: f32, color: Color32) {
    let w = (s / 10.0).max(1.25);
    let stroke = Stroke::new(w, color);
    let h = s / 2.0;
    let line = |a: Vec2, b: Vec2| p.line_segment([c + a, c + b], stroke);
    match icon {
        Icon::ArrowUp => {
            line(Vec2::new(0.0, h * 0.8), Vec2::new(0.0, -h * 0.8));
            p.add(egui::Shape::line(
                vec![c + Vec2::new(-h * 0.65, -h * 0.15), c + Vec2::new(0.0, -h * 0.8), c + Vec2::new(h * 0.65, -h * 0.15)],
                PathStroke::new(w, color),
            ));
        }
        Icon::Refresh => {
            let r = h * 0.72;
            let pts: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let a = -1.2 + i as f32 / 24.0 * 5.0;
                    c + Vec2::angled(a) * r
                })
                .collect();
            let end = *pts.last().unwrap_or(&c);
            p.add(egui::Shape::line(pts, PathStroke::new(w, color)));
            let a = -1.2 + 5.0;
            let tangent = Vec2::angled(a + std::f32::consts::FRAC_PI_2);
            let normal = Vec2::angled(a);
            p.add(egui::Shape::line(
                vec![end - tangent * h * 0.45 + normal * h * 0.3, end, end - tangent * h * 0.45 - normal * h * 0.3],
                PathStroke::new(w, color),
            ));
        }
        Icon::Search => {
            p.circle_stroke(c + Vec2::new(-h * 0.15, -h * 0.15), h * 0.55, stroke);
            line(Vec2::new(h * 0.28, h * 0.28), Vec2::new(h * 0.8, h * 0.8));
        }
        Icon::Settings => {
            // Two sliders.
            for (y, knob) in [(-h * 0.45, h * 0.25), (h * 0.45, -h * 0.3)] {
                line(Vec2::new(-h * 0.85, y), Vec2::new(h * 0.85, y));
                p.circle_filled(c + Vec2::new(knob, y), h * 0.3, color);
            }
        }
        Icon::Minimize => {
            line(Vec2::new(-h * 0.7, 0.0), Vec2::new(h * 0.7, 0.0));
        }
        Icon::Maximize => {
            let r = Rect::from_center_size(c, Vec2::splat(h * 1.55));
            p.rect_stroke(r, CornerRadius::same(1), stroke, egui::StrokeKind::Middle);
        }
        Icon::Restore => {
            let r = Rect::from_center_size(c + Vec2::new(-h * 0.18, h * 0.18), Vec2::splat(h * 1.2));
            p.rect_stroke(r, CornerRadius::same(1), stroke, egui::StrokeKind::Middle);
            p.add(egui::Shape::line(
                vec![
                    c + Vec2::new(-h * 0.35, -h * 0.55),
                    c + Vec2::new(h * 0.6, -h * 0.55),
                    c + Vec2::new(h * 0.6, h * 0.35),
                ],
                PathStroke::new(w, color),
            ));
        }
        Icon::Close => {
            let k = h * 0.6;
            line(Vec2::new(-k, -k), Vec2::new(k, k));
            line(Vec2::new(-k, k), Vec2::new(k, -k));
        }
        Icon::Lock => {
            let body = Rect::from_min_max(c + Vec2::new(-h * 0.62, -h * 0.05), c + Vec2::new(h * 0.62, h * 0.8));
            p.rect_filled(body, CornerRadius::same(2), color);
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::PI + i as f32 / 16.0 * std::f32::consts::PI;
                    c + Vec2::new(0.0, -h * 0.1) + Vec2::angled(a) * h * 0.4
                })
                .collect();
            p.add(egui::Shape::line(pts, PathStroke::new(w, color)));
        }
    }
}

/// A round avatar: the photo if there is one, otherwise initials on a pastel disc.
pub fn avatar(p: &Painter, c: Pos2, radius: f32, seed: u64, initials: &str, dark: bool) {
    let (bg, fg) = theme::avatar_colors(seed, dark);
    p.circle_filled(c, radius, bg);
    let size = (radius * 0.72).round();
    let galley = p.layout_job(theme::job(initials, size, theme::SEMIBOLD, fg));
    p.galley(c - galley.size() / 2.0, galley, fg);
}

/// A frosted label: pill-shaped, text with an optional leading icon.
pub fn pill(ui: &mut Ui, pal: &Palette, icon: Option<Icon>, label: &str, fill: Color32) -> Response {
    let galley = ui.painter().layout_job(theme::job(label, 12.0, theme::MEDIUM, pal.muted));
    let icon_w = if icon.is_some() { 16.0 } else { 0.0 };
    let size = Vec2::new(galley.size().x + icon_w + 20.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(theme::R_PILL), fill);
    p.rect_stroke(rect, CornerRadius::same(theme::R_PILL), Stroke::new(1.0, pal.control_edge), egui::StrokeKind::Inside);
    let mut x = rect.left() + 10.0;
    if let Some(icon) = icon {
        paint_icon(p, icon, Pos2::new(x + 5.0, rect.center().y), 11.0, pal.muted);
        x += icon_w;
    }
    p.galley(Pos2::new(x, rect.center().y - galley.size().y / 2.0), galley, pal.muted);
    response
}

pub enum RoundStyle {
    /// Solid white with a black glyph: the primary action on a card (as on the link screen).
    White,
    /// Accent fill, white glyph.
    Accent,
    /// Transparent until hovered.
    Quiet,
    /// Title bar close button: turns red on hover.
    Close,
}

/// A round icon button with a short hover fade.
pub fn round_button(ui: &mut Ui, pal: &Palette, icon: Icon, diameter: f32, style: RoundStyle, enabled: bool, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), if enabled { Sense::click() } else { Sense::hover() });
    let label = label.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &label));
    let t = ui.ctx().animate_bool_with_time(response.id.with("hover"), enabled && response.hovered(), 0.12);
    let press = if response.is_pointer_button_down_on() { 0.94 } else { 1.0 };
    let r = diameter / 2.0 * press;
    let c = rect.center();
    let p = ui.painter();
    let glyph = diameter * 0.42;
    match style {
        RoundStyle::White => {
            p.add(egui::Shape::from(pal.shadow.as_shape(Rect::from_center_size(c, Vec2::splat(r * 2.0)), CornerRadius::same(theme::R_PILL))));
            p.circle_filled(c, r, Color32::WHITE.lerp_to_gamma(Color32::from_gray(232), t));
            paint_icon(p, icon, c, glyph, if enabled { Color32::from_rgb(0x10, 0x14, 0x12) } else { Color32::from_gray(150) });
        }
        RoundStyle::Accent => {
            let fill = if enabled { theme::ACCENT.lerp_to_gamma(Color32::from_rgb(0x25, 0x5d, 0x4f), t) } else { theme::ACCENT.gamma_multiply(0.35) };
            p.circle_filled(c, r, fill);
            paint_icon(p, icon, c, glyph, if enabled { theme::ON_ACCENT } else { Color32::from_white_alpha(170) });
        }
        RoundStyle::Quiet => {
            if t > 0.0 {
                p.circle_filled(c, r, pal.surface.gamma_multiply(t));
            }
            paint_icon(p, icon, c, glyph * 0.9, pal.ink.gamma_multiply(0.85 + 0.15 * t));
        }
        RoundStyle::Close => {
            let red = Color32::from_rgb(0xd9, 0x3f, 0x3a);
            if t > 0.0 {
                p.circle_filled(c, r, red.gamma_multiply(t));
            }
            paint_icon(p, icon, c, glyph * 0.9, pal.ink.gamma_multiply(0.85 + 0.15 * t).lerp_to_gamma(Color32::WHITE, t));
        }
    }
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Text laid out on one line and cut with an ellipsis to fit `width`.
pub fn elided(ui: &Ui, text: &str, size: f32, weight: f32, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = theme::job(text.replace('\n', " "), size, weight, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(10.0));
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Paints `text` with its left edge at `x`, vertically centered on `y`.
pub fn text_at(p: &Painter, text: &str, pos: Pos2, align: Align2, size: f32, weight: f32, color: Color32) -> Rect {
    let galley = p.layout_job(theme::job(text, size, weight, color));
    let rect = align.anchor_size(pos, galley.size());
    p.galley(rect.min, galley, color);
    rect
}
