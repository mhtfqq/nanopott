//! Runs the real program the way a script would.

use nanopott_core::encode_proxy_jpeg;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::{TempDir, tempdir};

struct Folders {
    root: TempDir,
    photos: PathBuf,
}

/// Two different photos, a copy of the first one, and one in a subfolder.
fn folders() -> Folders {
    let root = tempdir().unwrap();
    let photos = root.path().join("photos");
    fs::create_dir_all(photos.join("day 2")).unwrap();
    fs::write(photos.join("A.jpg"), jpeg(10)).unwrap();
    fs::write(photos.join("A_copy.jpg"), jpeg(10)).unwrap();
    fs::write(photos.join("B.jpg"), jpeg(90)).unwrap();
    fs::write(photos.join("day 2").join("C.jpg"), jpeg(170)).unwrap();
    Folders { root, photos }
}

fn jpeg(shade: u8) -> Vec<u8> {
    let img = image::RgbImage::from_fn(320, 240, |x, y| {
        image::Rgb([shade + ((x / 8 + y / 8) % 2) as u8 * 60, x as u8, y as u8])
    });
    encode_proxy_jpeg(&img.into(), 90).unwrap()
}

impl Folders {
    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn run(&self, args: &[&dyn AsRef<Path>]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_nanopott"))
            .args(args.iter().map(|a| (*a).as_ref()))
            // The settings of the person who runs the tests must not matter
            .env("NANOPOTT_DATA_DIR", self.path("data"))
            .output()
            .unwrap()
    }

    fn ok(&self, args: &[&dyn AsRef<Path>]) -> String {
        let output = self.run(args);
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    /// Runs something that has to end with exit code 1 and returns what it says about that.
    fn fails(&self, args: &[&dyn AsRef<Path>]) -> String {
        let output = self.run(args);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        String::from_utf8(output.stderr).unwrap()
    }
}

fn files(dir: &Path) -> usize {
    fs::read_dir(dir).map_or(0, |entries| entries.count())
}

#[test]
fn pack_inspect_verify_extract_and_restore() {
    let f = folders();
    let (archive, out) = (f.path("trip.npot"), f.path("out"));
    f.ok(&[&"pack", &f.photos, &archive, &"--keep-bursts"]);
    assert!(f.ok(&[&"verify", &archive]).contains("Verified 4/4"));
    let list = f.ok(&[&"inspect", &archive, &"--list"]);
    assert!(list.contains("day 2/C.jpg") && list.contains("4 (3 unique blobs)"));
    f.ok(&[&"restore", &archive, &out]);
    for name in ["A.jpg", "A_copy.jpg", "B.jpg", "day 2/C.jpg"] {
        let original = fs::read(f.photos.join(name)).unwrap();
        assert_eq!(fs::read(out.join(name)).unwrap(), original, "{name}");
    }
    let one = f.path("one");
    f.ok(&[&"extract", &archive, &"0", &one]);
    assert_eq!(files(&one), 1);
    f.fails(&[&"extract", &archive, &"99", &one]);
}

#[test]
fn pack_refuses_to_replace_a_photo() {
    let f = folders();
    let photo = f.photos.join("A.jpg");
    assert!(
        f.fails(&[&"pack", &f.photos, &photo])
            .contains("already exists")
    );
    assert_eq!(fs::read(photo).unwrap(), jpeg(10));
    assert_eq!(files(&f.photos), 4);
}

/// Photos without a small copy were not mentioned, and the exit code was 0.
#[test]
fn export_names_the_photos_that_failed() {
    let f = folders();
    fs::write(f.photos.join("broken.jpg"), b"not a photo").unwrap();
    fs::write(f.photos.join("empty.jpg"), b"").unwrap();
    let out = f.path("small");
    let errors = f.fails(&[&"export-proxies", &f.photos, &out]);
    assert!(errors.contains("FAIL: broken.jpg"), "{errors}");
    assert!(errors.contains("SKIPPED: empty.jpg"), "{errors}");
    assert_eq!(files(&out), 4, "three small copies and the folder 'day 2'");
}

#[test]
fn pack_says_when_photos_are_missing_in_the_archive() {
    let f = folders();
    fs::write(f.photos.join("empty.jpg"), b"").unwrap();
    let archive = f.path("trip.npot");
    let errors = f.fails(&[&"pack", &f.photos, &archive]);
    assert!(errors.contains("SKIPPED: empty.jpg"), "{errors}");
    f.ok(&[&"verify", &archive]);
}

#[test]
fn a_damaged_archive_is_reported_and_the_rest_restored() {
    let f = folders();
    let (archive, out) = (f.path("trip.npot"), f.path("out"));
    f.ok(&[&"pack", &f.photos, &archive, &"--keep-bursts"]);
    // The first blob begins right after the 8 bytes of the header
    let mut bytes = fs::read(&archive).unwrap();
    bytes[20] ^= 0xFF;
    fs::write(&archive, bytes).unwrap();
    assert!(f.fails(&[&"verify", &archive]).contains("FAIL:"));
    assert!(f.fails(&[&"restore", &archive, &out]).contains("FAIL:"));
    assert!(files(&out) >= 2);

    fs::write(&archive, b"something else").unwrap();
    f.fails(&[&"verify", &archive]);
}

#[test]
fn analyze_and_copy() {
    let f = folders();
    let json = f.ok(&[&"analyze", &f.photos, &"--json"]);
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(json["scan_count"], 4);
    assert_eq!(json["dedup"]["duplicate_file_count"], 1);

    let (photo, out) = (f.photos.join("B.jpg"), f.path("selected"));
    f.ok(&[&"copy", &photo, &out]);
    f.ok(&[&"copy", &photo, &out]);
    assert_eq!(files(&out), 1, "the same photo is not copied twice");
    f.fails(&[&"analyze", &f.path("no such folder")]);
}

#[test]
fn the_licences_of_the_models_come_with_the_program() {
    let text = folders().ok(&[&"licenses"]);
    assert!(text.contains("YuNet") && text.contains("Permission is hereby granted"));
    assert!(text.contains("open-closed-eye-0001") && text.contains("Apache License"));
}
