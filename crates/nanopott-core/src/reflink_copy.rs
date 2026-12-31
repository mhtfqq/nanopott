use crate::config::{CollisionPolicy, CopyStrategy};
use crate::dedup::full_blake3;
use crate::error::{NanopottError, Result};
use crate::model::CopyMethod;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CopyActionRecord {
    pub photo_id: u64,
    pub source_path: PathBuf,
    pub dest_path: PathBuf,
    pub method: CopyMethod,
    pub bytes: u64,
    /// Only true when a brand-new file was written at `dest_path` (safe to delete on Undo).
    pub created_new_file: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsCapabilityProbe {
    pub supports_reflink: bool,
    pub supports_hardlink: bool,
    pub same_volume_hint: bool,
    pub recommended_label: String,
}

/// One copy at a time: two photos with the same file name must not pick the same free name.
static COPY_LOCK: Mutex<()> = Mutex::new(());

/// Copies a photo to `output_dir` using the configured 3-tier copy strategy:
///   1) Reflink (CoW on macOS APFS / Win ReFS / Linux Btrfs/XFS)
///   2) Hardlink (instant 0-byte on Windows NTFS same volume, if enabled)
///   3) Full copy (cross-volume or fallback)
///
/// The file is prepared under a temporary name and then renamed, so an interrupted copy never
/// leaves a damaged photo and an overwritten file is only replaced by a complete one.
pub fn copy_photo_to_output(
    photo_id: u64,
    source_path: &Path,
    output_dir: &Path,
    strategy: CopyStrategy,
    collision: CollisionPolicy,
) -> Result<CopyActionRecord> {
    let _guard = COPY_LOCK.lock().unwrap_or_else(PoisonError::into_inner);

    let file_name = source_path
        .file_name()
        .filter(|_| source_path.is_file())
        .ok_or_else(|| NanopottError::PathNotFound(source_path.to_path_buf()))?;
    fs::create_dir_all(output_dir)?;

    let bytes = fs::metadata(source_path)?.len();
    let initial_dest = output_dir.join(file_name);

    let record = |dest_path, method, created_new_file| CopyActionRecord {
        photo_id,
        source_path: source_path.to_path_buf(),
        dest_path,
        method,
        bytes,
        created_new_file,
    };

    // The output folder is the folder of the photo itself: there is nothing to copy, and
    // overwriting would destroy the original.
    if is_same_path(source_path, &initial_dest) {
        return Ok(record(initial_dest, CopyMethod::AlreadyIdentical, false));
    }

    let (dest_path, skip_identical) = resolve_destination(source_path, &initial_dest, collision)?;
    if skip_identical {
        return Ok(record(dest_path, CopyMethod::AlreadyIdentical, false));
    }

    let replaces_file = dest_path.exists();
    let method = place_file(source_path, &dest_path, strategy)?;
    Ok(record(dest_path, method, !replaces_file))
}

/// Undoes a previous 'M' copy by removing the file it created. Returns `false` and keeps the
/// file when it was there before, was changed since, or is the only copy left.
pub fn undo_copy_action(record: &CopyActionRecord) -> Result<bool> {
    if !record.created_new_file || !record.source_path.exists() {
        return Ok(false);
    }
    match fs::metadata(&record.dest_path) {
        Ok(meta) if meta.len() == record.bytes => {
            fs::remove_file(&record.dest_path)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Probes whether `source_dir -> output_dir` supports native Reflink (CoW) or Hardlink.
/// Nothing is written to a source on another drive, such as a camera card.
pub fn probe_filesystem_capability(source_dir: &Path, output_dir: &Path) -> FsCapabilityProbe {
    let mut probe = FsCapabilityProbe {
        supports_reflink: false,
        supports_hardlink: false,
        same_volume_hint: same_volume(source_dir, output_dir),
        recommended_label: "Full copy (source and output are on different drives)".into(),
    };
    if !probe.same_volume_hint {
        return probe;
    }

    // Both folders share a volume, so probing inside the output folder answers for both.
    let pid = std::process::id();
    let src_tmp = output_dir.join(format!(".nanopott_probe_src_{pid}.tmp"));
    let ref_tmp = output_dir.join(format!(".nanopott_probe_ref_{pid}.tmp"));
    let hlk_tmp = output_dir.join(format!(".nanopott_probe_hlk_{pid}.tmp"));
    if fs::write(&src_tmp, b"nanopott-probe").is_ok() {
        probe.supports_reflink = reflink_copy::reflink(&src_tmp, &ref_tmp).is_ok();
        probe.supports_hardlink = fs::hard_link(&src_tmp, &hlk_tmp).is_ok();
    }
    for tmp in [ref_tmp, hlk_tmp, src_tmp] {
        let _ = fs::remove_file(tmp);
    }

    probe.recommended_label = if probe.supports_reflink {
        "Reflink (copy-on-write, instant, no extra space)"
    } else if probe.supports_hardlink {
        "Hardlink (instant, no extra space; both names share one file)"
    } else {
        "Full copy (this drive supports neither reflinks nor hardlinks)"
    }
    .into();
    probe
}

fn is_same_path(a: &Path, b: &Path) -> bool {
    matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

#[cfg(windows)]
fn same_volume(a: &Path, b: &Path) -> bool {
    // The first component is the drive or network share.
    let volume = |p: &Path| {
        let full = fs::canonicalize(p).ok()?;
        let prefix = full.components().next()?;
        Some(prefix.as_os_str().to_ascii_uppercase())
    };
    volume(a).is_some_and(|va| Some(va) == volume(b))
}

#[cfg(unix)]
fn same_volume(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    matches!((fs::metadata(a), fs::metadata(b)), (Ok(a), Ok(b)) if a.dev() == b.dev())
}

fn has_same_content(a: &Path, b: &Path) -> Result<bool> {
    Ok(fs::metadata(a)?.len() == fs::metadata(b)?.len() && full_blake3(a)? == full_blake3(b)?)
}

/// Picks the destination name; the flag says that an identical file is already there.
fn resolve_destination(
    source: &Path,
    initial_dest: &Path,
    policy: CollisionPolicy,
) -> Result<(PathBuf, bool)> {
    if policy == CollisionPolicy::Overwrite {
        return Ok((initial_dest.to_path_buf(), false));
    }

    let stem = initial_dest
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "photo".into());
    let ext = initial_dest
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();

    // `photo.jpg`, `photo_2.jpg`, `photo_3.jpg`, ...
    for idx in 1..100_000u32 {
        let candidate = if idx == 1 {
            initial_dest.to_path_buf()
        } else {
            initial_dest.with_file_name(format!("{stem}_{idx}{ext}"))
        };
        if !candidate.exists() {
            return Ok((candidate, false));
        }
        if policy == CollisionPolicy::SkipIfIdenticalElseRename
            && has_same_content(source, &candidate).unwrap_or(false)
        {
            return Ok((candidate, true));
        }
    }

    Err(NanopottError::Io(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "No free file name left in the output folder",
    )))
}

fn place_file(src: &Path, dst: &Path, strategy: CopyStrategy) -> Result<CopyMethod> {
    let name = dst
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "copy".into());
    let tmp = dst.with_file_name(format!(".{name}.nanopott.tmp"));
    let _ = fs::remove_file(&tmp);

    let placed = prepare_file(src, &tmp, strategy).and_then(|method| {
        fs::rename(&tmp, dst)?;
        Ok(method)
    });
    // Left over after an error, or when `dst` was already a hardlink to the same file.
    let _ = fs::remove_file(&tmp);
    placed
}

fn prepare_file(src: &Path, tmp: &Path, strategy: CopyStrategy) -> Result<CopyMethod> {
    if strategy != CopyStrategy::AlwaysCopy {
        if reflink_copy::reflink(src, tmp).is_ok() {
            return Ok(CopyMethod::Reflink);
        }
        let _ = fs::remove_file(tmp);
        if strategy == CopyStrategy::AutoReflinkHardlinkCopy && fs::hard_link(src, tmp).is_ok() {
            return Ok(CopyMethod::Hardlink);
        }
    }
    fs::copy(src, tmp)?;
    Ok(CopyMethod::FullCopy)
}
