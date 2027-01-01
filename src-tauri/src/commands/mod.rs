//! Commands called by the UI. All of them are `async`, which keeps file and image work off the
//! window thread.

pub mod archive;
pub mod folder;
pub mod fotoyu;
pub mod marks;
pub mod search;
pub mod small_copies;
pub mod system;
mod views;

use crate::state::SharedState;
use nanopott_core::{NanopottError, PhotoEntry, ProgressUpdate};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter, State};
use views::PhotoUpdateDelta;

type CommandResult<T> = Result<T, String>;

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

#[tauri::command]
pub async fn cancel_active_operation(state: State<'_, SharedState>) -> CommandResult<()> {
    state.cancel_operations();
    Ok(())
}

fn by_id(photos: Vec<PhotoEntry>) -> HashMap<u64, PhotoEntry> {
    photos.into_iter().map(|p| (p.id, p)).collect()
}
