pub mod archive;
pub mod burst;
pub mod catalog;
pub mod codec;
pub mod config;
pub mod decoder;
pub mod dedup;
pub mod error;
pub mod exif_meta;
mod heif;
pub mod model;
mod mpf;
pub mod progress;
pub mod proxy;
pub mod reflink_copy;
pub mod scanner;

pub use archive::{
    ArchiveEntry, ArchiveEntryRole, ArchiveManifest, PackOptions, PackReport, RestoreReport,
    SingleExtractReport, VerifyReport, estimate_archive_savings, extract_next_to_archive,
    extract_single_entry, pack_archive, pack_archive_with_progress, read_archive_entry_bytes,
    read_archive_manifest, restore_archive, restore_archive_with_progress, verify_archive,
    verify_archive_with_progress,
};
pub use burst::{
    auto_cull_bursts, compute_dhash, compute_exposure_clipping, compute_sharpness_score,
    detect_bursts, detect_bursts_with_progress, hamming_distance,
};
pub use catalog::{CatalogRecord, SessionCatalog};
pub use codec::{
    CodecId, LosslessCodec, compress_keeper_jpeg, decompress_blob, lepton::LeptonCodec,
};
pub use config::{AppConfig, CollisionPolicy, CopyStrategy};
pub use decoder::{
    apply_exif_orientation, decode_photo, decode_photo_bytes, decode_photo_resized,
    decode_preview_image, resize_longest_edge,
};
pub use dedup::{
    detect_exact_duplicates, detect_exact_duplicates_with_progress, full_blake3, partial_blake3,
    reject_duplicate_copies,
};
pub use error::{NanopottError, Result};
pub use model::{
    ArchiveSavingsEstimate, BurstGroup, BurstReport, CopyMethod, CullingState, DedupReport,
    DuplicateGroup, PhotoEntry, PhotoFormat, ScanResult,
};
pub use progress::{CancelToken, ProgressCallback, ProgressUpdate, noop_progress};
pub use proxy::{
    BatchProxyReport, PreviewSize, ProxyCache, encode_proxy_jpeg, export_batch_proxies,
    generate_proxy_bytes,
};
pub use reflink_copy::{
    CopyActionRecord, FsCapabilityProbe, copy_photo_to_output, probe_filesystem_capability,
    undo_copy_action,
};
pub use scanner::scan_folder;

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};
    use std::fs::{self, OpenOptions};
    use std::io::{Seek, SeekFrom, Write};
    use tempfile::tempdir;

    fn make_synthetic_jpeg(width: u32, height: u32, seed: u8, sharp_edges: bool) -> Vec<u8> {
        let mut img = ImageBuffer::<Rgb<u8>, Vec<u8>>::new(width, height);
        for (x, y, px) in img.enumerate_pixels_mut() {
            if sharp_edges {
                let checker = (((x / 4) + (y / 4)) % 2) as u8 * 180;
                let r = checker.wrapping_add(seed).wrapping_add((x % 64) as u8);
                let g = ((y * 3) as u8).wrapping_add(seed / 2);
                let b = (255u8.saturating_sub(checker)).wrapping_add((x ^ y) as u8 % 40);
                *px = Rgb([r, g, b]);
            } else {
                let r = ((x * 255 / width) as u8).wrapping_add(seed / 4);
                let g = ((y * 255 / height) as u8).wrapping_add(seed / 4);
                let b = 120u8;
                *px = Rgb([r, g, b]);
            }
        }
        let dyn_img = image::DynamicImage::ImageRgb8(img);
        encode_proxy_jpeg(&dyn_img, 92).expect("encode synthetic jpeg")
    }

    #[test]
    fn test_lepton_lossless_bit_exact_roundtrip() {
        let jpeg = make_synthetic_jpeg(512, 384, 7, true);
        let original_hash = blake3::hash(&jpeg).to_hex().to_string();

        let codec = LeptonCodec::new();
        let compressed = compress_keeper_jpeg(&jpeg, &codec, true);

        assert_eq!(compressed.codec, CodecId::LeptonV1);
        assert!(compressed.data.len() < jpeg.len());

        let restored = decompress_blob(compressed.codec, &compressed.data).expect("decompress");
        let restored_hash = blake3::hash(&restored).to_hex().to_string();
        assert_eq!(original_hash, restored_hash);
        assert_eq!(jpeg, restored);
    }

    #[test]
    fn test_scan_dedup_burst_and_npot_archive_roundtrip() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("photos");
        let out_copy = dir.path().join("selected");
        let restore_dir = dir.path().join("restored");
        fs::create_dir_all(&src).unwrap();

        let sharp_jpg = make_synthetic_jpeg(640, 480, 10, true);
        let blurry_jpg = make_synthetic_jpeg(640, 480, 10, false);

        fs::write(src.join("IMG_0001.jpg"), &sharp_jpg).unwrap();
        fs::write(src.join("IMG_0001_copy.jpg"), &sharp_jpg).unwrap();
        fs::write(src.join("IMG_0002.jpg"), &blurry_jpg).unwrap();
        fs::write(src.join("IMG_0003.jpg"), &blurry_jpg).unwrap();

        let mut scan = scan_folder(&src, true).unwrap();
        assert_eq!(scan.photos.len(), 4);

        let dedup = detect_exact_duplicates(&mut scan.photos);
        assert_eq!(dedup.groups.len(), 2);
        assert_eq!(dedup.duplicate_file_count, 2);

        let primary = scan
            .photos
            .iter()
            .find(|p| p.file_name == "IMG_0001.jpg")
            .unwrap();
        let rec = copy_photo_to_output(
            primary.id,
            &primary.path,
            &out_copy,
            CopyStrategy::AutoReflinkHardlinkCopy,
            CollisionPolicy::SkipIfIdenticalElseRename,
        )
        .unwrap();
        assert!(rec.dest_path.exists());
        assert_eq!(
            full_blake3(&primary.path).unwrap(),
            full_blake3(&rec.dest_path).unwrap()
        );

        let rec2 = copy_photo_to_output(
            primary.id,
            &primary.path,
            &out_copy,
            CopyStrategy::AutoReflinkHardlinkCopy,
            CollisionPolicy::SkipIfIdenticalElseRename,
        )
        .unwrap();
        assert_eq!(rec2.method, CopyMethod::AlreadyIdentical);
        assert!(undo_copy_action(&rec).unwrap());
        assert!(!rec.dest_path.exists());

        for p in &mut scan.photos {
            if p.file_name == "IMG_0001.jpg" {
                p.culling = CullingState::Keeper;
            } else if !p.is_duplicate_secondary {
                p.culling = CullingState::Reject;
            }
        }

        let archive_path = dir.path().join("trip.npot");
        let opts = PackOptions {
            archive_rejects_as_proxy: true,
            include_unreviewed_as_keeper: true,
            include_rejects_as_keeper: false,
            proxy_max_dimension: 320,
            proxy_quality: 65,
            verify_lossless_roundtrip: true,
        };
        let pack = pack_archive(&src, &scan.photos, &archive_path, &opts).unwrap();
        assert!(pack.final_archive_bytes < pack.total_original_bytes);
        assert!(pack.keeper_lossless_count >= 1);
        assert!(pack.deduplicated_count >= 1);

        let verify = verify_archive(&archive_path).unwrap();
        assert!(
            verify.failures.is_empty(),
            "Failures: {:?}",
            verify.failures
        );
        assert_eq!(verify.verified_ok, 4);

        let restored = restore_archive(&archive_path, &restore_dir, true).unwrap();
        assert!(restored.bit_exact_restored >= 1);
        assert_eq!(
            fs::read(restore_dir.join("IMG_0001.jpg")).unwrap(),
            sharp_jpg
        );
    }

    #[test]
    fn test_stage2_catalog_persistence_and_batch_proxies() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("shoot");
        let proxy_out = dir.path().join("proxies");
        let catalog_file = dir.path().join("test.catalog.zst");
        fs::create_dir_all(&src).unwrap();

        let a = make_synthetic_jpeg(800, 600, 5, true);
        let b = make_synthetic_jpeg(800, 600, 6, false);
        fs::write(src.join("A.jpg"), &a).unwrap();
        fs::write(src.join("B.jpg"), &b).unwrap();

        let mut scan1 = scan_folder(&src, true).unwrap();
        let _bursts = detect_bursts(&mut scan1.photos, 5.0, 64);
        scan1.photos[0].culling = CullingState::Keeper;
        scan1.photos[1].culling = CullingState::Reject;

        // Save Zstd session catalog
        let cat = SessionCatalog::from_photos(&src, &scan1.photos);
        cat.save_to(&catalog_file).unwrap();

        // Reload onto fresh scan and verify decisions + sharpness survive
        let mut scan2 = scan_folder(&src, true).unwrap();
        let loaded = SessionCatalog::load_from(&catalog_file).unwrap();
        let restored_count = loaded.apply_to_photos(&mut scan2.photos);
        assert_eq!(restored_count, 2);
        assert_eq!(scan2.photos[0].culling, CullingState::Keeper);
        assert_eq!(scan2.photos[1].culling, CullingState::Reject);
        assert!(scan2.photos[0].sharpness.is_some());
        assert!(scan2.photos[0].highlight_clip_pct.is_some());

        // Export compact lossy proxies for rejects only
        let cancel = CancelToken::new();
        let proxy_rep = export_batch_proxies(
            &scan2.photos,
            &proxy_out,
            320,
            65,
            true,
            &cancel,
            &noop_progress,
        )
        .unwrap();
        assert_eq!(proxy_rep.exported_count, 1);
        assert!(proxy_rep.total_proxy_bytes < proxy_rep.total_original_bytes);
        assert!(proxy_out.join("B.proxy.jpg").exists());
    }

    #[test]
    fn test_stage3_single_extract_bit_flip_detection_and_cancel() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("shoot");
        let single_out = dir.path().join("single");
        let archive_path = dir.path().join("integrity.npot");
        fs::create_dir_all(&src).unwrap();

        let keeper_jpg = make_synthetic_jpeg(640, 480, 42, true);
        let reject_jpg = make_synthetic_jpeg(640, 480, 99, false);
        fs::write(src.join("KEEPER.jpg"), &keeper_jpg).unwrap();
        fs::write(src.join("REJECT.jpg"), &reject_jpg).unwrap();

        let mut scan = scan_folder(&src, true).unwrap();
        for p in &mut scan.photos {
            p.culling = if p.file_name == "KEEPER.jpg" {
                CullingState::Keeper
            } else {
                CullingState::Reject
            };
        }

        let opts = PackOptions {
            archive_rejects_as_proxy: true,
            include_unreviewed_as_keeper: true,
            include_rejects_as_keeper: false,
            proxy_max_dimension: 320,
            proxy_quality: 65,
            verify_lossless_roundtrip: true,
        };

        // Pre-cancelled pack must abort cleanly without leaving an archive file
        let cancelled = CancelToken::new();
        cancelled.cancel();
        let err = pack_archive_with_progress(
            &src,
            &scan.photos,
            &archive_path,
            &opts,
            &cancelled,
            &noop_progress,
        );
        assert!(matches!(err, Err(NanopottError::Cancelled)));
        assert!(!archive_path.exists());

        // Real pack
        let _pack = pack_archive(&src, &scan.photos, &archive_path, &opts).unwrap();
        let manifest = read_archive_manifest(&archive_path).unwrap();
        let keeper_idx = manifest
            .entries
            .iter()
            .position(|e| e.file_name == "KEEPER.jpg")
            .unwrap();

        // Single-entry random-access extraction must be 100% bit-exact
        let extracted = extract_single_entry(&archive_path, keeper_idx, &single_out).unwrap();
        assert!(extracted.bit_exact);
        assert_eq!(fs::read(&extracted.dest_path).unwrap(), keeper_jpg);

        // Flip 1 single byte inside the keeper blob -> verify_archive MUST detect bit-rot!
        let corrupt_offset = manifest.entries[keeper_idx].blob_offset + 12;
        {
            let mut f = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&archive_path)
                .unwrap();
            f.seek(SeekFrom::Start(corrupt_offset)).unwrap();
            let mut b = [0u8; 1];
            std::io::Read::read_exact(&mut f, &mut b).unwrap();
            b[0] ^= 0xFF;
            f.seek(SeekFrom::Start(corrupt_offset)).unwrap();
            f.write_all(&b).unwrap();
        }

        let verify_after_rot = verify_archive(&archive_path).unwrap();
        assert!(
            !verify_after_rot.failures.is_empty(),
            "Expected verify_archive to catch 1-byte bit-rot corruption!"
        );
    }

    fn pack_all_keepers() -> PackOptions {
        PackOptions {
            archive_rejects_as_proxy: true,
            include_unreviewed_as_keeper: true,
            include_rejects_as_keeper: false,
            proxy_max_dimension: 320,
            proxy_quality: 65,
            verify_lossless_roundtrip: true,
        }
    }

    #[test]
    fn ids_are_stable_and_differ_between_folders() {
        let dir = tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let jpg = make_synthetic_jpeg(64, 48, 1, true);
        fs::write(a.join("IMG_1.jpg"), &jpg).unwrap();
        fs::write(b.join("IMG_1.jpg"), &jpg).unwrap();

        let id = |p: &std::path::Path| scan_folder(p, true).unwrap().photos[0].id;
        assert_eq!(id(&a), id(&a));
        assert_ne!(id(&a), id(&b), "webview caches images by id");
        assert!(id(&a) < 1 << 53);
    }

    #[test]
    fn copying_into_the_source_folder_never_touches_the_original() {
        let dir = tempdir().unwrap();
        let photo = dir.path().join("IMG_1.jpg");
        fs::write(&photo, b"original").unwrap();
        for policy in [
            CollisionPolicy::Overwrite,
            CollisionPolicy::AlwaysRename,
            CollisionPolicy::SkipIfIdenticalElseRename,
        ] {
            let rec = copy_photo_to_output(1, &photo, dir.path(), CopyStrategy::AlwaysCopy, policy)
                .unwrap();
            assert!(!undo_copy_action(&rec).unwrap());
            assert_eq!(fs::read(&photo).unwrap(), b"original");
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn overwrite_replaces_the_file_and_undo_keeps_what_it_cannot_restore() {
        let dir = tempdir().unwrap();
        let out = dir.path().join("out");
        fs::create_dir_all(&out).unwrap();
        let photo = dir.path().join("IMG_1.jpg");
        fs::write(&photo, b"new photo").unwrap();
        fs::write(out.join("IMG_1.jpg"), b"old").unwrap();
        for strategy in [
            CopyStrategy::AutoReflinkHardlinkCopy,
            CopyStrategy::AutoReflinkHardlinkCopy, // now already a link to the same file
            CopyStrategy::AlwaysCopy,
        ] {
            let rec = copy_photo_to_output(1, &photo, &out, strategy, CollisionPolicy::Overwrite)
                .unwrap();
            assert_eq!(fs::read(&rec.dest_path).unwrap(), b"new photo");
            assert!(!undo_copy_action(&rec).unwrap());
            assert_eq!(fs::read_dir(&out).unwrap().count(), 1, "no temporary files");
        }
    }

    #[test]
    fn undo_keeps_an_edited_copy_and_the_last_copy() {
        let dir = tempdir().unwrap();
        let out = dir.path().join("out");
        let photo = dir.path().join("IMG_1.jpg");
        let copy = || {
            copy_photo_to_output(
                1,
                &photo,
                &out,
                CopyStrategy::AlwaysCopy,
                CollisionPolicy::SkipIfIdenticalElseRename,
            )
            .unwrap()
        };
        fs::write(&photo, b"photo").unwrap();
        let edited = copy();
        fs::write(&edited.dest_path, b"edited afterwards").unwrap();
        assert!(!undo_copy_action(&edited).unwrap());

        let last = copy();
        assert!(last.dest_path.ends_with("IMG_1_2.jpg"));
        fs::remove_file(&photo).unwrap();
        assert!(!undo_copy_action(&last).unwrap());
        assert!(last.dest_path.exists());
    }

    #[test]
    fn restore_never_replaces_an_existing_file() {
        let dir = tempdir().unwrap();
        let (src, out) = (dir.path().join("src"), dir.path().join("out"));
        let archive = dir.path().join("a.npot");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&out).unwrap();
        let jpg = make_synthetic_jpeg(320, 240, 3, true);
        fs::write(src.join("A.jpg"), &jpg).unwrap();
        let scan = scan_folder(&src, true).unwrap();
        pack_archive(&src, &scan.photos, &archive, &pack_all_keepers()).unwrap();

        fs::write(out.join("A.jpg"), b"edited by the user").unwrap();
        restore_archive(&archive, &out, false).unwrap();
        restore_archive(&archive, &out, false).unwrap();
        assert_eq!(fs::read(out.join("A.jpg")).unwrap(), b"edited by the user");
        assert_eq!(fs::read(out.join("A_2.jpg")).unwrap(), jpg);
        assert_eq!(fs::read_dir(&out).unwrap().count(), 2);
    }

    #[test]
    fn a_keeper_duplicate_keeps_the_whole_group_lossless() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("src");
        let archive = dir.path().join("a.npot");
        fs::create_dir_all(&src).unwrap();
        let jpg = make_synthetic_jpeg(640, 480, 3, true);
        fs::write(src.join("A.jpg"), &jpg).unwrap();
        fs::write(src.join("A_copy.jpg"), &jpg).unwrap();
        let mut scan = scan_folder(&src, true).unwrap();
        detect_exact_duplicates(&mut scan.photos);
        for p in &mut scan.photos {
            p.culling = if p.is_duplicate_secondary {
                CullingState::Keeper
            } else {
                CullingState::Reject
            };
        }
        let report = pack_archive(&src, &scan.photos, &archive, &pack_all_keepers()).unwrap();
        assert_eq!(report.reject_proxy_count, 0);
        for idx in 0..2 {
            assert_eq!(read_archive_entry_bytes(&archive, idx).unwrap().1, jpg);
        }
    }

    #[test]
    fn extracting_makes_a_new_folder_and_cleans_up_after_a_failure() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("src");
        fs::create_dir_all(src.join("day 1")).unwrap();
        let jpg = make_synthetic_jpeg(640, 480, 3, true);
        fs::write(src.join("day 1").join("A.jpg"), &jpg).unwrap();
        let photos = scan_folder(&src, true).unwrap().photos;
        let archive = dir.path().join("My trip.npot");
        pack_archive(&src, &photos, &archive, &pack_all_keepers()).unwrap();

        // A folder with that name may hold anything, so it stays as it is
        let taken = dir.path().join("My trip");
        fs::create_dir(&taken).unwrap();
        let cancel = CancelToken::new();
        let report = extract_next_to_archive(&archive, &cancel, &noop_progress).unwrap();
        assert_eq!(report.output_dir, dir.path().join("My trip (2)"));
        let restored = report.output_dir.join("day 1").join("A.jpg");
        assert_eq!(fs::read(restored).unwrap(), jpg);
        assert_eq!(fs::read_dir(&taken).unwrap().count(), 0);

        cancel.cancel();
        assert!(extract_next_to_archive(&archive, &cancel, &noop_progress).is_err());
        let broken = dir.path().join("broken.npot");
        fs::write(&broken, b"not an archive").unwrap();
        assert!(extract_next_to_archive(&broken, &CancelToken::new(), &noop_progress).is_err());
        assert!(!dir.path().join("My trip (3)").exists());
        assert!(!dir.path().join("broken").exists());
    }

    #[test]
    fn archive_estimate_matches_what_is_really_stored() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("src");
        fs::create_dir_all(&src).unwrap();
        // Rejected with a kept duplicate, kept, rejected with its duplicate, not marked
        for (name, seed) in [
            ("A.jpg", 3),
            ("A_copy.jpg", 3),
            ("B.jpg", 4),
            ("C.jpg", 5),
            ("C_copy.jpg", 5),
            ("D.jpg", 6),
        ] {
            fs::write(src.join(name), make_synthetic_jpeg(640, 480, seed, true)).unwrap();
        }
        let mut photos = scan_folder(&src, true).unwrap().photos;
        detect_exact_duplicates(&mut photos);
        for p in &mut photos {
            p.culling = match p.file_name.as_str() {
                "A_copy.jpg" | "B.jpg" => CullingState::Keeper,
                "D.jpg" => CullingState::Unreviewed,
                _ => CullingState::Reject,
            };
        }

        // (everything full, small copies) -> full, small, left out, duplicates
        for (all, small, expected) in [
            (true, true, [4, 0, 0, 2]),
            (false, true, [2, 2, 0, 2]),
            (false, false, [2, 0, 3, 1]),
        ] {
            let opts = PackOptions {
                archive_rejects_as_proxy: small,
                include_unreviewed_as_keeper: all,
                include_rejects_as_keeper: all,
                ..pack_all_keepers()
            };
            let e = estimate_archive_savings(&photos, &opts);
            let counts = [
                e.full_count,
                e.small_count,
                e.left_out_count,
                e.duplicate_count,
            ];
            assert_eq!(counts, expected);

            let archive = dir.path().join(format!("{all}-{small}.npot"));
            let report = pack_archive(&src, &photos, &archive, &opts).unwrap();
            assert_eq!(report.skipped_rejects, e.left_out_count);
            assert_eq!(report.archived_entries, photos.len() - e.left_out_count);
            if all {
                let entries = read_archive_manifest(&archive).unwrap().entries;
                for (idx, entry) in entries.iter().enumerate() {
                    let original = fs::read(src.join(&entry.rel_path)).unwrap();
                    assert_eq!(read_archive_entry_bytes(&archive, idx).unwrap().1, original);
                }
            }
        }
    }

    #[test]
    fn catalog_forgets_groups_whose_other_photos_are_gone() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("src");
        fs::create_dir_all(&src).unwrap();
        let jpg = make_synthetic_jpeg(64, 48, 3, true);
        fs::write(src.join("A.jpg"), &jpg).unwrap();
        fs::write(src.join("A_copy.jpg"), &jpg).unwrap();
        let mut scan = scan_folder(&src, true).unwrap();
        detect_exact_duplicates(&mut scan.photos);
        let catalog = SessionCatalog::from_photos(&src, &scan.photos);

        fs::remove_file(src.join("A.jpg")).unwrap();
        let mut rescan = scan_folder(&src, true).unwrap();
        assert_eq!(catalog.apply_to_photos(&mut rescan.photos), 1);
        assert_eq!(rescan.photos[0].duplicate_group_id, None);
        assert!(!rescan.photos[0].is_duplicate_secondary);
    }

    #[test]
    fn proxies_of_photos_that_differ_only_by_extension_are_all_kept() {
        let dir = tempdir().unwrap();
        let (src, out) = (dir.path().join("src"), dir.path().join("out"));
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("A.jpg"), make_synthetic_jpeg(64, 48, 1, true)).unwrap();
        fs::write(src.join("A.jpeg"), make_synthetic_jpeg(64, 48, 9, true)).unwrap();
        let scan = scan_folder(&src, true).unwrap();
        export_batch_proxies(
            &scan.photos,
            &out,
            320,
            65,
            false,
            &CancelToken::new(),
            &noop_progress,
        )
        .unwrap();
        assert!(out.join("A.jpg.proxy.jpg").exists());
        assert!(out.join("A.jpeg.proxy.jpg").exists());
    }
}
