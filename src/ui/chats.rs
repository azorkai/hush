//! The left column: search and the list of conversations.

use egui::{Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Vec2};

use super::{theme, HushApp};
use crate::model::ChatId;

const ROW_HEIGHT: f32 = 64.0;

pub fn show(app: &mut HushApp, ui: &mut egui::Ui) {
    let pal = theme::palette(ui.visuals());
    let mut clicked: Option<ChatId> = None;

    egui::Panel::left("chats")
        .resizable(true)
        .default_size(320.0)
        .size_range(240.0..=480.0)
        .frame(egui::Frame::new().fill(pal.sidebar).stroke(Stroke::new(1.0, pal.divider)))
        .show(ui, |ui| {
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.label(RichText::new("Chats").size(20.0).strong());
                if let Some(label) = app.connection_label() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(16.0);
                        ui.label(RichText::new(label).size(12.0).color(pal.muted));
                    });
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.add(
                    egui::TextEdit::singleline(&mut app.search)
                        .hint_text("Search")
                        .desired_width(ui.available_width() - 12.0)
                        .margin(Vec2::new(10.0, 7.0)),
                );
            });
            ui.add_space(8.0);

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
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    let text = if query.is_empty() { "No conversations yet" } else { "No matches" };
                    ui.label(RichText::new(text).color(pal.muted));
                });
                return;
            }

            egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(
                ui,
                ROW_HEIGHT,
                visible.len(),
                |ui, range| {
                    for &i in &visible[range] {
                        let chat = &app.chats[i];
                        let selected = app.selected.as_ref() == Some(&chat.id);
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::click());
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(egui::Role::Button, true, selected, &chat.title)
                        });
                        let painter = ui.painter_at(rect);
                        let bg = if selected {
                            pal.selected
                        } else if response.hovered() {
                            pal.hover
                        } else {
                            Color32::TRANSPARENT
                        };
                        painter.rect_filled(rect.shrink2(Vec2::new(8.0, 2.0)), CornerRadius::same(10), bg);

                        let avatar_c = rect.left_center() + Vec2::new(40.0, 0.0);
                        painter.circle_filled(avatar_c, 22.0, theme::avatar_color(chat.id.ui_key()));
                        painter.text(
                            avatar_c,
                            Align2::CENTER_CENTER,
                            chat.initials(),
                            FontId::proportional(15.0),
                            Color32::WHITE,
                        );

                        let text_left = rect.left() + 74.0;
                        let right = rect.right() - 20.0;
                        let time = app.clock.short(chat.last_activity);
                        let time_galley = painter.layout_no_wrap(time, FontId::proportional(11.5), pal.muted);
                        let title_width = (right - text_left - time_galley.size().x - 8.0).max(20.0);
                        let strong = ui.visuals().strong_text_color();
                        let title = painter.layout(
                            chat.title.clone(),
                            FontId::proportional(15.0),
                            strong,
                            title_width,
                        );
                        let title = elide(ui, title, &chat.title, FontId::proportional(15.0), strong, title_width);
                        painter.galley(egui::pos2(text_left, rect.top() + 12.0), title, strong);
                        painter.galley(
                            egui::pos2(right - time_galley.size().x, rect.top() + 15.0),
                            time_galley,
                            pal.muted,
                        );

                        let mut preview_width = right - text_left;
                        if chat.unread > 0 {
                            let label = if chat.unread > 99 { "99+".to_string() } else { chat.unread.to_string() };
                            let g = painter.layout_no_wrap(label, FontId::proportional(11.5), Color32::WHITE);
                            let w = (g.size().x + 12.0).max(20.0);
                            let badge = Rect::from_min_size(
                                egui::pos2(right - w, rect.top() + 36.0),
                                Vec2::new(w, 20.0),
                            );
                            painter.rect_filled(badge, CornerRadius::same(10), theme::ACCENT);
                            painter.galley(badge.center() - g.size() / 2.0, g, Color32::WHITE);
                            preview_width -= w + 8.0;
                        }
                        if let Some(preview) = &chat.preview {
                            let color = if chat.unread > 0 { ui.visuals().text_color() } else { pal.muted };
                            let g = elide(
                                ui,
                                painter.layout_no_wrap(preview.clone(), FontId::proportional(13.0), color),
                                preview,
                                FontId::proportional(13.0),
                                color,
                                preview_width,
                            );
                            painter.galley(egui::pos2(text_left, rect.top() + 37.0), g, color);
                        }

                        if response.clicked() {
                            clicked = Some(chat.id.clone());
                        }
                    }
                },
            );
        });

    if let Some(chat) = clicked {
        app.open_chat(chat);
    }
}

/// Lays `text` out on one line, cut with an ellipsis to fit `width`.
fn elide(
    ui: &egui::Ui,
    galley: std::sync::Arc<egui::Galley>,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    if galley.size().x <= width && galley.rows.len() <= 1 {
        return galley;
    }
    let mut job = egui::text::LayoutJob::single_section(
        text.replace('\n', " "),
        egui::TextFormat::simple(font, color),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    ui.fonts_mut(|f| f.layout_job(job))
}
