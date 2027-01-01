//! Writing files without ever losing what was there before.

use crate::error::{NanopottError, Result};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A free name for a file that is not complete yet, in the folder where it will end up. Whatever
/// is there is removed when this is dropped, so a failed or cancelled write leaves nothing.
pub(crate) struct Unfinished(PathBuf);

impl Unfinished {
    pub(crate) fn beside(wanted: &Path) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!(".nanopott-{}-{number}.tmp", std::process::id());
            let path = wanted.with_file_name(name);
            if !path.exists() {
                return Self(path);
            }
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    /// Takes the wanted name, replacing the file that has it.
    pub(crate) fn replace(self, dest: &Path) -> io::Result<()> {
        fs::rename(&self.0, dest)
    }

    /// Takes the wanted name only if no file has it, otherwise fails with `AlreadyExists`.
    pub(crate) fn take_free_name(self, dest: &Path) -> io::Result<()> {
        // A rename alone would replace a file that appeared after a check. Creating the file
        // claims the name, and works on every kind of drive.
        File::create_new(dest)?;
        fs::rename(&self.0, dest).inspect_err(|_| {
            let _ = fs::remove_file(dest);
        })
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub(crate) fn create_parent(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => fs::create_dir_all(parent),
        _ => Ok(()),
    }
}

/// Replaces `path` in one step. After a crash or power loss it holds either the old or the new
/// content, never a part of it.
pub(crate) fn replace_file(path: &Path, bytes: &[u8]) -> Result<()> {
    create_parent(path)?;
    let unfinished = Unfinished::beside(path);
    let mut file = File::create_new(unfinished.path())?;
    file.write_all(bytes)?;
    // Without this the new name can reach the disk before the content does
    file.sync_all()?;
    drop(file);
    Ok(unfinished.replace(path)?)
}

/// `a.jpg`, `a_2.jpg`, `a_3.jpg`, ...
pub(crate) fn numbered_names(wanted: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    let stem = wanted.file_stem().unwrap_or_default().to_string_lossy();
    let ext = wanted
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let numbered = move |n: u32| wanted.with_file_name(format!("{stem}_{n}{ext}"));
    std::iter::once(wanted.to_path_buf()).chain((2..100_000).map(numbered))
}

pub(crate) fn no_free_name(wanted: &Path) -> NanopottError {
    NanopottError::Io(io::Error::new(
        ErrorKind::AlreadyExists,
        format!("no free file name left for '{}'", wanted.display()),
    ))
}

/// Writes a file next to whatever is there already and returns its path. Identical content is
/// left alone, anything else gets a numbered name. Other programs never see half a file.
pub(crate) fn write_beside(wanted: &Path, bytes: &[u8]) -> Result<PathBuf> {
    create_parent(wanted)?;
    for dest in numbered_names(wanted) {
        if let Ok(meta) = fs::metadata(&dest) {
            if meta.len() == bytes.len() as u64
                && fs::read(&dest).is_ok_and(|existing| existing == bytes)
            {
                return Ok(dest);
            }
            continue;
        }
        let unfinished = Unfinished::beside(&dest);
        fs::write(unfinished.path(), bytes)?;
        match unfinished.take_free_name(&dest) {
            Ok(()) => return Ok(dest),
            // Taken by another program or thread just now
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
    Err(no_free_name(wanted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_writers_share_a_name_without_losing_anything() {
        let dir = tempfile::tempdir().unwrap();
        let wanted = dir.path().join("a.jpg");
        std::thread::scope(|scope| {
            for i in 0..16u8 {
                let wanted = &wanted;
                scope.spawn(move || write_beside(wanted, &[i; 100]).unwrap());
            }
        });
        let mut contents: Vec<Vec<u8>> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| fs::read(e.unwrap().path()).unwrap())
            .collect();
        contents.sort();
        let expected: Vec<Vec<u8>> = (0..16).map(|i| vec![i; 100]).collect();
        assert_eq!(contents, expected);
    }

    #[test]
    fn a_failed_write_keeps_the_old_file_and_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        // A folder cannot be replaced by a file
        let folder = dir.path().join("config.json");
        fs::create_dir(&folder).unwrap();
        assert!(replace_file(&folder, b"new").is_err());
        assert!(folder.is_dir());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
