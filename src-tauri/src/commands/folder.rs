//! Settings and the open folder.

use super::views::FolderView;
use super::{CommandResult, blocking};
use crate::state::SharedState;
use nanopott_core::{
    AppConfig, FsCapabilityProbe, PhotoDetails, probe_filesystem_capability, read_photo_details,
};
use serde::Serialize;
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub async fn get_config(state: State<'_, SharedState>) -> CommandResult<AppConfig> {
    Ok(state.session().config.clone())
}

#[tauri::command]
pub async fn save_config(
    state: State<'_, SharedState>,
    mut config: AppConfig,
) -> CommandResult<AppConfig> {
    let mut session = state.session();
    config.last_source_dir = session.config.last_source_dir.clone();
    config.recent_dirs = session.config.recent_dirs.clone();
    config.save_default().map_err(|e| e.to_string())?;
    session.config = config.clone();
    Ok(config)
}

#[tauri::command]
pub async fn set_output_dir(
    state: State<'_, SharedState>,
    path: PathBuf,
) -> CommandResult<AppConfig> {
    let state = state.inner().clone();
    blocking(move || {
        std::fs::create_dir_all(&path)?;
        let mut session = state.session();
        let config = AppConfig {
            output_dir: Some(path),
            ..session.config.clone()
        };
        config.save_default()?;
        session.config = config.clone();
        Ok(config)
    })
    .await
}

/// Takes a folder off the list on the start page. The folder and its saved marks stay.
#[tauri::command]
pub async fn forget_recent_dir(
    state: State<'_, SharedState>,
    path: PathBuf,
) -> CommandResult<AppConfig> {
    let mut session = state.session();
    let mut config = session.config.clone();
    config.forget_source(&path);
    config.save_default().map_err(|e| e.to_string())?;
    session.config = config.clone();
    Ok(config)
}

/// Everything about a photo that is only read when somebody looks at it.
#[derive(Debug, Serialize)]
pub struct PhotoDetailsView {
    path: PathBuf,
    #[serde(flatten)]
    details: PhotoDetails,
}

#[tauri::command]
pub async fn photo_details(
    state: State<'_, SharedState>,
    photo_id: u64,
) -> CommandResult<PhotoDetailsView> {
    let path = state.session().photo(photo_id).map(|p| p.path.clone());
    let path = path.ok_or("Photo not found")?;
    blocking(move || {
        let details = read_photo_details(&path)?;
        Ok(PhotoDetailsView { path, details })
    })
    .await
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
) -> CommandResult<FolderView> {
    let state = state.inner().clone();
    blocking(move || state.load_folder(&path).map(FolderView::from)).await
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
) -> CommandResult<FolderView> {
    let state = state.inner().clone();
    blocking(move || state.start_over(&path).map(FolderView::from)).await
}
