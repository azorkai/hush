//! Image decoding with limits, run off the UI thread.

use std::sync::Arc;

use crate::model::DecodedImage;

/// Refuse to decode anything bigger than this (Signal's own attachment limit is ~100 MB).
pub const MAX_INPUT_BYTES: usize = 25 * 1024 * 1024;
/// Refuse images whose header claims more pixels than this.
const MAX_PIXELS: u64 = 40_000_000;
/// Decoded images are scaled down so their longer side is at most this.
pub const MAX_DISPLAY_SIDE: u32 = 1280;

/// Decodes JPEG, PNG, GIF (first frame) or WebP. The format is detected from the
/// bytes, never from the sender's content type.
pub fn decode(bytes: &[u8]) -> Result<DecodedImage, String> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err("image too large".into());
    }
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    match reader.format() {
        Some(image::ImageFormat::Png)
        | Some(image::ImageFormat::Jpeg)
        | Some(image::ImageFormat::Gif)
        | Some(image::ImageFormat::WebP) => {}
        _ => return Err("unsupported image format".into()),
    }
    let (w, h) = reader.into_dimensions().map_err(|e| e.to_string())?;
    if (w as u64) * (h as u64) > MAX_PIXELS {
        return Err("image dimensions too large".into());
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(512 * 1024 * 1024);
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    reader.limits(limits);
    let img = reader.decode().map_err(|e| e.to_string())?;
    let img = if img.width().max(img.height()) > MAX_DISPLAY_SIDE {
        img.thumbnail(MAX_DISPLAY_SIDE, MAX_DISPLAY_SIDE)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Ok(DecodedImage {
        width: rgba.width() as usize,
        height: rgba.height() as usize,
        rgba: Arc::new(rgba.into_raw()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([10, 20, 30, 255]));
        let mut out = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn decodes_png() {
        let d = decode(&png(4, 3)).unwrap();
        assert_eq!((d.width, d.height), (4, 3));
        assert_eq!(d.rgba.len(), 4 * 3 * 4);
    }

    #[test]
    fn scales_large_images_down() {
        let d = decode(&png(2560, 100)).unwrap();
        assert_eq!(d.width, MAX_DISPLAY_SIDE as usize);
    }

    #[test]
    fn rejects_garbage() {
        assert!(decode(b"definitely not an image").is_err());
    }
}
