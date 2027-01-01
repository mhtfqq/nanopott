use nanopott_core::{
    AppConfig, CancelToken, CopyActionRecord, CullingState, PhotoEntry, ProxyCache, Result,
    SessionCatalog,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

/// Quick key presses within this window are saved together.
const SAVE_DELAY: Duration = Duration::from_millis(400);

pub struct SessionData {
    pub config: AppConfig,
    pub source_dir: Option<PathBuf>,
    pub photos: Vec<PhotoEntry>,
    photo_index: HashMap<u64, usize>,
    pub undo_stack: Vec<CopyActionRecord>,
    pub active_archive_path: Option<PathBuf>,
}

impl SessionData {
    pub fn photo(&self, id: u64) -> Option<&PhotoEntry> {
        self.photo_index.get(&id).map(|&i| &self.photos[i])
    }

    pub fn photo_mut(&mut self, id: u64) -> Option<&mut PhotoEntry> {
        self.photo_index.get(&id).map(|&i| &mut self.photos[i])
    }

    /// Shows the photos of a folder. Reading the open folder again keeps the undo steps, and
    /// photos that were edited meanwhile keep their mark.
    pub fn open_folder(&mut self, source_dir: PathBuf, mut photos: Vec<PhotoEntry>) {
        if self.source_dir.as_ref() == Some(&source_dir) {
            let marks: HashMap<&str, CullingState> = self
                .photos
                .iter()
                .map(|p| (p.rel_path.as_str(), p.culling))
                .collect();
            for photo in &mut photos {
                if let Some(&culling) = marks.get(photo.rel_path.as_str()) {
                    photo.culling = culling;
                }
            }
        } else {
            self.undo_stack.clear();
        }
        self.photo_index = photos.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        self.photos = photos;
        self.config.remember_source(&source_dir);
        self.source_dir = Some(source_dir);
    }

    /// Forgets the open folder and the copy folder, which belonged to that piece of work.
    fn clear(&mut self) {
        self.source_dir = None;
        self.photos.clear();
        self.photo_index.clear();
        self.undo_stack.clear();
        self.active_archive_path = None;
        self.config.output_dir = None;
    }
}

#[derive(Clone)]
pub struct SharedState {
    session: Arc<Mutex<SessionData>>,
    saver: Arc<CatalogSaver>,
    pub previews: ProxyCache,
    pub cancel: CancelToken,
}

#[derive(Default)]
struct CatalogSaver {
    /// Set while the session holds decisions that are not on disk yet
    unsaved: AtomicBool,
    requested: Mutex<bool>,
    wake: Condvar,
    /// One writer at a time, so an older snapshot can never replace a newer one
    writing: Mutex<()>,
}

impl SharedState {
    pub fn new(config: AppConfig, previews: ProxyCache) -> Self {
        let state = Self {
            session: Arc::new(Mutex::new(SessionData {
                config,
                source_dir: None,
                photos: Vec::new(),
                photo_index: HashMap::new(),
                undo_stack: Vec::new(),
                active_archive_path: None,
            })),
            saver: Arc::default(),
            previews,
            cancel: CancelToken::new(),
        };
        let background = state.clone();
        thread::spawn(move || background.save_loop());
        state
    }

    pub fn session(&self) -> MutexGuard<'_, SessionData> {
        lock(&self.session)
    }

    /// Starts a cancellable operation and returns its token.
    pub fn begin_operation(&self) -> CancelToken {
        self.cancel.reset();
        self.cancel.clone()
    }

    /// Asks the background thread to save the culling decisions. Never blocks, and works from
    /// any thread, including the window thread.
    pub fn request_save(&self) {
        self.saver.unsaved.store(true, Ordering::SeqCst);
        *lock(&self.saver.requested) = true;
        self.saver.wake.notify_one();
    }

    /// Saves pending decisions right now; used before switching folders and on exit.
    pub fn save_now(&self) {
        if let Err(err) = self.try_save() {
            eprintln!("Could not save the session catalog: {err}");
        }
    }

    /// Closes the open folder. Its marks are saved first, and it stays open when that fails.
    pub fn close_folder(&self) -> Result<AppConfig> {
        self.try_save()?;
        let mut session = self.session();
        session.clear();
        session.config.save_default()?;
        Ok(session.config.clone())
    }

    /// Opens a folder as if for the first time: saved marks and search results are replaced.
    pub fn start_over(&self, source_dir: PathBuf, photos: Vec<PhotoEntry>) -> Result<()> {
        {
            let mut session = self.session();
            session.clear();
            session.open_folder(source_dir, photos);
            session.config.save_default()?;
        }
        self.saver.unsaved.store(true, Ordering::SeqCst);
        self.try_save()
    }

    fn try_save(&self) -> Result<()> {
        let _writing = lock(&self.saver.writing);
        if !self.saver.unsaved.swap(false, Ordering::SeqCst) {
            return Ok(());
        }
        let (dir, catalog) = {
            let session = self.session();
            let Some(dir) = session.source_dir.clone() else {
                return Ok(());
            };
            let catalog = SessionCatalog::from_photos(&dir, &session.photos);
            (dir, catalog)
        };
        catalog
            .save_for_source(&dir)
            .inspect_err(|_| self.saver.unsaved.store(true, Ordering::SeqCst))?;
        Ok(())
    }

    fn save_loop(&self) {
        loop {
            let mut requested = lock(&self.saver.requested);
            while !*requested {
                requested = self
                    .saver
                    .wake
                    .wait(requested)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            *requested = false;
            drop(requested);
            thread::sleep(SAVE_DELAY);
            self.save_now();
        }
    }
}

/// A panic elsewhere must not lock the user out of the whole session.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nanopott_core::{CopyMethod, CullingState, scan_folder};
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
        state.session().open_folder(photos.clone(), scan.photos);

        for culling in [CullingState::Reject, CullingState::Keeper] {
            state.session().photo_mut(id).unwrap().culling = culling;
            state.request_save();
        }
        let saved = || {
            let mut rescan = scan_folder(&photos, true).unwrap().photos;
            SessionCatalog::load_for_source(&photos)?.apply_to_photos(&mut rescan);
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
                .apply_to_photos(&mut rescan);
            rescan[0].culling
        };

        let previews = ProxyCache::new(dir.path().join("previews")).unwrap();
        let state = SharedState::new(AppConfig::default(), previews);
        {
            let mut session = state.session();
            session.open_folder(photos.clone(), scan());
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

        state.start_over(photos.clone(), scan()).unwrap();
        assert_eq!(state.session().photos[0].culling, CullingState::Unreviewed);
        assert_eq!(saved_mark(), CullingState::Unreviewed);
        assert!(photos.join("A.jpg").exists());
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
        session.open_folder(photos.clone(), scan_folder(&photos, true).unwrap().photos);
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
        session.open_folder(photos.clone(), scan_folder(&photos, true).unwrap().photos);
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

        session.open_folder(dir.path().to_path_buf(), Vec::new());
        assert!(session.undo_stack.is_empty());
    }
}
