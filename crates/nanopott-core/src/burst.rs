use crate::decoder::{decode_photo, resize_longest_edge};
use crate::error::{NanopottError, Result};
use crate::model::{BurstGroup, BurstReport, CullingState, PhotoEntry};
use crate::progress::{CancelToken, ProgressCallback, ProgressUpdate, noop_progress};
use image::DynamicImage;
use rayon::prelude::*;
use std::time::Instant;

/// Longest edge used for focus, exposure and similarity scoring.
const SCORING_DIMENSION: u32 = 1024;

struct FrameScore {
    dhash: u64,
    sharpness: f32,
    highlight_clip_pct: f32,
    shadow_clip_pct: f32,
}

impl FrameScore {
    fn of(img: &DynamicImage) -> Self {
        let (highlight_clip_pct, shadow_clip_pct) = compute_exposure_clipping(img);
        Self {
            dhash: compute_dhash(img),
            sharpness: compute_sharpness_score(img),
            highlight_clip_pct,
            shadow_clip_pct,
        }
    }
}

/// Marks the sharpest frame of every burst as keeper and the other frames as reject.
/// Returns the ids of the photos it changed.
pub fn auto_cull_bursts(photos: &mut [PhotoEntry]) -> Vec<u64> {
    photos
        .iter_mut()
        .filter(|p| p.burst_group_id.is_some())
        .map(|p| {
            p.culling = if p.is_burst_best {
                CullingState::Keeper
            } else {
                CullingState::Reject
            };
            p.id
        })
        .collect()
}

/// Computes a 64-bit difference hash (dHash) over a 9x8 luminance grid.
pub fn compute_dhash(img: &DynamicImage) -> u64 {
    let small = img
        .grayscale()
        .resize_exact(9, 8, image::imageops::FilterType::Triangle);
    let luma = small.to_luma8();
    let mut hash: u64 = 0;
    let mut bit = 0u32;
    for y in 0..8 {
        for x in 0..8 {
            let left = luma.get_pixel(x, y)[0];
            let right = luma.get_pixel(x + 1, y)[0];
            if left > right {
                hash |= 1u64 << bit;
            }
            bit += 1;
        }
    }
    hash
}

/// Computes a resolution-normalized focus/sharpness score using center-weighted Laplacian variance.
pub fn compute_sharpness_score(img: &DynamicImage) -> f32 {
    let gray = img.grayscale().to_luma8();
    let (w, h) = gray.dimensions();
    if w < 4 || h < 4 {
        return 0.0;
    }

    let x0 = (w / 5).max(1);
    let x1 = (w - w / 5).min(w - 1);
    let y0 = (h / 5).max(1);
    let y1 = (h - h / 5).min(h - 1);

    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut count = 0u64;

    for y in y0..y1 {
        for x in x0..x1 {
            let c = gray.get_pixel(x, y)[0] as f64;
            let n = gray.get_pixel(x, y - 1)[0] as f64;
            let s = gray.get_pixel(x, y + 1)[0] as f64;
            let e = gray.get_pixel(x + 1, y)[0] as f64;
            let w_px = gray.get_pixel(x - 1, y)[0] as f64;
            let lap = n + s + e + w_px - 4.0 * c;
            sum += lap;
            sum_sq += lap * lap;
            count += 1;
        }
    }

    if count == 0 {
        return 0.0;
    }

    let mean = sum / (count as f64);
    let variance = (sum_sq / (count as f64)) - mean * mean;
    variance.max(0.0) as f32
}

/// Computes highlight clipping (>= 250) and shadow clipping (<= 5) percentages (0.0..100.0).
pub fn compute_exposure_clipping(img: &DynamicImage) -> (f32, f32) {
    let gray = img.grayscale().to_luma8();
    let total = (gray.width() as u64) * (gray.height() as u64);
    if total == 0 {
        return (0.0, 0.0);
    }
    let mut blown = 0u64;
    let mut crushed = 0u64;
    for px in gray.pixels() {
        let v = px[0];
        if v >= 250 {
            blown += 1;
        } else if v <= 5 {
            crushed += 1;
        }
    }
    (
        (blown as f64 * 100.0 / total as f64) as f32,
        (crushed as f64 * 100.0 / total as f64) as f32,
    )
}

#[inline]
pub fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

pub fn detect_bursts(
    photos: &mut [PhotoEntry],
    max_gap_secs: f64,
    max_dhash_distance: u32,
) -> BurstReport {
    let cancel = CancelToken::new();
    detect_bursts_with_progress(
        photos,
        max_gap_secs,
        max_dhash_distance,
        &cancel,
        &noop_progress,
    )
    .unwrap_or(BurstReport {
        groups: Vec::new(),
        total_burst_photos: 0,
        total_reclaimable_bytes: 0,
        elapsed_ms: 0,
    })
}

/// Production burst detector with bounded parallel chunks, exposure-aware focus ranking,
/// cooperative cancellation, and live progress reporting for tens of thousands of photos.
pub fn detect_bursts_with_progress(
    photos: &mut [PhotoEntry],
    max_gap_secs: f64,
    max_dhash_distance: u32,
    cancel: &CancelToken,
    progress: ProgressCallback<'_>,
) -> Result<BurstReport> {
    let started = Instant::now();
    let max_gap_ms = (max_gap_secs * 1000.0).round() as i64;

    for p in photos.iter_mut() {
        p.burst_group_id = None;
        p.is_burst_best = false;
    }

    // Identify indices temporally adjacent to another shot (skip decoding isolated photos!)
    let mut temporal_candidates = vec![false; photos.len()];
    for i in 0..photos.len() {
        if photos[i].is_duplicate_secondary {
            continue;
        }
        let ti = photos[i].captured_ms.unwrap_or(photos[i].modified_ms);
        if i > 0 {
            let prev_t = photos[i - 1]
                .captured_ms
                .unwrap_or(photos[i - 1].modified_ms);
            if (ti - prev_t).abs() <= max_gap_ms {
                temporal_candidates[i] = true;
                temporal_candidates[i - 1] = true;
            }
        }
    }

    let candidate_indices: Vec<usize> = (0..photos.len())
        .filter(|&i| temporal_candidates[i] && !photos[i].is_duplicate_secondary)
        .collect();

    let total_candidates = candidate_indices.len();
    let mut completed = 0usize;

    progress(ProgressUpdate::new(
        "burst",
        0,
        total_candidates,
        format!("Analyzing {total_candidates} temporal burst candidates..."),
    ));

    // Process in bounded chunks of 64 so cancellation responds promptly and RAM stays flat
    for chunk in candidate_indices.chunks(64) {
        if cancel.is_cancelled() {
            return Err(NanopottError::Cancelled);
        }

        let scored: Vec<(usize, Option<FrameScore>)> = chunk
            .par_iter()
            .map(|&i| {
                let p = &photos[i];
                let already_scored =
                    p.dhash.is_some() && p.sharpness.is_some() && p.highlight_clip_pct.is_some();
                if already_scored || cancel.is_cancelled() {
                    return (i, None);
                }
                // Embedded 160 px thumbnails are too small to tell slightly soft frames apart,
                // so focus is always measured on the real pixels.
                let score = decode_photo(&p.path, p.format, p.orientation)
                    .and_then(|img| resize_longest_edge(&img, SCORING_DIMENSION))
                    .map(|img| FrameScore::of(&img));
                (i, score.ok())
            })
            .collect();

        for (i, score) in scored {
            if let Some(score) = score {
                photos[i].dhash = Some(score.dhash);
                photos[i].sharpness = Some(score.sharpness);
                photos[i].highlight_clip_pct = Some(score.highlight_clip_pct);
                photos[i].shadow_clip_pct = Some(score.shadow_clip_pct);
            }
        }

        completed += chunk.len();
        progress(ProgressUpdate::new(
            "burst",
            completed,
            total_candidates,
            format!("Scored {}/{} burst candidates", completed, total_candidates),
        ));
    }

    if cancel.is_cancelled() {
        return Err(NanopottError::Cancelled);
    }

    // Chronological clustering pass
    let mut raw_clusters: Vec<Vec<usize>> = Vec::new();
    let mut current_cluster: Vec<usize> = Vec::new();

    for i in 0..photos.len() {
        if photos[i].is_duplicate_secondary {
            continue;
        }
        if current_cluster.is_empty() {
            current_cluster.push(i);
            continue;
        }

        let prev_idx = *current_cluster.last().unwrap();
        let prev = &photos[prev_idx];
        let curr = &photos[i];

        let t_prev = prev.captured_ms.unwrap_or(prev.modified_ms);
        let t_curr = curr.captured_ms.unwrap_or(curr.modified_ms);
        let time_ok = (t_curr - t_prev).abs() <= max_gap_ms;

        let camera_ok = match (&prev.camera_model, &curr.camera_model) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        };

        let visual_ok = match (prev.dhash, curr.dhash) {
            (Some(a), Some(b)) => hamming_distance(a, b) <= max_dhash_distance,
            _ => true,
        };

        if time_ok && camera_ok && visual_ok {
            current_cluster.push(i);
        } else {
            if current_cluster.len() >= 2 {
                raw_clusters.push(std::mem::take(&mut current_cluster));
            } else {
                current_cluster.clear();
            }
            current_cluster.push(i);
        }
    }
    if current_cluster.len() >= 2 {
        raw_clusters.push(current_cluster);
    }

    let mut groups = Vec::with_capacity(raw_clusters.len());
    let mut total_burst_photos = 0usize;
    let mut total_reclaimable_bytes = 0u64;

    for (idx, cluster) in raw_clusters.into_iter().enumerate() {
        let group_id = (idx + 1) as u32;

        // Rank best frame by sharpness with gentle penalty if heavily highlight-blown (>18%)
        let best_idx = *cluster
            .iter()
            .max_by(|&&a, &&b| {
                let score = |p: &PhotoEntry| {
                    let s = p.sharpness.unwrap_or(0.0);
                    let blown = p.highlight_clip_pct.unwrap_or(0.0);
                    if blown > 18.0 { s * 0.85 } else { s }
                };
                score(&photos[a])
                    .partial_cmp(&score(&photos[b]))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    // Of identical files the first one wins
                    .then(b.cmp(&a))
            })
            .unwrap();

        let mut total_bytes = 0u64;
        let mut photo_ids = Vec::with_capacity(cluster.len());
        for &p_idx in &cluster {
            photos[p_idx].burst_group_id = Some(group_id);
            photos[p_idx].is_burst_best = p_idx == best_idx;
            total_bytes += photos[p_idx].size_bytes;
            photo_ids.push(photos[p_idx].id);
        }

        let best_bytes = photos[best_idx].size_bytes;
        let reclaimable = total_bytes.saturating_sub(best_bytes);
        let start_ms = photos[cluster[0]]
            .captured_ms
            .unwrap_or(photos[cluster[0]].modified_ms);
        let end_ms = photos[*cluster.last().unwrap()]
            .captured_ms
            .unwrap_or(photos[*cluster.last().unwrap()].modified_ms);

        total_burst_photos += cluster.len();
        total_reclaimable_bytes += reclaimable;

        groups.push(BurstGroup {
            group_id,
            photo_ids,
            best_photo_id: photos[best_idx].id,
            start_ms,
            end_ms,
            total_bytes,
            reclaimable_bytes: reclaimable,
        });
    }

    let mut done_ev = ProgressUpdate::new(
        "burst",
        total_candidates,
        total_candidates,
        format!("Detected {} burst groups", groups.len()),
    );
    done_ev.done = true;
    progress(done_ev);

    Ok(BurstReport {
        groups,
        total_burst_photos,
        total_reclaimable_bytes,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}
