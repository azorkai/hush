//! Design tokens: colors, type, spacing, radii and shadows. `docs/DESIGN.md` explains them.

use egui::epaint::text::VariationCoords;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, RichText, Shadow, Visuals};

/// The one accent: sent messages, the selected chat, unread counts, primary buttons.
/// White text on it is 6.2:1.
pub const ACCENT: Color32 = Color32::from_rgb(0x2e, 0x6f, 0x5e);
pub const ON_ACCENT: Color32 = Color32::WHITE;

// Spacing scale (points).
pub const S1: f32 = 4.0;
pub const S2: f32 = 8.0;
pub const S3: f32 = 12.0;
pub const S4: f32 = 16.0;
pub const S5: f32 = 20.0;
pub const S6: f32 = 24.0;
pub const S8: f32 = 32.0;

// Corner radii.
pub const R_CARD: u8 = 28;
pub const R_PANEL: u8 = 24;
pub const R_TILE: u8 = 16;
pub const R_BUBBLE: u8 = 18;
pub const R_BUBBLE_TAIL: u8 = 6;
pub const R_CONTROL: u8 = 14;
pub const R_PILL: u8 = 255;

/// Height of the custom title bar.
pub const TITLE_BAR: f32 = 44.0;

// Font weights (Inter is a variable font).
pub const LIGHT: f32 = 300.0;
pub const REGULAR: f32 = 400.0;
pub const MEDIUM: f32 = 500.0;
pub const SEMIBOLD: f32 = 600.0;
pub const BOLD: f32 = 680.0;

pub struct Palette {
    pub dark: bool,
    /// Primary text.
    pub ink: Color32,
    /// Secondary text: previews, subtitles, timestamps. 4.5:1 or better on glass.
    pub muted: Color32,
    /// Hints and placeholders.
    pub faint: Color32,
    /// Laid over the photo itself (dark theme only).
    pub veil: Color32,
    /// How much of the blurred photo stays visible under glass (multiplied).
    pub glass_sample: Color32,
    /// Glass tint over the blurred photo.
    pub glass: Color32,
    /// Denser glass for popovers and the title bar chips.
    pub glass_dense: Color32,
    /// The 1 px light edge of glass.
    pub glass_edge: Color32,
    /// Top-to-bottom sheen strength at the top of glass.
    pub sheen: u8,
    pub shadow: Shadow,
    /// Incoming bubbles, cards inside glass.
    pub surface: Color32,
    /// Text fields, search, segmented controls.
    pub control: Color32,
    pub control_edge: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub hairline: Color32,
    /// Meta text inside sent bubbles.
    pub on_accent_muted: Color32,
}

pub fn palette(visuals: &Visuals) -> Palette {
    if visuals.dark_mode { dark() } else { light() }
}

pub fn light() -> Palette {
    Palette {
        dark: false,
        ink: Color32::from_rgb(0x15, 0x1d, 0x1a),
        muted: Color32::from_rgb(0x40, 0x4a, 0x46),
        faint: Color32::from_rgb(0x6e, 0x78, 0x74),
        veil: Color32::TRANSPARENT,
        glass_sample: Color32::WHITE,
        glass: Color32::from_rgba_unmultiplied(0xfb, 0xfc, 0xfb, 133),
        glass_dense: Color32::from_rgba_unmultiplied(0xfb, 0xfc, 0xfb, 220),
        glass_edge: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 150),
        sheen: 70,
        shadow: Shadow {
            offset: [0, 18],
            blur: 48,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0x1c, 0x2a, 0x24, 40),
        },
        surface: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 214),
        control: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 150),
        control_edge: Color32::from_rgba_unmultiplied(0x15, 0x1d, 0x1a, 16),
        hover: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 110),
        selected: ACCENT.gamma_multiply(0.13),
        hairline: Color32::from_rgba_unmultiplied(0x15, 0x1d, 0x1a, 20),
        on_accent_muted: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 222),
    }
}

pub fn dark() -> Palette {
    Palette {
        dark: true,
        ink: Color32::from_rgb(0xee, 0xf2, 0xf0),
        muted: Color32::from_rgb(0xb4, 0xbe, 0xb9),
        faint: Color32::from_rgb(0x84, 0x8f, 0x8a),
        veil: Color32::from_rgba_unmultiplied(0x06, 0x0a, 0x09, 120),
        glass_sample: Color32::from_gray(215),
        glass: Color32::from_rgba_unmultiplied(0x10, 0x15, 0x14, 96),
        glass_dense: Color32::from_rgba_unmultiplied(0x14, 0x19, 0x18, 220),
        glass_edge: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 30),
        sheen: 14,
        shadow: Shadow {
            offset: [0, 20],
            blur: 56,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, 110),
        },
        surface: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 20),
        control: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 16),
        control_edge: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 14),
        hover: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 12),
        selected: ACCENT.gamma_multiply(0.42),
        hairline: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 16),
        on_accent_muted: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 222),
    }
}

/// The accent as small text: on light glass the accent itself, on dark glass a
/// lighter tint of it so it stays readable.
pub fn accent_text(pal: &Palette) -> Color32 {
    if pal.dark { Color32::from_rgb(0x8f, 0xd3, 0xbf) } else { ACCENT }
}

/// The small shadow under title bar chips and tiles.
pub fn chip_shadow(pal: &Palette) -> Shadow {
    Shadow { offset: [0, 4], blur: 18, spread: 0, color: pal.shadow.color.gamma_multiply(0.55) }
}

/// Installs Inter and the base style. Call once per context.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("Inter".into(), FontData::from_static(include_bytes!("../../assets/fonts/Inter.ttf")).into());
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "Inter".into());
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(S2, S2);
        style.spacing.button_padding = egui::vec2(S3, 6.0);
        style.interaction.selectable_labels = false;
        let dark = style.visuals.dark_mode;
        let pal = if dark { self::dark() } else { light() };
        let v = &mut style.visuals;
        v.selection.bg_fill = ACCENT.gamma_multiply(if dark { 0.55 } else { 0.28 });
        v.selection.stroke = egui::Stroke::new(1.0, pal.ink);
        v.text_cursor.stroke = egui::Stroke::new(2.0, if dark { pal.ink } else { ACCENT });
        v.hyperlink_color = if dark { Color32::from_rgb(0x8f, 0xd3, 0xbf) } else { ACCENT };
        v.override_text_color = Some(pal.ink);
        v.weak_text_color = Some(pal.muted);
        v.extreme_bg_color = pal.control;
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = pal.glass_dense;
        v.window_corner_radius = egui::CornerRadius::same(R_TILE);
        v.window_stroke = egui::Stroke::new(1.0, pal.glass_edge);
        v.popup_shadow = pal.shadow;
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = egui::CornerRadius::same(R_CONTROL);
        }
        v.widgets.inactive.weak_bg_fill = pal.control;
        v.widgets.inactive.bg_fill = pal.control;
        v.widgets.hovered.weak_bg_fill = pal.surface;
        v.widgets.hovered.bg_fill = pal.surface;
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, pal.control_edge);
        v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, pal.hairline);
        v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, pal.ink);
        v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, pal.ink);
    });
}

/// Inter at `size` and `weight`, as a `RichText`.
pub fn text(s: impl Into<String>, size: f32, weight: f32) -> RichText {
    let mut t = RichText::new(s).size(size).variation(*b"wght", weight);
    if size >= 20.0 {
        // Inter is drawn for text sizes; large sizes read better a little tighter.
        t = t.extra_letter_spacing(-0.02 * size);
    }
    t
}

/// A one-line layout job for painting text directly.
pub fn job(s: impl Into<String>, size: f32, weight: f32, color: Color32) -> LayoutJob {
    let mut format = TextFormat::simple(FontId::proportional(size), color);
    format.coords = VariationCoords::new([(*b"wght", weight)]);
    if size >= 20.0 {
        format.extra_letter_spacing = -0.02 * size;
    }
    LayoutJob::single_section(s.into(), format)
}

/// Avatar colors: a soft pastel disc with a deep ink of the same hue.
pub fn avatar_colors(seed: u64, dark: bool) -> (Color32, Color32) {
    let hue = HUES[(seed % HUES.len() as u64) as usize];
    if dark {
        (hsl(hue, 0.42, 0.76), hsl(hue, 0.45, 0.17))
    } else {
        (hsl(hue, 0.55, 0.86), hsl(hue, 0.45, 0.27))
    }
}

/// Color for a sender's name inside group chats: readable on glass and bubbles.
pub fn name_color(seed: u64, dark: bool) -> Color32 {
    let hue = HUES[(seed % HUES.len() as u64) as usize];
    if dark { hsl(hue, 0.55, 0.76) } else { hsl(hue, 0.50, 0.30) }
}

/// Hues (degrees) for avatars, spread so neighbours rarely look alike.
const HUES: [f32; 8] = [152.0, 28.0, 205.0, 268.0, 340.0, 96.0, 186.0, 48.0];

pub fn hsl(h: f32, s: f32, l: f32) -> Color32 {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(to(r), to(g), to(b))
}

/// WCAG 2 relative luminance of an opaque color.
pub fn luminance(c: Color32) -> f32 {
    let f = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

/// WCAG 2 contrast ratio between two opaque colors.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// `top` (premultiplied, possibly translucent) composited over opaque `base`.
pub fn over(base: Color32, top: Color32) -> Color32 {
    let a = top.a() as f32 / 255.0;
    let mix = |b: u8, t: u8| (t as f32 + b as f32 * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(mix(base.r(), top.r()), mix(base.g(), top.g()), mix(base.b(), top.b()))
}

/// Opaque `c` multiplied by `m` (how a tinted texture sample works).
pub fn multiply(c: Color32, m: Color32) -> Color32 {
    let f = |a: u8, b: u8| ((a as u16 * b as u16) / 255) as u8;
    Color32::from_rgb(f(c.r(), m.r()), f(c.g(), m.g()), f(c.b(), m.b()))
}

/// What a glass panel looks like over a blurred photo pixel `photo`.
pub fn glass_over(pal: &Palette, photo: Color32) -> Color32 {
    let backdrop = super::glass::adjust_for_theme(photo, pal.dark);
    over(over(multiply(backdrop, pal.glass_sample), pal.veil), pal.glass)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Blurred photo colors to test against: the darkest and brightest areas of the
    /// shipped photos after blurring (forest shadow, misty sky), and a mid tone.
    const PHOTO_SAMPLES: [Color32; 3] = [
        Color32::from_rgb(0x1e, 0x2a, 0x24),
        Color32::from_rgb(0x8a, 0x96, 0x90),
        Color32::from_rgb(0xec, 0xef, 0xee),
    ];

    #[test]
    fn text_on_glass_meets_wcag_aa() {
        for pal in [light(), dark()] {
            for photo in PHOTO_SAMPLES {
                let glass = glass_over(&pal, photo);
                let surface = over(glass, pal.surface);
                for (name, bg) in [("glass", glass), ("surface", surface)] {
                    let ink = contrast(pal.ink, bg);
                    let muted = contrast(pal.muted, bg);
                    assert!(ink >= 7.0, "ink on {name} {photo:?} dark={}: {ink:.2}", pal.dark);
                    assert!(muted >= 4.5, "muted on {name} {photo:?} dark={}: {muted:.2}", pal.dark);
                }
            }
        }
    }

    #[test]
    fn accent_meets_wcag_aa() {
        assert!(contrast(ON_ACCENT, ACCENT) >= 4.5);
        let meta = over(ACCENT, light().on_accent_muted);
        assert!(contrast(meta, ACCENT) >= 4.5, "{:.2}", contrast(meta, ACCENT));
    }

    #[test]
    fn avatar_initials_are_readable() {
        for seed in 0..HUES.len() as u64 {
            for dark in [false, true] {
                let (bg, fg) = avatar_colors(seed, dark);
                assert!(contrast(bg, fg) >= 4.5, "seed {seed} dark={dark}: {:.2}", contrast(bg, fg));
            }
        }
    }
}
