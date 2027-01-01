//! Reading the stored photos. Everything that leaves this module was checked against its hash.

use super::manifest::{ArchiveEntry, read_archive_manifest};
use crate::codec::{CodecId, decompress_blob};
use crate::error::{NanopottError, Result};
use crate::memory::reserve_for_jpeg;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Offset, size and codec identify one stored blob.
pub(super) type BlobKey = (u64, u64, CodecId);

pub(super) fn blob_key(entry: &ArchiveEntry) -> BlobKey {
    (entry.blob_offset, entry.blob_size, entry.codec)
}

/// A stored blob after decompression. Duplicates share one blob but each has its own entry, so
/// verifying and restoring both ask [`OpenedBlob::check`] for every entry.
pub(super) struct OpenedBlob {
    stored_blake3: String,
    /// The photo and its hash, or why the blob cannot be read.
    photo: std::result::Result<(Vec<u8>, String), String>,
}

impl OpenedBlob {
    /// `entries` are the photos that use this blob.
    pub(super) fn open(blob: Vec<u8>, entries: &[&ArchiveEntry]) -> Self {
        let stored_blake3 = blake3::hash(&blob).to_hex().to_string();
        let codec = entries[0].codec;
        let photo = if entries.iter().all(|e| e.blob_blake3 != stored_blake3) {
            Err("the stored data is damaged".into())
        } else if matches!(codec, CodecId::RawPassThrough | CodecId::ProxyJpegV1) {
            Ok((blob, stored_blake3.clone()))
        } else {
            let _memory = reserve_for_jpeg(entries[0].original_size);
            decompress_blob(codec, &blob)
                .map(|photo| {
                    let hash = blake3::hash(&photo).to_hex().to_string();
                    (photo, hash)
                })
                .map_err(|e| e.to_string())
        };
        Self {
            stored_blake3,
            photo,
        }
    }

    pub(super) fn unreadable(entry: &ArchiveEntry, why: &NanopottError) -> Self {
        Self {
            stored_blake3: entry.blob_blake3.clone(),
            photo: Err(format!("cannot be read ({why})")),
        }
    }

    /// Frees the photo itself. [`OpenedBlob::check`] still works, but returns no bytes.
    pub(super) fn hashes_only(mut self) -> Self {
        if let Ok((photo, _)) = &mut self.photo {
            *photo = Vec::new();
        }
        self
    }

    /// The photo of this entry, if the stored bytes are intact and, unless it is a small copy,
    /// the result equals the original photo.
    pub(super) fn check(&self, entry: &ArchiveEntry) -> Result<&[u8]> {
        let equal = |actual: &str, expected: &str| {
            if actual == expected {
                return Ok(());
            }
            Err(NanopottError::IntegrityMismatch {
                entry: entry.rel_path.clone(),
                expected: expected.to_string(),
                actual: actual.to_string(),
            })
        };
        equal(&self.stored_blake3, &entry.blob_blake3)?;
        let (photo, photo_blake3) = self
            .photo
            .as_ref()
            .map_err(|why| NanopottError::Archive(format!("'{}': {why}", entry.rel_path)))?;
        if entry.codec != CodecId::ProxyJpegV1 {
            equal(photo_blake3, &entry.original_blake3)?;
        }
        Ok(photo)
    }
}

fn read_blob(file: &mut File, entry: &ArchiveEntry) -> Result<Vec<u8>> {
    file.seek(SeekFrom::Start(entry.blob_offset))?;
    let mut blob = vec![0u8; entry.blob_size as usize];
    file.read_exact(&mut blob)?;
    Ok(blob)
}

/// Reads the blobs of some entries in the order of the file. Duplicates are read only once.
pub(super) fn read_blobs<'a>(
    file: &mut File,
    entries: &[&'a ArchiveEntry],
) -> Vec<(Vec<&'a ArchiveEntry>, Result<Vec<u8>>)> {
    let mut by_blob: BTreeMap<BlobKey, Vec<&ArchiveEntry>> = BTreeMap::new();
    for &entry in entries {
        by_blob.entry(blob_key(entry)).or_default().push(entry);
    }
    by_blob
        .into_values()
        .map(|users| {
            let blob = read_blob(file, users[0]);
            (users, blob)
        })
        .collect()
}

/// Reads one photo by its place in the list; see [`read_entry_bytes`].
pub fn read_archive_entry_bytes(
    archive_path: &Path,
    entry_index: usize,
) -> Result<(ArchiveEntry, Vec<u8>)> {
    let entry = read_archive_manifest(archive_path)?
        .entry(entry_index)?
        .clone();
    let bytes = read_entry_bytes(archive_path, &entry)?;
    Ok((entry, bytes))
}

/// Random-access read of a single photo (seeks directly to its data, verifies the BLAKE3
/// checksums, and decompresses without unpacking the archive).
pub fn read_entry_bytes(archive_path: &Path, entry: &ArchiveEntry) -> Result<Vec<u8>> {
    let mut file = File::open(archive_path)?;
    let opened = OpenedBlob::open(read_blob(&mut file, entry)?, &[entry]);
    opened.check(entry)?;
    let (bytes, _) = opened.photo.expect("checked above");
    Ok(bytes)
}
