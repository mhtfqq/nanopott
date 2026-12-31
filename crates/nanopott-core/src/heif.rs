//! HEIF/HEIC decoding through the codec of the operating system:
//! Windows Imaging Component on Windows, ImageIO (`sips`) on macOS.
//!
//! `decode` always returns an upright picture. The rotation of a HEIF photo belongs to its
//! container; the EXIF orientation only repeats it and must not be applied a second time.

use crate::error::{NanopottError, Result};
use image::DynamicImage;

#[cfg(windows)]
pub(crate) fn decode(bytes: &[u8]) -> Result<DynamicImage> {
    let (width, height, pixels) = wic::decode_rgb(bytes).map_err(|e| {
        NanopottError::Image(format!(
            "Windows could not decode this HEIC/HEIF photo ({}). Install 'HEIF Image Extensions' \
             and 'HEVC Video Extensions' from the Microsoft Store.",
            e.message()
        ))
    })?;
    image::RgbImage::from_raw(width, height, pixels)
        .map(DynamicImage::ImageRgb8)
        .ok_or_else(|| NanopottError::Image("Unexpected HEIF pixel buffer size".into()))
}

#[cfg(windows)]
mod wic {
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat24bppRGB, IWICImagingFactory,
        WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use windows::core::Result;

    struct ComGuard(bool);

    impl ComGuard {
        fn new() -> Self {
            // SAFETY: plain COM initialisation; balanced in `drop` only when it succeeded.
            // A thread that already uses another apartment can use WIC as it is.
            Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: matches the successful CoInitializeEx of this guard.
                unsafe { CoUninitialize() };
            }
        }
    }

    pub fn decode_rgb(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
        // Declared first so that it is dropped after every COM object below.
        let _com = ComGuard::new();
        // SAFETY: `bytes` outlives the stream, and the pixel buffer length is passed along
        // with the stride, so WIC cannot write past its end.
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = factory.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder = factory.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame = decoder.GetFrame(0)?;
            let converter = factory.CreateFormatConverter()?;
            converter.Initialize(
                &frame,
                &GUID_WICPixelFormat24bppRGB,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let (mut width, mut height) = (0u32, 0u32);
            converter.GetSize(&mut width, &mut height)?;
            let stride = width * 3;
            let mut pixels = vec![0u8; stride as usize * height as usize];
            converter.CopyPixels(std::ptr::null(), stride, &mut pixels)?;
            Ok((width, height, pixels))
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn decode(bytes: &[u8]) -> Result<DynamicImage> {
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let base = std::env::temp_dir().join(format!(
        "nanopott_heif_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let (src, dst) = (base.with_extension("heic"), base.with_extension("jpg"));
    std::fs::write(&src, bytes)?;
    let output = Command::new("/usr/bin/sips")
        .args(["-s", "format", "jpeg", "-s", "formatOptions", "92"])
        .arg(&src)
        .arg("--out")
        .arg(&dst)
        .output();
    let jpeg = std::fs::read(&dst);
    let _ = std::fs::remove_file(&src);
    let _ = std::fs::remove_file(&dst);
    let output = output?;
    if !output.status.success() {
        return Err(NanopottError::Image(format!(
            "macOS sips failed to decode HEIF: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    // Whether `sips` rotated the pixels or only kept the tag, the JPEG itself tells
    let jpeg = jpeg?;
    let orientation = crate::exif_meta::jpeg_orientation(&jpeg);
    crate::decoder::decode_jpeg_bytes_fast(&jpeg)
        .map(|img| crate::decoder::apply_exif_orientation(img, orientation))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn decode(_bytes: &[u8]) -> Result<DynamicImage> {
    Err(NanopottError::Image(
        "HEIF decoding needs Windows or macOS".into(),
    ))
}

/// Finds a JPEG preview stored near the start of a HEIF container.
pub(crate) fn embedded_jpeg(data: &[u8]) -> Option<&[u8]> {
    let head = &data[..data.len().min(512_000)];
    let start = head.windows(3).position(|w| w == [0xFF, 0xD8, 0xFF])?;
    let rest = &head[start..];
    let end = rest.windows(2).position(|w| w == [0xFF, 0xD9])?;
    (end + 2 >= 1024).then(|| &rest[..end + 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 640x480, red on the left and blue on the right, with a container rotation (`irot`) of
    /// 90 degrees counter-clockwise: displayed upright it is 480x640 with blue on top.
    const ROTATED: &[u8] = include_bytes!("../tests/data/rotated.heic");

    #[test]
    fn heic_is_decoded_upright() {
        let img = match decode(ROTATED) {
            Ok(img) => img.to_rgb8(),
            Err(err) => {
                eprintln!("skipped, no HEIC codec on this computer: {err}");
                return;
            }
        };
        assert_eq!(img.dimensions(), (480, 640));
        let (top, bottom) = (img.get_pixel(240, 100), img.get_pixel(240, 540));
        assert!(top[2] > 200 && top[0] < 60, "top is blue: {top:?}");
        assert!(
            bottom[0] > 200 && bottom[2] < 60,
            "bottom is red: {bottom:?}"
        );
    }
}
