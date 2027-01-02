use crate::decoder::{Damage, apply_exif_orientation, decode_photo_resized, resize_longest_edge};
use crate::error::{NanopottError, Result};
use crate::eyes;
use crate::faces::{Face, main_face};
use crate::model::{BurstGroup, BurstReport, CullingState, PhotoEntry, PhotoFormat};
use crate::mpf;
use crate::progress::{CancelToken, PhotoCounter, ProgressCallback, ProgressUpdate, noop_progress};
use image::{DynamicImage, GrayImage};
use rayon::prelude::*;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

/// Longest edge used for focus, exposure and similarity scoring.
const SCORING_DIMENSION: u32 = 1024;

#[derive(Clone, Copy)]
struct FrameScore {
    dhash: u64,
    sharpness: f32,
    face_sharpness: Option<f32>,
    eye_openness: Option<f32>,
    highlight_clip_pct: f32,
    shadow_clip_pct: f32,
}

impl FrameScore {
    fn of(img: &DynamicImage) -> Self {
        let gray = img.to_luma8();
        let (highlight_clip_pct, shadow_clip_pct) = exposure_clipping(&gray);
        let face = main_face(img);
        Self {
            dhash: dhash(&gray),
            sharpness: sharpness(&gray),
            face_sharpness: face.and_then(|face| sharpness_of_face(&gray, &face)),
            eye_openness: face.and_then(|face| match img.as_rgb8() {
                Some(img) => eyes::openness(img, &face),
                None => eyes::openness(&img.to_rgb8(), &face),
            }),
            highlight_clip_pct,
            shadow_clip_pct,
        }
    }

    /// The score from an earlier search, when it was made from the same `source`.
    fn known(photo: &PhotoEntry, source: Source) -> Option<Self> {
        (photo.scored_from_preview == (source == Source::Preview)).then_some(())?;
        Some(Self {
            dhash: photo.dhash?,
            sharpness: photo.sharpness?,
            // Every photo with a sharpness was searched for faces
            face_sharpness: photo.face_sharpness,
            eye_openness: photo.eye_openness,
            highlight_clip_pct: photo.highlight_clip_pct?,
            shadow_clip_pct: photo.shadow_clip_pct?,
        })
    }

    /// `None` when the photo cannot be read or has no preview that is large enough.
    fn measure(photo: &PhotoEntry, source: Source) -> Option<Self> {
        let img = match source {
            Source::Preview if photo.format == PhotoFormat::Jpeg => {
                let preview = mpf::large_preview(&photo.path, SCORING_DIMENSION)?;
                let small = resize_longest_edge(&preview, SCORING_DIMENSION).ok()?;
                apply_exif_orientation(small, photo.orientation)
            }
            Source::Preview => return None,
            Source::Photo => decode_photo_resized(
                &photo.path,
                photo.format,
                photo.orientation,
                SCORING_DIMENSION,
                Damage::Refuse,
            )
            .ok()?,
        };
        Some(Self::of(&img))
    }
}

/// What a score was measured on. The embedded 160 px thumbnails are too small to tell slightly
/// soft frames apart, so they are never used.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    /// The large preview many cameras store in the file: about ten times faster
    Preview,
    Photo,
}

/// Scores photos that were taken right after each other. They will be compared, so all of them
/// are measured in the same way: on the previews only if every photo has one.
fn score_series(
    photos: &[PhotoEntry],
    series: &[usize],
    cancel: &CancelToken,
    counter: &PhotoCounter<'_>,
) -> (Source, Vec<Option<FrameScore>>) {
    let score_all = |source: Source| {
        let counted = AtomicUsize::new(0);
        let unusable = AtomicBool::new(false);
        let scores: Vec<Option<FrameScore>> = series
            .par_iter()
            .map(|&i| {
                if cancel.is_cancelled() || unusable.load(Ordering::Relaxed) {
                    return None;
                }
                let score = FrameScore::known(&photos[i], source)
                    .or_else(|| FrameScore::measure(&photos[i], source));
                if score.is_none() && source == Source::Preview {
                    unusable.store(true, Ordering::Relaxed);
                    return None;
                }
                counter.one_done();
                counted.fetch_add(1, Ordering::Relaxed);
                score
            })
            .collect();
        (scores, counted.into_inner())
    };

    let known = |&i: &usize| FrameScore::known(&photos[i], Source::Photo).is_some();
    if !series.iter().all(known) {
        let (scores, counted) = score_all(Source::Preview);
        if scores.iter().all(Option::is_some) || cancel.is_cancelled() {
            return (Source::Preview, scores);
        }
        counter.take_back(counted);
    }
    (Source::Photo, score_all(Source::Photo).0)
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
fn dhash(gray: &GrayImage) -> u64 {
    let luma = image::imageops::resize(gray, 9, 8, image::imageops::FilterType::Triangle);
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

/// How sharp the middle 60% of the picture is.
fn sharpness(gray: &GrayImage) -> f32 {
    let (w, h) = gray.dimensions();
    if w < 4 || h < 4 {
        return 0.0;
    }

    let x0 = (w / 5).max(1);
    let x1 = (w - w / 5).min(w - 1);
    let y0 = (h / 5).max(1);
    let y1 = (h - h / 5).min(h - 1);
    laplacian_variance(gray, x0..x1, y0..y1)
}

/// How sharp the part of a face is that lies inside the picture. `None` when that is too little.
fn sharpness_of_face(gray: &GrayImage, face: &Face) -> Option<f32> {
    const MIN_EDGE: usize = 12;
    let range = |start: f32, length: f32, size: u32| {
        let last = size.saturating_sub(1);
        // Converting a negative number gives zero
        (start as u32).clamp(1, last.max(1))..((start + length) as u32).min(last)
    };
    let columns = range(face.x, face.width, gray.width());
    let rows = range(face.y, face.height, gray.height());
    (columns.len() >= MIN_EDGE && rows.len() >= MIN_EDGE)
        .then(|| laplacian_variance(gray, columns, rows))
}

/// Edges become weaker when a picture is out of focus or shaken, and this number smaller. The
/// ranges must leave out the outermost pixels.
fn laplacian_variance(gray: &GrayImage, columns: Range<u32>, rows: Range<u32>) -> f32 {
    let width = gray.width() as usize;
    let count = rows.len() as u64 * columns.len() as u64;
    let columns = columns.start as usize..columns.end as usize;
    let (mut sum, mut sum_sq) = (0i64, 0i64);
    for y in rows.start as usize..rows.end as usize {
        let row = |y: usize| &gray.as_raw()[y * width..(y + 1) * width];
        let (above, line, below) = (row(y - 1), row(y), row(y + 1));
        // 32 bits are enough for one row and let the compiler use SIMD
        let (mut row_sum, mut row_sq) = (0i32, 0i64);
        for x in columns.clone() {
            let px = |line: &[u8], x: usize| i32::from(line[x]);
            let lap =
                px(above, x) + px(below, x) + px(line, x - 1) + px(line, x + 1) - 4 * px(line, x);
            row_sum += lap;
            row_sq += i64::from(lap * lap);
        }
        sum += i64::from(row_sum);
        sum_sq += row_sq;
    }

    if count == 0 {
        return 0.0;
    }

    let mean = sum as f64 / (count as f64);
    let variance = (sum_sq as f64 / (count as f64)) - mean * mean;
    variance.max(0.0) as f32
}

/// Computes highlight clipping (>= 250) and shadow clipping (<= 5) percentages (0.0..100.0).
fn exposure_clipping(gray: &GrayImage) -> (f32, f32) {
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

/// Finds the photos of a group in which the eyes are shut although another one has them open.
fn mark_shut_eyes(photos: &mut [PhotoEntry], group: &[usize]) {
    let openness = group.iter().filter_map(|&i| photos[i].eye_openness);
    let Some(most_open) = openness.max_by(f32::total_cmp) else {
        return;
    };
    for &i in group {
        let p = &mut photos[i];
        p.eyes_shut = (p.eye_openness).is_some_and(|open| eyes::are_shut(open, most_open));
    }
}

fn hamming_distance(a: u64, b: u64) -> u32 {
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

/// Production burst detector with exposure-aware focus ranking, cooperative cancellation, and
/// live progress reporting for tens of thousands of photos.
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
        p.judged_by_face = false;
        p.eyes_shut = false;
    }

    // Only photos taken right before or after another one are decoded at all. Extra copies of the
    // same file are left out first, so they never come between two photos.
    let visible: Vec<usize> = (0..photos.len())
        .filter(|&i| !photos[i].is_duplicate_secondary)
        .collect();
    let taken_ms = |i: usize| photos[i].captured_ms.unwrap_or(photos[i].modified_ms);
    let series: Vec<&[usize]> = visible
        .chunk_by(|&a, &b| (taken_ms(b) - taken_ms(a)).abs() <= max_gap_ms)
        .filter(|series| series.len() > 1)
        .collect();
    let total_candidates = series.iter().map(|s| s.len()).sum();

    let counter = PhotoCounter::start("burst", total_candidates, progress);
    let scored: Vec<(Source, Vec<Option<FrameScore>>)> = series
        .par_iter()
        .map(|series| score_series(photos, series, cancel, &counter))
        .collect();
    if cancel.is_cancelled() {
        return Err(NanopottError::Cancelled);
    }

    let scored: Vec<(usize, Source, FrameScore)> = series
        .iter()
        .zip(scored)
        .flat_map(|(series, (source, scores))| {
            let found = series.iter().zip(scores);
            found.filter_map(move |(&i, score)| Some((i, source, score?)))
        })
        .collect();
    let mut comparable = vec![false; photos.len()];
    for (i, source, score) in scored {
        comparable[i] = true;
        let p = &mut photos[i];
        p.dhash = Some(score.dhash);
        p.sharpness = Some(score.sharpness);
        p.face_sharpness = score.face_sharpness;
        p.eye_openness = score.eye_openness;
        p.highlight_clip_pct = Some(score.highlight_clip_pct);
        p.shadow_clip_pct = Some(score.shadow_clip_pct);
        p.scored_from_preview = source == Source::Preview;
    }

    // Chronological clustering pass. A photo that cannot be decoded is in no group: nobody can say
    // what it shows, and "keep only the sharpest" would reject it.
    let mut raw_clusters: Vec<Vec<usize>> = Vec::new();
    let mut current_cluster: Vec<usize> = Vec::new();

    for i in 0..photos.len() {
        if !comparable[i] {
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

        // A face and the middle of a photo cannot be compared: all photos or none by their faces
        let by_face = cluster.iter().all(|&i| photos[i].face_sharpness.is_some());
        for &i in &cluster {
            photos[i].judged_by_face = by_face;
        }
        if by_face {
            mark_shut_eyes(photos, &cluster);
        }

        // A photo with shut eyes loses to all others. Then rank by sharpness, with a gentle penalty
        // if heavily highlight-blown (>18%)
        let best_idx = *cluster
            .iter()
            .max_by(|&&a, &&b| {
                let score = |p: &PhotoEntry| {
                    let s = p.compared_sharpness().unwrap_or(0.0);
                    let blown = p.highlight_clip_pct.unwrap_or(0.0);
                    if blown > 18.0 { s * 0.85 } else { s }
                };
                let shut = |i: usize| photos[i].eyes_shut;
                (shut(b).cmp(&shut(a)))
                    .then(
                        score(&photos[a])
                            .partial_cmp(&score(&photos[b]))
                            .unwrap_or(std::cmp::Ordering::Equal),
                    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawn_face::{drawn_face, drawn_face_with_shut_eyes};
    use crate::encode_proxy_jpeg;
    use crate::mpf::tests::with_preview;
    use crate::scanner::scan_folder;
    use image::{Rgb, RgbImage};
    use std::fs;

    /// A checkerboard; smaller `contrast` looks less sharp.
    fn board(width: u32, height: u32, contrast: u8) -> Vec<u8> {
        let img = RgbImage::from_fn(width, height, |x, y| {
            Rgb([100 + ((x / 16 + y / 16) % 2) as u8 * contrast; 3])
        });
        encode_proxy_jpeg(&DynamicImage::ImageRgb8(img), 90).unwrap()
    }

    #[test]
    fn a_series_is_scored_from_previews_only_when_every_photo_has_one() {
        let dir = tempfile::tempdir().unwrap();
        let with =
            |contrast| with_preview(&board(1536, 1024, contrast), &board(1200, 800, contrast));
        fs::write(dir.path().join("a.jpg"), with(60)).unwrap();
        fs::write(dir.path().join("b.jpg"), with(120)).unwrap();
        let scan = || {
            let mut photos = scan_folder(dir.path(), true).unwrap().photos;
            photos.iter_mut().for_each(|p| p.captured_ms = Some(1000));
            photos
        };
        let best = |photos: &[PhotoEntry]| {
            let best = photos.iter().find(|p| p.is_burst_best).unwrap();
            best.file_name.clone()
        };

        let mut photos = scan();
        detect_bursts(&mut photos, 2.0, 64);
        assert!(photos.iter().all(|p| p.scored_from_preview));
        assert_eq!(best(&photos), "b.jpg");

        // A photo without a preview joins: earlier preview scores must not be compared with it
        fs::write(dir.path().join("c.jpg"), board(1536, 1024, 90)).unwrap();
        let mut more = scan();
        for (new, old) in more.iter_mut().zip(&photos) {
            new.clone_from(old);
        }
        detect_bursts(&mut more, 2.0, 64);
        assert!(
            more.iter()
                .all(|p| !p.scored_from_preview && p.sharpness.is_some())
        );
        assert_eq!(best(&more), "b.jpg");
    }

    #[test]
    fn an_extra_copy_between_two_photos_does_not_hide_the_first() {
        let dir = tempfile::tempdir().unwrap();
        for (name, contrast) in [("a.jpg", 120), ("a_copy.jpg", 120), ("b.jpg", 60)] {
            fs::write(dir.path().join(name), board(640, 480, contrast)).unwrap();
        }
        let mut photos = scan_folder(dir.path(), true).unwrap().photos;
        for (p, ms) in photos.iter_mut().zip([0, 0, 500]) {
            p.captured_ms = Some(ms);
        }
        crate::detect_exact_duplicates(&mut photos);
        let report = detect_bursts(&mut photos, 2.0, 64);
        assert_eq!(report.groups[0].photo_ids, [photos[0].id, photos[2].id]);
        assert_eq!(report.groups[0].best_photo_id, photos[0].id);
    }

    /// A face near the left edge, and a pattern in the middle with the given contrast.
    fn portrait(blurred_face: bool, contrast: u8) -> Vec<u8> {
        let mut img = drawn_face(1024, 768, 130.0, 380.0, 100.0);
        if blurred_face {
            img = image::imageops::fast_blur(&img, 3.0);
        }
        for (x, y, px) in img.enumerate_pixels_mut() {
            if x >= 300 {
                *px = Rgb([100 + ((x / 16 + y / 16) % 2) as u8 * contrast; 3]);
            }
        }
        encode_proxy_jpeg(&DynamicImage::ImageRgb8(img), 92).unwrap()
    }

    fn search(files: &[(&str, Vec<u8>)]) -> Vec<PhotoEntry> {
        let dir = tempfile::tempdir().unwrap();
        for (name, bytes) in files {
            fs::write(dir.path().join(name), bytes).unwrap();
        }
        let mut photos = scan_folder(dir.path(), true).unwrap().photos;
        photos.iter_mut().for_each(|p| p.captured_ms = Some(1000));
        let report = detect_bursts(&mut photos, 2.0, 64);
        assert_eq!(report.groups.len(), 1);
        photos.sort_by(|a, b| a.file_name.cmp(&b.file_name));
        photos
    }

    #[test]
    fn a_blurred_face_loses_even_when_the_background_is_sharper() {
        let photos = search(&[
            ("blurred.jpg", portrait(true, 120)),
            ("sharp.jpg", portrait(false, 60)),
        ]);
        let [blurred, sharp] = &photos[..] else {
            panic!()
        };
        // The middle of the photo alone would choose the wrong one
        assert!(blurred.sharpness > sharp.sharpness);
        assert!(blurred.face_sharpness < sharp.face_sharpness);
        assert!(sharp.judged_by_face && sharp.is_burst_best && !blurred.is_burst_best);
        assert_eq!(sharp.compared_sharpness(), sharp.face_sharpness);
    }

    fn person(eyes_open: bool, blur: f32) -> Vec<u8> {
        let draw = if eyes_open {
            drawn_face
        } else {
            drawn_face_with_shut_eyes
        };
        let mut img = draw(1024, 768, 500.0, 400.0, 180.0);
        if blur > 0.0 {
            img = image::imageops::fast_blur(&img, blur);
        }
        encode_proxy_jpeg(&DynamicImage::ImageRgb8(img), 92).unwrap()
    }

    #[test]
    fn a_photo_with_shut_eyes_loses_only_to_open_eyes_and_is_not_rejected() {
        let photos = search(&[
            ("open.jpg", person(true, 2.0)),
            ("shut.jpg", person(false, 0.0)),
        ]);
        let [open, shut] = &photos[..] else { panic!() };
        // The sharper face alone would choose the wrong one
        assert!(shut.face_sharpness > open.face_sharpness);
        assert!(shut.eyes_shut && !open.eyes_shut);
        assert!(open.is_burst_best && !shut.is_burst_best);
        assert!(photos.iter().all(|p| p.culling == CullingState::Unreviewed));

        // Nobody has open eyes: the sharpest photo is the best, without a warning
        let photos = search(&[
            ("sharp.jpg", person(false, 0.0)),
            ("soft.jpg", person(false, 2.0)),
        ]);
        assert!(
            photos
                .iter()
                .all(|p| p.eye_openness.is_some() && !p.eyes_shut)
        );
        assert!(photos[0].is_burst_best);

        // A photo without a face: nobody can say whether the faces show the same person
        let photos = search(&[
            ("no_face.jpg", board(1024, 768, 5)),
            ("open.jpg", person(true, 2.0)),
            ("shut.jpg", person(false, 0.0)),
        ]);
        assert!(photos.iter().all(|p| !p.eyes_shut));
    }

    #[test]
    fn a_series_is_judged_by_faces_only_when_every_photo_has_one() {
        let photos = search(&[
            ("blurred.jpg", portrait(true, 90)),
            ("no_face.jpg", board(1024, 768, 120)),
            ("sharp.jpg", portrait(false, 60)),
        ]);
        let [blurred, no_face, sharp] = &photos[..] else {
            panic!()
        };
        assert!(blurred.face_sharpness.is_some() && sharp.face_sharpness.is_some());
        assert_eq!(no_face.face_sharpness, None);
        assert!(no_face.is_burst_best);
        assert!(photos.iter().all(|p| !p.judged_by_face));
        assert!(photos.iter().all(|p| p.compared_sharpness() == p.sharpness));
    }

    #[test]
    fn only_the_part_of_a_face_inside_the_picture_is_measured() {
        let gray = image::load_from_memory(&board(400, 300, 100))
            .unwrap()
            .to_luma8();
        let face = |x: f32, width: f32| Face {
            x,
            y: -50.0,
            width,
            height: 500.0,
            eyes: [[0.0; 2]; 2],
            score: 1.0,
        };
        assert!(sharpness_of_face(&gray, &face(-80.0, 200.0)).unwrap() > 0.0);
        assert!(sharpness_of_face(&gray, &face(350.0, 200.0)).unwrap() > 0.0);
        assert_eq!(sharpness_of_face(&gray, &face(395.0, 200.0)), None);
        assert_eq!(sharpness_of_face(&gray, &face(-300.0, 200.0)), None);
    }
}
