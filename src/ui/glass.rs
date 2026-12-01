//! Frosted glass over a real photo.
//!
//! egui has no backdrop blur, so the blur is baked: when the background (or the theme)
//! changes, the photo is downscaled to [`BLUR_WIDTH`] pixels, blurred once on the CPU and
//! uploaded as a second texture. A glass panel samples that texture with the UVs of the
//! screen area it covers, so it shows exactly the part of the photo behind it, blurred,
//! and then gets a tint, a sheen, a 1 px edge and a soft shadow. Nothing is blurred per
//! frame; a frame costs a few textured quads.

use std::collections::HashMap;

use egui::epaint::{RectShape, StrokeKind};
use egui::{Color32, ColorImage, CornerRadius, Painter, Rect, Shadow, Shape, Stroke, TextureHandle, TextureOptions, Vec2};
use image::RgbaImage;

use super::theme::Palette;

/// Width the photo is reduced to before blurring.
pub const BLUR_WIDTH: u32 = 320;
/// Gaussian sigma at [`BLUR_WIDTH`]: about 36 px on a 1760 px photo.
const BLUR_SIGMA: f32 = 6.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Background {
    Mist,
    Coast,
    Lake,
    Gradient,
    Plain,
}

impl Background {
    pub const ALL: [Background; 5] =
        [Background::Mist, Background::Coast, Background::Lake, Background::Gradient, Background::Plain];

    pub fn label(self) -> &'static str {
        match self {
            Background::Mist => "Mist",
            Background::Coast => "Coast",
            Background::Lake => "Lake",
            Background::Gradient => "Soft gradient",
            Background::Plain => "Plain",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Background::Mist => "mist",
            Background::Coast => "coast",
            Background::Lake => "lake",
            Background::Gradient => "gradient",
            Background::Plain => "plain",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.key() == key)
    }

    fn photo(self) -> Option<&'static [u8]> {
        match self {
            Background::Mist => Some(include_bytes!("../../assets/backgrounds/mist.jpg")),
            Background::Coast => Some(include_bytes!("../../assets/backgrounds/coast.jpg")),
            Background::Lake => Some(include_bytes!("../../assets/backgrounds/lake.jpg")),
            Background::Gradient | Background::Plain => None,
        }
    }
}

/// Plain background color.
pub fn plain_color(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x12, 0x16, 0x15) } else { Color32::from_rgb(0xe9, 0xed, 0xeb) }
}

/// Pulls blurred photo colors toward the theme's ground, so text on glass keeps its
/// contrast over the darkest and brightest parts of any photo.
pub fn adjust_for_theme(c: Color32, dark: bool) -> Color32 {
    let (target, amount) = if dark { (Color32::from_rgb(0x0c, 0x10, 0x0f), 0.30) } else { (Color32::WHITE, 0.40) };
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * amount).round() as u8;
    Color32::from_rgb(mix(c.r(), target.r()), mix(c.g(), target.g()), mix(c.b(), target.b()))
}

/// The decoded, theme-independent parts of one background.
struct Source {
    sharp: TextureHandle,
    /// Small unblurred copy: thumbnails, and the input for the blur.
    small: RgbaImage,
    thumb: TextureHandle,
    size: Vec2,
    /// Generated for this theme (the gradient); `None` for photos, which suit both.
    theme: Option<bool>,
}

struct Active {
    choice: Background,
    dark: bool,
    blurred: Option<TextureHandle>,
}

#[derive(Default)]
pub struct Backdrop {
    sources: HashMap<Background, Source>,
    active: Option<Active>,
    sheen: Option<TextureHandle>,
}

impl Backdrop {
    /// Makes sure the textures for `choice` exist. Cheap when nothing changed.
    pub fn prepare(&mut self, ctx: &egui::Context, choice: Background, dark: bool) {
        if self.active.as_ref().is_some_and(|a| a.choice == choice && a.dark == dark) {
            return;
        }
        let blurred = self.source(ctx, choice, dark).map(|s| {
            let blurred = blur(&s.small, dark);
            ctx.load_texture(format!("backdrop-blur-{}", choice.key()), to_color_image(&blurred), TextureOptions::LINEAR)
        });
        self.active = Some(Active { choice, dark, blurred });
        if self.sheen.is_none() {
            self.sheen = Some(ctx.load_texture("glass-sheen", sheen_image(), TextureOptions::LINEAR));
        }
    }

    /// Decodes (once) the photo or gradient behind `choice`. `None` for plain.
    fn source(&mut self, ctx: &egui::Context, choice: Background, dark: bool) -> Option<&Source> {
        if choice == Background::Plain {
            return None;
        }
        // The gradient differs per theme; photos do not.
        if self.sources.get(&choice).is_some_and(|s| s.theme.is_some_and(|d| d != dark)) {
            self.sources.remove(&choice);
        }
        if let std::collections::hash_map::Entry::Vacant(slot) = self.sources.entry(choice) {
            let theme = choice.photo().is_none().then_some(dark);
            let full = match choice.photo() {
                Some(bytes) => match image::load_from_memory(bytes) {
                    Ok(img) => img.to_rgba8(),
                    Err(e) => {
                        tracing::warn!(error = %e, "could not decode background");
                        return None;
                    }
                },
                None => gradient_image(dark),
            };
            let size = Vec2::new(full.width() as f32, full.height() as f32);
            let h = (full.height() * BLUR_WIDTH / full.width()).max(1);
            let small = image::imageops::resize(&full, BLUR_WIDTH, h, image::imageops::FilterType::Triangle);
            let sharp = ctx.load_texture(format!("backdrop-{}", choice.key()), to_color_image(&full), TextureOptions::LINEAR);
            let thumb = ctx.load_texture(format!("backdrop-thumb-{}", choice.key()), to_color_image(&small), TextureOptions::LINEAR);
            slot.insert(Source { sharp, small, thumb, size, theme });
        }
        self.sources.get(&choice)
    }

    /// Thumbnail texture for the settings picker (decodes the photo if needed).
    pub fn thumbnail(&mut self, ctx: &egui::Context, choice: Background, dark: bool) -> Option<egui::TextureId> {
        self.source(ctx, choice, dark).map(|s| s.thumb.id())
    }

    fn current(&self) -> Option<(&Source, &TextureHandle)> {
        let active = self.active.as_ref()?;
        let blurred = active.blurred.as_ref()?;
        Some((self.sources.get(&active.choice)?, blurred))
    }

    /// UV rectangle of the photo, scaled to cover `screen`, for the part under `rect`.
    fn uv(size: Vec2, screen: Rect, rect: Rect) -> Rect {
        let scale = (screen.width() / size.x).max(screen.height() / size.y);
        let shown = size * scale;
        let origin = screen.center() - shown / 2.0;
        let to_uv = |p: egui::Pos2| egui::pos2((p.x - origin.x) / shown.x, (p.y - origin.y) / shown.y);
        Rect::from_min_max(to_uv(rect.min), to_uv(rect.max))
    }

    /// Paints the background over the whole window.
    pub fn paint(&self, painter: &Painter, screen: Rect, pal: &Palette) {
        match self.current() {
            Some((src, _)) => {
                painter.add(
                    RectShape::filled(screen, CornerRadius::ZERO, Color32::WHITE)
                        .with_texture(src.sharp.id(), Self::uv(src.size, screen, screen)),
                );
            }
            None => {
                painter.rect_filled(screen, CornerRadius::ZERO, plain_color(pal.dark));
            }
        }
        if pal.veil.a() > 0 {
            painter.rect_filled(screen, CornerRadius::ZERO, pal.veil);
        }
    }

    /// Paints a glass pane over `rect`: shadow, blurred photo, tint, sheen and edge.
    #[allow(clippy::too_many_arguments)]
    pub fn glass(&self, painter: &Painter, screen: Rect, rect: Rect, radius: u8, pal: &Palette, tint: Color32, shadow: Shadow) {
        painter.extend(self.glass_shapes(screen, rect, radius, pal, tint, shadow));
    }

    /// The shapes of [`Self::glass`], for painting under content laid out first.
    pub fn glass_shapes(&self, screen: Rect, rect: Rect, radius: u8, pal: &Palette, tint: Color32, shadow: Shadow) -> Vec<Shape> {
        let cr = CornerRadius::same(radius);
        let mut out = Vec::with_capacity(6);
        if shadow.color.a() > 0 {
            out.push(shadow.as_shape(rect, cr).into());
        }
        match self.current() {
            Some((src, blurred)) => {
                out.push(
                    RectShape::filled(rect, cr, pal.glass_sample)
                        .with_texture(blurred.id(), Self::uv(src.size, screen, rect))
                        .into(),
                );
                if pal.veil.a() > 0 {
                    out.push(Shape::rect_filled(rect, cr, pal.veil));
                }
            }
            None => {
                let base = adjust_for_theme(plain_color(pal.dark), pal.dark);
                out.push(Shape::rect_filled(rect, cr, super::theme::over(base, pal.veil)));
            }
        }
        out.push(Shape::rect_filled(rect, cr, tint));
        if let Some(sheen) = &self.sheen {
            // A light falloff over the top of the pane, the way real glass catches light.
            let sheen_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), (rect.height() * 0.4).min(220.0)));
            let top_only = CornerRadius { nw: radius, ne: radius, sw: 0, se: 0 };
            out.push(
                RectShape::filled(sheen_rect, top_only, Color32::from_white_alpha(pal.sheen))
                    .with_texture(sheen.id(), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)))
                    .into(),
            );
        }
        out.push(Shape::rect_stroke(rect, cr, Stroke::new(1.0, pal.glass_edge), StrokeKind::Inside));
        out
    }
}

fn to_color_image(img: &RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

/// Blurs the small copy and pulls it toward the theme's ground.
fn blur(small: &RgbaImage, dark: bool) -> RgbaImage {
    let mut out = image::imageops::blur(small, BLUR_SIGMA);
    for p in out.pixels_mut() {
        let c = adjust_for_theme(Color32::from_rgb(p[0], p[1], p[2]), dark);
        // A little extra saturation keeps the glass from looking grey.
        let l = c.r() as f32 * 0.2126 + c.g() as f32 * 0.7152 + c.b() as f32 * 0.0722;
        let sat = |v: u8| (l + (v as f32 - l) * 1.18).round().clamp(0.0, 255.0) as u8;
        *p = image::Rgba([sat(c.r()), sat(c.g()), sat(c.b()), 255]);
    }
    out
}

/// One column, white fading to transparent: the sheen at the top of glass.
fn sheen_image() -> ColorImage {
    let h = 64;
    let mut px = Vec::with_capacity(h);
    for y in 0..h {
        let t = y as f32 / (h - 1) as f32;
        let a = ((1.0 - t).powf(2.2) * 255.0).round() as u8;
        px.push(Color32::from_white_alpha(a));
    }
    ColorImage::new([1, h], px)
}

/// The soft pastel (light) or deep (dark) gradient background.
fn gradient_image(dark: bool) -> RgbaImage {
    let (w, h) = (240u32, 150u32);
    let stops: [[f32; 3]; 3] = if dark {
        [[0x16 as f32, 0x15 as f32, 0x22 as f32], [0x0f as f32, 0x22 as f32, 0x1e as f32], [0x24 as f32, 0x18 as f32, 0x16 as f32]]
    } else {
        // Lavender, mint, peach.
        [[0xe4 as f32, 0xdf as f32, 0xf8 as f32], [0xd6 as f32, 0xf1 as f32, 0xe6 as f32], [0xfb as f32, 0xe2 as f32, 0xd2 as f32]]
    };
    RgbaImage::from_fn(w, h, |x, y| {
        let t = (x as f32 / w as f32) * 0.6 + (y as f32 / h as f32) * 0.4;
        let (a, b, k) = if t < 0.5 { (stops[0], stops[1], t / 0.5) } else { (stops[1], stops[2], (t - 0.5) / 0.5) };
        let k = k * k * (3.0 - 2.0 * k);
        // Tiny ordered dither against banding when the texture is stretched.
        let d = (((x * 7 + y * 13) % 5) as f32 - 2.0) * 0.35;
        let c = |i: usize| (a[i] + (b[i] - a[i]) * k + d).round().clamp(0.0, 255.0) as u8;
        image::Rgba([c(0), c(1), c(2), 255])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_samples_the_part_of_the_photo_behind_it() {
        let size = Vec2::new(2000.0, 1000.0);
        let screen = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1000.0, 1000.0));
        // Cover: the photo is scaled to 2000x1000 and cropped left and right by 500.
        let uv = Backdrop::uv(size, screen, screen);
        assert!((uv.min.x - 0.25).abs() < 1e-4 && (uv.max.x - 0.75).abs() < 1e-4);
        assert!((uv.min.y).abs() < 1e-4 && (uv.max.y - 1.0).abs() < 1e-4);
        let left = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(500.0, 1000.0));
        let uv = Backdrop::uv(size, screen, left);
        assert!((uv.max.x - 0.5).abs() < 1e-4);
    }

    #[test]
    fn backgrounds_round_trip_through_their_keys() {
        for b in Background::ALL {
            assert_eq!(Background::from_key(b.key()), Some(b));
        }
    }

    #[test]
    fn shipped_photos_decode_and_stay_small() {
        for b in [Background::Mist, Background::Coast, Background::Lake] {
            let bytes = b.photo().unwrap();
            assert!(bytes.len() < 400 * 1024, "{b:?} is {} bytes", bytes.len());
            let img = image::load_from_memory(bytes).unwrap();
            assert!(img.width() >= 1600);
        }
    }
}
