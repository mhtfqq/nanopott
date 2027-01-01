//! Writing an archive.

use super::manifest::{
    ARCHIVE_MAGIC_END, ARCHIVE_MAGIC_START, ArchiveEntry, ArchiveEntryRole, ArchiveManifest,
    FORMAT_VERSION,
};
use crate::codec::lepton::LeptonCodec;
use crate::codec::{CodecId, compress_keeper_jpeg};
use crate::config::AppConfig;
use crate::error::{NanopottError, Result};
use crate::files::{Unfinished, create_parent};
use crate::memory::{batch_len, reserve_for_jpeg};
use crate::model::{ArchiveSavingsEstimate, CullingState, PhotoEntry, PhotoFormat};
use crate::progress::{CancelToken, ProgressCallback, ProgressUpdate, noop_progress};
use crate::proxy::archive_proxy_bytes;
use chrono::Utc;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufWriter, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackOptions {
    pub archive_rejects_as_proxy: bool,
    pub include_unreviewed_as_keeper: bool,
    /// Stores rejected photos in full quality too, for a complete backup.
    #[serde(default)]
    pub include_rejects_as_keeper: bool,
    pub proxy_max_dimension: u32,
    pub proxy_quality: u8,
    pub verify_lossless_roundtrip: bool,
}

impl From<&AppConfig> for PackOptions {
    fn from(cfg: &AppConfig) -> Self {
        Self {
            archive_rejects_as_proxy: cfg.archive_rejects_as_proxy,
            include_unreviewed_as_keeper: true,
            include_rejects_as_keeper: false,
            proxy_max_dimension: cfg.proxy_max_dimension,
            proxy_quality: cfg.proxy_quality,
            verify_lossless_roundtrip: cfg.verify_lossless_roundtrip,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackReport {
    pub archive_path: PathBuf,
    pub total_input_files: usize,
    pub archived_entries: usize,
    pub skipped_rejects: usize,
    pub keeper_lossless_count: usize,
    pub keeper_raw_count: usize,
    pub reject_proxy_count: usize,
    pub deduplicated_count: usize,
    pub total_original_bytes: u64,
    pub final_archive_bytes: u64,
    pub saved_bytes: u64,
    pub saved_pct: f64,
    pub elapsed_ms: u64,
}

/// Decides for each photo whether it is stored in full quality.
///
/// Exact duplicates share one blob, so they share one decision: a keeper anywhere in the
/// group keeps the whole group lossless, otherwise the primary photo decides.
fn full_quality_flags(photos: &[PhotoEntry], opts: &PackOptions) -> Vec<bool> {
    let mut culling_by_group: HashMap<u32, CullingState> = HashMap::new();
    for p in photos {
        let Some(gid) = p.duplicate_group_id else {
            continue;
        };
        if p.culling == CullingState::Keeper {
            culling_by_group.insert(gid, CullingState::Keeper);
        } else if !p.is_duplicate_secondary {
            culling_by_group.entry(gid).or_insert(p.culling);
        }
    }
    photos
        .iter()
        .map(|p| {
            let state = p
                .duplicate_group_id
                .and_then(|gid| culling_by_group.get(&gid).copied())
                .unwrap_or(p.culling);
            match state {
                CullingState::Keeper => true,
                CullingState::Unreviewed => opts.include_unreviewed_as_keeper,
                CullingState::Reject => opts.include_rejects_as_keeper,
            }
        })
        .collect()
}

/// Estimates real-time `.npot` archive savings based on current culling, burst, and dedup states.
pub fn estimate_archive_savings(
    photos: &[PhotoEntry],
    opts: &PackOptions,
) -> ArchiveSavingsEstimate {
    let mut total_input_bytes = 0u64;
    let mut keeper_count = 0usize;
    let mut reject_count = 0usize;
    let mut unreviewed_count = 0usize;
    let mut full_count = 0usize;
    let mut small_count = 0usize;
    let mut left_out_count = 0usize;
    let mut duplicate_count = 0usize;
    let mut estimated_output_bytes = 0u64;

    for (p, full) in photos.iter().zip(full_quality_flags(photos, opts)) {
        total_input_bytes += p.size_bytes;
        match p.culling {
            CullingState::Keeper => keeper_count += 1,
            CullingState::Reject => reject_count += 1,
            CullingState::Unreviewed => unreviewed_count += 1,
        }

        if !full && !opts.archive_rejects_as_proxy {
            left_out_count += 1;
        } else if p.is_duplicate_secondary {
            duplicate_count += 1;
            estimated_output_bytes += 256;
        } else if full {
            full_count += 1;
            estimated_output_bytes += match p.format {
                PhotoFormat::Jpeg => (p.size_bytes as f64 * 0.78) as u64,
                PhotoFormat::Heif => p.size_bytes,
            };
        } else {
            small_count += 1;
            estimated_output_bytes += 92_000u64
                .min((p.size_bytes as f64 * 0.15) as u64)
                .max(8_192);
        }
    }

    let estimated_savings_bytes = total_input_bytes.saturating_sub(estimated_output_bytes);
    let estimated_savings_pct = if total_input_bytes > 0 {
        (estimated_savings_bytes as f64 / total_input_bytes as f64) * 100.0
    } else {
        0.0
    };

    ArchiveSavingsEstimate {
        total_photos: photos.len(),
        total_input_bytes,
        keeper_count,
        reject_count,
        unreviewed_count,
        full_count,
        small_count,
        left_out_count,
        duplicate_count,
        estimated_output_bytes,
        estimated_savings_bytes,
        estimated_savings_pct,
    }
}

/// A photo that was read for the archive.
struct Original<'a> {
    photo: &'a PhotoEntry,
    full: bool,
    bytes: Vec<u8>,
    blake3: String,
}

/// Photos that are equal in this are stored in the same way.
type OriginalKey = (String, PhotoFormat, bool);

struct EncodedPhoto {
    role: ArchiveEntryRole,
    codec: CodecId,
    blob: Vec<u8>,
    blob_blake3: String,
}

#[derive(Clone)]
struct StoredBlob {
    codec: CodecId,
    offset: u64,
    size: u64,
    blake3: String,
}

impl<'a> Original<'a> {
    fn read(photo: &'a PhotoEntry, full: bool) -> Result<Self> {
        let bytes = fs::read(&photo.path).map_err(|e| {
            NanopottError::Archive(format!("cannot read '{}': {e}", photo.rel_path))
        })?;
        Ok(Self {
            photo,
            full,
            blake3: blake3::hash(&bytes).to_hex().to_string(),
            bytes,
        })
    }

    fn key(&self) -> OriginalKey {
        (self.blake3.clone(), self.photo.format, self.full)
    }

    fn encode(&self, opts: &PackOptions) -> EncodedPhoto {
        let (role, codec, blob) = if self.full {
            self.encode_full(opts)
        } else {
            self.encode_small(opts)
        };
        EncodedPhoto {
            role,
            codec,
            blob_blake3: blake3::hash(&blob).to_hex().to_string(),
            blob,
        }
    }

    fn encode_full(&self, opts: &PackOptions) -> (ArchiveEntryRole, CodecId, Vec<u8>) {
        if self.photo.format == PhotoFormat::Jpeg {
            let _memory = reserve_for_jpeg(self.bytes.len() as u64);
            let codec = LeptonCodec::new();
            let blob = compress_keeper_jpeg(&self.bytes, &codec, opts.verify_lossless_roundtrip);
            if blob.codec != CodecId::RawPassThrough {
                return (ArchiveEntryRole::KeeperLossless, blob.codec, blob.data);
            }
        }
        self.as_it_is()
    }

    fn encode_small(&self, opts: &PackOptions) -> (ArchiveEntryRole, CodecId, Vec<u8>) {
        let small = archive_proxy_bytes(
            &self.bytes,
            self.photo.format,
            self.photo.orientation,
            opts.proxy_max_dimension,
            opts.proxy_quality,
        );
        match small {
            Ok(small) if small.len() < self.bytes.len() => {
                (ArchiveEntryRole::RejectProxy, CodecId::ProxyJpegV1, small)
            }
            // Without a smaller proxy the original bytes are kept
            _ => self.as_it_is(),
        }
    }

    fn as_it_is(&self) -> (ArchiveEntryRole, CodecId, Vec<u8>) {
        let bytes = self.bytes.clone();
        (ArchiveEntryRole::KeeperRaw, CodecId::RawPassThrough, bytes)
    }
}

pub fn pack_archive(
    source_root: &Path,
    photos: &[PhotoEntry],
    archive_path: &Path,
    opts: &PackOptions,
) -> Result<PackReport> {
    let cancel = CancelToken::new();
    pack_archive_with_progress(
        source_root,
        photos,
        archive_path,
        opts,
        &cancel,
        &noop_progress,
    )
}

/// Bounded-memory chunked streaming `.npot` packer designed for 50,000+ photos:
/// Processes as many photos at once as the free memory allows, streams deduplicated blobs
/// directly to disk, frees chunk memory immediately, and emits live progress + cancellation.
///
/// A file that is already at `archive_path` is never replaced: it may be one of the photos or the
/// only backup.
pub fn pack_archive_with_progress(
    source_root: &Path,
    photos: &[PhotoEntry],
    archive_path: &Path,
    opts: &PackOptions,
    cancel: &CancelToken,
    progress: ProgressCallback<'_>,
) -> Result<PackReport> {
    if archive_path.exists() {
        return Err(NanopottError::AlreadyExists(archive_path.to_path_buf()));
    }
    create_parent(archive_path)?;
    let unfinished = Unfinished::beside(archive_path);
    let started = Instant::now();
    let total_input_files = photos.len();
    let total_original_bytes: u64 = photos.iter().map(|p| p.size_bytes).sum();

    let full_flags = full_quality_flags(photos, opts);
    let mut active_photos: Vec<(&PhotoEntry, bool)> = Vec::with_capacity(photos.len());
    let mut skipped_rejects = 0usize;
    for (p, full) in photos.iter().zip(full_flags) {
        if !full && !opts.archive_rejects_as_proxy {
            skipped_rejects += 1;
            continue;
        }
        active_photos.push((p, full));
    }

    let file = File::create_new(unfinished.path())?;
    let mut writer = BufWriter::with_capacity(2 * 1024 * 1024, file);
    writer.write_all(ARCHIVE_MAGIC_START)?;

    let mut current_offset: u64 = ARCHIVE_MAGIC_START.len() as u64;
    let mut blob_index: HashMap<(String, CodecId), StoredBlob> = HashMap::new();
    let mut stored: HashMap<OriginalKey, StoredBlob> = HashMap::new();
    let mut entries: Vec<ArchiveEntry> = Vec::with_capacity(active_photos.len());

    let mut keeper_lossless_count = 0usize;
    let mut keeper_raw_count = 0usize;
    let mut reject_proxy_count = 0usize;
    let mut deduplicated_count = 0usize;
    let mut total_stored_blob_bytes = 0u64;
    let mut processed_input_bytes = 0u64;

    let total_active = active_photos.len();
    progress(ProgressUpdate::new(
        "pack",
        0,
        total_active,
        format!("Packing {total_active} photos into .npot archive (streaming)..."),
    ));

    let mut waiting = active_photos.as_slice();
    while !waiting.is_empty() {
        if cancel.is_cancelled() {
            return Err(NanopottError::Cancelled);
        }
        // The file and its compressed form are in memory together
        let (batch, rest) = waiting.split_at(batch_len(waiting, |(p, _)| p.size_bytes * 2));
        waiting = rest;

        let originals = batch
            .par_iter()
            .map(|&(photo, full)| {
                if cancel.is_cancelled() {
                    return Err(NanopottError::Cancelled);
                }
                Original::read(photo, full)
            })
            .collect::<Result<Vec<Original>>>()?;

        // Copies of a photo are compressed only once
        let mut first_of_its_kind = HashSet::new();
        let new: Vec<&Original> = originals
            .iter()
            .filter(|o| !stored.contains_key(&o.key()) && first_of_its_kind.insert(o.key()))
            .collect();
        let encoded = new
            .par_iter()
            .map(|original| {
                if cancel.is_cancelled() {
                    return Err(NanopottError::Cancelled);
                }
                Ok((original.key(), original.encode(opts)))
            })
            .collect::<Result<Vec<(OriginalKey, EncodedPhoto)>>>()?;
        let mut encoded: HashMap<OriginalKey, EncodedPhoto> = encoded.into_iter().collect();

        for original in &originals {
            processed_input_bytes += original.bytes.len() as u64;
            let key = original.key();
            let mut role = ArchiveEntryRole::DuplicateRef;
            if let Some(photo) = encoded.remove(&key) {
                let blob_key = (photo.blob_blake3.clone(), photo.codec);
                // Different photos can have the same small copy
                let blob = blob_index.entry(blob_key).or_insert_with(|| {
                    role = photo.role;
                    let blob = StoredBlob {
                        codec: photo.codec,
                        offset: current_offset,
                        size: photo.blob.len() as u64,
                        blake3: photo.blob_blake3,
                    };
                    current_offset += blob.size;
                    blob
                });
                if role != ArchiveEntryRole::DuplicateRef {
                    writer.write_all(&photo.blob)?;
                    total_stored_blob_bytes += blob.size;
                }
                stored.insert(key.clone(), blob.clone());
            }
            match role {
                ArchiveEntryRole::KeeperLossless => keeper_lossless_count += 1,
                ArchiveEntryRole::KeeperRaw => keeper_raw_count += 1,
                ArchiveEntryRole::RejectProxy => reject_proxy_count += 1,
                ArchiveEntryRole::DuplicateRef => deduplicated_count += 1,
            }
            let blob = &stored[&key];
            entries.push(ArchiveEntry {
                rel_path: original.photo.rel_path.clone(),
                file_name: original.photo.file_name.clone(),
                format: original.photo.format,
                role,
                codec: blob.codec,
                original_size: original.bytes.len() as u64,
                original_blake3: original.blake3.clone(),
                captured_ms: original.photo.captured_ms,
                blob_offset: blob.offset,
                blob_size: blob.size,
                blob_blake3: blob.blake3.clone(),
                deduplicated: role == ArchiveEntryRole::DuplicateRef,
            });
        }

        let mut ev = ProgressUpdate::new(
            "pack",
            entries.len(),
            total_active,
            format!("Packed {}/{total_active} photos", entries.len()),
        );
        ev.bytes_processed = processed_input_bytes;
        ev.bytes_output = total_stored_blob_bytes;
        progress(ev);
    }

    let manifest = ArchiveManifest {
        format_version: FORMAT_VERSION,
        created_utc: Utc::now().to_rfc3339(),
        source_root: source_root.to_string_lossy().into_owned(),
        total_entries: entries.len(),
        unique_blobs: blob_index.len(),
        total_original_bytes,
        total_stored_blob_bytes,
        keeper_count: keeper_lossless_count + keeper_raw_count,
        reject_proxy_count,
        duplicate_ref_count: deduplicated_count,
        entries,
    };

    let manifest_json = serde_json::to_vec(&manifest)?;
    let manifest_zstd = zstd::bulk::compress(&manifest_json, 6)
        .map_err(|e| NanopottError::Archive(format!("Zstd manifest compression failed: {e}")))?;

    let manifest_offset = current_offset;
    let manifest_zstd_len = manifest_zstd.len() as u64;

    writer.write_all(&manifest_zstd)?;
    writer.write_all(&manifest_offset.to_le_bytes())?;
    writer.write_all(&manifest_zstd_len.to_le_bytes())?;
    writer.write_all(ARCHIVE_MAGIC_END)?;
    writer.flush()?;
    writer.get_ref().sync_all()?;
    drop(writer);

    unfinished
        .take_free_name(archive_path)
        .map_err(|e| match e.kind() {
            ErrorKind::AlreadyExists => NanopottError::AlreadyExists(archive_path.to_path_buf()),
            _ => e.into(),
        })?;
    let final_archive_bytes = fs::metadata(archive_path)?.len();
    let saved_bytes = total_original_bytes.saturating_sub(final_archive_bytes);
    let saved_pct = if total_original_bytes > 0 {
        (saved_bytes as f64 / total_original_bytes as f64) * 100.0
    } else {
        0.0
    };

    let mut done_ev = ProgressUpdate::new(
        "pack",
        total_active,
        total_active,
        format!("Archive packed — saved {saved_pct:.1}%"),
    );
    done_ev.bytes_processed = total_original_bytes;
    done_ev.bytes_output = final_archive_bytes;
    done_ev.done = true;
    progress(done_ev);

    Ok(PackReport {
        archive_path: archive_path.to_path_buf(),
        total_input_files,
        archived_entries: manifest.total_entries,
        skipped_rejects,
        keeper_lossless_count,
        keeper_raw_count,
        reject_proxy_count,
        deduplicated_count,
        total_original_bytes,
        final_archive_bytes,
        saved_bytes,
        saved_pct,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}
