//! `.npot` archives: stored photos one after another, then a compressed list of them, then a
//! footer that says where the list starts.

mod blob;
mod manifest;
mod pack;
mod restore;
mod verify;

pub use blob::{read_archive_entry_bytes, read_entry_bytes};
pub use manifest::{
    ArchiveCache, ArchiveEntry, ArchiveEntryRole, ArchiveManifest, read_archive_manifest,
};
pub use pack::{
    PackOptions, PackReport, estimate_archive_savings, pack_archive, pack_archive_with_progress,
};
pub use restore::{
    RestoreReport, SingleExtractReport, extract_entry, extract_next_to_archive,
    extract_single_entry, restore_archive, restore_archive_with_progress,
};
pub use verify::{VerifyReport, verify_archive, verify_archive_with_progress};
