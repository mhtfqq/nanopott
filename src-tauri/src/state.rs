use nanopott_core::{
    AppConfig, ArchiveCache, CancelToken, CatalogRecord, CopyActionRecord, CullingState,
    PhotoEntry, ProxyCache, Result, ScanResult, SessionCatalog, scan_folder, scan_folder_again,
};
use std::collections::HashMap;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Quick key presses within this window are saved together.
const SAVE_DELAY: Duration = Duration::from_millis(400);
/// Work is checked for a stop between photos, so it normally ends much sooner.
const STOP_TIMEOUT: Duration = Duration::from_secs(10);

pub struct SessionData {
    pub config: AppConfig,
    pub source_dir: Option<PathBuf>,
    pub photos: Vec<PhotoEntry>,
    photo_index: HashMap<u64, usize>,
    /// Saved marks of photos that the last scan did not look at, such as those in subfolders
    out_of_sight: Vec<CatalogRecord>,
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
    fn open_folder(
        &mut self,
        source_dir: PathBuf,
        mut photos: Vec<PhotoEntry>,
        out_of_sight: Vec<CatalogRecord>,
    ) {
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
        self.out_of_sight = out_of_sight;
        self.config.remember_source(&source_dir);
        self.source_dir = Some(source_dir);
    }

    /// Forgets the open folder and the copy folder, which belonged to that piece of work.
    fn clear(&mut self) {
        self.source_dir = None;
        self.photos.clear();
        self.photo_index.clear();
        self.out_of_sight.clear();
        self.undo_stack.clear();
        self.active_archive_path = None;
        self.config.output_dir = None;
    }

    fn catalog(&self) -> Option<SessionCatalog> {
        let dir = self.source_dir.as_ref()?;
        Some(catalog_of(dir, &self.photos, &self.out_of_sight))
    }

    /// Whether the user decided anything that would be missed.
    fn has_marks(&self) -> bool {
        self.photos
            .iter()
            .any(|p| p.culling != CullingState::Unreviewed || p.copied_to_output)
    }
}

fn catalog_of(dir: &Path, photos: &[PhotoEntry], out_of_sight: &[CatalogRecord]) -> SessionCatalog {
    let mut catalog = SessionCatalog::from_photos(dir, photos);
    catalog.records.extend_from_slice(out_of_sight);
    catalog
}

#[derive(Clone)]
pub struct SharedState {
    session: Arc<Mutex<SessionData>>,
    saver: Arc<CatalogSaver>,
    running: Running,
    pub previews: ProxyCache,
    pub archives: Arc<ArchiveCache>,
}

/// The stop buttons of everything that is running. Each operation has its own, so starting one
/// can never revive another that was just stopped.
type Running = Arc<Mutex<Vec<(u64, CancelToken)>>>;

/// A long operation that the user can stop. It counts as running until this is dropped.
pub struct Operation {
    id: u64,
    cancel: CancelToken,
    running: Running,
}

impl Deref for Operation {
    type Target = CancelToken;

    fn deref(&self) -> &CancelToken {
        &self.cancel
    }
}

impl Drop for Operation {
    fn drop(&mut self) {
        lock(&self.running).retain(|(id, _)| *id != self.id);
    }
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
                out_of_sight: Vec::new(),
                undo_stack: Vec::new(),
                active_archive_path: None,
            })),
            saver: Arc::default(),
            running: Arc::default(),
            previews,
            archives: Arc::default(),
        };
        let background = state.clone();
        thread::spawn(move || background.save_loop());
        state
    }

    pub fn session(&self) -> MutexGuard<'_, SessionData> {
        lock(&self.session)
    }

    /// Starts a cancellable operation; keep the result until the work is done.
    pub fn begin_operation(&self) -> Operation {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let cancel = CancelToken::new();
        lock(&self.running).push((id, cancel.clone()));
        Operation {
            id,
            cancel,
            running: self.running.clone(),
        }
    }

    pub fn cancel_operations(&self) {
        for (_, cancel) in lock(&self.running).iter() {
            cancel.cancel();
        }
    }

    /// Stops running work and gives it time to remove its unfinished files; used on exit.
    pub fn stop_operations(&self) {
        let started = Instant::now();
        while !lock(&self.running).is_empty() && started.elapsed() < STOP_TIMEOUT {
            self.cancel_operations();
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Asks the background thread to save the culling decisions. Never blocks, and works from
    /// any thread, including the window thread.
    pub fn request_save(&self) {
        self.saver.unsaved.store(true, Ordering::SeqCst);
        *lock(&self.saver.requested) = true;
        self.saver.wake.notify_one();
    }

    /// Saves pending decisions right now; used on exit.
    pub fn save_now(&self) {
        if let Err(err) = self.try_save() {
            eprintln!("Could not save the session catalog: {err}");
        }
    }

    /// Before another folder takes the place of this one. An error keeps it open, unless there is
    /// nothing to lose.
    fn save_before_leaving(&self) -> Result<()> {
        self.try_save().or_else(|err| {
            if self.session().has_marks() {
                Err(err)
            } else {
                Ok(())
            }
        })
    }

    /// Reads a folder and shows it with everything that is known about its photos. Used for
    /// opening a folder and for reading the open one again.
    pub fn load_folder(&self, path: &Path) -> Result<ScanResult> {
        let (recursive, known) = {
            let session = self.session();
            let same_folder = session.source_dir.as_deref() == Some(path);
            let known = same_folder.then(|| session.photos.clone());
            (session.config.recursive_scan, known.unwrap_or_default())
        };
        let mut scan = scan_folder_again(path, recursive, &known)?;
        drop(known);
        // Marks made while the scan was running belong to the folder that is still open
        let same_folder = self.session().source_dir.as_ref() == Some(&scan.source_dir);
        let known = if same_folder {
            // Saving may fail, but the session knows the marks as well
            self.save_now();
            self.session().catalog()
        } else {
            self.save_before_leaving()?;
            SessionCatalog::load_for_source(&scan.source_dir)?
        };
        let mut out_of_sight = Vec::new();
        if let Some(known) = known {
            scan.restored_from_catalog = known.apply_to_photos(&mut scan.photos);
            out_of_sight = known.records_out_of_sight(&scan, recursive);
        }
        {
            let mut session = self.session();
            let photos = std::mem::take(&mut scan.photos);
            session.open_folder(scan.source_dir.clone(), photos, out_of_sight);
            scan.photos.clone_from(&session.photos);
            // Only the "last folder" shortcut depends on this, so a failure is not worth an error
            let _ = session.config.save_default();
        }
        self.request_save();
        Ok(scan)
    }

    /// Closes the open folder. Its marks are saved first, and it stays open when that fails.
    pub fn close_folder(&self) -> Result<AppConfig> {
        self.save_before_leaving()?;
        let mut session = self.session();
        let config = AppConfig {
            output_dir: None,
            ..session.config.clone()
        };
        config.save_default()?;
        session.clear();
        Ok(config)
    }

    /// Opens a folder as if for the first time: the marks and search results of the photos that it
    /// shows are forgotten. They are forgotten on the disk first, and nothing at all changes when
    /// that fails.
    pub fn start_over(&self, path: &Path) -> Result<ScanResult> {
        let recursive = self.session().config.recursive_scan;
        let scan = scan_folder(path, recursive)?;
        self.save_before_leaving()?;
        let out_of_sight = SessionCatalog::load_for_source(&scan.source_dir)?
            .map(|known| known.records_out_of_sight(&scan, recursive))
            .unwrap_or_default();

        // No other save may come between the new file and the new session
        let _writing = lock(&self.saver.writing);
        catalog_of(&scan.source_dir, &scan.photos, &out_of_sight)
            .save_for_source(&scan.source_dir)?;
        let mut session = self.session();
        session.clear();
        session.open_folder(scan.source_dir.clone(), scan.photos.clone(), out_of_sight);
        self.saver.unsaved.store(false, Ordering::SeqCst);
        // As after any other scan, only shortcuts depend on this
        let _ = session.config.save_default();
        Ok(scan)
    }

    fn try_save(&self) -> Result<()> {
        let _writing = lock(&self.saver.writing);
        if !self.saver.unsaved.swap(false, Ordering::SeqCst) {
            return Ok(());
        }
        let Some(catalog) = self.session().catalog() else {
            return Ok(());
        };
        catalog
            .save_for_source(Path::new(&catalog.source_dir))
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
mod tests;
