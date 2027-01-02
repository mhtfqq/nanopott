use anyhow::Result;
use clap::{Parser, Subcommand};
use nanopott_core::{
    AppConfig, CancelToken, PackOptions, ScanResult, auto_cull_bursts, copy_photo_to_output,
    detect_bursts, detect_exact_duplicates, export_batch_proxies, extract_single_entry,
    noop_progress, pack_archive, probe_filesystem_capability, read_archive_manifest,
    restore_archive, scan_folder, verify_archive,
};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Parser)]
#[command(
    name = "nanopott",
    version,
    about = "NanoPott — High-speed photo burst culler, reflink copier, and lossless JPEG archiver"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Scan a folder and report photo count, exact duplicates, and burst groups
    Analyze {
        source: PathBuf,
        #[arg(long, default_value_t = 2.5)]
        burst_gap: f64,
        #[arg(long, default_value_t = 16)]
        burst_dhash: u32,
        #[arg(long)]
        json: bool,
    },
    /// Copy a single photo to the output folder using Reflink -> Hardlink -> Copy
    Copy { photo: PathBuf, output: PathBuf },
    /// Probe Reflink / Hardlink support between source and output directories
    Probe {
        source_dir: PathBuf,
        output_dir: PathBuf,
    },
    /// Export compact lossy proxies for an entire folder (or burst rejects only)
    ExportProxies {
        source: PathBuf,
        output_dir: PathBuf,
        #[arg(long, default_value_t = 1440)]
        max_dim: u32,
        #[arg(long, default_value_t = 70)]
        quality: u8,
    },
    /// Pack a folder into a streaming .npot archive (dedup + burst proxies + lossless JPEG keepers)
    Pack {
        source: PathBuf,
        archive: PathBuf,
        /// Keep every burst frame lossless instead of storing all but the sharpest as proxies
        #[arg(long)]
        keep_bursts: bool,
        #[arg(long, default_value_t = false)]
        drop_rejects: bool,
        #[arg(long, default_value_t = 1440)]
        proxy_dim: u32,
        #[arg(long, default_value_t = 70)]
        proxy_quality: u8,
    },
    /// Inspect a .npot archive manifest instantaneously (<5 ms)
    Inspect {
        archive: PathBuf,
        /// Print per-entry table
        #[arg(long, default_value_t = false)]
        list: bool,
    },
    /// Random-access extract a single entry by index from a .npot archive
    Extract {
        archive: PathBuf,
        index: usize,
        output_dir: PathBuf,
    },
    /// Verify BLAKE3 and bit-exact lossless integrity of a .npot archive in parallel
    Verify { archive: PathBuf },
    /// Restore photos from a .npot archive in parallel
    Restore {
        archive: PathBuf,
        output_dir: PathBuf,
        #[arg(long, default_value_t = false)]
        keepers_only: bool,
    },
    /// Show the licences of the face and eye models that are part of this program
    Licenses,
    /// Run a full end-to-end throughput & compression benchmark on a photo folder
    Benchmark {
        source: PathBuf,
        #[arg(long, default_value_t = 1440)]
        proxy_dim: u32,
        #[arg(long, default_value_t = 70)]
        proxy_quality: u8,
    },
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut idx = 0usize;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{val:.2} {}", UNITS[idx])
    }
}

/// Lists what went wrong and ends the program with exit code 1, so that scripts notice it.
fn fail_if_any(failures: &[String]) {
    if failures.is_empty() {
        return;
    }
    for failure in failures {
        eprintln!("FAIL: {failure}");
    }
    std::process::exit(1);
}

/// Scans with all subfolders and says what could not be read.
fn scan(source: &Path) -> Result<ScanResult> {
    let scan = scan_folder(source, true)?;
    for skipped in &scan.skipped {
        eprintln!("SKIPPED: {skipped}");
    }
    Ok(scan)
}

/// Ends with exit code 1 when photos of the folder are missing in the result.
fn fail_if_skipped(scan: &ScanResult) {
    if !scan.skipped.is_empty() {
        eprintln!("{} photos or folders are missing", scan.skipped.len());
        std::process::exit(1);
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Analyze {
            source,
            burst_gap,
            burst_dhash,
            json,
        } => {
            let mut scan = scan(&source)?;
            let dedup = detect_exact_duplicates(&mut scan.photos);
            let bursts = detect_bursts(&mut scan.photos, burst_gap, burst_dhash);

            if json {
                let payload = serde_json::json!({
                    "scan_count": scan.photos.len(),
                    "jpeg_count": scan.jpeg_count,
                    "heif_count": scan.heif_count,
                    "total_bytes": scan.total_bytes,
                    "scan_ms": scan.elapsed_ms,
                    "dedup": dedup,
                    "bursts": bursts,
                });
                println!("{}", serde_json::to_string_pretty(&payload)?);
            } else {
                println!(
                    "Scanned {} photos ({} JPEG, {} HEIF) totaling {} in {} ms",
                    scan.photos.len(),
                    scan.jpeg_count,
                    scan.heif_count,
                    format_bytes(scan.total_bytes),
                    scan.elapsed_ms
                );
                println!(
                    "Exact duplicates: {} groups, {} redundant files ({} reclaimable) in {} ms",
                    dedup.groups.len(),
                    dedup.duplicate_file_count,
                    format_bytes(dedup.total_wasted_bytes),
                    dedup.elapsed_ms
                );
                println!(
                    "Burst sequences:  {} groups, {} burst photos ({} reclaimable via culling) in {} ms",
                    bursts.groups.len(),
                    bursts.total_burst_photos,
                    format_bytes(bursts.total_reclaimable_bytes),
                    bursts.elapsed_ms
                );
            }
        }
        Commands::Copy { photo, output } => {
            let cfg = AppConfig::load_default();
            let rec =
                copy_photo_to_output(0, &photo, &output, cfg.copy_strategy, cfg.collision_policy)?;
            println!(
                "Copied via {:?}: {} -> {}",
                rec.method,
                rec.source_path.display(),
                rec.dest_path.display()
            );
        }
        Commands::Licenses => {
            println!("Face model YuNet (face_detection_yunet_2023mar.onnx)\n");
            println!("{}\n", nanopott_core::faces::MODEL_LICENSE.trim_end());
            println!("Eye model open-closed-eye-0001 (open-closed-eye-0001.onnx)\n");
            println!("{}", nanopott_core::eyes::MODEL_LICENSE.trim_end());
        }
        Commands::Probe {
            source_dir,
            output_dir,
        } => {
            let probe = probe_filesystem_capability(&source_dir, &output_dir);
            println!("Reflink (CoW): {}", probe.supports_reflink);
            println!("Hardlink:      {}", probe.supports_hardlink);
            println!("Mode:          {}", probe.recommended_label);
        }
        Commands::ExportProxies {
            source,
            output_dir,
            max_dim,
            quality,
        } => {
            let scan = scan(&source)?;
            let cancel = CancelToken::new();
            let rep = export_batch_proxies(
                &scan.photos,
                &output_dir,
                max_dim,
                quality,
                false,
                &cancel,
                &noop_progress,
            )?;
            println!(
                "Exported {} proxies ({} -> {}, saved {:.1}%) to {} in {} ms",
                rep.exported_count,
                format_bytes(rep.total_original_bytes),
                format_bytes(rep.total_proxy_bytes),
                rep.saved_pct,
                rep.output_dir.display(),
                rep.elapsed_ms
            );
            fail_if_any(&rep.failures);
            fail_if_skipped(&scan);
        }
        Commands::Pack {
            source,
            archive,
            keep_bursts,
            drop_rejects,
            proxy_dim,
            proxy_quality,
        } => {
            let cfg = AppConfig::load_default();
            let mut scan = scan(&source)?;
            detect_exact_duplicates(&mut scan.photos);
            if !keep_bursts {
                detect_bursts(
                    &mut scan.photos,
                    cfg.burst_max_gap_secs,
                    cfg.burst_max_dhash_distance,
                );
                auto_cull_bursts(&mut scan.photos);
            }

            let opts = PackOptions {
                archive_rejects_as_proxy: !drop_rejects,
                include_unreviewed_as_keeper: true,
                include_rejects_as_keeper: false,
                proxy_max_dimension: proxy_dim,
                proxy_quality,
                verify_lossless_roundtrip: true,
            };

            let report = pack_archive(&source, &scan.photos, &archive, &opts)?;
            println!("Created archive: {}", report.archive_path.display());
            println!(
                "Original: {} -> Archive: {} (Saved {} / {:.1}%) in {} ms",
                format_bytes(report.total_original_bytes),
                format_bytes(report.final_archive_bytes),
                format_bytes(report.saved_bytes),
                report.saved_pct,
                report.elapsed_ms
            );
            println!(
                "Breakdown: {} lossless JPEG keepers | {} raw keepers | {} compact proxies | {} deduplicated refs | {} dropped",
                report.keeper_lossless_count,
                report.keeper_raw_count,
                report.reject_proxy_count,
                report.deduplicated_count,
                report.skipped_rejects
            );
            fail_if_skipped(&scan);
        }
        Commands::Inspect { archive, list } => {
            let manifest = read_archive_manifest(&archive)?;
            println!(
                "NanoPott Archive v{} ({})",
                manifest.format_version, manifest.created_utc
            );
            println!("Source root:     {}", manifest.source_root);
            println!(
                "Entries:         {} ({} unique blobs)",
                manifest.total_entries, manifest.unique_blobs
            );
            println!(
                "Original bytes:  {} -> Stored blobs: {}",
                format_bytes(manifest.total_original_bytes),
                format_bytes(manifest.total_stored_blob_bytes)
            );
            println!(
                "Keepers: {} | Reject Proxies: {} | Deduplicated Refs: {}",
                manifest.keeper_count, manifest.reject_proxy_count, manifest.duplicate_ref_count
            );
            if list {
                println!("\nIndex | Role             | Codec           | Orig -> Stored | Path");
                for (i, e) in manifest.entries.iter().enumerate() {
                    println!(
                        "{:>5} | {:<16?} | {:<15?} | {} -> {} | {}",
                        i,
                        e.role,
                        e.codec,
                        format_bytes(e.original_size),
                        format_bytes(e.blob_size),
                        e.rel_path
                    );
                }
            }
        }
        Commands::Extract {
            archive,
            index,
            output_dir,
        } => {
            let rep = extract_single_entry(&archive, index, &output_dir)?;
            println!(
                "Extracted entry #{} ({}, {}) -> {} [bit-exact: {}]",
                rep.entry_index,
                rep.rel_path,
                format_bytes(rep.restored_bytes),
                rep.dest_path.display(),
                rep.bit_exact
            );
        }
        Commands::Verify { archive } => {
            let report = verify_archive(&archive)?;
            println!(
                "Verified {}/{} entries in {} ms (parallel)",
                report.verified_ok, report.total_entries, report.elapsed_ms
            );
            fail_if_any(&report.failures);
        }
        Commands::Restore {
            archive,
            output_dir,
            keepers_only,
        } => {
            let report = restore_archive(&archive, &output_dir, keepers_only)?;
            println!(
                "Restored {} files ({} bit-exact keepers, {} proxies, {}) to {} in {} ms (parallel)",
                report.restored_files,
                report.bit_exact_restored,
                report.proxy_restored,
                format_bytes(report.total_restored_bytes),
                report.output_dir.display(),
                report.elapsed_ms
            );
            fail_if_any(&report.failures);
        }
        Commands::Benchmark {
            source,
            proxy_dim,
            proxy_quality,
        } => {
            let total_start = Instant::now();
            let mut scan = scan(&source)?;
            let dedup = detect_exact_duplicates(&mut scan.photos);
            let bursts = detect_bursts(&mut scan.photos, 2.5, 16);

            auto_cull_bursts(&mut scan.photos);

            let tmp_archive =
                std::env::temp_dir().join(format!("nanopott_bench_{}.npot", std::process::id()));
            let opts = PackOptions {
                archive_rejects_as_proxy: true,
                include_unreviewed_as_keeper: true,
                include_rejects_as_keeper: false,
                proxy_max_dimension: proxy_dim,
                proxy_quality,
                verify_lossless_roundtrip: true,
            };

            let pack = pack_archive(&source, &scan.photos, &tmp_archive, &opts)?;
            let verify = verify_archive(&tmp_archive)?;
            let _ = std::fs::remove_file(&tmp_archive);

            let mb = (scan.total_bytes as f64) / (1024.0 * 1024.0);
            let pack_mb_s = if pack.elapsed_ms > 0 {
                mb / (pack.elapsed_ms as f64 / 1000.0)
            } else {
                0.0
            };

            println!("=== NanoPott Benchmark ===");
            println!(
                "Photos:       {} ({} JPEG, {} HEIF, {})",
                scan.photos.len(),
                scan.jpeg_count,
                scan.heif_count,
                format_bytes(scan.total_bytes)
            );
            println!("Scan + EXIF:  {} ms", scan.elapsed_ms);
            println!(
                "BLAKE3 Dedup: {} ms ({} redundant files)",
                dedup.elapsed_ms, dedup.duplicate_file_count
            );
            println!(
                "Burst + Focus:{} ms ({} bursts)",
                bursts.elapsed_ms,
                bursts.groups.len()
            );
            println!(
                "Pack (.npot): {} ms ({:.1} MB/s) | {} -> {} (Saved {:.1}%)",
                pack.elapsed_ms,
                pack_mb_s,
                format_bytes(pack.total_original_bytes),
                format_bytes(pack.final_archive_bytes),
                pack.saved_pct
            );
            println!(
                "Verify (par): {} ms ({}/{} OK, {} failures)",
                verify.elapsed_ms,
                verify.verified_ok,
                verify.total_entries,
                verify.failures.len()
            );
            println!("Total time:   {} ms", total_start.elapsed().as_millis());
        }
    }

    Ok(())
}
