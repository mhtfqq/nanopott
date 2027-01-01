use crate::codec::lepton::LeptonCodec;
use crate::codec::{CodecId, compress_keeper_jpeg, decompress_blob};
use crate::config::AppConfig;
use crate::error::{NanopottError, Result};
use crate::model::{ArchiveSavingsEstimate, CullingState, PhotoEntry, PhotoFormat};
use crate::progress::{CancelToken, ProgressCallback, ProgressUpdate, noop_progress};
use crate::proxy::generate_proxy_bytes;
use chrono::Utc;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

const ARCHIVE_MAGIC_START: &[u8; 8] = b"NPOT\x01\x00\x00\x00";
const ARCHIVE_MAGIC_END: &[u8; 4] = b"TONP";
const FOOTER_LEN: u64 = 20; // u64 manifest_offset + u64 manifest_len + [u8; 4] magic
const STREAM_CHUNK_SIZE: usize = 48; // Bounded RAM chunk for 50,000+ photos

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyReport {
    pub archive_path: PathBuf,
    pub total_entries: usize,
    pub verified_ok: usize,
    pub failures: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreReport {
    pub archive_path: PathBuf,
    pub output_dir: PathBuf,
    pub restored_files: usize,
    pub bit_exact_restored: usize,
    pub proxy_restored: usize,
    pub total_restored_bytes: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SingleExtractReport {
    pub entry_index: usize,
    pub rel_path: String,
    pub dest_path: PathBuf,
    pub restored_bytes: u64,
    pub bit_exact: bool,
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

/// Offset, size and codec identify one stored blob.
type BlobKey = (u64, u64, CodecId);

struct PreparedItem {
    rel_path: String,
    file_name: String,
    format: PhotoFormat,
    role: ArchiveEntryRole,
    codec: CodecId,
    original_size: u64,
    original_blake3: String,
    captured_ms: Option<i64>,
    blob_bytes: Vec<u8>,
    blob_blake3: String,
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
/// Processes `STREAM_CHUNK_SIZE` photos in parallel per chunk, streams deduplicated blobs
/// directly to disk, frees chunk memory immediately, and emits live progress + cancellation.
pub fn pack_archive_with_progress(
    source_root: &Path,
    photos: &[PhotoEntry],
    archive_path: &Path,
    opts: &PackOptions,
    cancel: &CancelToken,
    progress: ProgressCallback<'_>,
) -> Result<PackReport> {
    if let Some(parent) = archive_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let tmp_archive = archive_path.with_extension("npot.tmp");
    let report = write_archive(
        source_root,
        photos,
        archive_path,
        &tmp_archive,
        opts,
        cancel,
        progress,
    );
    if report.is_err() {
        let _ = fs::remove_file(&tmp_archive);
    }
    report
}

fn write_archive(
    source_root: &Path,
    photos: &[PhotoEntry],
    archive_path: &Path,
    tmp_archive: &Path,
    opts: &PackOptions,
    cancel: &CancelToken,
    progress: ProgressCallback<'_>,
) -> Result<PackReport> {
    let started = Instant::now();
    let codec = LeptonCodec::new();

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

    let file = File::create(tmp_archive)?;
    let mut writer = BufWriter::with_capacity(2 * 1024 * 1024, file);
    writer.write_all(ARCHIVE_MAGIC_START)?;

    let mut current_offset: u64 = ARCHIVE_MAGIC_START.len() as u64;
    let mut blob_index: HashMap<(String, CodecId), (u64, u64)> = HashMap::new();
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

    for chunk in active_photos.chunks(STREAM_CHUNK_SIZE) {
        if cancel.is_cancelled() {
            return Err(NanopottError::Cancelled);
        }

        // Encode only this bounded chunk in parallel, then write & release immediately!
        let prepared_chunk: Vec<Result<PreparedItem>> = chunk
            .par_iter()
            .map(|&(p, full)| {
                if cancel.is_cancelled() {
                    return Err(NanopottError::Cancelled);
                }
                let raw_bytes = fs::read(&p.path).map_err(|e| {
                    NanopottError::Archive(format!("cannot read '{}': {e}", p.rel_path))
                })?;
                let original_size = raw_bytes.len() as u64;
                let original_blake3 = blake3::hash(&raw_bytes).to_hex().to_string();

                let (role, codec, blob_bytes) = if !full {
                    // Without a smaller proxy the original bytes are kept
                    match generate_proxy_bytes(
                        &p.path,
                        p.format,
                        p.orientation,
                        opts.proxy_max_dimension,
                        opts.proxy_quality,
                    ) {
                        Ok(proxy) if proxy.len() < raw_bytes.len() => {
                            (ArchiveEntryRole::RejectProxy, CodecId::ProxyJpegV1, proxy)
                        }
                        _ => (
                            ArchiveEntryRole::KeeperRaw,
                            CodecId::RawPassThrough,
                            raw_bytes,
                        ),
                    }
                } else if p.format == PhotoFormat::Jpeg {
                    let blob =
                        compress_keeper_jpeg(&raw_bytes, &codec, opts.verify_lossless_roundtrip);
                    let role = if blob.codec == CodecId::RawPassThrough {
                        ArchiveEntryRole::KeeperRaw
                    } else {
                        ArchiveEntryRole::KeeperLossless
                    };
                    (role, blob.codec, blob.data)
                } else {
                    (
                        ArchiveEntryRole::KeeperRaw,
                        CodecId::RawPassThrough,
                        raw_bytes,
                    )
                };

                Ok(PreparedItem {
                    rel_path: p.rel_path.clone(),
                    file_name: p.file_name.clone(),
                    format: p.format,
                    role,
                    codec,
                    original_size,
                    original_blake3,
                    captured_ms: p.captured_ms,
                    blob_blake3: blake3::hash(&blob_bytes).to_hex().to_string(),
                    blob_bytes,
                })
            })
            .collect();

        for res in prepared_chunk {
            let item = res?;

            processed_input_bytes += item.original_size;
            let key = (item.blob_blake3.clone(), item.codec);

            let (blob_offset, blob_size, deduplicated, role) =
                if let Some(&(off, sz)) = blob_index.get(&key) {
                    deduplicated_count += 1;
                    (off, sz, true, ArchiveEntryRole::DuplicateRef)
                } else {
                    let off = current_offset;
                    let sz = item.blob_bytes.len() as u64;
                    writer.write_all(&item.blob_bytes)?;
                    current_offset += sz;
                    total_stored_blob_bytes += sz;
                    blob_index.insert(key, (off, sz));

                    match item.role {
                        ArchiveEntryRole::KeeperLossless => keeper_lossless_count += 1,
                        ArchiveEntryRole::KeeperRaw => keeper_raw_count += 1,
                        ArchiveEntryRole::RejectProxy => reject_proxy_count += 1,
                        ArchiveEntryRole::DuplicateRef => {}
                    }
                    (off, sz, false, item.role)
                };

            entries.push(ArchiveEntry {
                rel_path: item.rel_path,
                file_name: item.file_name,
                format: item.format,
                role,
                codec: item.codec,
                original_size: item.original_size,
                original_blake3: item.original_blake3,
                captured_ms: item.captured_ms,
                blob_offset,
                blob_size,
                blob_blake3: item.blob_blake3,
                deduplicated,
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
        format_version: 1,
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

    fs::rename(tmp_archive, archive_path)?;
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

    let decompressed = zstd::stream::decode_all(&compressed[..])
        .map_err(|e| NanopottError::Archive(format!("Zstd manifest decode failed: {e}")))?;

    let manifest: ArchiveManifest = serde_json::from_slice(&decompressed)?;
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

/// Random-access read of a single entry from a `.npot` archive (seeks directly to `blob_offset`,
/// verifies BLAKE3 checksum, and decompresses bit-exact lossless JPEG without unpacking the archive).
pub fn read_archive_entry_bytes(
    archive_path: &Path,
    entry_index: usize,
) -> Result<(ArchiveEntry, Vec<u8>)> {
    let manifest = read_archive_manifest(archive_path)?;
    let entry = manifest
        .entries
        .get(entry_index)
        .ok_or_else(|| {
            NanopottError::Archive(format!("Archive entry index {entry_index} out of bounds"))
        })?
        .clone();

    let mut file = File::open(archive_path)?;
    let blob = read_blob(&mut file, &entry)?;
    let bytes = decode_verified(&entry, &blob)?;
    Ok((entry, bytes))
}

fn read_blob(file: &mut File, entry: &ArchiveEntry) -> Result<Vec<u8>> {
    file.seek(SeekFrom::Start(entry.blob_offset))?;
    let mut blob = vec![0u8; entry.blob_size as usize];
    file.read_exact(&mut blob)?;
    Ok(blob)
}

/// Decompresses a stored blob, checking the stored bytes and, unless it is a proxy, that the
/// result equals the original photo.
fn decode_verified(entry: &ArchiveEntry, blob: &[u8]) -> Result<Vec<u8>> {
    let check = |bytes: &[u8], expected: &str| {
        let actual = blake3::hash(bytes).to_hex().to_string();
        if actual == expected {
            Ok(())
        } else {
            Err(NanopottError::IntegrityMismatch {
                entry: entry.rel_path.clone(),
                expected: expected.to_string(),
                actual,
            })
        }
    };
    check(blob, &entry.blob_blake3)?;
    let bytes = decompress_blob(entry.codec, blob)?;
    if entry.codec != CodecId::ProxyJpegV1 {
        check(&bytes, &entry.original_blake3)?;
    }
    Ok(bytes)
}

/// Writes a restored photo below `output_dir`. An existing file is never replaced: identical
/// content is left alone, anything else gets a numbered name next to it.
fn write_restored(output_dir: &Path, entry: &ArchiveEntry, bytes: &[u8]) -> Result<PathBuf> {
    let safe_rel = sanitize_relative_path(&entry.rel_path);
    let wanted = if entry.codec == CodecId::ProxyJpegV1 {
        let mut path = output_dir.join("_proxies").join(safe_rel);
        if entry.format != PhotoFormat::Jpeg {
            // Proxies are always JPEG, whatever the original was
            let mut name = path.file_name().unwrap_or_default().to_os_string();
            name.push(".jpg");
            path.set_file_name(name);
        }
        path
    } else {
        output_dir.join(safe_rel)
    };
    if let Some(parent) = wanted.parent() {
        fs::create_dir_all(parent)?;
    }

    let stem = wanted.file_stem().unwrap_or_default().to_string_lossy();
    let ext = wanted
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for idx in 1..10_000u32 {
        let dest = if idx == 1 {
            wanted.clone()
        } else {
            wanted.with_file_name(format!("{stem}_{idx}{ext}"))
        };
        match File::create_new(&dest) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(bytes) {
                    drop(file);
                    let _ = fs::remove_file(&dest);
                    return Err(e.into());
                }
                return Ok(dest);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let same_len = fs::metadata(&dest).is_ok_and(|m| m.len() == bytes.len() as u64);
                if same_len && fs::read(&dest).is_ok_and(|existing| existing == bytes) {
                    return Ok(dest);
                }
            }
            Err(e) => return Err(e.into()),
        }
    }
    Err(NanopottError::Archive(format!(
        "no free file name left for '{}'",
        entry.rel_path
    )))
}

/// Extracts a single photo by index out of a `.npot` archive into `output_dir` with full integrity check.
pub fn extract_single_entry(
    archive_path: &Path,
    entry_index: usize,
    output_dir: &Path,
) -> Result<SingleExtractReport> {
    let (entry, bytes) = read_archive_entry_bytes(archive_path, entry_index)?;
    let is_proxy = entry.codec == CodecId::ProxyJpegV1;
    let dest_path = write_restored(output_dir, &entry, &bytes)?;

    Ok(SingleExtractReport {
        entry_index,
        rel_path: entry.rel_path,
        dest_path,
        restored_bytes: bytes.len() as u64,
        bit_exact: !is_proxy,
    })
}

pub fn verify_archive(archive_path: &Path) -> Result<VerifyReport> {
    let cancel = CancelToken::new();
    verify_archive_with_progress(archive_path, &cancel, &noop_progress)
}

/// Multi-threaded chunked archive verifier: reads blobs sequentially in bounded chunks and
/// verifies BLAKE3 + bit-exact Lepton decompression in parallel across all CPU cores!
pub fn verify_archive_with_progress(
    archive_path: &Path,
    cancel: &CancelToken,
    progress: ProgressCallback<'_>,
) -> Result<VerifyReport> {
    let started = Instant::now();
    let manifest = read_archive_manifest(archive_path)?;
    let mut file = File::open(archive_path)?;

    let total = manifest.entries.len();
    let mut verified_ok = 0usize;
    let mut failures = Vec::new();
    let mut checked = 0usize;

    // Cache unique verified blob outcomes `(offset, size, codec)` so deduplicated refs aren't re-decoded redundantly!
    let mut verified_blob_cache: HashMap<BlobKey, std::result::Result<String, String>> =
        HashMap::new();

    progress(ProgressUpdate::new(
        "verify",
        0,
        total,
        format!("Verifying {total} entries in parallel..."),
    ));

    for chunk in manifest.entries.chunks(STREAM_CHUNK_SIZE) {
        if cancel.is_cancelled() {
            return Err(NanopottError::Cancelled);
        }

        // Read uncached blobs sequentially from disk (optimal for HDD & SSD I/O)
        let mut to_verify: Vec<(&ArchiveEntry, Vec<u8>)> = Vec::with_capacity(chunk.len());
        for entry in chunk {
            let key = (entry.blob_offset, entry.blob_size, entry.codec);
            if verified_blob_cache.contains_key(&key) {
                continue;
            }
            match read_blob(&mut file, entry) {
                Ok(blob) => to_verify.push((entry, blob)),
                Err(e) => failures.push(format!("{}: read failed ({e})", entry.rel_path)),
            }
        }

        // Parallel BLAKE3 + Lepton bit-exact decode verification across cores
        let results: Vec<(BlobKey, std::result::Result<String, String>)> = to_verify
            .into_par_iter()
            .map(|(entry, blob)| {
                let blob_hash = blake3::hash(&blob).to_hex().to_string();
                let outcome = if blob_hash != entry.blob_blake3 {
                    Err(format!(
                        "blob checksum mismatch (expected {}, got {blob_hash})",
                        entry.blob_blake3
                    ))
                } else if entry.codec == CodecId::ProxyJpegV1 {
                    Ok(blob_hash)
                } else {
                    decompress_blob(entry.codec, &blob)
                        .map(|restored| blake3::hash(&restored).to_hex().to_string())
                        .map_err(|e| format!("decompress failed ({e})"))
                };
                ((entry.blob_offset, entry.blob_size, entry.codec), outcome)
            })
            .collect();

        for (key, outcome) in results {
            verified_blob_cache.entry(key).or_insert(outcome);
        }

        // Evaluate every entry in this chunk against verified cache
        for entry in chunk {
            checked += 1;
            let key = (entry.blob_offset, entry.blob_size, entry.codec);
            match verified_blob_cache.get(&key) {
                Some(Ok(restored_hash)) => {
                    if entry.codec != CodecId::ProxyJpegV1
                        && restored_hash != &entry.original_blake3
                    {
                        failures.push(format!(
                            "{}: bit-exact restore mismatch (expected {}, got {})",
                            entry.rel_path, entry.original_blake3, restored_hash
                        ));
                    } else {
                        verified_ok += 1;
                    }
                }
                Some(Err(msg)) => {
                    failures.push(format!("{}: {msg}", entry.rel_path));
                }
                None => {}
            }
        }

        progress(ProgressUpdate::new(
            "verify",
            checked,
            total,
            format!("Verified {checked}/{total} entries"),
        ));
    }

    let mut done_ev = ProgressUpdate::new(
        "verify",
        total,
        total,
        format!("Verified {verified_ok}/{total} entries"),
    );
    done_ev.done = true;
    progress(done_ev);

    Ok(VerifyReport {
        archive_path: archive_path.to_path_buf(),
        total_entries: manifest.total_entries,
        verified_ok,
        failures,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

pub fn restore_archive(
    archive_path: &Path,
    output_dir: &Path,
    keepers_only: bool,
) -> Result<RestoreReport> {
    let cancel = CancelToken::new();
    restore_archive_with_progress(
        archive_path,
        output_dir,
        keepers_only,
        &cancel,
        &noop_progress,
    )
}

/// Multi-threaded bounded-memory `.npot` restorer with full BLAKE3 integrity verification
/// and cooperative cancellation.
pub fn restore_archive_with_progress(
    archive_path: &Path,
    output_dir: &Path,
    keepers_only: bool,
    cancel: &CancelToken,
    progress: ProgressCallback<'_>,
) -> Result<RestoreReport> {
    let started = Instant::now();
    let manifest = read_archive_manifest(archive_path)?;
    fs::create_dir_all(output_dir)?;

    let targets: Vec<&ArchiveEntry> = manifest
        .entries
        .iter()
        .filter(|e| !(keepers_only && e.codec == CodecId::ProxyJpegV1))
        .collect();

    let total = targets.len();
    let mut file = File::open(archive_path)?;
    let mut restored_files = 0usize;
    let mut bit_exact_restored = 0usize;
    let mut proxy_restored = 0usize;
    let mut total_restored_bytes = 0u64;

    progress(ProgressUpdate::new(
        "restore",
        0,
        total,
        format!("Restoring {total} files..."),
    ));

    for chunk in targets.chunks(STREAM_CHUNK_SIZE) {
        if cancel.is_cancelled() {
            return Err(NanopottError::Cancelled);
        }

        // Read blobs sequentially
        let mut loaded: Vec<(&ArchiveEntry, Vec<u8>)> = Vec::with_capacity(chunk.len());
        for &entry in chunk {
            loaded.push((entry, read_blob(&mut file, entry)?));
        }

        // Parallel decompress + BLAKE3 check + write to destination
        let outcomes: Vec<Result<(bool, u64)>> = loaded
            .into_par_iter()
            .map(|(entry, blob)| {
                if cancel.is_cancelled() {
                    return Err(NanopottError::Cancelled);
                }
                let bytes = decode_verified(entry, &blob)?;
                write_restored(output_dir, entry, &bytes)?;
                Ok((entry.codec == CodecId::ProxyJpegV1, bytes.len() as u64))
            })
            .collect();

        for res in outcomes {
            let (is_proxy, sz) = res?;
            restored_files += 1;
            total_restored_bytes += sz;
            if is_proxy {
                proxy_restored += 1;
            } else {
                bit_exact_restored += 1;
            }
        }

        let mut ev = ProgressUpdate::new(
            "restore",
            restored_files,
            total,
            format!("Restored {restored_files}/{total} files"),
        );
        ev.bytes_output = total_restored_bytes;
        progress(ev);
    }

    let mut done_ev = ProgressUpdate::new(
        "restore",
        total,
        total,
        format!("Restored {restored_files} files cleanly"),
    );
    done_ev.bytes_output = total_restored_bytes;
    done_ev.done = true;
    progress(done_ev);

    Ok(RestoreReport {
        archive_path: archive_path.to_path_buf(),
        output_dir: output_dir.to_path_buf(),
        restored_files,
        bit_exact_restored,
        proxy_restored,
        total_restored_bytes,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// Restores everything into a new folder next to the archive, named after the archive.
/// Existing folders are never touched, and nothing is left behind when it fails or is cancelled.
pub fn extract_next_to_archive(
    archive_path: &Path,
    cancel: &CancelToken,
    progress: ProgressCallback<'_>,
) -> Result<RestoreReport> {
    // Reading the list first avoids an empty folder for a file that is not an archive
    read_archive_manifest(archive_path)?;
    let folder = create_folder_for(archive_path)?;
    let report = restore_archive_with_progress(archive_path, &folder, false, cancel, progress);
    if report.is_err() {
        let _ = fs::remove_dir_all(&folder);
    }
    report
}

fn create_folder_for(archive_path: &Path) -> Result<PathBuf> {
    let parent = archive_path.parent().unwrap_or(Path::new(""));
    let stem = archive_path.file_stem().unwrap_or_default();
    for idx in 1..10_000u32 {
        let mut name = stem.to_os_string();
        if idx > 1 {
            name.push(format!(" ({idx})"));
        }
        let folder = parent.join(name);
        // Not create_dir_all: that would also accept a folder that is already there
        match fs::create_dir(&folder) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
            Ok(()) => return Ok(folder),
        }
    }
    Err(NanopottError::Archive(
        "cannot find a free folder name".into(),
    ))
}

fn sanitize_relative_path(rel: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in Path::new(rel).components() {
        if let std::path::Component::Normal(seg) = comp {
            out.push(seg);
        }
    }
    if out.as_os_str().is_empty() {
        out.push("restored_photo.jpg");
    }
    out
}
