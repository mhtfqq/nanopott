use crate::error::{NanopottError, Result};
use crate::exif_meta::extract_embedded_exif_thumbnail;
use crate::heif;
use crate::memory::reserve;
use crate::model::PhotoFormat;
use crate::proxy::encode_proxy_jpeg;
use fast_image_resize::images::Image as FirImage;
use fast_image_resize::{IntoImageView, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::{DynamicImage, ImageBuffer, Rgb};
use std::fs;
use std::path::Path;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

/// Decodes a JPEG or HEIF photo into an upright picture.
fn decode_photo_bytes(bytes: &[u8], format: PhotoFormat, orientation: u16) -> Result<DynamicImage> {
    match format {
        PhotoFormat::Jpeg => {
            decode_jpeg_bytes_fast(bytes).map(|img| apply_exif_orientation(img, orientation))
        }
        PhotoFormat::Heif => heif::decode(bytes),
    }
}

/// What to do with a photo whose picture data is damaged or ends too early.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Damage {
    /// Show what there is; the rest stays gray
    Tolerate,
    /// Fail: for judging photos and for small copies that replace the original
    Refuse,
}

/// Decodes a photo and shrinks it to `max_dimension`. Turning the picture upright comes last:
/// rotating all pixels of a 20 megapixel photo takes longer than everything else together.
pub fn decode_photo_resized(
    path: &Path,
    format: PhotoFormat,
    orientation: u16,
    max_dimension: u32,
    damage: Damage,
) -> Result<DynamicImage> {
    decode_bytes_resized(&fs::read(path)?, format, orientation, max_dimension, damage)
}

pub(crate) fn decode_bytes_resized(
    bytes: &[u8],
    format: PhotoFormat,
    orientation: u16,
    max_dimension: u32,
    damage: Damage,
) -> Result<DynamicImage> {
    let _memory = reserve(decoded_bytes(bytes, format));
    match format {
        PhotoFormat::Jpeg => {
            let img = match damage {
                Damage::Tolerate => decode_jpeg_bytes_fast(bytes)?,
                Damage::Refuse => decode_complete_jpeg(bytes)?,
            };
            resize_longest_edge(&img, max_dimension)
                .map(|img| apply_exif_orientation(img, orientation))
        }
        PhotoFormat::Heif => resize_longest_edge(&heif::decode(bytes)?, max_dimension),
    }
}

/// Memory for the pixels of a photo while it is decoded and converted.
fn decoded_bytes(bytes: &[u8], format: PhotoFormat) -> u64 {
    let guess = bytes.len() as u64 * 10;
    if format != PhotoFormat::Jpeg {
        return guess;
    }
    let mut decoder = JpegDecoder::new(ZCursor::new(bytes));
    match (decoder.decode_headers(), decoder.info()) {
        (Ok(()), Some(info)) => u64::from(info.width) * u64::from(info.height) * 4,
        _ => guess,
    }
}

/// The whole photo, upright, as a JPEG that every browser can show.
pub fn full_size_jpeg(bytes: &[u8], format: PhotoFormat, orientation: u16) -> Result<Vec<u8>> {
    // Turning the picture makes a second copy of it
    let _memory = reserve(decoded_bytes(bytes, format) * 2);
    encode_proxy_jpeg(&decode_photo_bytes(bytes, format, orientation)?, 92)
}

/// Decodes a thumbnail or viewer preview. Small sizes prefer the embedded EXIF thumbnail, and a
/// HEIF file without an installed codec falls back to its embedded JPEG: fine for looking at,
/// but never used for scoring or archiving.
pub fn decode_preview_image(
    path: &Path,
    format: PhotoFormat,
    orientation: u16,
    upright_size: Option<(u32, u32)>,
    max_dimension: u32,
) -> Result<DynamicImage> {
    if max_dimension <= 360
        && let Some(thumb_bytes) = extract_embedded_exif_thumbnail(path)
        && let Ok(img) = decode_jpeg_bytes_fast(&thumb_bytes)
    {
        let upright = apply_exif_orientation(img, orientation);
        return resize_longest_edge(&trim_letterbox(upright, upright_size), max_dimension);
    }

    let bytes = fs::read(path)?;
    let shown = Damage::Tolerate;
    decode_bytes_resized(&bytes, format, orientation, max_dimension, shown).or_else(|err| {
        heif::embedded_jpeg(&bytes)
            .filter(|_| format == PhotoFormat::Heif)
            .and_then(|jpeg| {
                let format = PhotoFormat::Jpeg;
                decode_bytes_resized(jpeg, format, orientation, max_dimension, shown).ok()
            })
            .ok_or(err)
    })
}

/// Cameras store 4:3 thumbnails and fill the rest of a 3:2 or 16:9 photo with black bars. Cuts
/// the thumbnail to the shape of the photo, but only when the part cut off really is black.
fn trim_letterbox(thumb: DynamicImage, photo_size: Option<(u32, u32)>) -> DynamicImage {
    const DARK: u8 = 24;
    let Some((pw, ph)) = photo_size.filter(|&(w, h)| w > 0 && h > 0) else {
        return thumb;
    };
    let (w, h) = (thumb.width(), thumb.height());
    let (pw, ph) = (f64::from(pw), f64::from(ph));
    let keep_w = ((f64::from(h) * pw / ph).round() as u32).clamp(1, w);
    let keep_h = ((f64::from(w) * ph / pw).round() as u32).clamp(1, h);
    let (x, y) = ((w - keep_w) / 2, (h - keep_h) / 2);
    if x < 2 && y < 2 {
        return thumb;
    }
    // One pixel next to the picture may already show a bit of it
    let (bar_x, bar_y) = (x.saturating_sub(1), y.saturating_sub(1));
    let luma = thumb.to_luma8();
    let (mut dark, mut total) = (0u32, 0u32);
    for (px, py, value) in luma.enumerate_pixels() {
        if px < bar_x || px >= w - bar_x || py < bar_y || py >= h - bar_y {
            total += 1;
            dark += u32::from(value[0] < DARK);
        }
    }
    if total == 0 || dark * 10 < total * 9 {
        return thumb;
    }
    thumb.crop_imm(x, y, keep_w, keep_h)
}

/// Ultra-fast SIMD JPEG decoder using `zune-jpeg`, with safe fallback to the `image` crate
/// for unusual color spaces (e.g. CMYK/YCCK).
pub fn decode_jpeg_bytes_fast(bytes: &[u8]) -> Result<DynamicImage> {
    // Fallback for CMYK / exotic JPEG streams
    decode_rgb_jpeg(bytes, DecoderOptions::default()).or_else(|_| {
        image::load_from_memory(bytes).map_err(|e| NanopottError::Image(e.to_string()))
    })
}

/// Like [`decode_jpeg_bytes_fast`], but fails when a part of the picture is missing.
fn decode_complete_jpeg(bytes: &[u8]) -> Result<DynamicImage> {
    decode_rgb_jpeg(bytes, DecoderOptions::default().set_strict_mode(true))
}

fn decode_rgb_jpeg(bytes: &[u8], options: DecoderOptions) -> Result<DynamicImage> {
    let options = options.jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let pixels = decoder
        .decode()
        .map_err(|e| NanopottError::Image(e.to_string()))?;
    decoder
        .info()
        .and_then(|info| {
            ImageBuffer::<Rgb<u8>, Vec<u8>>::from_raw(
                u32::from(info.width),
                u32::from(info.height),
                pixels,
            )
        })
        .map(DynamicImage::ImageRgb8)
        .ok_or_else(|| NanopottError::Image("unexpected picture size".into()))
}

/// Applies standard EXIF orientation transforms (1..8).
pub fn apply_exif_orientation(img: DynamicImage, orientation: u16) -> DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

/// High-speed SIMD resizing keeping aspect ratio so longest edge <= `max_dimension`.
pub fn resize_longest_edge(img: &DynamicImage, max_dimension: u32) -> Result<DynamicImage> {
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 || (w <= max_dimension && h <= max_dimension) {
        return Ok(img.clone());
    }

    let scale = (max_dimension as f64) / (w.max(h) as f64);
    let dst_w = ((w as f64) * scale).round().max(1.0) as u32;
    let dst_h = ((h as f64) * scale).round().max(1.0) as u32;

    // Decoded photos already are RGB; copying them again would only cost time and memory
    let converted;
    let src_dyn = if matches!(img, DynamicImage::ImageRgb8(_)) {
        img
    } else {
        converted = DynamicImage::ImageRgb8(img.to_rgb8());
        &converted
    };
    let mut dst_image = FirImage::new(
        dst_w,
        dst_h,
        src_dyn.pixel_type().unwrap_or(PixelType::U8x3),
    );

    let mut resizer = Resizer::new();
    let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(
        fast_image_resize::FilterType::Lanczos3,
    ));
    resizer
        .resize(src_dyn, &mut dst_image, Some(&options))
        .map_err(|e| NanopottError::Image(e.to_string()))?;

    let buf = ImageBuffer::<Rgb<u8>, Vec<u8>>::from_raw(dst_w, dst_h, dst_image.into_vec())
        .ok_or_else(|| NanopottError::Image("Failed to construct resized RGB buffer".into()))?;
    Ok(DynamicImage::ImageRgb8(buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thumb_with_bars(bar: Rgb<u8>) -> DynamicImage {
        DynamicImage::ImageRgb8(ImageBuffer::from_fn(160, 120, |_, y| {
            if (7..113).contains(&y) {
                Rgb([180, 160, 140])
            } else {
                bar
            }
        }))
    }

    #[test]
    fn black_bars_of_camera_thumbnails_are_cut_off() {
        let trimmed = trim_letterbox(thumb_with_bars(Rgb([2, 2, 2])), Some((6000, 4000)));
        assert_eq!((trimmed.width(), trimmed.height()), (160, 107));
        let upright = trim_letterbox(
            thumb_with_bars(Rgb([2, 2, 2])).rotate90(),
            Some((4000, 6000)),
        );
        assert_eq!((upright.width(), upright.height()), (107, 160));
    }

    #[test]
    fn thumbnails_without_bars_are_left_alone() {
        let bright = trim_letterbox(thumb_with_bars(Rgb([200, 200, 200])), Some((6000, 4000)));
        assert_eq!(bright.height(), 120);
        let same_shape = trim_letterbox(thumb_with_bars(Rgb([0, 0, 0])), Some((4000, 3000)));
        assert_eq!(same_shape.height(), 120);
    }
}
