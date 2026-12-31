use crate::error::{NanopottError, Result};
use crate::exif_meta::extract_embedded_exif_thumbnail;
use crate::heif;
use crate::model::PhotoFormat;
use fast_image_resize::images::Image as FirImage;
use fast_image_resize::{IntoImageView, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::{DynamicImage, ImageBuffer, Rgb};
use std::fs;
use std::path::Path;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

/// Decodes a JPEG or HEIF photo into a upright `DynamicImage`.
pub fn decode_photo(path: &Path, format: PhotoFormat, orientation: u16) -> Result<DynamicImage> {
    decode_photo_bytes(&fs::read(path)?, format, orientation)
}

/// Same as [`decode_photo`] for a photo that is already in memory.
pub fn decode_photo_bytes(
    bytes: &[u8],
    format: PhotoFormat,
    orientation: u16,
) -> Result<DynamicImage> {
    match format {
        PhotoFormat::Jpeg => {
            decode_jpeg_bytes_fast(bytes).map(|img| apply_exif_orientation(img, orientation))
        }
        PhotoFormat::Heif => heif::decode(bytes),
    }
}

/// Decodes a thumbnail or viewer preview. Small sizes prefer the embedded EXIF thumbnail, and a
/// HEIF file without an installed codec falls back to its embedded JPEG: fine for looking at,
/// but never used for scoring or archiving.
pub fn decode_preview_image(
    path: &Path,
    format: PhotoFormat,
    orientation: u16,
    max_dimension: u32,
) -> Result<DynamicImage> {
    if max_dimension <= 360
        && let Some(thumb_bytes) = extract_embedded_exif_thumbnail(path)
        && let Ok(img) = decode_jpeg_bytes_fast(&thumb_bytes)
    {
        return resize_longest_edge(&apply_exif_orientation(img, orientation), max_dimension);
    }

    let bytes = fs::read(path)?;
    let full = match decode_photo_bytes(&bytes, format, orientation) {
        Ok(img) => img,
        Err(err) => heif::embedded_jpeg(&bytes)
            .filter(|_| format == PhotoFormat::Heif)
            .and_then(|jpeg| decode_jpeg_bytes_fast(jpeg).ok())
            .map(|img| apply_exif_orientation(img, orientation))
            .ok_or(err)?,
    };
    resize_longest_edge(&full, max_dimension)
}

/// Ultra-fast SIMD JPEG decoder using `zune-jpeg`, with safe fallback to the `image` crate
/// for unusual color spaces (e.g. CMYK/YCCK).
pub fn decode_jpeg_bytes_fast(bytes: &[u8]) -> Result<DynamicImage> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    if let Ok(pixels) = decoder.decode()
        && let Some(info) = decoder.info()
        && let Some(buf) = ImageBuffer::<Rgb<u8>, Vec<u8>>::from_raw(
            u32::from(info.width),
            u32::from(info.height),
            pixels,
        )
    {
        return Ok(DynamicImage::ImageRgb8(buf));
    }

    // Fallback for CMYK / exotic JPEG streams
    image::load_from_memory(bytes).map_err(|e| NanopottError::Image(e.to_string()))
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

    let rgb = img.to_rgb8();
    let src_dyn = DynamicImage::ImageRgb8(rgb);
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
        .resize(&src_dyn, &mut dst_image, Some(&options))
        .map_err(|e| NanopottError::Image(e.to_string()))?;

    let buf = ImageBuffer::<Rgb<u8>, Vec<u8>>::from_raw(dst_w, dst_h, dst_image.into_vec())
        .ok_or_else(|| NanopottError::Image("Failed to construct resized RGB buffer".into()))?;
    Ok(DynamicImage::ImageRgb8(buf))
}
