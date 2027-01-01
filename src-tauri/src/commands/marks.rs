//! Marking and copying photos.

use super::views::PhotoUpdateDelta;
use super::{CommandResult, blocking, by_id, update_photos};
use crate::state::SharedState;
use nanopott_core::{CopyActionRecord, CullingState, copy_photo_to_output, undo_copy_action};
use serde::Serialize;
use std::path::PathBuf;
use tauri::State;

const NO_OUTPUT_DIR: &str = "Choose an output folder first";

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
    // Closing the app waits for the copy
    let running = state.begin_operation();
    let record =
        blocking(move || copy_photo_to_output(photo_id, &source, &output, strategy, collision))
            .await?;
    drop(running);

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
