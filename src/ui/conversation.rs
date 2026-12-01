//! The right glass pane: the open conversation and the composer.

use egui::{Align, Align2, CornerRadius, Key, Layout, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use super::theme::{self, Palette};
use super::widgets::{self, Icon, RoundStyle};
use super::{HushApp, ImageSlot};
use crate::model::{ChatMessage, Delivery};

const MAX_IMAGE_WIDTH: f32 = 320.0;
const HEADER: f32 = 68.0;
/// A run of bubbles from one sender within this window is drawn as one group.
const GROUP_WINDOW_MS: u64 = 5 * 60_000;

pub fn show(app: &mut HushApp, ui: &mut Ui, screen: Rect, rect: Rect, pal: &Palette) {
    app.backdrop.glass(ui.painter(), screen, rect, theme::R_PANEL, pal, pal.glass, pal.shadow);
    let mut ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("conversation")
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    let ui = &mut ui;
    ui.set_clip_rect(rect.shrink(1.0));

    let Some(chat) = app.selected.clone() else {
        empty_state(ui, rect, pal);
        return;
    };
    let title = app.chats.iter().find(|c| c.id == chat).map(|c| c.title.clone()).unwrap_or_default();

    // Header: avatar, name, a quiet encryption note.
    let header = Rect::from_min_size(rect.min, Vec2::new(rect.width(), HEADER));
    {
        let p = ui.painter().clone();
        let c = Pos2::new(header.left() + theme::S5 + 20.0, header.center().y);
        widgets::avatar(&p, c, 20.0, chat.ui_key(), &crate::model::initials(&title), pal.dark);
        let left = c.x + 20.0 + theme::S3;
        if chat.is_group() {
            widgets::text_at(&p, &title, Pos2::new(left, c.y - 9.0), Align2::LEFT_CENTER, 16.0, theme::SEMIBOLD, pal.ink);
            widgets::text_at(&p, "Group", Pos2::new(left, c.y + 11.0), Align2::LEFT_CENTER, 12.5, theme::REGULAR, pal.muted);
        } else {
            widgets::text_at(&p, &title, Pos2::new(left, c.y), Align2::LEFT_CENTER, 16.0, theme::SEMIBOLD, pal.ink);
        }
        p.rect_filled(
            Rect::from_min_max(Pos2::new(header.left() + theme::S5, header.bottom() - 1.0), Pos2::new(header.right() - theme::S5, header.bottom())),
            CornerRadius::ZERO,
            pal.hairline,
        );
        let mut right = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(header.shrink2(Vec2::new(theme::S5, 0.0)))
                .layout(Layout::right_to_left(Align::Center)),
        );
        widgets::pill(&mut right, pal, Some(Icon::Lock), "End-to-end encrypted", pal.control);
    }

    // Composer, measured from the bottom.
    let mut send = false;
    let composer_outer = Rect::from_min_max(Pos2::new(rect.left(), rect.top() + HEADER), rect.max).shrink2(Vec2::new(theme::S4, theme::S4));
    let draft_rows = app.draft_mut(&chat).lines().count().clamp(1, 6) as f32;
    let field_h = (20.0 * draft_rows + 24.0).max(48.0);
    let field = Rect::from_min_max(Pos2::new(composer_outer.left(), composer_outer.bottom() - field_h), composer_outer.max);
    {
        let has_focus = ui.memory(|m| m.has_focus(egui::Id::unique(("composer", chat.ui_key()))));
        let focus_t = ui.ctx().animate_bool_with_time(egui::Id::unique(("composer-focus", chat.ui_key())), has_focus, 0.15);
        let p = ui.painter().clone();
        let cr = CornerRadius::same(24);
        p.rect_filled(field, cr, pal.control.lerp_to_gamma(pal.surface, 0.4 + 0.6 * focus_t));
        p.rect_stroke(field, cr, Stroke::new(1.0, pal.control_edge.lerp_to_gamma(theme::ACCENT.gamma_multiply(0.6), focus_t)), egui::StrokeKind::Inside);

        let button = 36.0;
        let edit_rect = Rect::from_min_max(
            Pos2::new(field.left() + 20.0, field.top() + 4.0),
            Pos2::new(field.right() - button - 18.0, field.bottom() - 4.0),
        );
        let draft = app.draft_mut(&chat);
        let edit = egui::TextEdit::multiline(draft)
            .id(egui::Id::unique(("composer", chat.ui_key())))
            .frame(egui::Frame::NONE)
            .hint_text(theme::text("Write a message", 14.5, theme::REGULAR).color(pal.muted))
            .font(egui::FontId::proportional(14.5))
            .text_color(pal.ink)
            .desired_rows(1)
            .desired_width(edit_rect.width())
            .align(Align2::LEFT_CENTER)
            .margin(Vec2::new(0.0, 10.0))
            .return_key(Some(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, Key::Enter)));
        let response = ui.put(edit_rect, edit);
        if response.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift) {
            send = true;
        }
        let can_send = !app.draft_mut(&chat).trim().is_empty();
        let b = Rect::from_center_size(Pos2::new(field.right() - 6.0 - button / 2.0, field.bottom() - 6.0 - button / 2.0), Vec2::splat(button));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(b));
        if widgets::round_button(&mut child, pal, Icon::ArrowUp, button, RoundStyle::Accent, can_send, "Send").clicked() {
            send = true;
        }
    }
    if send {
        app.send_draft();
    }

    // Messages between the header and the composer.
    let list = Rect::from_min_max(Pos2::new(rect.left(), header.bottom()), Pos2::new(rect.right(), field.top() - theme::S2));
    let messages: Vec<ChatMessage> = app.messages(&chat).to_vec();
    let stick = std::mem::take(&mut app.scroll_to_bottom);
    let mut list_ui = ui.new_child(egui::UiBuilder::new().max_rect(list).layout(Layout::top_down(Align::Min)));
    list_ui.set_clip_rect(list);
    egui::ScrollArea::vertical()
        .id_salt(("messages", chat.ui_key()))
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(&mut list_ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(theme::S5 as i8, 0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add_space(theme::S3);
                let width = ui.available_width();
                for (i, m) in messages.iter().enumerate() {
                    let prev = i.checked_sub(1).map(|j| &messages[j]);
                    if prev.is_none_or(|p| !app.clock.same_day(p.timestamp, m.timestamp)) {
                        ui.add_space(theme::S2);
                        day_label(ui, pal, &app.clock.day(m.timestamp));
                        ui.add_space(theme::S2);
                    }
                    let joined = |a: &ChatMessage, b: &ChatMessage| {
                        a.outgoing == b.outgoing
                            && a.sender == b.sender
                            && b.timestamp.saturating_sub(a.timestamp) < GROUP_WINDOW_MS
                            && app.clock.same_day(a.timestamp, b.timestamp)
                    };
                    let first = !prev.is_some_and(|p| joined(p, m));
                    ui.add_space(if first { theme::S2 } else { 2.0 });
                    bubble(app, ui, m, width, first, pal);
                }
                ui.add_space(theme::S3);
                if stick {
                    ui.scroll_to_cursor(Some(Align::BOTTOM));
                }
            });
        });
}

fn empty_state(ui: &mut Ui, rect: Rect, pal: &Palette) {
    let p = ui.painter().clone();
    let c = rect.center() - Vec2::new(0.0, 24.0);
    p.circle_filled(c, 34.0, pal.surface);
    p.circle_stroke(c, 34.0, Stroke::new(1.0, pal.control_edge));
    widgets::paint_icon(&p, Icon::Lock, c, 22.0, pal.muted);
    widgets::text_at(&p, "Pick a conversation", c + Vec2::new(0.0, 60.0), Align2::CENTER_CENTER, 18.0, theme::MEDIUM, pal.ink);
    widgets::text_at(
        &p,
        "Messages are end-to-end encrypted with the Signal Protocol.",
        c + Vec2::new(0.0, 86.0),
        Align2::CENTER_CENTER,
        13.0,
        theme::REGULAR,
        pal.muted,
    );
}

/// A frosted "Today" label between days.
fn day_label(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.vertical_centered(|ui| {
        let g = ui.painter().layout_job(theme::job(text, 11.5, theme::MEDIUM, pal.muted));
        let (r, _) = ui.allocate_exact_size(Vec2::new(g.size().x + 24.0, 24.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(theme::R_PILL), pal.control);
        ui.painter().rect_stroke(r, CornerRadius::same(theme::R_PILL), Stroke::new(1.0, pal.control_edge), egui::StrokeKind::Inside);
        ui.painter().galley(r.center() - g.size() / 2.0, g, pal.muted);
    });
}

fn bubble(app: &mut HushApp, ui: &mut Ui, m: &ChatMessage, width: f32, first: bool, pal: &Palette) {
    let max_width = (width * 0.72).clamp(180.0, 580.0);
    let layout = if m.outgoing { Layout::right_to_left(Align::Min) } else { Layout::left_to_right(Align::Min) };
    let (fill, text_color, meta_color) = if m.outgoing {
        (theme::ACCENT, theme::ON_ACCENT, pal.on_accent_muted)
    } else {
        (pal.surface, pal.ink, pal.muted)
    };
    let big = theme::R_BUBBLE;
    let tail = theme::R_BUBBLE_TAIL;
    // Bubbles in a run hug each other on the sender's side; only the first one keeps a
    // round top corner there, and the bottom corner on that side stays small as a tail.
    let side = if first { big } else { tail };
    let corners = if m.outgoing {
        CornerRadius { nw: big, ne: side, sw: big, se: tail }
    } else {
        CornerRadius { nw: side, ne: big, sw: tail, se: big }
    };
    let ctx = ui.ctx().clone();

    ui.with_layout(layout, |ui| {
        let frame = egui::Frame::new()
            .fill(fill)
            .corner_radius(corners)
            .inner_margin(egui::Margin { left: 14, right: 14, top: 9, bottom: 8 });
        let frame = if m.outgoing || pal.dark {
            frame
        } else {
            frame.stroke(Stroke::new(1.0, pal.control_edge)).shadow(egui::Shadow {
                offset: [0, 1],
                blur: 3,
                spread: 0,
                color: egui::Color32::from_black_alpha(10),
            })
        };
        frame.show(ui, |ui| {
            ui.set_max_width(max_width);
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.with_layout(Layout::top_down(if m.outgoing { Align::Max } else { Align::Min }), |ui| {
                if first && m.chat.is_group() && !m.outgoing {
                    let name = m.sender_name.clone().unwrap_or_else(|| short_id(&m.sender));
                    let seed = crate::model::ChatId::Contact(m.sender.clone()).ui_key();
                    ui.label(theme::text(name, 12.5, theme::SEMIBOLD).color(theme::name_color(seed, pal.dark)));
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
                                ui.add_space(2.0);
                                ui.add(egui::Image::new((texture.id(), tex_size * scale)).corner_radius(CornerRadius::same(12)));
                            }
                            Some(ImageSlot::Failed(reason)) => {
                                ui.label(theme::text(format!("Image unavailable ({reason})"), 13.0, theme::REGULAR).italics().color(meta_color));
                            }
                            _ => {
                                let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                                ui.painter().rect_filled(r, CornerRadius::same(12), pal.control);
                                ui.put(Rect::from_center_size(r.center(), Vec2::splat(20.0)), egui::Spinner::new());
                            }
                        }
                    } else {
                        let name = a.file_name.clone().unwrap_or_else(|| a.content_type.clone());
                        ui.label(theme::text(format!("Attachment: {name}"), 14.0, theme::REGULAR).color(text_color));
                    }
                }
                if !m.body.is_empty() {
                    ui.add(egui::Label::new(theme::text(&m.body, 14.5, theme::REGULAR).color(text_color)).wrap());
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let time = theme::text(app.clock.time(m.timestamp), 11.0, theme::MEDIUM).color(meta_color);
                    if m.outgoing {
                        // Inside a right-aligned bubble this row fills from the right.
                        let color = if m.delivery == Delivery::Failed { egui::Color32::from_rgb(0xff, 0xd6, 0xd2) } else { meta_color };
                        ui.label(theme::text(delivery_mark(m.delivery), 11.0, theme::MEDIUM).color(color));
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
