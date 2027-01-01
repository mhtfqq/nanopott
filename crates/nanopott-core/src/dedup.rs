use crate::error::{NanopottError, Result};
use crate::model::{CullingState, DedupReport, DuplicateGroup, PhotoEntry};
use crate::progress::{CancelToken, PhotoCounter, ProgressCallback, ProgressUpdate, noop_progress};
use crate::scanner::modified_ms;
use rayon::ThreadPoolBuilder;
use rayon::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Instant;

const READ_BYTES: usize = 1024 * 1024;
/// Mostly waiting for the disk, so more threads than processor cores are useful.
const MAX_READERS: usize = 16;
const PARTIAL_WINDOW: usize = 65_536; // 64 KB head + 64 KB tail

/// Computes a fast partial BLAKE3 fingerprint (size + first 64KB + last 64KB).
pub fn partial_blake3(path: &Path, file_size: u64) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(&file_size.to_le_bytes());

    let mut buf = Vec::with_capacity(PARTIAL_WINDOW);
    file.by_ref()
        .take(PARTIAL_WINDOW as u64)
        .read_to_end(&mut buf)?;
    hasher.update(&buf);

    if file_size > (PARTIAL_WINDOW as u64) * 2 {
        file.seek(SeekFrom::End(-(PARTIAL_WINDOW as i64)))?;
        let mut tail = Vec::with_capacity(PARTIAL_WINDOW);
        file.read_to_end(&mut tail)?;
        hasher.update(&tail);
    } else if file_size > PARTIAL_WINDOW as u64 {
        let mut rest = Vec::new();
        file.read_to_end(&mut rest)?;
        hasher.update(&rest);
    }

    Ok(hasher.finalize().to_hex().to_string())
}

/// Computes the exact full-file streaming BLAKE3 hash.
pub fn full_blake3(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    // Reading in large pieces keeps a fast disk busy
    thread_local! {
        static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }
    BUFFER.with_borrow_mut(|buf| {
        buf.resize(READ_BYTES, 0);
        loop {
            let n = file.read(buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hasher.finalize().to_hex().to_string())
    })
}

/// The hash found earlier, as long as the file still is what it was when the folder was read.
fn known_hash(photo: &PhotoEntry) -> Option<&String> {
    let hash = photo.blake3_hash.as_ref()?;
    let meta = std::fs::metadata(&photo.path).ok()?;
    (meta.len() == photo.size_bytes && modified_ms(&meta) == photo.modified_ms).then_some(hash)
}

/// See [`detect_exact_duplicates_with_progress`].
pub fn detect_exact_duplicates(photos: &mut [PhotoEntry]) -> DedupReport {
    detect_exact_duplicates_with_progress(photos, &CancelToken::new(), &noop_progress)
        .expect("only a cancelled search fails")
}

/// 3-stage exact file deduplication optimized for 50,000+ photos:
/// 1) Group by file size (zero disk reads)
/// 2) Partial BLAKE3 (head + tail 64KB) in parallel
/// 3) Full BLAKE3 only for partial collisions in parallel, unless it is known already
///
/// Updates `photos` in place with `blake3_hash`, `duplicate_group_id`, and `is_duplicate_secondary`.
pub fn detect_exact_duplicates_with_progress(
    photos: &mut [PhotoEntry],
    cancel: &CancelToken,
    progress: ProgressCallback<'_>,
) -> Result<DedupReport> {
    let started = Instant::now();
    // How many files must be read completely is only known after the first two stages
    progress(ProgressUpdate::new("dedup", 0, 0, "Comparing sizes"));

    // Reset previous duplicate annotations
    for p in photos.iter_mut() {
        p.duplicate_group_id = None;
        p.is_duplicate_secondary = false;
    }

    // Stage 1: bucket by exact file size
    let mut by_size: HashMap<u64, Vec<usize>> = HashMap::with_capacity(photos.len());
    for (idx, p) in photos.iter().enumerate() {
        by_size.entry(p.size_bytes).or_default().push(idx);
    }
    let mut same_size: Vec<usize> = by_size
        .into_values()
        .filter(|indices| indices.len() > 1)
        .flatten()
        .collect();
    // Folder order, which usually is the order on the disk as well
    same_size.sort_unstable();

    let readers = std::thread::available_parallelism()
        .map_or(4, |n| n.get() * 2)
        .min(MAX_READERS);
    let pool = ThreadPoolBuilder::new()
        .num_threads(readers)
        .build()
        .map_err(|e| NanopottError::Io(std::io::Error::other(e)))?;

    // Stage 2: partial hashes in parallel
    let partial: Vec<(usize, String)> = pool.install(|| {
        same_size
            .par_iter()
            .filter(|_| !cancel.is_cancelled())
            .filter_map(|&idx| {
                let p = &photos[idx];
                partial_blake3(&p.path, p.size_bytes).ok().map(|h| (idx, h))
            })
            .collect()
    });
    let mut by_partial: HashMap<String, Vec<usize>> = HashMap::with_capacity(partial.len());
    for (idx, h) in partial {
        by_partial.entry(h).or_default().push(idx);
    }
    let mut candidates: Vec<usize> = by_partial
        .into_values()
        .filter(|indices| indices.len() > 1)
        .flatten()
        .collect();
    candidates.sort_unstable();
    if cancel.is_cancelled() {
        return Err(NanopottError::Cancelled);
    }

    // Stage 3: exact full BLAKE3 hashes in parallel
    let counter = PhotoCounter::start("dedup", candidates.len(), progress);
    let full_results: Vec<(usize, String)> = pool.install(|| {
        candidates
            .par_iter()
            .filter(|_| !cancel.is_cancelled())
            .filter_map(|&idx| {
                let p = &photos[idx];
                let hash = known_hash(p).cloned().or_else(|| full_blake3(&p.path).ok());
                counter.one_done();
                hash.map(|h| (idx, h))
            })
            .collect()
    });
    if cancel.is_cancelled() {
        return Err(NanopottError::Cancelled);
    }

    let mut by_full: HashMap<String, Vec<usize>> = HashMap::new();
    for (idx, hash) in full_results {
        photos[idx].blake3_hash = Some(hash.clone());
        by_full.entry(hash).or_default().push(idx);
    }

    let mut groups = Vec::new();
    let mut duplicate_file_count = 0usize;
    let mut total_wasted_bytes = 0u64;

    let mut raw_groups: Vec<(String, Vec<usize>)> = by_full
        .into_iter()
        .filter(|(_, indices)| indices.len() > 1)
        .collect();

    // Sort groups deterministically by wasted bytes descending (biggest wins first!)
    raw_groups.sort_by(|a, b| {
        let wa = photos[a.1[0]].size_bytes * (a.1.len() as u64 - 1);
        let wb = photos[b.1[0]].size_bytes * (b.1.len() as u64 - 1);
        wb.cmp(&wa).then_with(|| a.0.cmp(&b.0))
    });

    for (group_id, (hash, mut indices)) in (1u32..).zip(raw_groups) {
        // Choose shortest/cleanest path (or earliest index) as primary keeper candidate
        indices.sort_by(|&a, &b| {
            photos[a]
                .rel_path
                .len()
                .cmp(&photos[b].rel_path.len())
                .then_with(|| photos[a].rel_path.cmp(&photos[b].rel_path))
        });

        let primary_idx = indices[0];
        let file_size = photos[primary_idx].size_bytes;
        let wasted = file_size * (indices.len() as u64 - 1);

        let mut photo_ids = Vec::with_capacity(indices.len());
        for (pos, &idx) in indices.iter().enumerate() {
            photos[idx].duplicate_group_id = Some(group_id);
            photos[idx].is_duplicate_secondary = pos > 0;
            photo_ids.push(photos[idx].id);
        }

        duplicate_file_count += indices.len() - 1;
        total_wasted_bytes += wasted;

        groups.push(DuplicateGroup {
            group_id,
            blake3_hash: hash,
            file_size,
            photo_ids,
            primary_photo_id: photos[primary_idx].id,
            wasted_bytes: wasted,
        });
    }

    Ok(DedupReport {
        total_scanned: photos.len(),
        groups,
        duplicate_file_count,
        total_wasted_bytes,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// Marks the extra copies of every duplicate group as reject. When any of the identical files was
/// chosen, the first file takes over that choice, so the picture itself is never lost.
pub fn reject_duplicate_copies(photos: &mut [PhotoEntry]) {
    let chosen: std::collections::HashSet<u32> = photos
        .iter()
        .filter(|p| p.culling == CullingState::Keeper)
        .filter_map(|p| p.duplicate_group_id)
        .collect();
    for p in photos.iter_mut() {
        if p.is_duplicate_secondary {
            p.culling = CullingState::Reject;
        } else if p.duplicate_group_id.is_some_and(|id| chosen.contains(&id)) {
            p.culling = CullingState::Keeper;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_hashes_are_used_again_until_the_file_changes() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["A.jpg", "B.jpg"] {
            std::fs::write(dir.path().join(name), b"same").unwrap();
        }
        let mut photos = crate::scan_folder(dir.path(), true).unwrap().photos;
        assert_eq!(detect_exact_duplicates(&mut photos).duplicate_file_count, 1);

        // A wrong hash shows that the file is not read a second time
        photos[0].blake3_hash = Some("remembered".into());
        assert_eq!(detect_exact_duplicates(&mut photos).duplicate_file_count, 0);
        photos[0].modified_ms -= 5000;
        assert_eq!(detect_exact_duplicates(&mut photos).duplicate_file_count, 1);

        let cancel = CancelToken::new();
        cancel.cancel();
        let stopped = detect_exact_duplicates_with_progress(&mut photos, &cancel, &noop_progress);
        assert!(matches!(stopped, Err(NanopottError::Cancelled)));
    }

    #[test]
    fn rejecting_copies_keeps_one_file_of_a_chosen_photo() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["A.jpg", "A_copy.jpg", "B.jpg", "B_copy.jpg", "C.jpg"] {
            std::fs::write(dir.path().join(name), &name[..1]).unwrap();
        }
        let mut photos = crate::scan_folder(dir.path(), true).unwrap().photos;
        detect_exact_duplicates(&mut photos);
        // The copy was chosen and the first file rejected, as burst culling can do
        for p in &mut photos {
            p.culling = match p.file_name.as_str() {
                "A.jpg" => CullingState::Reject,
                "A_copy.jpg" => CullingState::Keeper,
                _ => CullingState::Unreviewed,
            };
        }
        reject_duplicate_copies(&mut photos);
        for p in &photos {
            let expected = match p.file_name.as_str() {
                "A.jpg" => CullingState::Keeper,
                "B.jpg" | "C.jpg" => CullingState::Unreviewed,
                _ => CullingState::Reject,
            };
            assert_eq!(p.culling, expected, "{}", p.file_name);
        }
    }
}
