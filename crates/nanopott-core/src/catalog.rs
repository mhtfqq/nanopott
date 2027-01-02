use crate::config::AppConfig;
use crate::error::{NanopottError, Result};
use crate::files::replace_file;
use crate::model::{CopyMethod, CullingState, PhotoEntry, ScanResult};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Scores of an older version are not used, and neither are the groups, whose best photo was chosen
/// with them. Version 1 scored tiny thumbnails, version 2 did not look for faces, version 3 did not
/// look at the eyes.
const CATALOG_VERSION: u32 = 4;

/// Per-photo persisted state keyed by `(rel_path, size_bytes, modified_ms)` so reopening
/// a 50,000-photo folder restores all culling decisions, BLAKE3 hashes, dHash, sharpness,
/// burst clusters, and copy status in milliseconds without recomputing!
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogRecord {
    pub rel_path: String,
    pub size_bytes: u64,
    pub modified_ms: i64,
    pub blake3_hash: Option<String>,
    pub dhash: Option<u64>,
    pub sharpness: Option<f32>,
    #[serde(default)]
    pub face_sharpness: Option<f32>,
    #[serde(default)]
    pub eye_openness: Option<f32>,
    #[serde(default)]
    pub eyes_shut: bool,
    #[serde(default)]
    pub judged_by_face: bool,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionCatalog {
    pub version: u32,
    pub source_dir: String,
    pub updated_utc: String,
    pub records: Vec<CatalogRecord>,
}

impl SessionCatalog {
    pub fn catalog_path_for(source_dir: &Path) -> PathBuf {
        let canonical = source_dir
            .to_string_lossy()
            .to_ascii_lowercase()
            .replace('\\', "/");
        let key = blake3::hash(canonical.as_bytes()).to_hex()[..24].to_string();
        AppConfig::default_cache_dir()
            .join("catalogs")
            .join(format!("{key}.catalog.zst"))
    }

    pub fn from_photos(source_dir: &Path, photos: &[PhotoEntry]) -> Self {
        let records = photos
            .iter()
            .map(|p| CatalogRecord {
                rel_path: p.rel_path.clone(),
                size_bytes: p.size_bytes,
                modified_ms: p.modified_ms,
                blake3_hash: p.blake3_hash.clone(),
                dhash: p.dhash,
                sharpness: p.sharpness,
                face_sharpness: p.face_sharpness,
                eye_openness: p.eye_openness,
                eyes_shut: p.eyes_shut,
                judged_by_face: p.judged_by_face,
                scored_from_preview: p.scored_from_preview,
                highlight_clip_pct: p.highlight_clip_pct,
                shadow_clip_pct: p.shadow_clip_pct,
                burst_group_id: p.burst_group_id,
                is_burst_best: p.is_burst_best,
                duplicate_group_id: p.duplicate_group_id,
                is_duplicate_secondary: p.is_duplicate_secondary,
                culling: p.culling,
                copied_to_output: p.copied_to_output,
                copied_dest_path: p.copied_dest_path.clone(),
                copied_method: p.copied_method,
            })
            .collect();

        Self {
            version: CATALOG_VERSION,
            source_dir: source_dir.to_string_lossy().into_owned(),
            updated_utc: Utc::now().to_rfc3339(),
            records,
        }
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        let json = serde_json::to_vec(self)?;
        let compressed = zstd::bulk::compress(&json, 3)
            .map_err(|e| NanopottError::Archive(format!("Catalog zstd compress failed: {e}")))?;
        replace_file(path, &compressed)
    }

    pub fn save_for_source(&self, source_dir: &Path) -> Result<PathBuf> {
        let path = Self::catalog_path_for(source_dir);
        self.save_to(&path)?;
        Ok(path)
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        let compressed = fs::read(path)?;
        let json = zstd::stream::decode_all(&compressed[..])
            .map_err(|e| NanopottError::Archive(format!("Catalog zstd decode failed: {e}")))?;
        let catalog: Self = serde_json::from_slice(&json)?;
        Ok(catalog)
    }

    /// `None` when nothing was saved for this folder. A damaged file is set aside instead of being
    /// replaced by the next save.
    pub fn load_for_source(source_dir: &Path) -> Result<Option<Self>> {
        let path = Self::catalog_path_for(source_dir);
        match Self::load_from(&path) {
            Ok(catalog) => Ok(Some(catalog)),
            Err(NanopottError::Io(e)) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(NanopottError::Io(e)) => Err(e.into()),
            Err(_damaged) => {
                let _ = fs::rename(&path, path.with_extension("damaged"));
                Ok(None)
            }
        }
    }

    /// What is saved about photos that `scan` did not find although they may still exist: those in
    /// subfolders when only the folder itself was read, and any photo when a part of the folder
    /// could not be read. Saved again together with the photos that were found.
    pub fn records_out_of_sight(self, scan: &ScanResult, recursive: bool) -> Vec<CatalogRecord> {
        let found: HashSet<&str> = scan.photos.iter().map(|p| p.rel_path.as_str()).collect();
        let may_exist = |r: &CatalogRecord| {
            !scan.skipped.is_empty() || (!recursive && r.rel_path.contains('/'))
        };
        // They are saved again as records of this version
        let current = self.version >= CATALOG_VERSION;
        self.records
            .into_iter()
            .filter(|r| may_exist(r) && !found.contains(r.rel_path.as_str()))
            .map(|r| CatalogRecord {
                dhash: r.dhash.filter(|_| current),
                sharpness: r.sharpness.filter(|_| current),
                face_sharpness: r.face_sharpness.filter(|_| current),
                eye_openness: r.eye_openness.filter(|_| current),
                highlight_clip_pct: r.highlight_clip_pct.filter(|_| current),
                shadow_clip_pct: r.shadow_clip_pct.filter(|_| current),
                // The next search numbers its groups from one again
                burst_group_id: None,
                is_burst_best: false,
                judged_by_face: false,
                eyes_shut: false,
                duplicate_group_id: None,
                is_duplicate_secondary: false,
                ..r
            })
            .collect()
    }

    /// Merges persisted catalog metadata onto freshly scanned photos when `(rel_path, size_bytes, modified_ms)` match.
    /// Returns the number of restored photo records.
    pub fn apply_to_photos(&self, photos: &mut [PhotoEntry]) -> usize {
        let mut map: HashMap<(&str, u64, i64), &CatalogRecord> =
            HashMap::with_capacity(self.records.len());
        for rec in &self.records {
            map.insert(
                (rec.rel_path.as_str(), rec.size_bytes, rec.modified_ms),
                rec,
            );
        }

        let mut restored = 0usize;
        for p in photos.iter_mut() {
            if let Some(rec) = map.get(&(p.rel_path.as_str(), p.size_bytes, p.modified_ms)) {
                p.blake3_hash = rec.blake3_hash.clone();
                if self.version >= CATALOG_VERSION {
                    p.dhash = rec.dhash;
                    p.sharpness = rec.sharpness;
                    p.face_sharpness = rec.face_sharpness;
                    p.eye_openness = rec.eye_openness;
                    p.scored_from_preview = rec.scored_from_preview;
                    p.highlight_clip_pct = rec.highlight_clip_pct;
                    p.shadow_clip_pct = rec.shadow_clip_pct;
                    p.burst_group_id = rec.burst_group_id;
                    p.is_burst_best = rec.is_burst_best;
                    p.judged_by_face = rec.judged_by_face;
                    p.eyes_shut = rec.eyes_shut;
                }
                p.duplicate_group_id = rec.duplicate_group_id;
                p.is_duplicate_secondary = rec.is_duplicate_secondary;
                p.culling = rec.culling;
                // Only preserve copied badge if destination file still exists on disk
                let still_copied = rec
                    .copied_dest_path
                    .as_ref()
                    .map(|d| d.exists())
                    .unwrap_or(false);
                p.copied_to_output = rec.copied_to_output && still_copied;
                p.copied_dest_path = if p.copied_to_output {
                    rec.copied_dest_path.clone()
                } else {
                    None
                };
                p.copied_method = if p.copied_to_output {
                    rec.copied_method
                } else {
                    None
                };
                restored += 1;
            }
        }
        drop_incomplete_groups(photos);
        restored
    }
}

/// Files may have been deleted since the catalog was written. A group whose leading photo is
/// gone, or that has one member left, is no longer a group: its survivors are ordinary photos.
fn drop_incomplete_groups(photos: &mut [PhotoEntry]) {
    let mut duplicates: HashMap<u32, (usize, bool)> = HashMap::new();
    let mut bursts: HashMap<u32, (usize, bool)> = HashMap::new();
    for p in photos.iter() {
        if let Some(id) = p.duplicate_group_id {
            let group = duplicates.entry(id).or_default();
            group.0 += 1;
            group.1 |= !p.is_duplicate_secondary;
        }
        if let Some(id) = p.burst_group_id {
            let group = bursts.entry(id).or_default();
            group.0 += 1;
            group.1 |= p.is_burst_best;
        }
    }
    let complete = |groups: &HashMap<u32, (usize, bool)>, id: u32| {
        groups
            .get(&id)
            .is_some_and(|&(count, led)| count > 1 && led)
    };
    for p in photos.iter_mut() {
        if p.duplicate_group_id
            .is_some_and(|id| !complete(&duplicates, id))
        {
            p.duplicate_group_id = None;
            p.is_duplicate_secondary = false;
        }
        if p.burst_group_id.is_some_and(|id| !complete(&bursts, id)) {
            p.burst_group_id = None;
            p.is_burst_best = false;
            p.judged_by_face = false;
            p.eyes_shut = false;
        }
    }
}
