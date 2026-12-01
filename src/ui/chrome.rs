//! The custom title bar, window edges and the appearance popover.
//!
//! The native window has no system decorations (unless `--system-titlebar`), so hush
//! draws its own: a drag area (which keeps Windows snap working, since the move goes
//! through the system's own move loop), minimize / maximize / close, and invisible
//! resize edges that hand the resize to the window manager.

use egui::{Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2, ViewportCommand};

use super::glass::Background;
use super::prefs::ThemeChoice;
use super::theme::{self, Palette};
use super::widgets::{self, Icon, RoundStyle};
use super::HushApp;

const CHIP_H: f32 = 34.0;

pub fn title_bar(app: &mut HushApp, ui: &mut Ui, screen: Rect, pal: &Palette) {
    let bar = Rect::from_min_size(screen.min, Vec2::new(screen.width(), theme::TITLE_BAR));
    if app.custom_chrome {
        let drag = ui.interact(bar, Id::unique("title-bar"), Sense::click_and_drag());
        if drag.double_clicked() {
            let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }

    let y = bar.center().y;
    let painter = ui.painter().clone();

    // Wordmark chip.
    let word = painter.layout_job(theme::job("hush", 14.0, theme::SEMIBOLD, pal.ink));
    let chip = Rect::from_min_size(
        Pos2::new(bar.left() + theme::S4, y - CHIP_H / 2.0 + 3.0),
        Vec2::new(word.size().x + 50.0, CHIP_H),
    );
    app.backdrop.glass(&painter, screen, chip, theme::R_PILL, pal, pal.glass_dense, theme::chip_shadow(pal));
    let mark = Pos2::new(chip.left() + 19.0, chip.center().y);
    paint_mark(&painter, mark);
    painter.galley(Pos2::new(chip.left() + 34.0, chip.center().y - word.size().y / 2.0), word, pal.ink);

    // Connection status, only when it is not simply online.
    let label = if matches!(app.screen, super::Screen::Main) { app.connection_label() } else { None };
    if let Some(label) = label {
        let g = painter.layout_job(theme::job(label, 12.0, theme::MEDIUM, pal.muted));
        let w = g.size().x + 40.0;
        let r = Rect::from_center_size(Pos2::new(bar.center().x, chip.center().y), Vec2::new(w, 28.0));
        app.backdrop.glass(&painter, screen, r, theme::R_PILL, pal, pal.glass_dense, theme::chip_shadow(pal));
        let dot = Pos2::new(r.left() + 15.0, r.center().y);
        let t = ui.ctx().input(|i| i.time) as f32;
        let pulse = 0.55 + 0.45 * (t * 3.0).sin().abs();
        painter.circle_filled(dot, 3.5, Color32::from_rgb(0xd9, 0x9a, 0x2b).gamma_multiply(pulse));
        painter.galley(Pos2::new(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, pal.muted);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }

    // Controls chip: settings, then the window buttons.
    let buttons = if app.custom_chrome { 4 } else { 1 };
    let bw = 30.0;
    let gap = 2.0;
    let divider = if app.custom_chrome { 9.0 } else { 0.0 };
    let width = 8.0 + buttons as f32 * bw + (buttons - 1) as f32 * gap + divider;
    let controls = Rect::from_min_size(
        Pos2::new(bar.right() - theme::S4 - width, chip.top()),
        Vec2::new(width, CHIP_H),
    );
    app.backdrop.glass(&painter, screen, controls, theme::R_PILL, pal, pal.glass_dense, theme::chip_shadow(pal));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(controls.shrink2(Vec2::new(4.0, (CHIP_H - bw) / 2.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = gap;
    let settings = widgets::round_button(&mut child, pal, Icon::Settings, bw, RoundStyle::Quiet, true, "Appearance");
    app.settings_anchor = Some(settings.rect);
    if settings.clicked() {
        app.settings_open = !app.settings_open;
    }
    if app.custom_chrome {
        child.add_space(divider / 2.0 - gap);
        let (r, _) = child.allocate_exact_size(Vec2::new(1.0, 16.0), Sense::hover());
        child.painter().rect_filled(r, CornerRadius::ZERO, pal.hairline);
        child.add_space(divider / 2.0 - gap);
        let ctx = child.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if widgets::round_button(&mut child, pal, Icon::Minimize, bw, RoundStyle::Quiet, true, "Minimize").clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        let (icon, label) = if maximized { (Icon::Restore, "Restore") } else { (Icon::Maximize, "Maximize") };
        if widgets::round_button(&mut child, pal, icon, bw, RoundStyle::Quiet, true, label).clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
        if widgets::round_button(&mut child, pal, Icon::Close, bw, RoundStyle::Close, true, "Close").clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

/// hush's mark: a quiet accent disc with a lowercase h.
fn paint_mark(p: &egui::Painter, c: Pos2) {
    p.circle_filled(c, 9.5, theme::ACCENT);
    widgets::text_at(p, "h", c + Vec2::new(0.0, -0.5), Align2::CENTER_CENTER, 12.0, theme::BOLD, theme::ON_ACCENT);
}

/// Invisible edges and corners that start a native resize.
pub fn resize_edges(app: &HushApp, ui: &mut Ui, screen: Rect) {
    if !app.custom_chrome {
        return;
    }
    let ctx = ui.ctx().clone();
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    use egui::viewport::ResizeDirection as D;
    let e = 5.0;
    let k = 14.0;
    let (l, r, t, b) = (screen.left(), screen.right(), screen.top(), screen.bottom());
    let zones = [
        (Rect::from_min_max(Pos2::new(l, t), Pos2::new(l + k, t + k)), D::NorthWest, egui::CursorIcon::ResizeNorthWest),
        (Rect::from_min_max(Pos2::new(r - k, t), Pos2::new(r, t + k)), D::NorthEast, egui::CursorIcon::ResizeNorthEast),
        (Rect::from_min_max(Pos2::new(l, b - k), Pos2::new(l + k, b)), D::SouthWest, egui::CursorIcon::ResizeSouthWest),
        (Rect::from_min_max(Pos2::new(r - k, b - k), Pos2::new(r, b)), D::SouthEast, egui::CursorIcon::ResizeSouthEast),
        (Rect::from_min_max(Pos2::new(l + k, t), Pos2::new(r - k, t + e)), D::North, egui::CursorIcon::ResizeVertical),
        (Rect::from_min_max(Pos2::new(l + k, b - e), Pos2::new(r - k, b)), D::South, egui::CursorIcon::ResizeVertical),
        (Rect::from_min_max(Pos2::new(l, t + k), Pos2::new(l + e, b - k)), D::West, egui::CursorIcon::ResizeHorizontal),
        (Rect::from_min_max(Pos2::new(r - e, t + k), Pos2::new(r, b - k)), D::East, egui::CursorIcon::ResizeHorizontal),
    ];
    for (i, (rect, dir, cursor)) in zones.into_iter().enumerate() {
        let resp = ui.interact(rect, Id::unique(("resize-edge", i)), Sense::drag());
        if resp.hovered() || resp.dragged() {
            ctx.set_cursor_icon(cursor);
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

/// The appearance popover under the settings button.
pub fn settings_popover(app: &mut HushApp, ui: &mut Ui, screen: Rect, pal: &Palette) {
    if !app.settings_open {
        return;
    }
    let ctx = ui.ctx().clone();
    let Some(anchor) = app.settings_anchor else { return };
    let tile = Vec2::new(64.0, 44.0);
    let pad = theme::S5;
    let width = tile.x * 5.0 + theme::S2 * 4.0 + pad * 2.0;
    let pos = Pos2::new((anchor.right() + 8.0 - width).max(screen.left() + 8.0), anchor.bottom() + 12.0);

    let mut picked_theme = None;
    let mut picked_background = None;
    let area = egui::Area::new(Id::unique("appearance"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(&ctx, |ui| {
            ui.set_width(width);
            // The glass is painted under the content once its height is known.
            let bg = ui.painter().add(egui::Shape::Noop);
            let inner = ui
                .scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos + Vec2::splat(pad), Vec2::new(width - 2.0 * pad, 1000.0))), |ui| {
                    ui.spacing_mut().item_spacing.y = theme::S2;
                    ui.label(theme::text("Appearance", 16.0, theme::SEMIBOLD).color(pal.ink));
                    ui.add_space(theme::S1);
                    ui.label(theme::text("Theme", 12.0, theme::MEDIUM).color(pal.muted));
                    picked_theme = segmented(ui, pal, app.prefs.theme);
                    ui.add_space(theme::S2);
                    ui.label(theme::text("Background", 12.0, theme::MEDIUM).color(pal.muted));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::S2;
                        for b in Background::ALL {
                            if background_tile(app, ui, pal, b, tile) {
                                picked_background = Some(b);
                            }
                        }
                    });
                    ui.add_space(theme::S1);
                    ui.label(
                        theme::text("Photos are public domain (CC0). Credits ship with the source.", 11.5, theme::REGULAR)
                            .color(pal.muted),
                    );
                })
                .response
                .rect;
            let rect = Rect::from_min_max(pos, Pos2::new(pos.x + width, inner.bottom() + pad));
            let glass = app.backdrop.glass_shapes(screen, rect, theme::R_TILE + 4, pal, pal.glass_dense, pal.shadow);
            ui.painter().set(bg, egui::Shape::Vec(glass));
            // The area owns its padding too, so clicks there do not reach the panels below.
            ui.expand_to_include_rect(rect);
            rect
        });

    let rect = area.inner;
    let clicked_outside = ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| !rect.contains(p) && !anchor.contains(p));
    if clicked_outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.settings_open = false;
    }
    if let Some(t) = picked_theme {
        app.prefs.theme = t;
        ctx.set_theme(t.preference());
        app.prefs_file.save(&app.prefs);
    }
    if let Some(b) = picked_background {
        app.prefs.background = b;
        app.prefs_file.save(&app.prefs);
    }
}

fn segmented(ui: &mut Ui, pal: &Palette, current: ThemeChoice) -> Option<ThemeChoice> {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(theme::R_PILL), pal.control);
    p.rect_stroke(rect, CornerRadius::same(theme::R_PILL), Stroke::new(1.0, pal.control_edge), egui::StrokeKind::Inside);
    let seg = (rect.width() - 6.0) / 3.0;
    let mut picked = None;
    for (i, choice) in ThemeChoice::ALL.into_iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rect.left() + 3.0 + i as f32 * seg, rect.top() + 3.0), Vec2::new(seg, 30.0));
        let resp = ui.interact(r, Id::unique(("theme-seg", i)), Sense::click());
        let label = choice.label();
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, choice == current, label));
        let on = ui.ctx().animate_bool_with_time(resp.id, choice == current, 0.15);
        let hover = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
        if on > 0.0 {
            let fill = if pal.dark { Color32::from_white_alpha(34) } else { Color32::WHITE };
            p.rect_filled(r, CornerRadius::same(theme::R_PILL), fill.gamma_multiply(on));
        } else if hover > 0.0 {
            p.rect_filled(r, CornerRadius::same(theme::R_PILL), pal.hover.gamma_multiply(hover));
        }
        let color = if choice == current { pal.ink } else { pal.muted };
        widgets::text_at(&p, label, r.center(), Align2::CENTER_CENTER, 13.0, theme::MEDIUM, color);
        if resp.clicked() {
            picked = Some(choice);
        }
    }
    picked
}

fn background_tile(app: &mut HushApp, ui: &mut Ui, pal: &Palette, b: Background, size: Vec2) -> bool {
    let ctx = ui.ctx().clone();
    let (outer, resp) = ui.allocate_exact_size(Vec2::new(size.x, size.y + 20.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, app.prefs.background == b, b.label()));
    let rect = Rect::from_min_size(outer.min, size);
    let cr = CornerRadius::same(10);
    let p = ui.painter().clone();
    match app.backdrop.thumbnail(&ctx, b, pal.dark) {
        Some(tex) => {
            p.add(
                egui::epaint::RectShape::filled(rect, cr, Color32::WHITE)
                    .with_texture(tex, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))),
            );
        }
        None => {
            p.rect_filled(rect, cr, super::glass::plain_color(pal.dark));
        }
    }
    p.rect_stroke(rect, cr, Stroke::new(1.0, pal.control_edge), egui::StrokeKind::Inside);
    let selected = app.prefs.background == b;
    let on = ctx.animate_bool_with_time(resp.id, selected, 0.15);
    let hover = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
    if on > 0.0 {
        p.rect_stroke(rect.expand(3.0), CornerRadius::same(13), Stroke::new(2.0, theme::ACCENT.gamma_multiply(on)), egui::StrokeKind::Inside);
    } else if hover > 0.0 {
        p.rect_stroke(rect.expand(3.0), CornerRadius::same(13), Stroke::new(2.0, pal.hairline.gamma_multiply(hover * 2.0)), egui::StrokeKind::Inside);
    }
    let short = match b {
        Background::Gradient => "Gradient",
        other => other.label(),
    };
    widgets::text_at(
        &p,
        short,
        Pos2::new(rect.center().x, rect.bottom() + 11.0),
        Align2::CENTER_CENTER,
        11.5,
        if selected { theme::SEMIBOLD } else { theme::REGULAR },
        if selected { pal.ink } else { pal.muted },
    );
    resp.clicked()
}
