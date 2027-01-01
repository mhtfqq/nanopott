use crate::decoder::{
    apply_exif_orientation, decode_photo_resized, decode_preview_image, resize_longest_edge,
};
use crate::error::{NanopottError, Result};
use crate::model::{CullingState, PhotoEntry, PhotoFormat};
use crate::mpf;
use crate::progress::{CancelToken, ProgressCallback, ProgressUpdate};
use image::DynamicImage;
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const REPORT_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchProxyReport {
    pub output_dir: PathBuf,
    pub exported_count: usize,
    pub failed_count: usize,
    pub total_original_bytes: u64,
    pub total_proxy_bytes: u64,
    pub saved_bytes: u64,
    pub saved_pct: f64,
    pub elapsed_ms: u64,
}

/// Encodes a compact lossy JPEG proxy (typically 50–140 KB, 94–97% smaller than camera originals).
pub fn encode_proxy_jpeg(img: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let rgb = match img {
        DynamicImage::ImageRgb8(rgb) => Cow::Borrowed(rgb),
        other => Cow::Owned(other.to_rgb8()),
    };
    let too_large = |_| NanopottError::Image("picture is too large for a JPEG".into());
    let width = u16::try_from(rgb.width()).map_err(too_large)?;
    let height = u16::try_from(rgb.height()).map_err(too_large)?;
    let mut out = Vec::with_capacity(128 * 1024);
    let mut encoder = Encoder::new(&mut out, quality.clamp(25, 95));
    // Full color resolution, so that red and blue edges stay sharp
    encoder.set_sampling_factor(SamplingFactor::F_1_1);
    encoder
        .encode(rgb.as_raw(), width, height, ColorType::Rgb)
        .map_err(|e| NanopottError::Image(e.to_string()))?;
    Ok(out)
}

/// Generates a lossy proxy byte buffer directly from a source photo path.
pub fn generate_proxy_bytes(
    path: &Path,
    format: PhotoFormat,
    orientation: u16,
    max_dimension: u32,
    quality: u8,
) -> Result<Vec<u8>> {
    // Strict decoding on purpose: a proxy can be the only copy that is kept
    let img = decode_photo_resized(path, format, orientation, max_dimension)?;
    encode_proxy_jpeg(&img, quality)
}

/// Like [`generate_proxy_bytes`], but starts from the large preview that many cameras store in
/// the file. Only for copies next to an original that stays where it is.
fn small_copy_bytes(photo: &PhotoEntry, max_dimension: u32, quality: u8) -> Result<Vec<u8>> {
    if photo.format == PhotoFormat::Jpeg
        && let Some(preview) = mpf::large_preview(&photo.path, max_dimension)
    {
        let small = resize_longest_edge(&preview, max_dimension)?;
        return encode_proxy_jpeg(&apply_exif_orientation(small, photo.orientation), quality);
    }
    generate_proxy_bytes(
        &photo.path,
        photo.format,
        photo.orientation,
        max_dimension,
        quality,
    )
}

/// Exports compact lossy proxies for selected photos (all or rejects-only) in parallel
/// with cooperative cancellation and live progress reporting.
pub fn export_batch_proxies(
    photos: &[PhotoEntry],
    output_dir: &Path,
    max_dimension: u32,
    quality: u8,
    rejects_only: bool,
    cancel: &CancelToken,
    progress: ProgressCallback<'_>,
) -> Result<BatchProxyReport> {
    let started = Instant::now();
    fs::create_dir_all(output_dir)?;

    let targets: Vec<&PhotoEntry> = photos
        .iter()
        .filter(|p| !p.is_duplicate_secondary)
        .filter(|p| !rejects_only || p.culling == CullingState::Reject)
        .collect();

    let targets: Vec<(&PhotoEntry, PathBuf)> = targets
        .iter()
        .copied()
        .zip(proxy_file_names(&targets))
        .collect();

    let total = targets.len();
    let mut exported_count = 0usize;
    let mut failed_count = 0usize;
    let mut total_original_bytes = 0u64;
    let mut total_proxy_bytes = 0u64;

    progress(ProgressUpdate::new(
        "proxy",
        0,
        total,
        format!("Generating {total} compact proxies ({max_dimension}px Q{quality})..."),
    ));

    // The lock keeps the reported numbers in order while several threads finish photos
    let finished = Mutex::new((0usize, started));
    let photo_done = || {
        let mut guard = finished.lock().unwrap_or_else(|e| e.into_inner());
        let (count, last_report) = &mut *guard;
        *count += 1;
        // Hundreds of photos per second would only keep the window busy
        if *count < total && last_report.elapsed() < REPORT_INTERVAL {
            return;
        }
        *last_report = Instant::now();
        progress(ProgressUpdate::new(
            "proxy",
            *count,
            total,
            format!("Generated {count}/{total} proxies"),
        ));
    };

    let results: Vec<(u64, Result<u64>)> = targets
        .par_iter()
        .map(|(p, name)| {
            if cancel.is_cancelled() {
                return (p.size_bytes, Err(NanopottError::Cancelled));
            }
            let res = (|| -> Result<u64> {
                let bytes = small_copy_bytes(p, max_dimension, quality)?;
                let dest = output_dir.join(name);
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent)?;
                }
                let tmp = dest.with_extension("jpg.tmp");
                fs::write(&tmp, &bytes)?;
                fs::rename(&tmp, &dest)?;
                Ok(bytes.len() as u64)
            })();
            photo_done();
            (p.size_bytes, res)
        })
        .collect();

    for (orig, res) in results {
        match res {
            Ok(written) => {
                exported_count += 1;
                total_original_bytes += orig;
                total_proxy_bytes += written;
            }
            Err(NanopottError::Cancelled) => return Err(NanopottError::Cancelled),
            Err(_) => failed_count += 1,
        }
    }

    let saved_bytes = total_original_bytes.saturating_sub(total_proxy_bytes);
    let saved_pct = if total_original_bytes > 0 {
        (saved_bytes as f64 / total_original_bytes as f64) * 100.0
    } else {
        0.0
    };

    let mut done_ev = ProgressUpdate::new(
        "proxy",
        total,
        total,
        format!("Exported {exported_count} proxies ({saved_pct:.1}% smaller)"),
    );
    done_ev.bytes_processed = total_original_bytes;
    done_ev.bytes_output = total_proxy_bytes;
    done_ev.done = true;
    progress(done_ev);

    Ok(BatchProxyReport {
        output_dir: output_dir.to_path_buf(),
        exported_count,
        failed_count,
        total_original_bytes,
        total_proxy_bytes,
        saved_bytes,
        saved_pct,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// `IMG_1.jpg` becomes `IMG_1.proxy.jpg`. When several photos differ only by extension
/// (`IMG_1.HEIC` next to `IMG_1.JPG`) the full name is kept so that none replaces another.
fn proxy_file_names(photos: &[&PhotoEntry]) -> Vec<PathBuf> {
    let short = |p: &PhotoEntry| Path::new(&p.rel_path).with_extension("proxy.jpg");
    let key = |path: &Path| path.to_string_lossy().to_lowercase();
    let mut uses: HashMap<String, usize> = HashMap::with_capacity(photos.len());
    for p in photos {
        *uses.entry(key(&short(p))).or_default() += 1;
    }
    photos
        .iter()
        .map(|p| {
            let name = short(p);
            if uses[&key(&name)] == 1 {
                name
            } else {
                PathBuf::from(format!("{}.proxy.jpg", p.rel_path))
            }
        })
        .collect()
}

/// Sizes kept in the preview cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewSize {
    /// Filmstrip and grid tiles
    Thumbnail,
    /// Fit-to-window viewer
    Viewer,
}

impl PreviewSize {
    fn dimension_and_quality(self) -> (u32, u8) {
        match self {
            // Part of the cache key: change it when thumbnails should be made again
            Self::Thumbnail => (320, 74),
            Self::Viewer => (1600, 84),
        }
    }
}

/// Disk-backed thumbnail and viewer-preview cache so browsing 50,000+ photos feels instant.
#[derive(Debug, Clone)]
pub struct ProxyCache {
    root: PathBuf,
}

impl ProxyCache {
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    fn cache_key(path: &Path, size: u64, modified_ms: i64, max_dim: u32, quality: u8) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update(path.to_string_lossy().as_bytes());
        hasher.update(&size.to_le_bytes());
        hasher.update(&modified_ms.to_le_bytes());
        hasher.update(&max_dim.to_le_bytes());
        hasher.update(&[quality]);
        hasher.finalize().to_hex()[..24].to_string()
    }

    /// Pre-warms grid thumbnails on disk in bounded parallel chunks so scrolling 50,000 photos stays 60fps.
    pub fn warm_thumbnails(
        &self,
        photos: &[PhotoEntry],
        cancel: &CancelToken,
        progress: ProgressCallback<'_>,
    ) -> Result<usize> {
        let total = photos.len();
        let mut warmed = 0usize;
        for chunk in photos.chunks(64) {
            if cancel.is_cancelled() {
                return Err(NanopottError::Cancelled);
            }
            chunk.par_iter().for_each(|p| {
                if !cancel.is_cancelled() {
                    let _ = self.get_or_generate(p, PreviewSize::Thumbnail);
                }
            });
            warmed += chunk.len();
            progress(ProgressUpdate::new(
                "warm_cache",
                warmed.min(total),
                total,
                format!("Pre-warmed {}/{total} thumbnails", warmed.min(total)),
            ));
        }
        let mut done_ev = ProgressUpdate::new("warm_cache", total, total, "Thumbnail cache warm");
        done_ev.done = true;
        progress(done_ev);
        Ok(warmed)
    }

    /// Returns JPEG bytes for a grid thumbnail or viewer preview, reading from disk cache when warm.
    pub fn get_or_generate(&self, photo: &PhotoEntry, size: PreviewSize) -> Result<Vec<u8>> {
        static NEXT_TMP: AtomicU64 = AtomicU64::new(0);

        let (max_dim, quality) = size.dimension_and_quality();
        let key = Self::cache_key(
            &photo.path,
            photo.size_bytes,
            photo.modified_ms,
            max_dim,
            quality,
        );
        let shard = self.root.join(&key[..2]);
        let cached_path = shard.join(format!("{key}.jpg"));

        if let Ok(bytes) = fs::read(&cached_path)
            && !bytes.is_empty()
        {
            return Ok(bytes);
        }

        let img = decode_preview_image(
            &photo.path,
            photo.format,
            photo.orientation,
            photo.width.zip(photo.height),
            max_dim,
        )?;
        let bytes = encode_proxy_jpeg(&img, quality)?;

        // The same photo can be requested twice at once, so every writer gets its own file
        if fs::create_dir_all(&shard).is_ok() {
            let tmp = shard.join(format!(
                "{key}.{}.{}.tmp",
                std::process::id(),
                NEXT_TMP.fetch_add(1, Ordering::Relaxed)
            ));
            if fs::write(&tmp, &bytes)
                .and_then(|()| fs::rename(&tmp, &cached_path))
                .is_err()
            {
                let _ = fs::remove_file(&tmp);
            }
        }

        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpf::tests::{plain, with_preview};
    use crate::scanner::scan_folder;
    use tempfile::tempdir;

    #[test]
    fn small_copies_use_the_camera_preview_but_archives_use_the_photo() {
        let dir = tempdir().unwrap();
        let bytes = with_preview(
            &plain(1200, 800, [200, 0, 0]),
            &plain(600, 400, [0, 0, 200]),
        );
        fs::write(dir.path().join("a.jpg"), bytes).unwrap();
        let mut photo = scan_folder(dir.path(), true).unwrap().photos.remove(0);
        photo.orientation = 6;

        let pixel = |jpeg: &[u8]| {
            let img = image::load_from_memory(jpeg).unwrap().to_rgb8();
            assert_eq!(img.dimensions(), (200, 300), "upright and shrunk");
            img[(100, 150)]
        };
        assert!(pixel(&small_copy_bytes(&photo, 300, 80).unwrap())[2] > 150);
        let strict = generate_proxy_bytes(&photo.path, photo.format, 6, 300, 80).unwrap();
        assert!(pixel(&strict)[0] > 150);

        // Nothing stored is large enough: the photo itself is used
        let large = small_copy_bytes(&photo, 900, 80).unwrap();
        assert!(image::load_from_memory(&large).unwrap().to_rgb8()[(300, 450)][0] > 150);
    }
}
