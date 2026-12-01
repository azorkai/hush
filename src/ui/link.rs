//! "Link this device" screen: shows the provisioning URL as a QR code for the phone.

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use qrcode::{Color, EcLevel, QrCode};

use super::theme::{self, Palette};
use super::widgets::{self, Icon, RoundStyle};
use super::{HushApp, Screen};
use crate::model::Command;

pub enum LinkState {
    Requesting,
    Showing { url: String, code: Option<QrCode> },
    Failed(String),
    /// Linked; the first sync with the phone is running.
    Syncing,
}

impl LinkState {
    pub fn showing(url: String) -> Self {
        let code = qr_for(&url);
        LinkState::Showing { url, code }
    }
}

pub fn qr_for(url: &str) -> Option<QrCode> {
    QrCode::with_error_correction_level(url.as_bytes(), EcLevel::M).ok()
}

/// Draws `code` as crisp squares with the standard 4-module quiet zone.
pub fn paint_qr(ui: &mut egui::Ui, code: &QrCode, side: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(theme::R_PANEL), Color32::WHITE);
    let width = code.width();
    let quiet = 4.0;
    let module = (side / (width as f32 + 2.0 * quiet)).floor().max(1.0);
    let drawn = module * width as f32;
    let origin = (rect.center() - Vec2::splat(drawn / 2.0)).round();
    let colors = code.to_colors();
    for y in 0..width {
        for x in 0..width {
            if colors[y * width + x] == Color::Dark {
                let min = Pos2::new(origin.x + x as f32 * module, origin.y + y as f32 * module);
                painter.rect_filled(
                    Rect::from_min_size(min, Vec2::splat(module)),
                    CornerRadius::ZERO,
                    Color32::BLACK,
                );
            }
        }
    }
    response
}

/// One big glass card on the photo: steps on the left, the code on the right.
pub fn show(app: &mut HushApp, ui: &mut egui::Ui, screen: Rect, body: Rect, pal: &Palette) {
    let mut request_new = false;
    let card_w = 880.0_f32.min(body.width() - 2.0 * theme::S4);
    let card_h = 500.0_f32.min(body.height() - 2.0 * theme::S4);
    let card = Rect::from_center_size(body.center() - Vec2::new(0.0, theme::S2), Vec2::new(card_w, card_h));
    app.backdrop.glass(ui.painter(), screen, card, theme::R_CARD, pal, pal.glass, pal.shadow);

    let pad = 44.0;
    let qr_side = 300.0;
    let qr_col = Rect::from_min_size(Pos2::new(card.right() - pad - qr_side, card.top() + pad), Vec2::new(qr_side, card.height() - 2.0 * pad));
    let text_col = Rect::from_min_max(card.min + Vec2::splat(pad), Pos2::new(qr_col.left() - 48.0, card.bottom() - pad));

    let Screen::Link(state) = &app.screen else { return };

    // Left: what to do.
    let mut left = ui.new_child(egui::UiBuilder::new().max_rect(text_col).layout(egui::Layout::top_down(egui::Align::Min)));
    left.spacing_mut().item_spacing.y = 0.0;
    widgets::pill(&mut left, pal, Some(Icon::Lock), "Signal linked device", pal.control);
    left.add_space(theme::S5);
    left.label(theme::text("Link hush to your phone", 32.0, theme::LIGHT).color(pal.ink));
    left.add_space(theme::S2);
    left.label(
        theme::text("Scan the code with Signal. Your phone stays the primary device.", 14.5, theme::REGULAR).color(pal.muted),
    );
    left.add_space(theme::S6);
    for (i, step) in ["Open Signal on your phone", "Settings, then Linked devices", "Tap \"Link new device\"", "Point the camera at this code"]
        .iter()
        .enumerate()
    {
        let (r, _) = left.allocate_exact_size(Vec2::new(left.available_width(), 36.0), Sense::hover());
        let c = Pos2::new(r.left() + 14.0, r.center().y);
        let p = left.painter();
        p.circle_filled(c, 14.0, pal.surface);
        p.circle_stroke(c, 14.0, Stroke::new(1.0, pal.control_edge));
        widgets::text_at(p, &(i + 1).to_string(), c, Align2::CENTER_CENTER, 12.5, theme::SEMIBOLD, pal.ink);
        widgets::text_at(p, step, Pos2::new(r.left() + 40.0, c.y), Align2::LEFT_CENTER, 15.0, theme::REGULAR, pal.ink);
        left.add_space(theme::S1);
    }
    left.add_space(theme::S5);
    left.label(theme::text("It will appear on your phone as", 12.5, theme::REGULAR).color(pal.muted));
    left.add_space(theme::S2);
    widgets::pill(&mut left, pal, None, &app.device_name, pal.surface);

    // Footnote pinned to the bottom of the card.
    let foot = Rect::from_min_max(Pos2::new(text_col.left(), text_col.bottom() - 34.0), text_col.max);
    let mut foot_ui = ui.new_child(egui::UiBuilder::new().max_rect(foot).layout(egui::Layout::top_down(egui::Align::Min)));
    foot_ui.label(
        theme::text(
            "Messages are end-to-end encrypted by libsignal. hush keeps them in an encrypted database on this computer.",
            12.0,
            theme::REGULAR,
        )
        .color(pal.muted),
    );

    // Right: the code, or what happened to it.
    let qr_rect = Rect::from_min_size(qr_col.min, Vec2::splat(qr_side));
    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(qr_col).layout(egui::Layout::top_down(egui::Align::Center)));
    right.spacing_mut().item_spacing.y = 0.0;
    match state {
        LinkState::Showing { code: Some(code), .. } => {
            let p = right.painter();
            p.add(pal.shadow.as_shape(qr_rect, CornerRadius::same(theme::R_PANEL)));
            paint_qr(&mut right, code, qr_side);
            right.add_space(theme::S4);
            right.horizontal(|ui| {
                ui.add_space((qr_side - 190.0) / 2.0);
                ui.add(egui::Spinner::new().size(14.0).color(pal.muted));
                ui.add_space(theme::S1);
                ui.label(theme::text("Waiting for your phone", 13.0, theme::MEDIUM).color(pal.muted));
            });
        }
        LinkState::Showing { code: None, .. } => {
            request_new = retry_panel(&mut right, pal, qr_side, "The link could not be drawn as a code.", None);
        }
        LinkState::Requesting => {
            placeholder(&mut right, pal, qr_side, "Getting a code from Signal");
        }
        LinkState::Syncing => {
            placeholder(&mut right, pal, qr_side, "Linked. Syncing contacts and groups");
        }
        LinkState::Failed(reason) => {
            request_new = retry_panel(&mut right, pal, qr_side, "The code expired or linking failed.", Some(reason));
        }
    }

    if request_new {
        app.screen = Screen::Link(LinkState::Requesting);
        app.backend.send(Command::StartLink { device_name: app.device_name.clone() });
    }
}

/// The empty code square with the white round "new code" button: the card's primary action.
fn retry_panel(ui: &mut egui::Ui, pal: &Palette, side: f32, title: &str, reason: Option<&String>) -> bool {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(theme::R_PANEL), pal.control);
    ui.painter().rect_stroke(rect, CornerRadius::same(theme::R_PANEL), Stroke::new(1.0, pal.control_edge), egui::StrokeKind::Inside);
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink(theme::S6))
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    inner.add_space(56.0);
    let clicked = widgets::round_button(&mut inner, pal, Icon::Refresh, 64.0, RoundStyle::White, true, "Get a new code").clicked();
    inner.add_space(theme::S5);
    inner.label(theme::text(title, 14.5, theme::MEDIUM).color(pal.ink));
    if let Some(reason) = reason {
        inner.add_space(theme::S1);
        inner.label(theme::text(reason, 12.0, theme::REGULAR).color(pal.muted));
    }
    inner.add_space(theme::S2);
    inner.label(theme::text("Get a new code", 12.5, theme::MEDIUM).color(theme::accent_text(pal)));
    clicked
}

fn placeholder(ui: &mut egui::Ui, pal: &Palette, side: f32, text: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(theme::R_PANEL), pal.control);
    ui.painter().rect_stroke(rect, CornerRadius::same(theme::R_PANEL), Stroke::new(1.0, pal.control_edge), egui::StrokeKind::Inside);
    let spinner = Rect::from_center_size(rect.center() - Vec2::new(0.0, 14.0), Vec2::splat(24.0));
    ui.put(spinner, egui::Spinner::new().color(pal.muted));
    widgets::text_at(ui.painter(), text, rect.center() + Vec2::new(0.0, 22.0), Align2::CENTER_CENTER, 13.0, theme::MEDIUM, pal.muted);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provisioning_url_fits_in_a_qr_code() {
        // Real links are ~120 characters; leave lots of headroom.
        let url = format!("sgnl://linkdevice?uuid={}&pub_key={}", "a".repeat(22), "B".repeat(60));
        let code = qr_for(&url).unwrap();
        assert!(code.width() >= 21);
        assert!(qr_for(&"x".repeat(600)).is_some());
    }
}
