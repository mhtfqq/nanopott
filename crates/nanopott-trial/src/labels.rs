//! Labels: which photo of a series a person would keep, and how often the app agrees.

use crate::{read_folder, read_folders};
use anyhow::{Context, Result, ensure};
use nanopott_core::{PhotoEntry, generate_proxy_bytes};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

const PAGE: &str = include_str!("label.html");
const DATA_PLACE: &str = "/*DATA*/ []";

#[derive(Deserialize)]
struct Labels {
    version: u32,
    series: Vec<LabelledSeries>,
}

#[derive(Deserialize)]
struct LabelledSeries {
    photos: Vec<PathBuf>,
    done: bool,
    /// Empty when the person could not decide
    best: Vec<PathBuf>,
}

/// Writes `index.html` and small copies of the photos into `out`. The page does not say what the
/// app would choose, because that would influence the person.
pub fn write_page(photos: &[PhotoEntry], out: &Path) -> Result<()> {
    fs::create_dir_all(out)?;
    let mut series: BTreeMap<u32, Vec<&PhotoEntry>> = BTreeMap::new();
    for (start, folder) in photos
        .chunk_by(|a, b| a.path.parent() == b.path.parent())
        .scan(0, |start, folder| {
            let here = *start;
            *start += folder.len() as u32;
            Some((here, folder))
        })
    {
        // Group numbers start again in every folder
        for photo in folder {
            if let Some(group) = photo.burst_group_id {
                series.entry(start + group).or_default().push(photo);
            }
        }
    }

    let members: Vec<&PhotoEntry> = series.values().flatten().copied().collect();
    members.par_iter().try_for_each(|photo| -> Result<()> {
        let jpeg = generate_proxy_bytes(&photo.path, photo.format, photo.orientation, 1600, 88)?;
        Ok(fs::write(out.join(format!("{}.jpg", photo.id)), jpeg)?)
    })?;

    let data: Vec<Vec<_>> = series
        .values()
        .map(|photos| {
            let describe = |photo: &&PhotoEntry| {
                json!({
                    "id": photo.id.to_string(),
                    "name": photo.file_name,
                    "path": photo.path,
                    "small": format!("{}.jpg", photo.id),
                    "original": file_url(&photo.path),
                })
            };
            photos.iter().map(describe).collect()
        })
        .collect();
    // "<" could end the script
    let data = serde_json::to_string(&data)?.replace('<', "\\u003c");
    ensure!(PAGE.contains(DATA_PLACE), "the page has no place for data");
    fs::write(out.join("index.html"), PAGE.replace(DATA_PLACE, &data))?;
    println!(
        "{} series with {} photos: open {}",
        series.len(),
        members.len(),
        out.join("index.html").display()
    );
    Ok(())
}

fn file_url(path: &Path) -> String {
    let mut url = String::from("file://");
    let path = path.to_string_lossy().replace('\\', "/");
    if !path.starts_with('/') {
        url.push('/');
    }
    for byte in path.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b':' | b'.' | b'-' | b'_' => {
                url.push(byte as char);
            }
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}

#[derive(Default)]
struct Tally {
    series: usize,
    same: usize,
    /// Hits that a random choice would have on average
    by_chance: f64,
}

pub fn compare(labels: &Path) -> Result<()> {
    let text = fs::read_to_string(labels).with_context(|| labels.display().to_string())?;
    let labels: Labels = serde_json::from_str(&text)?;
    ensure!(labels.version == 1, "unknown version of the label file");

    let folders: BTreeSet<PathBuf> = labels
        .series
        .iter()
        .flat_map(|series| &series.photos)
        .filter_map(|photo| photo.parent().map(Path::to_path_buf))
        .collect();
    let folders: Vec<PathBuf> = folders.into_iter().collect();
    // The first run only brings the files into the memory of the system, so that runs compare
    read_folders(&folders)?;
    let started = Instant::now();
    let mut photos = Vec::new();
    for folder in &folders {
        photos.push(read_folder(folder)?);
    }
    let seconds = started.elapsed().as_secs_f64();
    let photos: Vec<PhotoEntry> = photos.into_iter().flatten().collect();
    let by_path: HashMap<&Path, &PhotoEntry> =
        photos.iter().map(|p| (p.path.as_path(), p)).collect();

    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    let (mut undecided, mut open, mut changed) = (0, 0, 0);
    for series in &labels.series {
        if !series.done {
            open += 1;
            continue;
        }
        if series.best.is_empty() {
            undecided += 1;
            continue;
        }
        let Some(choice) = choice_of_app(series, &by_path) else {
            changed += 1;
            continue;
        };
        let same = series.best.iter().any(|best| best == choice);
        let folder = series.photos[0].parent().unwrap_or(Path::new(""));
        for name in [folder.display().to_string(), "All".into()] {
            let tally = tallies.entry(name).or_default();
            tally.series += 1;
            tally.same += usize::from(same);
            tally.by_chance += series.best.len() as f64 / series.photos.len() as f64;
        }
        if !same {
            println!(
                "different: app {}, person {}",
                choice.display(),
                series
                    .best
                    .iter()
                    .filter_map(|p| p.file_name())
                    .map(|name| name.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" or ")
            );
        }
    }
    for (name, tally) in &tallies {
        let (low, high) = interval(tally.same, tally.series);
        println!(
            "{name}: same choice in {} of {} series ({:.0}%, 95% interval {:.0}-{:.0}%), by chance {:.0}%",
            tally.same,
            tally.series,
            percent(tally.same as f64, tally.series),
            low * 100.0,
            high * 100.0,
            percent(tally.by_chance, tally.series),
        );
    }
    let warned: Vec<&PhotoEntry> = photos.iter().filter(|p| p.eyes_shut).collect();
    let best_of_person = |p: &&&PhotoEntry| labels.series.iter().any(|s| s.best.contains(&p.path));
    println!(
        "eyes called shut in {} photos; a person chose {} of them as the best",
        warned.len(),
        warned.iter().filter(best_of_person).count()
    );
    for photo in warned {
        println!("shut: {}", photo.path.display());
    }
    println!("left out: {undecided} undecided, {open} not labelled, {changed} grouped differently");
    println!(
        "{} photos in {seconds:.2} s, {:.2} s per 100",
        photos.len(),
        seconds * 100.0 / photos.len().max(1) as f64
    );
    Ok(())
}

/// `None` when the app does not put exactly these photos into one series.
fn choice_of_app<'a>(
    series: &LabelledSeries,
    photos: &HashMap<&Path, &'a PhotoEntry>,
) -> Option<&'a Path> {
    let members: Vec<&PhotoEntry> = series
        .photos
        .iter()
        .map(|path| photos.get(path.as_path()).copied())
        .collect::<Option<_>>()?;
    let first = members.first()?;
    let group = first.burst_group_id?;
    let folder = first.path.parent();
    let in_group = photos
        .values()
        .filter(|p| p.burst_group_id == Some(group) && p.path.parent() == folder)
        .count();
    if in_group != members.len() || members.iter().any(|p| p.burst_group_id != Some(group)) {
        return None;
    }
    members
        .into_iter()
        .find(|p| p.is_burst_best)
        .map(|p| p.path.as_path())
}

fn percent(part: f64, of: usize) -> f64 {
    part * 100.0 / of.max(1) as f64
}

/// The Wilson interval: where the true share probably is, given so few series.
fn interval(hits: usize, of: usize) -> (f64, f64) {
    if of == 0 {
        return (0.0, 1.0);
    }
    const Z: f64 = 1.96;
    let (n, share) = (of as f64, hits as f64 / of as f64);
    let middle = share + Z * Z / (2.0 * n);
    let reach = Z * (share * (1.0 - share) / n + Z * Z / (4.0 * n * n)).sqrt();
    let scale = 1.0 + Z * Z / n;
    ((middle - reach) / scale, (middle + reach) / scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interval_is_wide_for_few_series() {
        let (low, high) = interval(5, 10);
        assert!((low - 0.237).abs() < 0.001 && (high - 0.763).abs() < 0.001);
        assert_eq!(interval(0, 0), (0.0, 1.0));
    }

    #[test]
    fn paths_become_addresses_the_browser_understands() {
        assert_eq!(
            file_url(Path::new("E:\\My photos\\a#1.JPG")),
            "file:///E:/My%20photos/a%231.JPG"
        );
    }
}
