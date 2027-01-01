//! Measures how well small face and eye models work on real photos. Only reads the photos.

mod eyes;
mod faces;
mod labels;
mod network;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use eyes::{EyeReader, cut_eye, eye_distance};
use faces::{Face, FaceFinder};
use image::DynamicImage;
use nanopott_core::decoder::{apply_exif_orientation, resize_longest_edge};
use nanopott_core::{
    AppConfig, Damage, PhotoEntry, decode_photo_resized, detect_bursts, detect_exact_duplicates,
    large_preview, scan_folder,
};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Same size as the scores of the app.
const PREVIEW_EDGE: u32 = 1024;
/// Enough to find the faces, and much faster than the whole scoring size.
const FACE_EDGE: u32 = 640;

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Find faces and read the eyes in every photo of a folder; one JSON object per line
    Scan {
        folders: Vec<PathBuf>,
        /// Pixels the eyes are cut from
        #[arg(long, value_enum, default_value_t = Pixels::Scoring)]
        pixels: Pixels,
        /// Longest edge of the picture in which faces are searched
        #[arg(long, default_value_t = FACE_EDGE)]
        edge: u32,
        #[arg(long, default_value_t = 0.7)]
        min_score: f32,
        /// Side of the eye picture as a part of the distance between the eyes
        #[arg(long, default_value_t = 1.1)]
        eye_part: f32,
        /// Save the eye pictures here
        #[arg(long)]
        eyes: Option<PathBuf>,
        /// Only every n-th photo
        #[arg(long, default_value_t = 1)]
        every: usize,
        /// Stop before the models, to see what reading the photos costs
        #[arg(long)]
        only_read: bool,
    },
    /// Make a page on which a person chooses the best photo of every series
    LabelPage {
        folders: Vec<PathBuf>,
        #[arg(long)]
        out: PathBuf,
    },
    /// How often the app chooses a photo that the person chose, and how long it takes
    Compare {
        #[arg(long)]
        labels: PathBuf,
    },
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Pixels {
    /// The large picture the camera stored in the file, else the photo
    Preview,
    Photo,
    /// The same, but shrunk to the size the app scores: needs no extra work
    Scoring,
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Scan {
            folders,
            pixels,
            edge,
            min_score,
            eye_part,
            eyes,
            every,
            only_read,
        } => {
            let photos: Vec<PhotoEntry> = read_folders(&folders)?
                .into_iter()
                .step_by(every.max(1))
                .collect();
            let (finder, reader) = (FaceFinder::default(), EyeReader::new()?);
            let started = Instant::now();
            let lines: Vec<Value> = photos
                .par_iter()
                .map(|photo| {
                    let mut line = json!({ "path": photo.path });
                    let mut study = || -> Result<()> {
                        let clock = Instant::now();
                        let mut img = load(photo, pixels)?;
                        if pixels == Pixels::Scoring {
                            img = resize_longest_edge(&img, PREVIEW_EDGE)?;
                        }
                        let small = resize_longest_edge(&img, edge)?.into_rgb8();
                        let img = img.into_rgb8();
                        line["read_ms"] = ms(clock);
                        line["size"] = json!([img.width(), img.height()]);
                        if only_read {
                            return Ok(());
                        }
                        let clock = Instant::now();
                        let up = img.width() as f32 / small.width() as f32;
                        let mut found: Vec<Face> = finder
                            .find(&small, min_score)?
                            .into_iter()
                            .map(|face| face.scaled(up))
                            .collect();
                        line["faces_ms"] = ms(clock);
                        found.sort_by(|a, b| b.area().total_cmp(&a.area()));
                        let clock = Instant::now();
                        let described = found.iter().enumerate().map(|(i, face)| {
                            let states = [0, 1].map(|eye| -> Result<Option<f32>> {
                                let Some(cut) = cut_eye(&img, face, eye, eye_part) else {
                                    return Ok(None);
                                };
                                if let Some(dir) = &eyes {
                                    let name = format!("{}_{i}_{eye}.png", photo.id);
                                    cut.save(dir.join(name))?;
                                }
                                reader.openness(&cut).map(Some)
                            });
                            let [right, left] = states;
                            Ok(json!({
                                "box": [face.x, face.y, face.width, face.height],
                                "score": face.score,
                                "points": face.eyes,
                                "eye_distance": eye_distance(face),
                                "open": [right?, left?],
                            }))
                        });
                        let described = described.collect::<Result<Vec<Value>>>()?;
                        line["eyes_ms"] = ms(clock);
                        line["id"] = json!(photo.id);
                        line["faces"] = json!(described);
                        Ok(())
                    };
                    if let Err(err) = study() {
                        line["error"] = json!(format!("{err:#}"));
                    }
                    line
                })
                .collect();
            let seconds = started.elapsed().as_secs_f64();
            lines.iter().for_each(|line| println!("{line}"));
            eprintln!(
                "{} photos in {seconds:.2} s, {:.2} s per 100",
                photos.len(),
                seconds * 100.0 / photos.len().max(1) as f64
            );
        }
        Command::LabelPage { folders, out } => labels::write_page(&read_folders(&folders)?, &out)?,
        Command::Compare { labels } => labels::compare(&labels)?,
    }
    Ok(())
}

fn ms(since: Instant) -> Value {
    json!((since.elapsed().as_secs_f64() * 10_000.0).round() / 10.0)
}

fn load(photo: &PhotoEntry, pixels: Pixels) -> Result<DynamicImage> {
    let preview = (pixels != Pixels::Photo)
        .then(|| large_preview(&photo.path, PREVIEW_EDGE))
        .flatten()
        .map(|img| apply_exif_orientation(img, photo.orientation));
    Ok(match preview {
        Some(img) => img,
        None => decode_photo_resized(
            &photo.path,
            photo.format,
            photo.orientation,
            u32::MAX,
            Damage::Refuse,
        )?,
    })
}

/// The photos of all folders with the series the app would find in them.
fn read_folders(folders: &[PathBuf]) -> Result<Vec<PhotoEntry>> {
    let mut all = Vec::new();
    for folder in folders {
        all.extend(read_folder(folder).with_context(|| folder.display().to_string())?);
    }
    Ok(all)
}

fn read_folder(folder: &Path) -> Result<Vec<PhotoEntry>> {
    let mut photos = scan_folder(folder, false)?.photos;
    detect_exact_duplicates(&mut photos);
    let config = AppConfig::default();
    detect_bursts(
        &mut photos,
        config.burst_max_gap_secs,
        config.burst_max_dhash_distance,
    );
    Ok(photos)
}
