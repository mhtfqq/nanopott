//! Commands called by the UI. All of them are `async`, which keeps file and image work off the
//! window thread.

use crate::file_menu;
use crate::launch::{Launch, LaunchRequest};
use crate::state::SharedState;
use nanopott_core::{
    AppConfig, ArchiveManifest, ArchiveSavingsEstimate, BatchProxyReport, BurstReport,
    CopyActionRecord, CopyMethod, CullingState, DedupReport, FsCapabilityProbe, NanopottError,
    PackOptions, PackReport, PhotoEntry, ProgressUpdate, RestoreReport, ScanResult, SessionCatalog,
    SingleExtractReport, VerifyReport, copy_photo_to_output, detect_bursts_with_progress,
    detect_exact_duplicates_with_progress, estimate_archive_savings, export_batch_proxies,
    extract_next_to_archive, extract_single_entry, pack_archive_with_progress,
    probe_filesystem_capability, read_archive_manifest, restore_archive_with_progress, scan_folder,
    undo_copy_action, verify_archive_with_progress,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, State};

type CommandResult<T> = Result<T, String>;

const NO_OUTPUT_DIR: &str = "Choose an output folder first";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PhotoUpdateDelta {
    id: u64,
    blake3_hash: Option<String>,
    dhash: Option<u64>,
    sharpness: Option<f32>,
    highlight_clip_pct: Option<f32>,
    shadow_clip_pct: Option<f32>,
    burst_group_id: Option<u32>,
    is_burst_best: bool,
    duplicate_group_id: Option<u32>,
    is_duplicate_secondary: bool,
    culling: CullingState,
    copied_to_output: bool,
    copied_dest_path: Option<PathBuf>,
    copied_method: Option<CopyMethod>,
}

impl From<&PhotoEntry> for PhotoUpdateDelta {
    fn from(p: &PhotoEntry) -> Self {
        Self {
            id: p.id,
            blake3_hash: p.blake3_hash.clone(),
            dhash: p.dhash,
            sharpness: p.sharpness,
            highlight_clip_pct: p.highlight_clip_pct,
            shadow_clip_pct: p.shadow_clip_pct,
            burst_group_id: p.burst_group_id,
            is_burst_best: p.is_burst_best,
            duplicate_group_id: p.duplicate_group_id,
            is_duplicate_secondary: p.is_duplicate_secondary,
            culling: p.culling,
            copied_to_output: p.copied_to_output,
            copied_dest_path: p.copied_dest_path.clone(),
            copied_method: p.copied_method,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AnalysisResponse<R> {
    report: R,
    updates: Vec<PhotoUpdateDelta>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SingleBurstCullResponse {
    updates: Vec<PhotoUpdateDelta>,
    copied_record: Option<CopyActionRecord>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UndoResponse {
    photo_id: u64,
    dest_path: PathBuf,
    removed_file: bool,
}

/// Runs slow work on a blocking thread; a panic there becomes an error message in the UI.
async fn blocking<T, F>(work: F) -> CommandResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, NanopottError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| format!("Unexpected internal error: {e}"))?
        .map_err(|e| e.to_string())
}

fn progress_to(app: AppHandle) -> impl Fn(ProgressUpdate) + Send + Sync {
    move |update| {
        let _ = app.emit("nanopott://progress", update);
    }
}

/// Applies `change` to every photo of the session, saves, and returns the photos that differ.
fn update_photos(
    state: &SharedState,
    mut change: impl FnMut(&mut PhotoEntry),
) -> Vec<PhotoUpdateDelta> {
    let updates = state
        .session()
        .photos
        .iter_mut()
        .filter_map(|p| {
            let before = PhotoUpdateDelta::from(&*p);
            change(p);
            let after = PhotoUpdateDelta::from(&*p);
            (before != after).then_some(after)
        })
        .collect();
    state.request_save();
    updates
}

/// Copies one photo to the output folder and records it for undo.
async fn copy_to_output(state: &SharedState, photo_id: u64) -> CommandResult<CopyActionRecord> {
    let (source, output, strategy, collision) = {
        let session = state.session();
        let photo = session
            .photo(photo_id)
            .ok_or("This photo is no longer in the open folder")?;
        (
            photo.path.clone(),
            session.config.output_dir.clone().ok_or(NO_OUTPUT_DIR)?,
            session.config.copy_strategy,
            session.config.collision_policy,
        )
    };
    let record =
        blocking(move || copy_photo_to_output(photo_id, &source, &output, strategy, collision))
            .await?;

    let mut session = state.session();
    if let Some(photo) = session.photo_mut(photo_id) {
        photo.copied_to_output = true;
        photo.copied_dest_path = Some(record.dest_path.clone());
        photo.copied_method = Some(record.method);
        if photo.culling == CullingState::Unreviewed {
            photo.culling = CullingState::Keeper;
        }
        session.undo_stack.push(record.clone());
    }
    drop(session);
    state.request_save();
    Ok(record)
}

#[tauri::command]
pub async fn cancel_active_operation(state: State<'_, SharedState>) -> CommandResult<()> {
    state.cancel.cancel();
    Ok(())
}

#[tauri::command]
pub async fn get_config(state: State<'_, SharedState>) -> CommandResult<AppConfig> {
    Ok(state.session().config.clone())
}

#[tauri::command]
pub async fn save_config(
    state: State<'_, SharedState>,
    mut config: AppConfig,
) -> CommandResult<AppConfig> {
    {
        let session = state.session();
        config.last_source_dir = session.config.last_source_dir.clone();
        config.recent_dirs = session.config.recent_dirs.clone();
    }
    config.save_default().map_err(|e| e.to_string())?;
    state.session().config = config.clone();
    Ok(config)
}

#[tauri::command]
pub async fn set_output_dir(
    state: State<'_, SharedState>,
    path: PathBuf,
) -> CommandResult<AppConfig> {
    let mut config = state.session().config.clone();
    config.output_dir = Some(path.clone());
    let config = blocking(move || {
        std::fs::create_dir_all(&path)?;
        config.save_default()?;
        Ok(config)
    })
    .await?;
    state.session().config = config.clone();
    Ok(config)
}

#[tauri::command]
pub async fn probe_copy_capability(
    source_dir: PathBuf,
    output_dir: PathBuf,
) -> CommandResult<FsCapabilityProbe> {
    blocking(move || Ok(probe_filesystem_capability(&source_dir, &output_dir))).await
}

#[tauri::command]
pub async fn scan_source_folder(
    state: State<'_, SharedState>,
    path: PathBuf,
) -> CommandResult<ScanResult> {
    let state = state.inner().clone();
    blocking(move || {
        let recursive = state.session().config.recursive_scan;
        let mut scan = scan_folder(&path, recursive)?;
        // Marks made while the scan was running belong to the folder that is still open
        state.save_now();
        if let Some(catalog) = SessionCatalog::load_for_source(&scan.source_dir) {
            scan.restored_from_catalog = catalog.apply_to_photos(&mut scan.photos);
        }
        let mut session = state.session();
        session.open_folder(scan.source_dir.clone(), scan.photos);
        scan.photos = session.photos.clone();
        // Only the "last folder" shortcut depends on this, so a failure is not worth an error
        let _ = session.config.save_default();
        drop(session);
        state.request_save();
        Ok(scan)
    })
    .await
}

/// Closes the open folder, so the next one starts on a clean page. Its marks stay saved.
#[tauri::command]
pub async fn close_folder(state: State<'_, SharedState>) -> CommandResult<AppConfig> {
    let state = state.inner().clone();
    blocking(move || state.close_folder()).await
}

/// Reads a folder again and forgets its marks and search results. No photo file is changed.
#[tauri::command]
pub async fn start_folder_over(
    state: State<'_, SharedState>,
    path: PathBuf,
) -> CommandResult<ScanResult> {
    let state = state.inner().clone();
    blocking(move || {
        let recursive = state.session().config.recursive_scan;
        let scan = scan_folder(&path, recursive)?;
        state.start_over(scan.source_dir.clone(), scan.photos.clone())?;
        Ok(scan)
    })
    .await
}

#[tauri::command]
pub async fn run_dedup(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> CommandResult<AnalysisResponse<DedupReport>> {
    let state = state.inner().clone();
    let cancel = state.begin_operation();
    blocking(move || {
        let mut photos = state.session().photos.clone();
        let report =
            detect_exact_duplicates_with_progress(&mut photos, &cancel, &progress_to(app))?;
        let analysed = by_id(photos);
        let updates = update_photos(&state, |p| {
            if let Some(new) = analysed.get(&p.id) {
                p.blake3_hash.clone_from(&new.blake3_hash);
                p.duplicate_group_id = new.duplicate_group_id;
                p.is_duplicate_secondary = new.is_duplicate_secondary;
            }
        });
        Ok(AnalysisResponse { report, updates })
    })
    .await
}

#[tauri::command]
pub async fn run_burst_detection(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> CommandResult<AnalysisResponse<BurstReport>> {
    let state = state.inner().clone();
    let cancel = state.begin_operation();
    blocking(move || {
        let (mut photos, gap_secs, max_dhash) = {
            let session = state.session();
            (
                session.photos.clone(),
                session.config.burst_max_gap_secs,
                session.config.burst_max_dhash_distance,
            )
        };
        let report = detect_bursts_with_progress(
            &mut photos,
            gap_secs,
            max_dhash,
            &cancel,
            &progress_to(app),
        )?;
        let analysed = by_id(photos);
        let updates = update_photos(&state, |p| {
            if let Some(new) = analysed.get(&p.id) {
                p.dhash = new.dhash;
                p.sharpness = new.sharpness;
                p.scored_from_preview = new.scored_from_preview;
                p.highlight_clip_pct = new.highlight_clip_pct;
                p.shadow_clip_pct = new.shadow_clip_pct;
                p.burst_group_id = new.burst_group_id;
                p.is_burst_best = new.is_burst_best;
            }
        });
        Ok(AnalysisResponse { report, updates })
    })
    .await
}

fn by_id(photos: Vec<PhotoEntry>) -> std::collections::HashMap<u64, PhotoEntry> {
    photos.into_iter().map(|p| (p.id, p)).collect()
}

#[tauri::command]
pub async fn set_photo_culling(
    state: State<'_, SharedState>,
    photo_ids: Vec<u64>,
    culling: CullingState,
) -> CommandResult<usize> {
    let mut changed = 0;
    {
        let mut session = state.session();
        for id in photo_ids {
            if let Some(photo) = session.photo_mut(id) {
                photo.culling = culling;
                changed += 1;
            }
        }
    }
    state.request_save();
    Ok(changed)
}

#[tauri::command]
pub async fn auto_cull_bursts(
    state: State<'_, SharedState>,
) -> CommandResult<Vec<PhotoUpdateDelta>> {
    let updates = {
        let mut session = state.session();
        nanopott_core::auto_cull_bursts(&mut session.photos)
            .into_iter()
            .filter_map(|id| session.photo(id).map(PhotoUpdateDelta::from))
            .collect()
    };
    state.request_save();
    Ok(updates)
}

#[tauri::command]
pub async fn cull_single_burst(
    state: State<'_, SharedState>,
    group_id: u32,
    copy_best_to_output: bool,
) -> CommandResult<SingleBurstCullResponse> {
    let best = state
        .session()
        .photos
        .iter()
        .find(|p| p.burst_group_id == Some(group_id) && p.is_burst_best)
        .map(|p| p.id)
        .ok_or("This burst no longer exists; scan for bursts again")?;

    // Copy first: when it fails, no frame has been marked as reject yet
    let copied_record = if copy_best_to_output {
        Some(copy_to_output(state.inner(), best).await?)
    } else {
        None
    };
    update_photos(state.inner(), |p| {
        if p.burst_group_id == Some(group_id) {
            p.culling = if p.id == best {
                CullingState::Keeper
            } else {
                CullingState::Reject
            };
        }
    });
    let updates = state
        .session()
        .photos
        .iter()
        .filter(|p| p.burst_group_id == Some(group_id))
        .map(PhotoUpdateDelta::from)
        .collect();
    Ok(SingleBurstCullResponse {
        updates,
        copied_record,
    })
}

#[tauri::command]
pub async fn auto_reject_duplicates(
    state: State<'_, SharedState>,
) -> CommandResult<Vec<PhotoUpdateDelta>> {
    let mut photos = state.session().photos.clone();
    nanopott_core::reject_duplicate_copies(&mut photos);
    let marks = by_id(photos);
    Ok(update_photos(state.inner(), |p| {
        if let Some(new) = marks.get(&p.id) {
            p.culling = new.culling;
        }
    }))
}

/// Which photos get a small copy.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhotoChoice {
    /// Every photo, extra copies of the same file included
    All,
    Kept,
    /// The sharpest photo of every group of similar shots
    BestSimilar,
    /// The first file of every group of duplicates
    BestDuplicates,
}

impl PhotoChoice {
    fn includes(self, photo: &PhotoEntry) -> bool {
        match self {
            Self::All => true,
            Self::Kept => photo.culling == CullingState::Keeper,
            Self::BestSimilar => photo.burst_group_id.is_some() && photo.is_burst_best,
            Self::BestDuplicates => {
                photo.duplicate_group_id.is_some() && !photo.is_duplicate_secondary
            }
        }
    }
}

#[tauri::command]
pub async fn export_proxies_batch(
    app: AppHandle,
    state: State<'_, SharedState>,
    output_dir: PathBuf,
    which: PhotoChoice,
) -> CommandResult<BatchProxyReport> {
    let state = state.inner().clone();
    let cancel = state.begin_operation();
    blocking(move || {
        let (photos, max_dimension, quality) = {
            let session = state.session();
            (
                session.photos.clone(),
                session.config.proxy_max_dimension,
                session.config.proxy_quality,
            )
        };
        let photos: Vec<_> = photos.into_iter().filter(|p| which.includes(p)).collect();
        export_batch_proxies(
            &photos,
            &output_dir,
            max_dimension,
            quality,
            false,
            &cancel,
            &progress_to(app),
        )
    })
    .await
}

#[tauri::command]
pub async fn warm_thumbnails_cache(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> CommandResult<usize> {
    let state = state.inner().clone();
    let cancel = state.begin_operation();
    blocking(move || {
        let photos = state.session().photos.clone();
        state
            .previews
            .warm_thumbnails(&photos, &cancel, &progress_to(app))
    })
    .await
}

#[tauri::command]
pub async fn copy_photo_m(
    state: State<'_, SharedState>,
    photo_id: u64,
) -> CommandResult<CopyActionRecord> {
    copy_to_output(state.inner(), photo_id).await
}

#[tauri::command]
pub async fn undo_last_copy(state: State<'_, SharedState>) -> CommandResult<UndoResponse> {
    let record = state.session().undo_stack.pop().ok_or("Nothing to undo")?;
    let undo = record.clone();
    let removed_file = match blocking(move || undo_copy_action(&undo)).await {
        Ok(removed) => removed,
        Err(err) => {
            // Keep the step, so that undo can be tried again
            state.session().undo_stack.push(record);
            return Err(err);
        }
    };

    if removed_file {
        if let Some(photo) = state.session().photo_mut(record.photo_id) {
            photo.copied_to_output = false;
            photo.copied_dest_path = None;
            photo.copied_method = None;
        }
        state.request_save();
    }
    Ok(UndoResponse {
        photo_id: record.photo_id,
        dest_path: record.dest_path,
        removed_file,
    })
}

#[tauri::command]
pub async fn estimate_savings(
    state: State<'_, SharedState>,
    opts: PackOptions,
) -> CommandResult<ArchiveSavingsEstimate> {
    Ok(estimate_archive_savings(&state.session().photos, &opts))
}

#[tauri::command]
pub async fn pack_npot_archive(
    app: AppHandle,
    state: State<'_, SharedState>,
    archive_path: PathBuf,
    opts: PackOptions,
) -> CommandResult<PackReport> {
    let state = state.inner().clone();
    let (source, photos) = {
        let session = state.session();
        let source = session
            .source_dir
            .clone()
            .ok_or("Open a photo folder first")?;
        (source, session.photos.clone())
    };
    let cancel = state.begin_operation();
    blocking(move || {
        let report = pack_archive_with_progress(
            &source,
            &photos,
            &archive_path,
            &opts,
            &cancel,
            &progress_to(app),
        )?;
        state.session().active_archive_path = Some(archive_path);
        Ok(report)
    })
    .await
}

#[tauri::command]
pub async fn inspect_npot_archive(
    state: State<'_, SharedState>,
    archive_path: PathBuf,
) -> CommandResult<ArchiveManifest> {
    let state = state.inner().clone();
    blocking(move || {
        let manifest = read_archive_manifest(&archive_path)?;
        state.session().active_archive_path = Some(archive_path);
        Ok(manifest)
    })
    .await
}

#[tauri::command]
pub async fn extract_npot_entry(
    archive_path: PathBuf,
    entry_index: usize,
    output_dir: PathBuf,
) -> CommandResult<SingleExtractReport> {
    blocking(move || extract_single_entry(&archive_path, entry_index, &output_dir)).await
}

#[tauri::command]
pub async fn verify_npot_archive(
    app: AppHandle,
    state: State<'_, SharedState>,
    archive_path: PathBuf,
) -> CommandResult<VerifyReport> {
    let cancel = state.begin_operation();
    blocking(move || verify_archive_with_progress(&archive_path, &cancel, &progress_to(app))).await
}

#[tauri::command]
pub async fn restore_npot_archive(
    app: AppHandle,
    state: State<'_, SharedState>,
    archive_path: PathBuf,
    output_dir: PathBuf,
    keepers_only: bool,
) -> CommandResult<RestoreReport> {
    let cancel = state.begin_operation();
    blocking(move || {
        restore_archive_with_progress(
            &archive_path,
            &output_dir,
            keepers_only,
            &cancel,
            &progress_to(app),
        )
    })
    .await
}

#[tauri::command]
pub fn launch_request(launch: State<'_, Launch>) -> LaunchRequest {
    launch.request.clone()
}

/// Extracts the archive that Explorer asked for into a new folder next to it.
#[tauri::command]
pub async fn extract_launched_archive(
    app: AppHandle,
    state: State<'_, SharedState>,
    launch: State<'_, Launch>,
) -> CommandResult<RestoreReport> {
    let LaunchRequest::ExtractArchive(path) = launch.request.clone() else {
        return Err("No archive to extract".into());
    };
    let cancel = state.begin_operation();
    launch.extracting.store(true, Ordering::SeqCst);
    let result = blocking(move || extract_next_to_archive(&path, &cancel, &progress_to(app))).await;
    launch.extracting.store(false, Ordering::SeqCst);
    result
}

/// Opens a folder in the file manager.
#[tauri::command]
pub fn show_folder(path: PathBuf) -> CommandResult<()> {
    if !path.is_dir() {
        return Err(format!("Folder not found: {}", path.display()));
    }
    let program = if cfg!(windows) { "explorer" } else { "open" };
    std::process::Command::new(program)
        .arg(&path)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn close_app(app: AppHandle) {
    app.exit(0);
}

/// Whether `.npot` files have the right-click menu; `None` where there is no such menu.
#[tauri::command]
pub fn file_menu_status() -> Option<bool> {
    file_menu::status()
}

#[tauri::command]
pub fn set_file_menu(enabled: bool, label: String) -> CommandResult<Option<bool>> {
    file_menu::set(enabled, &label).map_err(|e| e.to_string())?;
    Ok(file_menu::status())
}
