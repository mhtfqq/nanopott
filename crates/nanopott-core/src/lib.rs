pub mod archive;
pub mod burst;
pub mod catalog;
pub mod codec;
pub mod config;
pub mod decoder;
pub mod dedup;
#[cfg(test)]
mod drawn_face;
pub mod error;
pub mod exif_meta;
pub mod eyes;
pub mod faces;
mod files;
mod heif;
mod memory;
pub mod model;
mod mpf;
pub mod network;
pub mod progress;
pub mod proxy;
pub mod reflink_copy;
pub mod scanner;

pub use archive::{
    ArchiveCache, ArchiveEntry, ArchiveEntryRole, ArchiveManifest, PackOptions, PackReport,
    RestoreReport, SingleExtractReport, VerifyReport, estimate_archive_savings, extract_entry,
    extract_next_to_archive, extract_single_entry, pack_archive, pack_archive_with_progress,
    read_archive_entry_bytes, read_archive_manifest, read_entry_bytes, restore_archive,
    restore_archive_with_progress, verify_archive, verify_archive_with_progress,
};
pub use burst::{auto_cull_bursts, detect_bursts, detect_bursts_with_progress};
pub use catalog::{CatalogRecord, SessionCatalog};
pub use codec::{
    CodecId, LosslessCodec, compress_keeper_jpeg, decompress_blob, lepton::LeptonCodec,
};
pub use config::{AppConfig, CollisionPolicy, CopyStrategy};
pub use decoder::{Damage, decode_photo_resized, full_size_jpeg};
pub use dedup::{
    detect_exact_duplicates, detect_exact_duplicates_with_progress, full_blake3, partial_blake3,
    reject_duplicate_copies,
};
pub use error::{NanopottError, Result};
pub use exif_meta::{PhotoDetails, read_photo_details};
pub use model::{
    ArchiveSavingsEstimate, BurstGroup, BurstReport, CopyMethod, CullingState, DedupReport,
    DuplicateGroup, PhotoEntry, PhotoFormat, ScanResult,
};
pub use mpf::large_preview;
pub use progress::{CancelToken, ProgressCallback, ProgressUpdate, noop_progress};
pub use proxy::{
    BatchProxyReport, PreviewSize, ProxyCache, encode_proxy_jpeg, export_batch_proxies,
    generate_proxy_bytes,
};
pub use reflink_copy::{
    CopyActionRecord, FsCapabilityProbe, copy_photo_to_output, probe_filesystem_capability,
    undo_copy_action,
};
pub use scanner::{scan_folder, scan_folder_again};

#[cfg(test)]
mod tests;
