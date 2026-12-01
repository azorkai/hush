//! The left glass pane: search and the list of conversations.

use egui::{Align2, CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use super::theme::{self, Palette};
use super::widgets::{self, Icon};
use super::HushApp;
use crate::model::ChatId;

const ROW_HEIGHT: f32 = 68.0;
const PAD: f32 = theme::S3;

pub fn show(app: &mut HushApp, ui: &mut Ui, screen: Rect, rect: Rect, pal: &Palette) {
    app.backdrop.glass(ui.painter(), screen, rect, theme::R_PANEL, pal, pal.glass, pal.shadow);
    let mut clicked: Option<ChatId> = None;

    let inner = rect.shrink(PAD);
    let mut ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("chats")
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let ui = &mut ui;
    ui.set_clip_rect(rect.shrink(1.0));

    // Header.
    ui.add_space(theme::S2);
    ui.horizontal(|ui| {
        ui.add_space(theme::S2);
        ui.label(theme::text("Chats", 24.0, theme::SEMIBOLD).color(pal.ink));
        let unread: u32 = app.chats.iter().map(|c| c.unread).sum();
        if unread > 0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(theme::S2);
                widgets::pill(ui, pal, None, &format!("{unread} unread"), pal.control);
            });
        }
    });
    ui.add_space(theme::S3);

    // Search.
    let search_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), 40.0));
    let has_focus = ui.memory(|m| m.has_focus(egui::Id::unique("chat-search")));
    let focus_t = ui.ctx().animate_bool_with_time(egui::Id::unique("chat-search-focus"), has_focus, 0.15);
    let p = ui.painter().clone();
    p.rect_filled(search_rect, CornerRadius::same(theme::R_CONTROL), pal.control.lerp_to_gamma(pal.surface, focus_t));
    p.rect_stroke(
        search_rect,
        CornerRadius::same(theme::R_CONTROL),
        Stroke::new(1.0, pal.control_edge.lerp_to_gamma(theme::ACCENT.gamma_multiply(0.6), focus_t)),
        egui::StrokeKind::Inside,
    );
    widgets::paint_icon(&p, Icon::Search, Pos2::new(search_rect.left() + 20.0, search_rect.center().y), 14.0, pal.muted);
    let edit_rect = Rect::from_min_max(
        Pos2::new(search_rect.left() + 36.0, search_rect.top()),
        Pos2::new(search_rect.right() - 10.0, search_rect.bottom()),
    );
    ui.put(
        edit_rect,
        egui::TextEdit::singleline(&mut app.search)
            .id(egui::Id::unique("chat-search"))
            .frame(egui::Frame::NONE)
            .hint_text(theme::text("Search", 14.0, theme::REGULAR).color(pal.muted))
            .font(egui::FontId::proportional(14.0))
            .text_color(pal.ink)
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(edit_rect.width()),
    );
    ui.add_space(theme::S3);

    let query = app.search.trim().to_lowercase();
    let visible: Vec<usize> = app
        .chats
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            if query.is_empty() {
                c.last_activity > 0 || c.id.is_group()
            } else {
                c.title.to_lowercase().contains(&query)
            }
        })
        .map(|(i, _)| i)
        .collect();

    if visible.is_empty() {
        ui.add_space(theme::S6);
        ui.vertical_centered(|ui| {
            let text = if query.is_empty() { "No conversations yet" } else { "No matches" };
            ui.label(theme::text(text, 14.0, theme::REGULAR).color(pal.muted));
        });
        return;
    }

    let dark = pal.dark;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT, visible.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for &i in &visible[range] {
                let chat = &app.chats[i];
                let selected = app.selected.as_ref() == Some(&chat.id);
                let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &chat.title));
                let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
                let sel = ui.ctx().animate_bool_with_time(response.id.with("sel"), selected, 0.18);
                let painter = ui.painter_at(rect);
                let row = rect.shrink2(Vec2::new(0.0, 2.0));
                if hover > 0.0 && !selected {
                    painter.rect_filled(row, CornerRadius::same(theme::R_TILE), pal.hover.gamma_multiply(hover));
                }
                if sel > 0.0 {
                    if !dark {
                        // On light glass the selection is a raised white tile with an accent tint.
                        painter.rect_filled(row, CornerRadius::same(theme::R_TILE), pal.surface.gamma_multiply(sel));
                    }
                    painter.rect_filled(row, CornerRadius::same(theme::R_TILE), pal.selected.gamma_multiply(sel));
                }

                let avatar_c = Pos2::new(rect.left() + 32.0, rect.center().y);
                widgets::avatar(&painter, avatar_c, 23.0, chat.id.ui_key(), &chat.initials(), dark);

                let text_left = rect.left() + 66.0;
                let right = rect.right() - theme::S3;
                let unread = chat.unread > 0;
                let time = app.clock.short(chat.last_activity);
                let time_color = if unread { theme::accent_text(pal) } else { pal.muted };
                let time_rect = widgets::text_at(
                    &painter,
                    &time,
                    Pos2::new(right, rect.top() + 23.0),
                    Align2::RIGHT_CENTER,
                    11.5,
                    if unread { theme::SEMIBOLD } else { theme::MEDIUM },
                    time_color,
                );
                let title_w = right - text_left - time_rect.width() - theme::S2;
                let title_weight = if selected || unread { theme::SEMIBOLD } else { theme::MEDIUM };
                let title = widgets::elided(ui, &chat.title, 15.0, title_weight, pal.ink, title_w);
                painter.galley(Pos2::new(text_left, rect.top() + 23.0 - title.size().y / 2.0), title, pal.ink);

                let mut preview_w = right - text_left;
                if unread {
                    let label = if chat.unread > 99 { "99+".to_string() } else { chat.unread.to_string() };
                    let g = painter.layout_job(theme::job(label, 11.5, theme::SEMIBOLD, theme::ON_ACCENT));
                    let w = (g.size().x + 12.0).max(20.0);
                    let badge = Rect::from_min_size(Pos2::new(right - w, rect.top() + 36.0), Vec2::new(w, 20.0));
                    painter.rect_filled(badge, CornerRadius::same(theme::R_PILL), theme::ACCENT);
                    painter.galley(badge.center() - g.size() / 2.0, g, theme::ON_ACCENT);
                    preview_w -= w + theme::S2;
                }
                if let Some(preview) = &chat.preview {
                    let color = if unread { pal.ink } else { pal.muted };
                    let g = widgets::elided(ui, preview, 13.0, theme::REGULAR, color, preview_w);
                    painter.galley(Pos2::new(text_left, rect.top() + 46.0 - g.size().y / 2.0), g, color);
                }

                if response.clicked() {
                    clicked = Some(chat.id.clone());
                }
                response.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
        });

    if let Some(chat) = clicked {
        app.open_chat(chat);
    }
}
