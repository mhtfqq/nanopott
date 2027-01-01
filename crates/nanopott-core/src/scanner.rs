use crate::error::{NanopottError, Result};
use crate::exif_meta::read_exif_summary;
use crate::model::{CullingState, PhotoEntry, PhotoFormat, ScanResult};
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};
use walkdir::WalkDir;

const MAX_PHOTO_ID: u64 = (1 << 53) - 1;

fn stable_photo_id(photo: &PhotoEntry) -> u64 {
    let mut hasher = blake3::Hasher::new();
    hasher.update(photo.path.to_string_lossy().as_bytes());
    hasher.update(&photo.size_bytes.to_le_bytes());
    hasher.update(&photo.modified_ms.to_le_bytes());
    let mut head = [0u8; 8];
    head.copy_from_slice(&hasher.finalize().as_bytes()[..8]);
    // Zero is falsy in the UI, so never hand it out
    (u64::from_le_bytes(head) & MAX_PHOTO_ID).max(1)
}

pub(crate) fn modified_ms(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64)
}

/// Parallel high-speed folder scanner for tens of thousands of JPG/JPEG/HEIF photos.
pub fn scan_folder(source_dir: &Path, recursive: bool) -> Result<ScanResult> {
    if !source_dir.is_dir() {
        return Err(NanopottError::PathNotFound(source_dir.to_path_buf()));
    }

    let started = Instant::now();
    let max_depth = if recursive { usize::MAX } else { 1 };

    let candidates: Vec<(PathBuf, PhotoFormat)> = WalkDir::new(source_dir)
        .max_depth(max_depth)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|entry| {
            let path = entry.into_path();
            let ext = path.extension()?.to_str()?;
            let fmt = PhotoFormat::from_extension(ext)?;
            // Ignore hidden macOS AppleDouble resource fork files like ._IMG_0001.JPG
            if let Some(name) = path.file_name().and_then(|n| n.to_str())
                && name.starts_with("._")
            {
                return None;
            }
            Some((path, fmt))
        })
        .collect();

    let mut photos: Vec<PhotoEntry> = candidates
        .into_par_iter()
        .filter_map(|(path, format)| {
            let meta = std::fs::metadata(&path).ok()?;
            let size_bytes = meta.len();
            if size_bytes == 0 {
                return None;
            }
            let modified_ms = modified_ms(&meta);

            let file_name = path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();

            let rel_path = path
                .strip_prefix(source_dir)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");

            let exif = read_exif_summary(&path, format);

            Some(PhotoEntry {
                id: 0,
                path,
                file_name,
                rel_path,
                format,
                size_bytes,
                modified_ms,
                captured_ms: exif.captured_ms,
                camera_model: exif.camera_model,
                lens_model: exif.lens_model,
                width: exif.width,
                height: exif.height,
                orientation: exif.orientation,
                iso: exif.iso,
                shutter_speed: exif.shutter_speed,
                aperture: exif.aperture,
                focal_length: exif.focal_length,
                blake3_hash: None,
                dhash: None,
                sharpness: None,
                scored_from_preview: false,
                highlight_clip_pct: None,
                shadow_clip_pct: None,
                burst_group_id: None,
                is_burst_best: false,
                duplicate_group_id: None,
                is_duplicate_secondary: false,
                culling: CullingState::Unreviewed,
                copied_to_output: false,
                copied_dest_path: None,
                copied_method: None,
            })
        })
        .collect();

    // Sort chronologically (capture timestamp -> modified time -> relative path) for burst detection & smooth culling
    photos.par_sort_unstable_by(|a, b| {
        let ta = a.captured_ms.unwrap_or(a.modified_ms);
        let tb = b.captured_ms.unwrap_or(b.modified_ms);
        ta.cmp(&tb).then_with(|| a.rel_path.cmp(&b.rel_path))
    });

    let mut total_bytes = 0u64;
    let mut jpeg_count = 0usize;
    let mut heif_count = 0usize;

    let mut used_ids = HashSet::with_capacity(photos.len());
    for photo in &mut photos {
        photo.id = stable_photo_id(photo);
        while !used_ids.insert(photo.id) {
            photo.id = (photo.id + 1) & MAX_PHOTO_ID;
        }
        total_bytes += photo.size_bytes;
        match photo.format {
            PhotoFormat::Jpeg => jpeg_count += 1,
            PhotoFormat::Heif => heif_count += 1,
        }
    }

    Ok(ScanResult {
        source_dir: source_dir.to_path_buf(),
        photos,
        total_bytes,
        jpeg_count,
        heif_count,
        restored_from_catalog: 0,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}
