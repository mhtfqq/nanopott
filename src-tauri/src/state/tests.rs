use super::*;
use nanopott_core::CopyMethod;
use std::fs;
use std::sync::OnceLock;

/// Settings and catalogs of the tests go to one temporary folder.
fn use_test_data_dir() {
    static DATA: OnceLock<tempfile::TempDir> = OnceLock::new();
    DATA.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        // SAFETY: every test that reads the environment calls this function first.
        unsafe { std::env::set_var("NANOPOTT_DATA_DIR", dir.path()) };
        dir
    });
}

/// Marking a photo used to spawn a Tokio task from the window thread, where no runtime
/// exists, and that panic closed the application.
#[test]
fn decisions_are_saved_from_a_thread_without_a_runtime() {
    let dir = tempfile::tempdir().unwrap();
    use_test_data_dir();
    let photos = dir.path().join("photos");
    fs::create_dir_all(&photos).unwrap();
    fs::write(photos.join("A.jpg"), b"not a real photo").unwrap();

    let previews = ProxyCache::new(dir.path().join("previews")).unwrap();
    let state = SharedState::new(AppConfig::default(), previews);
    let scan = scan_folder(&photos, true).unwrap();
    let id = scan.photos[0].id;
    state
        .session()
        .open_folder(photos.clone(), scan.photos, Vec::new());

    for culling in [CullingState::Reject, CullingState::Keeper] {
        state.session().photo_mut(id).unwrap().culling = culling;
        state.request_save();
    }
    let saved = || {
        let mut rescan = scan_folder(&photos, true).unwrap().photos;
        SessionCatalog::load_for_source(&photos)
            .unwrap()?
            .apply_to_photos(&mut rescan);
        Some(rescan[0].culling)
    };
    for _ in 0..100 {
        if saved() == Some(CullingState::Keeper) {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("the decision was not saved: {:?}", saved());
}

#[test]
fn closing_keeps_the_marks_and_starting_over_clears_them() {
    use_test_data_dir();
    let dir = tempfile::tempdir().unwrap();
    let photos = dir.path().join("photos");
    fs::create_dir_all(&photos).unwrap();
    fs::write(photos.join("A.jpg"), b"not a real photo").unwrap();
    let scan = || scan_folder(&photos, true).unwrap().photos;
    let saved_mark = || {
        let mut rescan = scan();
        SessionCatalog::load_for_source(&photos)
            .unwrap()
            .unwrap()
            .apply_to_photos(&mut rescan);
        rescan[0].culling
    };

    let previews = ProxyCache::new(dir.path().join("previews")).unwrap();
    let state = SharedState::new(AppConfig::default(), previews);
    {
        let mut session = state.session();
        session.open_folder(photos.clone(), scan(), Vec::new());
        session.photos[0].culling = CullingState::Keeper;
        session.config.output_dir = Some(dir.path().join("out"));
    }
    state.request_save();

    let config = state.close_folder().unwrap();
    assert_eq!(config.output_dir, None);
    assert_eq!(config.recent_dirs, std::slice::from_ref(&photos));
    assert!(state.session().source_dir.is_none());
    assert!(state.session().photos.is_empty());
    assert_eq!(saved_mark(), CullingState::Keeper);

    state.start_over(&photos).unwrap();
    assert_eq!(state.session().photos[0].culling, CullingState::Unreviewed);
    assert_eq!(saved_mark(), CullingState::Unreviewed);
    assert!(photos.join("A.jpg").exists());
}

/// The saved marks used to be gone when the disk was full or the file locked.
#[test]
fn starting_over_changes_nothing_when_it_cannot_be_saved() {
    use_test_data_dir();
    let dir = tempfile::tempdir().unwrap();
    let photos = dir.path().join("photos");
    fs::create_dir_all(&photos).unwrap();
    fs::write(photos.join("A.jpg"), b"not a real photo").unwrap();
    let scan = || scan_folder(&photos, true).unwrap().photos;
    let previews = ProxyCache::new(dir.path().join("previews")).unwrap();
    let state = SharedState::new(AppConfig::default(), previews);
    {
        let mut session = state.session();
        session.open_folder(photos.clone(), scan(), Vec::new());
        session.photos[0].culling = CullingState::Keeper;
        session.config.output_dir = Some(dir.path().join("out"));
    }
    // A folder in place of the file: writing it fails
    let catalog = SessionCatalog::catalog_path_for(&photos);
    fs::create_dir_all(&catalog).unwrap();

    assert!(state.start_over(&photos).is_err());
    let session = state.session();
    assert_eq!(session.photos[0].culling, CullingState::Keeper);
    assert!(session.config.output_dir.is_some());
    drop(session);
    fs::remove_dir(&catalog).unwrap();
}

/// Reading the folder without its subfolders used to delete the marks in them.
#[test]
fn marks_in_subfolders_survive_while_subfolders_are_switched_off() {
    use_test_data_dir();
    let dir = tempfile::tempdir().unwrap();
    let photos = dir.path().join("photos");
    fs::create_dir_all(photos.join("day 2")).unwrap();
    fs::write(photos.join("A.jpg"), b"one").unwrap();
    fs::write(photos.join("day 2").join("B.jpg"), b"two").unwrap();
    let previews = ProxyCache::new(dir.path().join("previews")).unwrap();
    let state = SharedState::new(AppConfig::default(), previews.clone());
    let marks = |state: &SharedState| {
        let mut marks: Vec<_> = (state.load_folder(&photos).unwrap().photos.iter())
            .map(|p| (p.rel_path.clone(), p.culling))
            .collect();
        marks.sort_by(|a, b| a.0.cmp(&b.0));
        marks
    };
    let a = ("A.jpg".to_string(), CullingState::Keeper);
    let b = ("day 2/B.jpg".to_string(), CullingState::Keeper);

    state.load_folder(&photos).unwrap();
    for photo in &mut state.session().photos {
        photo.culling = CullingState::Keeper;
    }
    state.request_save();
    state.session().config.recursive_scan = false;
    assert_eq!(marks(&state), std::slice::from_ref(&a));
    assert_eq!(marks(&state), std::slice::from_ref(&a));
    // Starting over is about the photos on the screen
    state.start_over(&photos).unwrap();
    state.save_now();

    // After a restart with subfolders
    let state = SharedState::new(AppConfig::default(), previews);
    let unmarked = ("A.jpg".to_string(), CullingState::Unreviewed);
    assert_eq!(marks(&state), [unmarked, b]);
}

#[test]
fn a_damaged_list_of_marks_is_set_aside() {
    use_test_data_dir();
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("A.jpg"), b"one").unwrap();
    let catalog = SessionCatalog::catalog_path_for(dir.path());
    fs::create_dir_all(catalog.parent().unwrap()).unwrap();
    fs::write(&catalog, b"damaged").unwrap();
    let previews = ProxyCache::new(dir.path().join("previews")).unwrap();
    let state = SharedState::new(AppConfig::default(), previews);
    assert_eq!(state.load_folder(dir.path()).unwrap().photos.len(), 1);
    let aside = catalog.with_extension("damaged");
    assert_eq!(fs::read(aside).unwrap(), b"damaged");
}

#[test]
fn a_new_operation_does_not_revive_a_stopped_one() {
    let dir = tempfile::tempdir().unwrap();
    let previews = ProxyCache::new(dir.path().join("previews")).unwrap();
    let state = SharedState::new(AppConfig::default(), previews);
    let first = state.begin_operation();
    state.cancel_operations();
    let second = state.begin_operation();
    assert!(first.is_cancelled() && !second.is_cancelled());
}

#[test]
fn exit_waits_for_running_work_to_clean_up() {
    let dir = tempfile::tempdir().unwrap();
    let previews = ProxyCache::new(dir.path().join("previews")).unwrap();
    let state = SharedState::new(AppConfig::default(), previews);
    state.stop_operations();

    let operation = state.begin_operation();
    assert!(!operation.is_cancelled());
    let unfinished = dir.path().join("trip.npot.tmp");
    fs::write(&unfinished, b"half").unwrap();
    let file = unfinished.clone();
    let work = thread::spawn(move || {
        while !operation.is_cancelled() {
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(Duration::from_millis(100));
        fs::remove_file(file).unwrap();
    });
    state.stop_operations();
    assert!(!unfinished.exists());
    work.join().unwrap();
}

#[test]
fn reading_the_folder_again_keeps_marks_and_undo() {
    let dir = tempfile::tempdir().unwrap();
    let photos = dir.path().join("photos");
    fs::create_dir_all(&photos).unwrap();
    fs::write(photos.join("A.jpg"), b"first").unwrap();
    fs::write(photos.join("B.jpg"), b"second").unwrap();

    let previews = ProxyCache::new(dir.path().join("previews")).unwrap();
    let state = SharedState::new(AppConfig::default(), previews);
    let mut session = state.session();
    session.open_folder(
        photos.clone(),
        scan_folder(&photos, true).unwrap().photos,
        Vec::new(),
    );
    for photo in &mut session.photos {
        photo.culling = match photo.rel_path.as_str() {
            "A.jpg" => CullingState::Keeper,
            _ => CullingState::Reject,
        };
    }
    let photo_id = session.photos[0].id;
    session.undo_stack.push(CopyActionRecord {
        photo_id,
        source_path: photos.join("A.jpg"),
        dest_path: dir.path().join("A.jpg"),
        method: CopyMethod::FullCopy,
        bytes: 5,
        created_new_file: true,
    });

    fs::write(photos.join("A.jpg"), b"first, edited").unwrap();
    fs::write(photos.join("C.jpg"), b"third").unwrap();
    session.open_folder(
        photos.clone(),
        scan_folder(&photos, true).unwrap().photos,
        Vec::new(),
    );
    assert_eq!(session.photos.len(), 3);
    for photo in &session.photos {
        let expected = match photo.rel_path.as_str() {
            "A.jpg" => CullingState::Keeper,
            "B.jpg" => CullingState::Reject,
            _ => CullingState::Unreviewed,
        };
        assert_eq!(photo.culling, expected, "{}", photo.rel_path);
    }
    assert_eq!(session.undo_stack.len(), 1);

    session.open_folder(dir.path().to_path_buf(), Vec::new(), Vec::new());
    assert!(session.undo_stack.is_empty());
}
