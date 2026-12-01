//! "Link this device" screen: shows the provisioning URL as a QR code for the phone.

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use qrcode::{Color, EcLevel, QrCode};

use super::{theme, HushApp, Screen};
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
    painter.rect_filled(rect, CornerRadius::same(12), Color32::WHITE);
    let width = code.width();
    let quiet = 4.0;
    let module = (side / (width as f32 + 2.0 * quiet)).floor().max(1.0);
    let drawn = module * width as f32;
    let origin = rect.center() - Vec2::splat(drawn / 2.0);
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

pub fn show(app: &mut HushApp, ui: &mut egui::Ui) {
    let pal = theme::palette(ui.visuals());
    let mut request_new = false;

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(pal.canvas))
        .show(ui, |ui| {
            let Screen::Link(state) = &app.screen else { return };
            let card = Vec2::new(760.0_f32.min(ui.available_width() - 32.0), 420.0);
            let top = ((ui.available_height() - card.y) / 2.0).max(16.0);
            ui.add_space(top);
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - card.x) / 2.0).max(16.0));
                egui::Frame::new()
                    .fill(pal.sidebar)
                    .stroke(Stroke::new(1.0, pal.divider))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(32)
                    .show(ui, |ui| {
                        ui.set_width(card.x - 64.0);
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(card.x - 64.0 - 300.0);
                                ui.label(RichText::new("Link hush to your phone").size(24.0).strong());
                                ui.add_space(16.0);
                                for (i, step) in [
                                    "Open Signal on your phone",
                                    "Go to Settings, then Linked devices",
                                    "Tap \"Link new device\"",
                                    "Point your phone at this code",
                                ]
                                .iter()
                                .enumerate()
                                {
                                    ui.horizontal(|ui| {
                                        let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                                        ui.painter().circle_filled(r.center(), 12.0, theme::ACCENT);
                                        ui.painter().text(
                                            r.center(),
                                            Align2::CENTER_CENTER,
                                            (i + 1).to_string(),
                                            FontId::proportional(13.0),
                                            Color32::WHITE,
                                        );
                                        ui.label(RichText::new(*step).size(15.0));
                                    });
                                    ui.add_space(6.0);
                                }
                                ui.add_space(18.0);
                                ui.label(RichText::new("This computer will show up on your phone as").color(pal.muted));
                                ui.label(RichText::new(&app.device_name).strong());
                                ui.add_space(18.0);
                                ui.label(
                                    RichText::new(
                                        "hush works as a linked device: your phone stays the primary. \
                                         Messages are end-to-end encrypted by libsignal; hush stores \
                                         them in an encrypted database on this computer.",
                                    )
                                    .size(12.0)
                                    .color(pal.muted),
                                );
                            });
                            ui.add_space(12.0);
                            ui.vertical_centered(|ui| {
                                ui.set_width(280.0);
                                match state {
                                    LinkState::Showing { code: Some(code), .. } => {
                                        paint_qr(ui, code, 280.0);
                                        ui.add_space(10.0);
                                        ui.horizontal(|ui| {
                                            ui.spinner();
                                            ui.label(RichText::new("Waiting for your phone...").color(pal.muted));
                                        });
                                    }
                                    LinkState::Showing { code: None, .. } => {
                                        ui.label("The link could not be turned into a QR code.");
                                        request_new = ui.button("Try again").clicked();
                                    }
                                    LinkState::Requesting => {
                                        placeholder(ui, 280.0, pal.canvas, "Getting a code from Signal...");
                                    }
                                    LinkState::Syncing => {
                                        placeholder(ui, 280.0, pal.canvas, "Linked. Syncing contacts and groups...");
                                    }
                                    LinkState::Failed(reason) => {
                                        ui.add_space(60.0);
                                        ui.label(RichText::new("The code expired or linking failed.").strong());
                                        ui.label(RichText::new(reason).size(12.0).color(pal.muted));
                                        ui.add_space(12.0);
                                        request_new = ui.button("Get a new code").clicked();
                                    }
                                }
                            });
                        });
                    });
            });
        });

    if request_new {
        app.screen = Screen::Link(LinkState::Requesting);
        app.backend.send(Command::StartLink { device_name: app.device_name.clone() });
    }
}

fn placeholder(ui: &mut egui::Ui, side: f32, fill: Color32, text: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    let spinner = Rect::from_center_size(rect.center() - Vec2::new(0.0, 14.0), Vec2::splat(24.0));
    ui.put(spinner, egui::Spinner::new());
    ui.painter().text(
        rect.center() + Vec2::new(0.0, 20.0),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(13.0),
        ui.visuals().weak_text_color(),
    );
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
