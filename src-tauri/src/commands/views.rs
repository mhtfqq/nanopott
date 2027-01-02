//! What the UI gets to see of photos and archives.

use nanopott_core::{
    ArchiveEntryRole, ArchiveManifest, CodecId, CullingState, PhotoEntry, PhotoFormat, ScanResult,
};
use serde::Serialize;
use std::path::PathBuf;

/// The part of a photo that searches, marks and copies change.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PhotoUpdateDelta {
    id: u64,
    /// The one that decided about the best photo of the group
    sharpness: Option<f32>,
    judged_by_face: bool,
    eyes_shut: bool,
    highlight_clip_pct: Option<f32>,
    burst_group_id: Option<u32>,
    is_burst_best: bool,
    duplicate_group_id: Option<u32>,
    is_duplicate_secondary: bool,
    culling: CullingState,
    copied_to_output: bool,
}

impl From<&PhotoEntry> for PhotoUpdateDelta {
    fn from(p: &PhotoEntry) -> Self {
        Self {
            id: p.id,
            sharpness: p.compared_sharpness(),
            judged_by_face: p.judged_by_face,
            eyes_shut: p.eyes_shut,
            highlight_clip_pct: p.highlight_clip_pct,
            burst_group_id: p.burst_group_id,
            is_burst_best: p.is_burst_best,
            duplicate_group_id: p.duplicate_group_id,
            is_duplicate_secondary: p.is_duplicate_secondary,
            culling: p.culling,
            copied_to_output: p.copied_to_output,
        }
    }
}

/// What the UI shows of a photo. Paths and hashes stay here: for 50,000 photos they would be
/// half of the data.
#[derive(Debug, Clone, Serialize)]
pub struct PhotoView {
    #[serde(flatten)]
    state: PhotoUpdateDelta,
    file_name: String,
    rel_path: String,
    format: PhotoFormat,
    size_bytes: u64,
    modified_ms: i64,
    captured_ms: Option<i64>,
    camera_model: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    iso: Option<u32>,
    shutter_speed: Option<String>,
    aperture: Option<String>,
    focal_length: Option<String>,
}

impl From<PhotoEntry> for PhotoView {
    fn from(p: PhotoEntry) -> Self {
        Self {
            state: PhotoUpdateDelta::from(&p),
            file_name: p.file_name,
            rel_path: p.rel_path,
            format: p.format,
            size_bytes: p.size_bytes,
            modified_ms: p.modified_ms,
            captured_ms: p.captured_ms,
            camera_model: p.camera_model,
            width: p.width,
            height: p.height,
            iso: p.iso,
            shutter_speed: p.shutter_speed,
            aperture: p.aperture,
            focal_length: p.focal_length,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FolderView {
    source_dir: PathBuf,
    photos: Vec<PhotoView>,
    total_bytes: u64,
    skipped: Vec<String>,
}

impl From<ScanResult> for FolderView {
    fn from(scan: ScanResult) -> Self {
        Self {
            source_dir: scan.source_dir,
            photos: scan.photos.into_iter().map(PhotoView::from).collect(),
            total_bytes: scan.total_bytes,
            skipped: scan.skipped,
        }
    }
}

/// What the UI shows of an archive.
#[derive(Debug, Clone, Serialize)]
pub struct ArchiveView {
    total_stored_blob_bytes: u64,
    entries: Vec<ArchiveEntryView>,
}

#[derive(Debug, Clone, Serialize)]
struct ArchiveEntryView {
    rel_path: String,
    file_name: String,
    format: PhotoFormat,
    role: ArchiveEntryRole,
    codec: CodecId,
}

impl From<&ArchiveManifest> for ArchiveView {
    fn from(manifest: &ArchiveManifest) -> Self {
        let entries = manifest.entries.iter().map(|e| ArchiveEntryView {
            rel_path: e.rel_path.clone(),
            file_name: e.file_name.clone(),
            format: e.format,
            role: e.role,
            codec: e.codec,
        });
        Self {
            total_stored_blob_bytes: manifest.total_stored_blob_bytes,
            entries: entries.collect(),
        }
    }
}
