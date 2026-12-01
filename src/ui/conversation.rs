//! The right side: the open conversation and the composer.

use egui::{Align, Color32, CornerRadius, Key, Layout, RichText, Stroke, Vec2};

use super::{theme, HushApp, ImageSlot};
use crate::model::{ChatMessage, Delivery};

const MAX_IMAGE_WIDTH: f32 = 320.0;

pub fn show(app: &mut HushApp, ui: &mut egui::Ui) {
    let pal = theme::palette(ui.visuals());
    let Some(chat) = app.selected.clone() else {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.canvas))
            .show(ui, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new("Select a conversation").size(15.0).color(pal.muted));
                });
            });
        return;
    };
    let title = app
        .chats
        .iter()
        .find(|c| c.id == chat)
        .map(|c| c.title.clone())
        .unwrap_or_default();

    egui::Panel::top("conversation-header")
        .exact_size(56.0)
        .frame(
            egui::Frame::new()
                .fill(pal.header)
                .inner_margin(egui::Margin::symmetric(20, 0))
                .stroke(Stroke::new(1.0, pal.divider)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 17.0, theme::avatar_color(chat.ui_key()));
                ui.painter().text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    crate::model::initials(&title),
                    egui::FontId::proportional(13.0),
                    Color32::WHITE,
                );
                ui.add_space(6.0);
                ui.label(RichText::new(&title).size(16.0).strong());
                if chat.is_group() {
                    ui.label(RichText::new("Group").size(12.0).color(pal.muted));
                }
            });
        });

    let mut send = false;
    egui::Panel::bottom("composer")
        .frame(
            egui::Frame::new()
                .fill(pal.header)
                .inner_margin(egui::Margin::symmetric(16, 12))
                .stroke(Stroke::new(1.0, pal.divider)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let button_width = 72.0;
                let draft = app.draft_mut(&chat);
                let edit = egui::TextEdit::multiline(draft)
                    .id_salt(("composer", chat.ui_key()))
                    .hint_text("Message")
                    .desired_rows(1)
                    .desired_width(ui.available_width() - button_width - 12.0)
                    .margin(Vec2::new(12.0, 9.0))
                    .return_key(Some(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, Key::Enter)));
                let response = ui.add(edit);
                if response.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift) {
                    send = true;
                }
                let can_send = !draft.trim().is_empty();
                let button = egui::Button::new(RichText::new("Send").color(Color32::WHITE))
                    .fill(if can_send { theme::ACCENT } else { pal.muted })
                    .corner_radius(CornerRadius::same(18))
                    .min_size(Vec2::new(button_width, 36.0));
                if ui.add_enabled(can_send, button).clicked() {
                    send = true;
                }
            });
        });
    if send {
        app.send_draft();
    }

    let messages: Vec<ChatMessage> = app.messages(&chat).to_vec();
    let stick = std::mem::take(&mut app.scroll_to_bottom);
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(pal.canvas).inner_margin(egui::Margin::symmetric(20, 0)))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.add_space(12.0);
                    let width = ui.available_width();
                    let mut prev: Option<&ChatMessage> = None;
                    for m in &messages {
                        if prev.is_none_or(|p| !app.clock.same_day(p.timestamp, m.timestamp)) {
                            ui.add_space(8.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new(app.clock.day(m.timestamp)).size(12.0).color(pal.muted));
                            });
                            ui.add_space(8.0);
                        }
                        let grouped = prev.is_some_and(|p| {
                            p.outgoing == m.outgoing
                                && p.sender == m.sender
                                && m.timestamp.saturating_sub(p.timestamp) < 5 * 60_000
                        });
                        ui.add_space(if grouped { 2.0 } else { 8.0 });
                        bubble(app, ui, m, width, !grouped, &pal);
                        prev = Some(m);
                    }
                    ui.add_space(12.0);
                    if stick {
                        ui.scroll_to_cursor(Some(Align::BOTTOM));
                    }
                });
        });
}

fn bubble(app: &mut HushApp, ui: &mut egui::Ui, m: &ChatMessage, width: f32, first: bool, pal: &theme::Palette) {
    let max_width = (width * 0.68).clamp(160.0, 560.0);
    let layout = if m.outgoing { Layout::right_to_left(Align::Min) } else { Layout::left_to_right(Align::Min) };
    let (fill, text_color) = if m.outgoing { (pal.bubble_out, pal.text_out) } else { (pal.bubble_in, pal.text_in) };
    let meta_color = if m.outgoing { Color32::from_white_alpha(190) } else { pal.muted };
    let ctx = ui.ctx().clone();

    ui.with_layout(layout, |ui| {
        egui::Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(16))
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_max_width(max_width);
                ui.with_layout(Layout::top_down(if m.outgoing { Align::Max } else { Align::Min }), |ui| {
                    if first && m.chat.is_group() && !m.outgoing {
                        let name = m.sender_name.clone().unwrap_or_else(|| short_id(&m.sender));
                        let seed = crate::model::ChatId::Contact(m.sender.clone()).ui_key();
                        ui.label(
                            RichText::new(name)
                                .size(12.5)
                                .strong()
                                .color(theme::name_color(seed, ui.visuals().dark_mode)),
                        );
                    }
                    for a in &m.attachments {
                        if a.is_image() {
                            let aspect = if a.width > 0 && a.height > 0 { a.height as f32 / a.width as f32 } else { 0.75 };
                            let w = MAX_IMAGE_WIDTH.min(max_width);
                            let size = Vec2::new(w, (w * aspect).min(420.0));
                            match app.image(&ctx, &a.key) {
                                Some(ImageSlot::Ready(texture)) => {
                                    let tex_size = texture.resolution_vec2();
                                    let scale = (size.x / tex_size.x).min(420.0 / tex_size.y).min(1.0);
                                    ui.add(
                                        egui::Image::new((texture.id(), tex_size * scale))
                                            .corner_radius(CornerRadius::same(10)),
                                    );
                                }
                                Some(ImageSlot::Failed(reason)) => {
                                    ui.label(RichText::new(format!("Image unavailable ({reason})")).italics().color(meta_color));
                                }
                                _ => {
                                    let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                                    ui.painter().rect_filled(r, CornerRadius::same(10), fill.gamma_multiply(0.7));
                                    ui.put(egui::Rect::from_center_size(r.center(), Vec2::splat(20.0)), egui::Spinner::new());
                                }
                            }
                        } else {
                            let name = a.file_name.clone().unwrap_or_else(|| a.content_type.clone());
                            ui.label(RichText::new(format!("Attachment: {name}")).color(text_color));
                        }
                    }
                    if !m.body.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&m.body).size(14.5).color(text_color)).wrap());
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let time = RichText::new(app.clock.time(m.timestamp)).size(11.0).color(meta_color);
                        if m.outgoing {
                            // Inside a right-aligned bubble this row fills from the right.
                            ui.label(RichText::new(delivery_mark(m.delivery)).size(11.0).color(meta_color));
                            ui.label(time);
                        } else {
                            ui.label(time);
                        }
                    });
                });
            });
    });
}

fn delivery_mark(d: Delivery) -> &'static str {
    match d {
        Delivery::Sending => "Sending",
        Delivery::Sent => "Sent",
        Delivery::Delivered => "Delivered",
        Delivery::Read => "Read",
        Delivery::Failed => "Not sent",
    }
}

fn short_id(id: &str) -> String {
    format!("User {}", id.chars().take(4).collect::<String>())
}
