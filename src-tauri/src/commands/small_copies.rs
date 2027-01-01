//! Small copies and thumbnails.

use super::{CommandResult, blocking, progress_to};
use crate::state::SharedState;
use nanopott_core::{BatchProxyReport, CullingState, PhotoEntry, export_batch_proxies};
use serde::Deserialize;
use std::path::PathBuf;
use tauri::{AppHandle, State};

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
