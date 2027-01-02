use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PhotoFormat {
    Jpeg,
    Heif,
}

impl PhotoFormat {
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" | "jpe" => Some(Self::Jpeg),
            "heic" | "heif" | "hif" => Some(Self::Heif),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CullingState {
    #[default]
    Unreviewed,
    Keeper,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyMethod {
    Reflink,
    Hardlink,
    FullCopy,
    AlreadyIdentical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoEntry {
    /// Derived from path, size and modification time, so it stays the same between scans and
    /// never repeats across folders. Fits in 53 bits: JavaScript numbers hold it exactly.
    pub id: u64,
    pub path: PathBuf,
    pub file_name: String,
    pub rel_path: String,
    pub format: PhotoFormat,
    pub size_bytes: u64,
    pub modified_ms: i64,
    pub captured_ms: Option<i64>,
    pub camera_model: Option<String>,
    pub lens_model: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub orientation: u16,
    pub iso: Option<u32>,
    pub shutter_speed: Option<String>,
    pub aperture: Option<String>,
    pub focal_length: Option<String>,
    pub blake3_hash: Option<String>,
    pub dhash: Option<u64>,
    /// Of the middle of the photo
    pub sharpness: Option<f32>,
    /// Of the largest face. `None` when the photo has a `sharpness`: no face was found
    #[serde(default)]
    pub face_sharpness: Option<f32>,
    /// How open the eyes of that face are, see `eyes::openness`. `None` when nobody can say
    #[serde(default)]
    pub eye_openness: Option<f32>,
    /// The eyes are shut while those of another photo of the group are open. Such a photo is not
    /// the best of its group
    #[serde(default)]
    pub eyes_shut: bool,
    /// The photos of its group were compared by their faces, because every one of them has one
    #[serde(default)]
    pub judged_by_face: bool,
    /// Scores of the camera preview are lower than those of the photo itself, so the two kinds
    /// must never be compared with each other.
    #[serde(default)]
    pub scored_from_preview: bool,
    pub highlight_clip_pct: Option<f32>,
    pub shadow_clip_pct: Option<f32>,
    pub burst_group_id: Option<u32>,
    pub is_burst_best: bool,
    pub duplicate_group_id: Option<u32>,
    pub is_duplicate_secondary: bool,
    pub culling: CullingState,
    pub copied_to_output: bool,
    pub copied_dest_path: Option<PathBuf>,
    pub copied_method: Option<CopyMethod>,
}

impl PhotoEntry {
    /// The sharpness that decided about the best photo of the group.
    pub fn compared_sharpness(&self) -> Option<f32> {
        if self.judged_by_face {
            self.face_sharpness
        } else {
            self.sharpness
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub group_id: u32,
    pub blake3_hash: String,
    pub file_size: u64,
    pub photo_ids: Vec<u64>,
    pub primary_photo_id: u64,
    pub wasted_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DedupReport {
    pub total_scanned: usize,
    pub groups: Vec<DuplicateGroup>,
    pub duplicate_file_count: usize,
    pub total_wasted_bytes: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BurstGroup {
    pub group_id: u32,
    pub photo_ids: Vec<u64>,
    pub best_photo_id: u64,
    pub start_ms: i64,
    pub end_ms: i64,
    pub total_bytes: u64,
    pub reclaimable_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BurstReport {
    pub groups: Vec<BurstGroup>,
    pub total_burst_photos: usize,
    pub total_reclaimable_bytes: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub source_dir: PathBuf,
    pub photos: Vec<PhotoEntry>,
    pub total_bytes: u64,
    pub jpeg_count: usize,
    pub heif_count: usize,
    pub restored_from_catalog: usize,
    /// Photos and folders that could not be read, each with the reason.
    #[serde(default)]
    pub skipped: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveSavingsEstimate {
    pub total_photos: usize,
    pub total_input_bytes: u64,
    pub keeper_count: usize,
    pub reject_count: usize,
    pub unreviewed_count: usize,
    /// How the photos end up in the archive; these four add up to `total_photos`.
    pub full_count: usize,
    pub small_count: usize,
    pub left_out_count: usize,
    pub duplicate_count: usize,
    pub estimated_output_bytes: u64,
    pub estimated_savings_bytes: u64,
    pub estimated_savings_pct: f64,
}
