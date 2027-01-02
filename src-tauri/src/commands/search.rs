//! Searching for duplicates and similar shots.

use super::views::PhotoUpdateDelta;
use super::{CommandResult, blocking, by_id, progress_to, update_photos};
use crate::state::SharedState;
use nanopott_core::{
    BurstReport, DedupReport, detect_bursts_with_progress, detect_exact_duplicates_with_progress,
};
use serde::Serialize;
use tauri::{AppHandle, State};

#[derive(Debug, Clone, Serialize)]
pub struct AnalysisResponse<R> {
    report: R,
    updates: Vec<PhotoUpdateDelta>,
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
                p.face_sharpness = new.face_sharpness;
                p.eye_openness = new.eye_openness;
                p.eyes_shut = new.eyes_shut;
                p.judged_by_face = new.judged_by_face;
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
