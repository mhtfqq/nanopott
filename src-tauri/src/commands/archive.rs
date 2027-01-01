//! Making, checking and restoring archives.

use super::views::ArchiveView;
use super::{CommandResult, blocking, progress_to};
use crate::state::SharedState;
use nanopott_core::{
    ArchiveSavingsEstimate, PackOptions, PackReport, RestoreReport, SingleExtractReport,
    VerifyReport, estimate_archive_savings, extract_entry, pack_archive_with_progress,
    restore_archive_with_progress, verify_archive_with_progress,
};
use std::path::PathBuf;
use tauri::{AppHandle, State};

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
) -> CommandResult<ArchiveView> {
    let state = state.inner().clone();
    blocking(move || {
        let manifest = state.archives.manifest(&archive_path)?;
        state.session().active_archive_path = Some(archive_path);
        Ok(ArchiveView::from(&*manifest))
    })
    .await
}

#[tauri::command]
pub async fn extract_npot_entry(
    state: State<'_, SharedState>,
    archive_path: PathBuf,
    entry_index: usize,
    output_dir: PathBuf,
) -> CommandResult<SingleExtractReport> {
    let _running = state.begin_operation();
    let archives = state.archives.clone();
    blocking(move || {
        let manifest = archives.manifest(&archive_path)?;
        extract_entry(&archive_path, &manifest, entry_index, &output_dir)
    })
    .await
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
