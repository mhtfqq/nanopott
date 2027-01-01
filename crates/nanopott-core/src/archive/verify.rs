//! Checking every photo of an archive without writing anything.

use super::blob::{BlobKey, OpenedBlob, blob_key, read_blobs};
use super::manifest::{ArchiveEntry, read_archive_manifest};
use crate::error::{NanopottError, Result};
use crate::memory::batch_len;
use crate::progress::{CancelToken, ProgressCallback, ProgressUpdate, noop_progress};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyReport {
    pub archive_path: PathBuf,
    pub total_entries: usize,
    pub verified_ok: usize,
    pub failures: Vec<String>,
    pub elapsed_ms: u64,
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
    // A duplicate may come much later than the first photo with the same blob
    let mut opened_before: HashMap<BlobKey, OpenedBlob> = HashMap::new();

    progress(ProgressUpdate::new(
        "verify",
        0,
        total,
        format!("Verifying {total} entries in parallel..."),
    ));

    let mut waiting = manifest.entries.as_slice();
    while !waiting.is_empty() {
        if cancel.is_cancelled() {
            return Err(NanopottError::Cancelled);
        }
        let (chunk, rest) = waiting.split_at(batch_len(waiting, ArchiveEntry::memory_bytes));
        waiting = rest;

        let unknown: Vec<&ArchiveEntry> = chunk
            .iter()
            .filter(|e| !opened_before.contains_key(&blob_key(e)))
            .collect();
        let opened: Vec<(BlobKey, OpenedBlob)> = read_blobs(&mut file, &unknown)
            .into_par_iter()
            .map(|(users, blob)| {
                let opened = match blob {
                    Ok(blob) => OpenedBlob::open(blob, &users).hashes_only(),
                    Err(e) => OpenedBlob::unreadable(users[0], &e),
                };
                (blob_key(users[0]), opened)
            })
            .collect();
        opened_before.extend(opened);

        for entry in chunk {
            checked += 1;
            match opened_before[&blob_key(entry)].check(entry) {
                Ok(_) => verified_ok += 1,
                Err(e) => failures.push(e.to_string()),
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
        total_entries: total,
        verified_ok,
        failures,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}
