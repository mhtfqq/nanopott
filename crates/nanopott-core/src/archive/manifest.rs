//! The list of photos at the end of an archive.

use crate::codec::CodecId;
use crate::error::{NanopottError, Result};
use crate::model::PhotoFormat;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

pub(super) const ARCHIVE_MAGIC_START: &[u8; 8] = b"NPOT\x01\x00\x00\x00";

pub(super) const ARCHIVE_MAGIC_END: &[u8; 4] = b"TONP";

const FOOTER_LEN: u64 = 20; // u64 manifest_offset + u64 manifest_len + [u8; 4] magic

/// Newer versions may store things this one would misread.
pub(super) const FORMAT_VERSION: u32 = 1;

/// Enough for well over a million photos. A damaged or hostile file must not fill the memory.
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveEntryRole {
    /// Keeper JPEG stored via bit-exact lossless recompression (Lepton)
    KeeperLossless,
    /// Keeper HEIF (or fallback JPEG) stored bit-exact verbatim
    KeeperRaw,
    /// Rejected / burst non-keeper soft-archived as tiny lossy proxy (~95% smaller)
    RejectProxy,
    /// Exact duplicate referencing an already stored blob (0 additional bytes!)
    DuplicateRef,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveEntry {
    pub rel_path: String,
    pub file_name: String,
    pub format: PhotoFormat,
    pub role: ArchiveEntryRole,
    pub codec: CodecId,
    pub original_size: u64,
    pub original_blake3: String,
    pub captured_ms: Option<i64>,
    pub blob_offset: u64,
    pub blob_size: u64,
    pub blob_blake3: String,
    pub deduplicated: bool,
}

impl ArchiveEntry {
    /// The stored and the restored photo are in memory together.
    pub(super) fn memory_bytes(&self) -> u64 {
        self.blob_size.saturating_add(self.original_size)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveManifest {
    pub format_version: u32,
    pub created_utc: String,
    pub source_root: String,
    pub total_entries: usize,
    pub unique_blobs: usize,
    pub total_original_bytes: u64,
    pub total_stored_blob_bytes: u64,
    pub keeper_count: usize,
    pub reject_proxy_count: usize,
    pub duplicate_ref_count: usize,
    pub entries: Vec<ArchiveEntry>,
}

impl ArchiveManifest {
    pub fn entry(&self, index: usize) -> Result<&ArchiveEntry> {
        self.entries.get(index).ok_or_else(|| {
            NanopottError::Archive(format!("Archive entry index {index} out of bounds"))
        })
    }
}

/// Reads the Zstd-compressed index manifest from a `.npot` archive instantaneously (<5 ms).
pub fn read_archive_manifest(archive_path: &Path) -> Result<ArchiveManifest> {
    if !archive_path.exists() {
        return Err(NanopottError::PathNotFound(archive_path.to_path_buf()));
    }
    let mut file = File::open(archive_path)?;
    let file_len = file.metadata()?.len();
    if file_len < ARCHIVE_MAGIC_START.len() as u64 + FOOTER_LEN {
        return Err(NanopottError::Archive(
            "File too small to be a valid .npot archive".into(),
        ));
    }

    let mut start_magic = [0u8; 8];
    file.read_exact(&mut start_magic)?;
    if &start_magic != ARCHIVE_MAGIC_START {
        return Err(NanopottError::Archive("Invalid .npot header magic".into()));
    }

    file.seek(SeekFrom::End(-(FOOTER_LEN as i64)))?;
    let mut footer = [0u8; 20];
    file.read_exact(&mut footer)?;
    if &footer[16..20] != ARCHIVE_MAGIC_END {
        return Err(NanopottError::Archive(
            "Invalid .npot footer magic (archive truncated)".into(),
        ));
    }

    let manifest_offset = u64::from_le_bytes(footer[0..8].try_into().unwrap());
    let manifest_len = u64::from_le_bytes(footer[8..16].try_into().unwrap());

    if manifest_offset
        .checked_add(manifest_len)
        .is_none_or(|end| end > file_len - FOOTER_LEN)
    {
        return Err(NanopottError::Archive(
            "Corrupted .npot manifest offset/length".into(),
        ));
    }

    file.seek(SeekFrom::Start(manifest_offset))?;
    let mut compressed = vec![0u8; manifest_len as usize];
    file.read_exact(&mut compressed)?;

    let manifest = decode_manifest(&compressed, MAX_MANIFEST_BYTES)?;
    // Checked once here so that readers can trust offsets and allocate `blob_size` bytes
    if let Some(bad) = manifest.entries.iter().find(|e| {
        e.blob_offset
            .checked_add(e.blob_size)
            .is_none_or(|end| end > manifest_offset)
    }) {
        return Err(NanopottError::Archive(format!(
            "Corrupted .npot entry '{}': data lies outside the archive",
            bad.rel_path
        )));
    }
    Ok(manifest)
}

fn decode_manifest(compressed: &[u8], max_bytes: u64) -> Result<ArchiveManifest> {
    #[derive(Deserialize)]
    struct Version {
        format_version: u32,
    }

    let failed =
        |e: std::io::Error| NanopottError::Archive(format!("Zstd manifest decode failed: {e}"));
    let mut json = Vec::new();
    zstd::stream::read::Decoder::new(compressed)
        .map_err(failed)?
        .take(max_bytes + 1)
        .read_to_end(&mut json)
        .map_err(failed)?;
    if json.len() as u64 > max_bytes {
        return Err(NanopottError::Archive(
            "The list of photos is too large; the file is damaged".into(),
        ));
    }

    // Read on its own first: the rest of a newer list may not fit the types of this version
    let Version { format_version } = serde_json::from_slice(&json)?;
    if format_version > FORMAT_VERSION {
        return Err(NanopottError::Archive(format!(
            "This archive was made by a newer NanoPott (format {format_version}). Update the app \
             to open it."
        )));
    }
    Ok(serde_json::from_slice(&json)?)
}

/// Remembers the photo list of the archive that was opened last. Reading the list of a large
/// archive for every picture on the screen would take longer than the picture itself.
#[derive(Default)]
pub struct ArchiveCache(Mutex<Option<CachedManifest>>);

struct CachedManifest {
    path: PathBuf,
    /// Size and time of the file: another archive may take the same name.
    stamp: (u64, Option<SystemTime>),
    manifest: Arc<ArchiveManifest>,
}

impl ArchiveCache {
    pub fn manifest(&self, archive_path: &Path) -> Result<Arc<ArchiveManifest>> {
        let meta = fs::metadata(archive_path)
            .map_err(|_| NanopottError::PathNotFound(archive_path.to_path_buf()))?;
        let stamp = (meta.len(), meta.modified().ok());
        let mut cached = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = cached.as_ref()
            && known.path == archive_path
            && known.stamp == stamp
        {
            return Ok(known.manifest.clone());
        }
        let manifest = Arc::new(read_archive_manifest(archive_path)?);
        *cached = Some(CachedManifest {
            path: archive_path.to_path_buf(),
            stamp,
            manifest: manifest.clone(),
        });
        Ok(manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(format_version: u32) -> Vec<u8> {
        let json = serde_json::json!({
            "format_version": format_version, "created_utc": "", "source_root": "",
            "total_entries": 0, "unique_blobs": 0, "total_original_bytes": 0,
            "total_stored_blob_bytes": 0, "keeper_count": 0, "reject_proxy_count": 0,
            "duplicate_ref_count": 0, "entries": [],
        });
        zstd::bulk::compress(json.to_string().as_bytes(), 3).unwrap()
    }

    #[test]
    fn unsuitable_photo_lists_are_refused() {
        assert!(decode_manifest(&manifest(1), 10_000).is_ok());
        let error = |result: Result<ArchiveManifest>| result.unwrap_err().to_string();
        assert!(error(decode_manifest(&manifest(1), 50)).contains("too large"));
        assert!(error(decode_manifest(&manifest(2), 10_000)).contains("newer NanoPott"));
    }
}
