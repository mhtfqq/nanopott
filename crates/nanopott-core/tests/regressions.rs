//! One test for every data-safety bug that was found, so that none of them comes back.

use image::{DynamicImage, Rgb, RgbImage};
use nanopott_core::*;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

/// A checkerboard; a smaller `contrast` looks less sharp.
fn jpeg(contrast: u8) -> Vec<u8> {
    let img = RgbImage::from_fn(640, 480, |x, y| {
        Rgb([60 + ((x / 16 + y / 16) % 2) as u8 * contrast; 3])
    });
    encode_proxy_jpeg(&DynamicImage::ImageRgb8(img), 90).unwrap()
}

fn options() -> PackOptions {
    PackOptions {
        archive_rejects_as_proxy: true,
        include_unreviewed_as_keeper: true,
        include_rejects_as_keeper: false,
        proxy_max_dimension: 320,
        proxy_quality: 65,
        verify_lossless_roundtrip: true,
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn packing_never_replaces_an_existing_file() {
    let dir = tempdir().unwrap();
    let photo = dir.path().join("A.jpg");
    fs::write(&photo, jpeg(150)).unwrap();
    let earlier = dir.path().join("earlier.npot");
    fs::write(&earlier, b"an earlier archive").unwrap();
    // Somebody else's file with the name that used to be taken for unfinished archives
    let other = dir.path().join("new.npot.tmp");
    fs::write(&other, b"not ours").unwrap();
    let photos = scan_folder(dir.path(), true).unwrap().photos;
    let before = names(dir.path());

    for target in [&photo, &earlier] {
        let content = fs::read(target).unwrap();
        assert!(pack_archive(dir.path(), &photos, target, &options()).is_err());
        assert_eq!(fs::read(target).unwrap(), content);
        assert_eq!(names(dir.path()), before, "nothing is left behind");
    }

    let new = dir.path().join("new.npot");
    pack_archive(dir.path(), &photos, &new, &options()).unwrap();
    assert_eq!(fs::read(&other).unwrap(), b"not ours");
    assert!(verify_archive(&new).unwrap().failures.is_empty());
}

/// Rewrites the list of photos in an archive.
fn edit_manifest(archive: &Path, edit: impl FnOnce(&mut ArchiveManifest)) {
    let bytes = fs::read(archive).unwrap();
    let mut manifest = read_archive_manifest(archive).unwrap();
    edit(&mut manifest);
    let footer = &bytes[bytes.len() - 20..];
    let offset = u64::from_le_bytes(footer[..8].try_into().unwrap());
    let list = zstd::bulk::compress(&serde_json::to_vec(&manifest).unwrap(), 3).unwrap();
    let mut out = bytes[..offset as usize].to_vec();
    out.extend(&list);
    out.extend(offset.to_le_bytes());
    out.extend((list.len() as u64).to_le_bytes());
    out.extend(b"TONP");
    fs::write(archive, out).unwrap();
}

#[test]
fn verify_finds_what_restore_would_refuse_in_duplicates() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("src");
    fs::create_dir(&src).unwrap();
    for name in ["A.jpg", "B.jpg"] {
        fs::write(src.join(name), jpeg(150)).unwrap();
    }
    let photos = scan_folder(&src, true).unwrap().photos;
    let archive = dir.path().join("a.npot");
    pack_archive(&src, &photos, &archive, &options()).unwrap();
    edit_manifest(&archive, |m| {
        assert_eq!(m.entries[1].role, ArchiveEntryRole::DuplicateRef);
        m.entries[1].blob_blake3 = "0".repeat(64);
    });

    assert!(read_archive_entry_bytes(&archive, 1).is_err());
    let report = verify_archive(&archive).unwrap();
    assert_eq!((report.verified_ok, report.failures.len()), (1, 1));
    assert!(
        report.failures[0].contains("B.jpg"),
        "{:?}",
        report.failures
    );

    // The damaged photo is reported and the other one is restored
    let out = dir.path().join("out");
    let report = restore_archive(&archive, &out, false).unwrap();
    assert_eq!((report.restored_files, report.failures.len()), (1, 1));
    assert_eq!(names(&out), ["A.jpg"]);
    let beside = extract_next_to_archive(&archive, &CancelToken::new(), &noop_progress).unwrap();
    assert_eq!(names(&beside.output_dir), ["A.jpg"]);

    // Nothing intact: no empty folder is left
    edit_manifest(&archive, |m| m.entries[0].original_blake3 = "0".repeat(64));
    assert_eq!(verify_archive(&archive).unwrap().verified_ok, 0);
    let before = names(dir.path());
    let nothing = extract_next_to_archive(&archive, &CancelToken::new(), &noop_progress).unwrap();
    assert_eq!(nothing.failures.len(), 2);
    assert_eq!(names(dir.path()), before);
}

fn burst(dir: &Path, files: &[(&str, Vec<u8>)]) -> Vec<PhotoEntry> {
    for (name, bytes) in files {
        fs::write(dir.join(name), bytes).unwrap();
    }
    let mut photos = scan_folder(dir, true).unwrap().photos;
    photos.iter_mut().for_each(|p| p.captured_ms = Some(1_000));
    detect_bursts(&mut photos, 2.0, 64);
    auto_cull_bursts(&mut photos);
    photos
}

#[test]
fn photos_that_cannot_be_decoded_stay_out_of_similar_groups() {
    let dir = tempdir().unwrap();
    let photos = burst(
        dir.path(),
        &[
            ("a.jpg", jpeg(60)),
            ("b_broken.jpg", b"\xFF\xD8 not a real photo".to_vec()),
            ("c.jpg", jpeg(150)),
        ],
    );
    let marks: Vec<CullingState> = photos.iter().map(|p| p.culling).collect();
    assert_eq!(photos[1].burst_group_id, None);
    use CullingState::*;
    assert_eq!(marks, [Reject, Unreviewed, Keeper]);

    let only_broken = tempdir().unwrap();
    let photos = burst(
        only_broken.path(),
        &[("a.jpg", vec![1; 50]), ("b.jpg", vec![2; 60])],
    );
    assert!(photos.iter().all(|p| p.culling == Unreviewed));
}

#[test]
fn a_half_photo_never_wins_over_a_complete_one() {
    let dir = tempdir().unwrap();
    let mut half = jpeg(150);
    half.truncate(half.len() * 6 / 10);
    let photos = burst(
        dir.path(),
        &[("a.jpg", jpeg(60)), ("b_half.jpg", half.clone())],
    );
    assert_eq!(photos[1].culling, CullingState::Unreviewed);

    // And as a rejected photo it is archived as it is, not as a small copy with a gray part
    let src = dir.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("half.jpg"), &half).unwrap();
    let mut photos = scan_folder(&src, true).unwrap().photos;
    photos[0].culling = CullingState::Reject;
    let archive = dir.path().join("a.npot");
    pack_archive(&src, &photos, &archive, &options()).unwrap();
    assert_eq!(read_archive_entry_bytes(&archive, 0).unwrap().1, half);
}

#[test]
fn a_scan_says_what_it_could_not_read() {
    let dir = tempdir().unwrap();
    let recycled = dir.path().join("$RECYCLE.BIN");
    fs::create_dir(&recycled).unwrap();
    fs::write(recycled.join("deleted.jpg"), b"deleted").unwrap();
    fs::write(dir.path().join("A.jpg"), jpeg(60)).unwrap();
    fs::write(dir.path().join("empty.jpg"), b"").unwrap();
    let scan = scan_folder(dir.path(), true).unwrap();
    assert_eq!(scan.photos.len(), 1);
    assert_eq!(scan.skipped.len(), 1, "{:?}", scan.skipped);
    assert!(scan.skipped[0].starts_with("empty.jpg: "));
}

/// Made by version 0.1.0 before the changes to packing and restoring: two full photos, a
/// duplicate and a small copy. Archives of users must stay readable.
#[test]
fn archives_of_the_first_version_still_open() {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/version-1.npot");
    assert_eq!(verify_archive(&archive).unwrap().verified_ok, 4);
    let out = tempdir().unwrap();
    let report = restore_archive(&archive, out.path(), false).unwrap();
    assert_eq!((report.bit_exact_restored, report.proxy_restored), (3, 1));
    assert!(report.failures.is_empty());
}

#[test]
fn the_remembered_photo_list_follows_the_file() {
    let dir = tempdir().unwrap();
    let archive = dir.path().join("a.npot");
    let pack = |name: &str| {
        let src = dir.path().join(name);
        fs::create_dir(&src).unwrap();
        fs::write(src.join(format!("{name}.jpg")), jpeg(60)).unwrap();
        let photos = scan_folder(&src, true).unwrap().photos;
        pack_archive(&src, &photos, &archive, &options()).unwrap();
    };
    let cache = ArchiveCache::default();
    assert!(cache.manifest(&archive).is_err());
    pack("first");
    let first = cache.manifest(&archive).unwrap();
    assert!(std::sync::Arc::ptr_eq(
        &first,
        &cache.manifest(&archive).unwrap()
    ));

    // Another archive under the same name, as after deleting and packing again
    fs::remove_file(&archive).unwrap();
    pack("second one");
    let second = cache.manifest(&archive).unwrap();
    assert_eq!(second.entries[0].file_name, "second one.jpg");
}

#[test]
fn refreshing_opens_only_photos_that_changed() {
    let dir = tempdir().unwrap();
    for name in ["same.jpg", "edited.jpg"] {
        fs::write(dir.path().join(name), jpeg(60)).unwrap();
    }
    let mut known = scan_folder(dir.path(), true).unwrap().photos;
    for photo in &mut known {
        photo.camera_model = Some("remembered".into());
    }
    fs::write(dir.path().join("edited.jpg"), jpeg(150)).unwrap();
    for photo in scan_folder_again(dir.path(), true, &known).unwrap().photos {
        let remembered = photo.camera_model.is_some();
        assert_eq!(remembered, photo.file_name == "same.jpg");
    }
}
