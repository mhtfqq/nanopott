// Sample data for working on the UI in a normal browser (`pnpm dev`). It is loaded only by the
// development server and is not part of the application that gets built.
import { PHOTO_CHOICES } from "./groups";
import type {
  AppConfig,
  ArchiveManifest,
  ArchiveSavingsEstimate,
  CopyActionRecord,
  CullingState,
  LaunchRequest,
  PackOptions,
  PhotoChoice,
  PhotoEntry,
  PhotoUpdateDelta,
  SingleBurstCullResponse,
} from "./types";

let demoConfig: AppConfig = {
  output_dir: "D:/Photos/Selected_Output",
  last_source_dir: "D:/Photos/2026_Bali_Shoot_Demo",
  recent_dirs: ["D:/Photos/2026_Bali_Shoot_Demo", "D:/Photos/2026_Family"],
  copy_strategy: "auto_reflink_hardlink_copy",
  collision_policy: "skip_if_identical_else_rename",
  burst_max_gap_secs: 2.5,
  burst_max_dhash_distance: 16,
  proxy_max_dimension: 1440,
  proxy_quality: 70,
  archive_rejects_as_proxy: true,
  verify_lossless_roundtrip: true,
  recursive_scan: true,
};
let demoPhotos: PhotoEntry[] = [];
let demoFileMenu = false;
let demoUndoStack: CopyActionRecord[] = [];
let demoManifest: ArchiveManifest | null = null;

function buildDemoPhotos(): PhotoEntry[] {
  const baseMs = Date.UTC(2026, 7, 14, 17, 42, 10);
  const scenes = [
    { name: "DSC_4001.JPG", fmt: "jpeg" as const, size: 7_420_000, dt: 0, cam: "Sony A7 IV", lens: "35mm f/1.4 GM", iso: 100, ss: "1/2000s", f: "f/1.8", fl: "35mm", sharp: 412, hi: 2.1, shd: 1.4, burst: 1, best: false },
    { name: "DSC_4002.JPG", fmt: "jpeg" as const, size: 7_580_000, dt: 300, cam: "Sony A7 IV", lens: "35mm f/1.4 GM", iso: 100, ss: "1/2000s", f: "f/1.8", fl: "35mm", sharp: 894, hi: 1.8, shd: 1.1, burst: 1, best: true },
    { name: "DSC_4003.JPG", fmt: "jpeg" as const, size: 7_310_000, dt: 600, cam: "Sony A7 IV", lens: "35mm f/1.4 GM", iso: 100, ss: "1/2000s", f: "f/1.8", fl: "35mm", sharp: 720, hi: 19.4, shd: 0.4, burst: 1, best: false },
    { name: "DSC_4004.JPG", fmt: "jpeg" as const, size: 7_490_000, dt: 950, cam: "Sony A7 IV", lens: "35mm f/1.4 GM", iso: 100, ss: "1/2000s", f: "f/1.8", fl: "35mm", sharp: 520, hi: 3.0, shd: 1.8, burst: 1, best: false },
    { name: "DSC_4005.JPG", fmt: "jpeg" as const, size: 7_220_000, dt: 1250, cam: "Sony A7 IV", lens: "35mm f/1.4 GM", iso: 100, ss: "1/2000s", f: "f/1.8", fl: "35mm", sharp: 289, hi: 2.5, shd: 2.2, burst: 1, best: false },
    { name: "DSC_4002_backup.JPG", fmt: "jpeg" as const, size: 7_580_000, dt: 300, cam: "Sony A7 IV", lens: "35mm f/1.4 GM", iso: 100, ss: "1/2000s", f: "f/1.8", fl: "35mm", sharp: 894, hi: 1.8, shd: 1.1, burst: null, best: false, dupGroup: 1, dupSec: true },
    { name: "IMG_8821.HEIC", fmt: "heif" as const, size: 3_650_000, dt: 48_000, cam: "iPhone 16 Pro", lens: "24mm f/1.78", iso: 64, ss: "1/1250s", f: "f/1.8", fl: "24mm", sharp: 745, hi: 0.9, shd: 0.7, burst: null, best: false },
    { name: "DSC_4010.JPG", fmt: "jpeg" as const, size: 8_120_000, dt: 120_000, cam: "Sony A7 IV", lens: "85mm f/1.4 GM", iso: 200, ss: "1/1000s", f: "f/1.4", fl: "85mm", sharp: 440, hi: 1.2, shd: 2.4, burst: 2, best: false },
    { name: "DSC_4011.JPG", fmt: "jpeg" as const, size: 8_340_000, dt: 120_400, cam: "Sony A7 IV", lens: "85mm f/1.4 GM", iso: 200, ss: "1/1000s", f: "f/1.4", fl: "85mm", sharp: 830, hi: 1.1, shd: 2.1, burst: 2, best: false },
    { name: "DSC_4012.JPG", fmt: "jpeg" as const, size: 8_410_000, dt: 120_800, cam: "Sony A7 IV", lens: "85mm f/1.4 GM", iso: 200, ss: "1/1000s", f: "f/1.4", fl: "85mm", sharp: 968, hi: 1.0, shd: 1.9, burst: 2, best: true },
    { name: "DSC_4013.JPG", fmt: "jpeg" as const, size: 8_190_000, dt: 121_200, cam: "Sony A7 IV", lens: "85mm f/1.4 GM", iso: 200, ss: "1/1000s", f: "f/1.4", fl: "85mm", sharp: 390, hi: 1.5, shd: 2.8, burst: 2, best: false },
    { name: "DSC_4014.JPG", fmt: "jpeg" as const, size: 8_080_000, dt: 121_600, cam: "Sony A7 IV", lens: "85mm f/1.4 GM", iso: 200, ss: "1/1000s", f: "f/1.4", fl: "85mm", sharp: 310, hi: 1.9, shd: 3.1, burst: 2, best: false },
    { name: "DSC_4012_copy.JPG", fmt: "jpeg" as const, size: 8_410_000, dt: 120_800, cam: "Sony A7 IV", lens: "85mm f/1.4 GM", iso: 200, ss: "1/1000s", f: "f/1.4", fl: "85mm", sharp: 968, hi: 1.0, shd: 1.9, burst: null, best: false, dupGroup: 2, dupSec: true },
    { name: "DSC_4025.JPG", fmt: "jpeg" as const, size: 6_890_000, dt: 320_000, cam: "Sony A7 IV", lens: "35mm f/1.4 GM", iso: 400, ss: "1/500s", f: "f/2.0", fl: "35mm", sharp: 810, hi: 0.8, shd: 1.5, burst: null, best: false },
    { name: "IMG_8845.HEIC", fmt: "heif" as const, size: 4_120_000, dt: 410_000, cam: "iPhone 16 Pro", lens: "77mm f/2.8", iso: 80, ss: "1/800s", f: "f/2.8", fl: "77mm", sharp: 790, hi: 1.3, shd: 1.1, burst: null, best: false },
    { name: "DSC_4030.JPG", fmt: "jpeg" as const, size: 7_950_000, dt: 540_000, cam: "Sony A7 IV", lens: "35mm f/1.4 GM", iso: 160, ss: "1/1600s", f: "f/1.4", fl: "35mm", sharp: 925, hi: 0.6, shd: 1.2, burst: null, best: false },
  ];

  return scenes.map((s, idx) => ({
    id: idx + 1,
    path: `D:/Photos/2026_Bali_Shoot_Demo/${s.name}`,
    file_name: s.name,
    rel_path: s.name,
    format: s.fmt,
    size_bytes: s.size,
    modified_ms: baseMs + s.dt,
    captured_ms: baseMs + s.dt,
    camera_model: s.cam,
    lens_model: s.lens,
    width: s.fmt === "heif" ? 4032 : 7008,
    height: s.fmt === "heif" ? 3024 : 4672,
    orientation: 1,
    iso: s.iso,
    shutter_speed: s.ss,
    aperture: s.f,
    focal_length: s.fl,
    blake3_hash: s.dupGroup ? `a9f4e2c1000${s.dupGroup}` : null,
    dhash: 1000 + (s.burst ?? idx) * 7,
    sharpness: s.sharp,
    highlight_clip_pct: s.hi,
    shadow_clip_pct: s.shd,
    burst_group_id: s.burst,
    is_burst_best: s.best,
    duplicate_group_id: s.dupGroup ?? (s.name === "DSC_4002.JPG" ? 1 : s.name === "DSC_4012.JPG" ? 2 : null),
    is_duplicate_secondary: Boolean(s.dupSec),
    culling: "unreviewed",
    copied_to_output: false,
    copied_dest_path: null,
    copied_method: null,
  }));
}

export function makeDemoPhotoDataUrl(id: number, photo?: PhotoEntry): string {
  const palettes = [
    ["#1e293b", "#c2410c", "#fbbf24"],
    ["#0f172a", "#0369a1", "#38bdf8"],
    ["#18181b", "#7c2d12", "#f59e0b"],
    ["#14211f", "#0f766e", "#34d399"],
    ["#1e1b2e", "#6d28d9", "#c084fc"],
  ];
  const [c1, c2, c3] = palettes[(photo?.burst_group_id ?? id) % palettes.length];
  const shift = ((id * 17) % 60) - 30;
  const label = photo?.file_name ?? `IMG_${id}.JPG`;
  const sub = photo?.camera_model
    ? `${photo.camera_model} · ${photo.focal_length ?? ""} ${photo.aperture ?? ""}`
    : "Preview";
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 800">
    <defs>
      <linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="${c1}" />
        <stop offset="58%" stop-color="${c2}" />
        <stop offset="100%" stop-color="${c3}" />
      </linearGradient>
    </defs>
    <rect width="1200" height="800" fill="url(#sky)" />
    <circle cx="${620 + shift * 2}" cy="${300 + shift}" r="110" fill="${c3}" opacity="0.88" />
    <path d="M0 540 L260 ${390 + shift} L540 520 L840 ${340 - shift} L1200 500 L1200 800 L0 800 Z" fill="#09090b" opacity="0.72" />
    <path d="M0 640 L340 ${520 - shift} L720 620 L1020 ${490 + shift} L1200 600 L1200 800 L0 800 Z" fill="#09090b" opacity="0.92" />
    <text x="48" y="736" fill="#fafafa" opacity="0.75" font-family="monospace" font-size="24">${label}</text>
    <text x="48" y="766" fill="#a1a1aa" opacity="0.75" font-family="monospace" font-size="16">${sub}</text>
  </svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

function toDemoDelta(p: PhotoEntry): PhotoUpdateDelta {
  return {
    id: p.id,
    blake3_hash: p.blake3_hash,
    dhash: p.dhash,
    sharpness: p.sharpness,
    highlight_clip_pct: p.highlight_clip_pct,
    shadow_clip_pct: p.shadow_clip_pct,
    burst_group_id: p.burst_group_id,
    is_burst_best: p.is_burst_best,
    duplicate_group_id: p.duplicate_group_id,
    is_duplicate_secondary: p.is_duplicate_secondary,
    culling: p.culling,
    copied_to_output: p.copied_to_output,
    copied_dest_path: p.copied_dest_path,
    copied_method: p.copied_method,
  };
}

function demoStoredFull(photo: PhotoEntry, opts: PackOptions): boolean {
  if (photo.culling === "reject") return opts.include_rejects_as_keeper;
  return photo.culling === "keeper" || opts.include_unreviewed_as_keeper;
}

const commands = {
  launch_request(): LaunchRequest {
    return { kind: "normal" };
  },

  file_menu_status(): boolean {
    return demoFileMenu;
  },

  set_file_menu({ enabled }: { enabled: boolean }): boolean {
    demoFileMenu = enabled;
    return demoFileMenu;
  },

  get_config() {
    return { ...demoConfig };
  },

  save_config({ config }: { config: AppConfig }) {
    demoConfig = { ...config };
    return { ...demoConfig };
  
  },

  set_output_dir({ path }: { path: string }) {
    demoConfig = { ...demoConfig, output_dir: path };
    return { ...demoConfig };
  
  },

  probe_copy_capability() {
    return {
      supports_reflink: false,
      supports_hardlink: true,
      same_volume_hint: true,
      recommended_label: "NTFS Hardlink (0 bytes, instant) — Reflink active on macOS APFS / Win ReFS",
    };
  
  },

  close_folder() {
    demoPhotos = [];
    demoUndoStack = [];
    demoConfig = { ...demoConfig, output_dir: null };
    return { ...demoConfig };
  },

  start_folder_over({ path }: { path: string }) {
    demoUndoStack = [];
    demoConfig = { ...demoConfig, output_dir: null };
    return this.scan_source_folder({ path });
  },

  scan_source_folder({ path }: { path: string }) {
    demoPhotos = buildDemoPhotos();
    const total_bytes = demoPhotos.reduce((acc, p) => acc + p.size_bytes, 0);
    return {
      source_dir: path,
      photos: demoPhotos.map((p) => ({ ...p })),
      total_bytes,
      jpeg_count: demoPhotos.filter((p) => p.format === "jpeg").length,
      heif_count: demoPhotos.filter((p) => p.format === "heif").length,
      restored_from_catalog: 0,
      elapsed_ms: 42,
    };
  
  },

  run_dedup() {
    const groups = [
      { group_id: 1, blake3_hash: "a9f4e2c10001", file_size: 7_580_000, photo_ids: [2, 6], primary_photo_id: 2, wasted_bytes: 7_580_000 },
      { group_id: 2, blake3_hash: "a9f4e2c10002", file_size: 8_410_000, photo_ids: [10, 13], primary_photo_id: 10, wasted_bytes: 8_410_000 },
    ];
    return {
      report: {
        total_scanned: demoPhotos.length,
        groups,
        duplicate_file_count: 2,
        total_wasted_bytes: 15_990_000,
        elapsed_ms: 19,
      },
      updates: demoPhotos.filter((p) => p.duplicate_group_id !== null).map(toDemoDelta),
    };
  
  },

  run_burst_detection() {
    const g1 = demoPhotos.filter((p) => p.burst_group_id === 1);
    const g2 = demoPhotos.filter((p) => p.burst_group_id === 2);
    const mk = (id: number, arr: PhotoEntry[]) => {
      const best = arr.find((x) => x.is_burst_best) ?? arr[0];
      const total = arr.reduce((a, b) => a + b.size_bytes, 0);
      return {
        group_id: id,
        photo_ids: arr.map((x) => x.id),
        best_photo_id: best.id,
        start_ms: arr[0].captured_ms ?? 0,
        end_ms: arr[arr.length - 1].captured_ms ?? 0,
        total_bytes: total,
        reclaimable_bytes: total - best.size_bytes,
      };
    };
    const groups = [mk(1, g1), mk(2, g2)];
    return {
      report: {
        groups,
        total_burst_photos: g1.length + g2.length,
        total_reclaimable_bytes: groups.reduce((a, g) => a + g.reclaimable_bytes, 0),
        elapsed_ms: 85,
      },
      updates: demoPhotos.filter((p) => p.burst_group_id !== null).map(toDemoDelta),
    };
  
  },

  set_photo_culling({ photoIds, culling }: { photoIds: number[]; culling: CullingState }) {
    for (const id of photoIds) {
      const p = demoPhotos.find((x) => x.id === id);
      if (p) p.culling = culling;
    }
    return photoIds.length;
  
  },

  auto_cull_bursts() {
    const out: PhotoUpdateDelta[] = [];
    for (const p of demoPhotos) {
      if (p.burst_group_id !== null) {
        p.culling = p.is_burst_best ? "keeper" : "reject";
        out.push(toDemoDelta(p));
      }
    }
    return out;
  
  },

  cull_single_burst({ groupId, copyBestToOutput }: { groupId: number; copyBestToOutput: boolean }): SingleBurstCullResponse {
    let copied_record: CopyActionRecord | null = null;
    const updates: PhotoUpdateDelta[] = [];
    for (const p of demoPhotos) {
      if (p.burst_group_id === groupId) {
        if (p.is_burst_best) {
          p.culling = "keeper";
          if (copyBestToOutput && demoConfig.output_dir) {
            copied_record = {
              photo_id: p.id,
              source_path: p.path,
              dest_path: `${demoConfig.output_dir}/${p.file_name}`,
              method: "hardlink",
              bytes: p.size_bytes,
              created_new_file: true,
            };
            p.copied_to_output = true;
            p.copied_dest_path = copied_record.dest_path;
            p.copied_method = copied_record.method;
            demoUndoStack.push(copied_record);
          }
        } else {
          p.culling = "reject";
        }
        updates.push(toDemoDelta(p));
      }
    }
    return { updates, copied_record };
  
  },

  auto_reject_duplicates() {
    const out: PhotoUpdateDelta[] = [];
    for (const p of demoPhotos) {
      if (p.is_duplicate_secondary) {
        p.culling = "reject";
        out.push(toDemoDelta(p));
      }
    }
    return out;
  
  },

  export_proxies_batch({ outputDir, which }: { outputDir: string; which: PhotoChoice }) {
    const targets = demoPhotos.filter(PHOTO_CHOICES[which]);
    const orig = targets.reduce((a, b) => a + b.size_bytes, 0);
    const prox = targets.length * 92_000;
    return {
      output_dir: outputDir,
      exported_count: targets.length,
      failed_count: 0,
      total_original_bytes: orig,
      total_proxy_bytes: prox,
      saved_bytes: Math.max(0, orig - prox),
      saved_pct: orig ? ((orig - prox) / orig) * 100 : 0,
      elapsed_ms: 210,
    };
  
  },

  warm_thumbnails_cache() {
    return demoPhotos.length;
  },

  copy_photo_m({ photoId }: { photoId: number }) {
    const p = demoPhotos.find((x) => x.id === photoId);
    if (!p) throw new Error("Photo not found");
    if (!demoConfig.output_dir) throw new Error("Output folder not configured.");
    const rec: CopyActionRecord = {
      photo_id: photoId,
      source_path: p.path,
      dest_path: `${demoConfig.output_dir}/${p.file_name}`,
      method: demoConfig.copy_strategy === "always_copy" ? "full_copy" : "hardlink",
      bytes: p.size_bytes,
      created_new_file: true,
    };
    p.copied_to_output = true;
    p.copied_dest_path = rec.dest_path;
    p.copied_method = rec.method;
    if (p.culling === "unreviewed") p.culling = "keeper";
    demoUndoStack.push(rec);
    return rec;
  
  },

  undo_last_copy() {
    const last = demoUndoStack.pop();
    if (!last) throw new Error("Nothing to undo");
    const p = demoPhotos.find((x) => x.id === last.photo_id);
    if (p) {
      p.copied_to_output = false;
      p.copied_dest_path = null;
      p.copied_method = null;
    }
    return { photo_id: last.photo_id, dest_path: last.dest_path, removed_file: true };
  
  },

  estimate_savings({ opts }: { opts: PackOptions }): ArchiveSavingsEstimate {
    let total_input_bytes = 0;
    let estimated_output_bytes = 0;
    const marks = { keeper: 0, reject: 0, unreviewed: 0 };
    const stored = { full: 0, small: 0, leftOut: 0, duplicate: 0 };

    for (const p of demoPhotos) {
      total_input_bytes += p.size_bytes;
      marks[p.culling]++;
      if (!demoStoredFull(p, opts) && !opts.archive_rejects_as_proxy) {
        stored.leftOut++;
      } else if (p.is_duplicate_secondary) {
        stored.duplicate++;
        estimated_output_bytes += 256;
      } else if (demoStoredFull(p, opts)) {
        stored.full++;
        estimated_output_bytes +=
          p.format === "jpeg" ? Math.round(p.size_bytes * 0.78) : p.size_bytes;
      } else {
        stored.small++;
        estimated_output_bytes += 92_000;
      }
    }
    const estimated_savings_bytes = Math.max(0, total_input_bytes - estimated_output_bytes);
    return {
      total_photos: demoPhotos.length,
      total_input_bytes,
      keeper_count: marks.keeper,
      reject_count: marks.reject,
      unreviewed_count: marks.unreviewed,
      full_count: stored.full,
      small_count: stored.small,
      left_out_count: stored.leftOut,
      duplicate_count: stored.duplicate,
      estimated_output_bytes,
      estimated_savings_bytes,
      estimated_savings_pct: total_input_bytes
        ? (estimated_savings_bytes / total_input_bytes) * 100
        : 0,
    };
  
  },

  pack_npot_archive({ archivePath, opts }: { archivePath: string; opts: PackOptions }) {
    const est = commands.estimate_savings({ opts });
    const stored = demoPhotos.filter(
      (p) => demoStoredFull(p, opts) || opts.archive_rejects_as_proxy,
    );
    demoManifest = {
      format_version: 1,
      created_utc: new Date().toISOString(),
      source_root: demoConfig.last_source_dir ?? "",
      total_entries: stored.length,
      unique_blobs: est.full_count + est.small_count,
      total_original_bytes: est.total_input_bytes,
      total_stored_blob_bytes: est.estimated_output_bytes,
      keeper_count: est.full_count,
      reject_proxy_count: est.small_count,
      duplicate_ref_count: est.duplicate_count,
      entries: stored.map((p, i) => ({
        rel_path: p.rel_path,
        file_name: p.file_name,
        format: p.format,
        role: p.is_duplicate_secondary
          ? "duplicate_ref"
          : !demoStoredFull(p, opts)
            ? "reject_proxy"
            : p.format === "jpeg"
              ? "keeper_lossless"
              : "keeper_raw",
        codec:
          !demoStoredFull(p, opts)
            ? "proxy_jpeg_v1"
            : p.format === "jpeg"
              ? "lepton_v1"
              : "raw_pass_through",
        original_size: p.size_bytes,
        original_blake3: `b3demo${i}abcdef0123456789`,
        captured_ms: p.captured_ms,
        blob_offset: i * 100_000,
        blob_size:
          !demoStoredFull(p, opts)
            ? 92_000
            : p.format === "jpeg"
              ? Math.round(p.size_bytes * 0.78)
              : p.size_bytes,
        blob_blake3: `blob${i}abcdef0123456789`,
        deduplicated: p.is_duplicate_secondary,
      })),
    };
    return {
      archive_path: archivePath,
      total_input_files: est.total_photos,
      archived_entries: est.total_photos - est.left_out_count,
      skipped_rejects: est.left_out_count,
      keeper_lossless_count: est.full_count,
      keeper_raw_count: 0,
      reject_proxy_count: est.small_count,
      deduplicated_count: est.duplicate_count,
      total_original_bytes: est.total_input_bytes,
      final_archive_bytes: est.estimated_output_bytes,
      saved_bytes: est.estimated_savings_bytes,
      saved_pct: est.estimated_savings_pct,
      elapsed_ms: 420,
    };
  
  },

  inspect_npot_archive() {
    if (demoManifest) return demoManifest;
    throw new Error("Pack a demo archive first or run inside the native Tauri desktop app.");
  
  },

  extract_npot_entry({ entryIndex, outputDir }: { entryIndex: number; outputDir: string }) {
    const entry = demoManifest?.entries[entryIndex];
    return {
      entry_index: entryIndex,
      rel_path: entry?.rel_path ?? `photo_${entryIndex}.jpg`,
      dest_path: `${outputDir}/${entry?.file_name ?? "photo.jpg"}`,
      restored_bytes: entry?.original_size ?? 7_500_000,
      bit_exact: entry?.codec !== "proxy_jpeg_v1",
    };
  
  },

  verify_npot_archive({ archivePath }: { archivePath: string }) {
    return {
      archive_path: archivePath,
      total_entries: demoManifest?.total_entries ?? demoPhotos.length,
      verified_ok: demoManifest?.total_entries ?? demoPhotos.length,
      failures: [],
      elapsed_ms: 140,
    };
  
  },

  restore_npot_archive({ archivePath, outputDir, keepersOnly }: { archivePath: string; outputDir: string; keepersOnly: boolean }) {
    return {
      archive_path: archivePath,
      output_dir: outputDir,
      restored_files: keepersOnly ? 6 : demoPhotos.length,
      bit_exact_restored: 6,
      proxy_restored: keepersOnly ? 0 : demoPhotos.length - 6,
      total_restored_bytes: 42_000_000,
      elapsed_ms: 280,
    };
  
  },

  cancel_active_operation() {},
};

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const handlers = commands as Record<string, (args: any) => unknown>;

export async function demoInvoke<T>(command: string, args: Record<string, unknown>): Promise<T> {
  const handler = handlers[command];
  if (!handler) throw new Error(`No demo for "${command}"`);
  return handler(args) as T;
}

export function demoFolder(title: string): string {
  return /copies|salinan|for the photos|menyimpan/i.test(title)
    ? "D:/Photos/Selected_Output"
    : "D:/Photos/2026_Bali_Shoot_24k";
}
