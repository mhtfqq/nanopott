//! How the app was started, the right-click menu, and the window.

use super::{CommandResult, blocking, progress_to};
use crate::file_menu;
use crate::launch::{Launch, LaunchRequest};
use crate::state::SharedState;
use nanopott_core::{RestoreReport, extract_next_to_archive};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, State};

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

/// Shows the newest release in the browser. The address is fixed, so the UI cannot open others.
#[tauri::command]
pub fn open_download_page() -> CommandResult<()> {
    const PAGE: &str = "https://github.com/mhtfqq/nanopott/releases/latest";
    tauri_plugin_opener::open_url(PAGE, None::<&str>).map_err(|e| e.to_string())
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
