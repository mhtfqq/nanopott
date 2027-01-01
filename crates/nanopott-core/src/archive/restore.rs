//! Writing photos of an archive back to the disk.

use super::blob::{OpenedBlob, read_blobs, read_entry_bytes};
use super::manifest::{ArchiveEntry, ArchiveManifest, read_archive_manifest};
use crate::codec::CodecId;
use crate::error::{NanopottError, Result};
use crate::files::write_beside;
use crate::memory::batch_len;
use crate::model::PhotoFormat;
use crate::progress::{CancelToken, ProgressCallback, ProgressUpdate, noop_progress};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreReport {
    pub archive_path: PathBuf,
    pub output_dir: PathBuf,
    pub restored_files: usize,
    pub bit_exact_restored: usize,
    pub proxy_restored: usize,
    pub total_restored_bytes: u64,
    /// Damaged photos; everything else was restored.
    #[serde(default)]
    pub failures: Vec<String>,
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

/// Extracts a single photo by index out of a `.npot` archive into `output_dir` with full integrity check.
pub fn extract_single_entry(
    archive_path: &Path,
    entry_index: usize,
    output_dir: &Path,
) -> Result<SingleExtractReport> {
    let manifest = read_archive_manifest(archive_path)?;
    extract_entry(archive_path, &manifest, entry_index, output_dir)
}

/// Like [`extract_single_entry`], with a list that was read before.
pub fn extract_entry(
    archive_path: &Path,
    manifest: &ArchiveManifest,
    entry_index: usize,
    output_dir: &Path,
) -> Result<SingleExtractReport> {
    let entry = manifest.entry(entry_index)?;
    let bytes = read_entry_bytes(archive_path, entry)?;
    Ok(SingleExtractReport {
        entry_index,
        rel_path: entry.rel_path.clone(),
        dest_path: write_restored(output_dir, entry, &bytes)?,
        restored_bytes: bytes.len() as u64,
        bit_exact: entry.codec != CodecId::ProxyJpegV1,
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
/// and cooperative cancellation. Photos that turn out to be damaged are listed in the report.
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
    let mut finished = 0usize;
    let mut restored_files = 0usize;
    let mut failures = Vec::new();
    let mut bit_exact_restored = 0usize;
    let mut proxy_restored = 0usize;
    let mut total_restored_bytes = 0u64;

    progress(ProgressUpdate::new(
        "restore",
        0,
        total,
        format!("Restoring {total} files..."),
    ));

    let mut waiting = targets.as_slice();
    while !waiting.is_empty() {
        if cancel.is_cancelled() {
            return Err(NanopottError::Cancelled);
        }
        let (chunk, rest) = waiting.split_at(batch_len(waiting, |e| e.memory_bytes()));
        waiting = rest;

        // A damaged photo is reported and must not keep the others from being restored. Writing
        // is different: when it fails once, for example on a full disk, the rest fails as well.
        let outcomes: Vec<(&ArchiveEntry, Result<std::result::Result<u64, String>>)> =
            read_blobs(&mut file, chunk)
                .into_par_iter()
                .flat_map_iter(|(users, blob)| {
                    let opened = blob.map(|blob| OpenedBlob::open(blob, &users));
                    users.into_iter().map(move |entry| {
                        if cancel.is_cancelled() {
                            return (entry, Err(NanopottError::Cancelled));
                        }
                        let photo = match &opened {
                            Ok(opened) => opened.check(entry).map_err(|e| e.to_string()),
                            Err(e) => Err(format!("'{}': cannot be read ({e})", entry.rel_path)),
                        };
                        let written = match photo {
                            Ok(photo) => write_restored(output_dir, entry, photo)
                                .map(|_| Ok(photo.len() as u64)),
                            Err(damaged) => Ok(Err(damaged)),
                        };
                        (entry, written)
                    })
                })
                .collect();

        for (entry, outcome) in outcomes {
            finished += 1;
            match outcome? {
                Ok(bytes) => {
                    restored_files += 1;
                    total_restored_bytes += bytes;
                    if entry.codec == CodecId::ProxyJpegV1 {
                        proxy_restored += 1;
                    } else {
                        bit_exact_restored += 1;
                    }
                }
                Err(damaged) => failures.push(damaged),
            }
        }

        let mut ev = ProgressUpdate::new(
            "restore",
            finished,
            total,
            format!("Restored {finished}/{total} files"),
        );
        ev.bytes_output = total_restored_bytes;
        progress(ev);
    }

    let mut done_ev = ProgressUpdate::new(
        "restore",
        total,
        total,
        format!("Restored {restored_files} files"),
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
        failures,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// Restores everything into a new folder next to the archive, named after the archive.
/// Existing folders are never touched, and nothing is left behind when it fails or is cancelled.
/// Of a damaged archive, everything that is still intact is restored.
pub fn extract_next_to_archive(
    archive_path: &Path,
    cancel: &CancelToken,
    progress: ProgressCallback<'_>,
) -> Result<RestoreReport> {
    // Reading the list first avoids an empty folder for a file that is not an archive
    read_archive_manifest(archive_path)?;
    let folder = create_folder_for(archive_path)?;
    let report = restore_archive_with_progress(archive_path, &folder, false, cancel, progress);
    if !report.as_ref().is_ok_and(|r| r.restored_files > 0) {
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
    write_beside(&wanted, bytes)
}

fn sanitize_relative_path(rel: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in Path::new(rel).components() {
        if let std::path::Component::Normal(seg) = comp {
            // On NTFS a colon would write into a hidden stream of another file
            out.push(seg.to_string_lossy().replace(':', "_"));
        }
    }
    if out.as_os_str().is_empty() {
        out.push("restored_photo.jpg");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_names_stay_inside_the_folder() {
        let safe = |rel: &str| sanitize_relative_path(rel);
        assert_eq!(safe("day 1/A.jpg"), Path::new("day 1").join("A.jpg"));
        assert_eq!(safe("../../A.jpg"), Path::new("A.jpg"));
        assert_eq!(safe("/A.jpg"), Path::new("A.jpg"));
        assert_eq!(
            safe("notes.txt:hidden.jpg"),
            Path::new("notes.txt_hidden.jpg")
        );
        assert_eq!(safe(".."), Path::new("restored_photo.jpg"));
    }
}
