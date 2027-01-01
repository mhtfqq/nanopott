export type PhotoFormat = "jpeg" | "heif";
export type CullingState = "unreviewed" | "keeper" | "reject";
export type CopyMethod = "reflink" | "hardlink" | "full_copy" | "already_identical";
export type CopyStrategy =
  | "auto_reflink_hardlink_copy"
  | "reflink_then_copy"
  | "always_copy";
export type CollisionPolicy =
  | "skip_if_identical_else_rename"
  | "always_rename"
  | "overwrite";

export interface AppConfig {
  output_dir: string | null;
  last_source_dir: string | null;
  recent_dirs: string[];
  copy_strategy: CopyStrategy;
  collision_policy: CollisionPolicy;
  burst_max_gap_secs: number;
  burst_max_dhash_distance: number;
  proxy_max_dimension: number;
  proxy_quality: number;
  archive_rejects_as_proxy: boolean;
  verify_lossless_roundtrip: boolean;
  recursive_scan: boolean;
}

export interface PhotoEntry {
  id: number;
  path: string;
  file_name: string;
  rel_path: string;
  format: PhotoFormat;
  size_bytes: number;
  modified_ms: number;
  captured_ms: number | null;
  camera_model: string | null;
  lens_model: string | null;
  width: number | null;
  height: number | null;
  orientation: number;
  iso: number | null;
  shutter_speed: string | null;
  aperture: string | null;
  focal_length: string | null;
  blake3_hash: string | null;
  dhash: number | null;
  sharpness: number | null;
  highlight_clip_pct: number | null;
  shadow_clip_pct: number | null;
  burst_group_id: number | null;
  is_burst_best: boolean;
  duplicate_group_id: number | null;
  is_duplicate_secondary: boolean;
  culling: CullingState;
  copied_to_output: boolean;
  copied_dest_path: string | null;
  copied_method: CopyMethod | null;
}

export interface ScanResult {
  source_dir: string;
  photos: PhotoEntry[];
  total_bytes: number;
  jpeg_count: number;
  heif_count: number;
  restored_from_catalog: number;
  elapsed_ms: number;
}

export interface ProgressUpdate {
  operation: string;
  current: number;
  total: number;
  bytes_processed: number;
  bytes_output: number;
  message: string;
  done: boolean;
  cancelled: boolean;
}

export interface DuplicateGroup {
  group_id: number;
  blake3_hash: string;
  file_size: number;
  photo_ids: number[];
  primary_photo_id: number;
  wasted_bytes: number;
}

export interface DedupReport {
  total_scanned: number;
  groups: DuplicateGroup[];
  duplicate_file_count: number;
  total_wasted_bytes: number;
  elapsed_ms: number;
}

export interface BurstGroup {
  group_id: number;
  photo_ids: number[];
  best_photo_id: number;
  start_ms: number;
  end_ms: number;
  total_bytes: number;
  reclaimable_bytes: number;
}

export interface BurstReport {
  groups: BurstGroup[];
  total_burst_photos: number;
  total_reclaimable_bytes: number;
  elapsed_ms: number;
}

export interface PhotoUpdateDelta {
  id: number;
  blake3_hash: string | null;
  dhash: number | null;
  sharpness: number | null;
  highlight_clip_pct: number | null;
  shadow_clip_pct: number | null;
  burst_group_id: number | null;
  is_burst_best: boolean;
  duplicate_group_id: number | null;
  is_duplicate_secondary: boolean;
  culling: CullingState;
  copied_to_output: boolean;
  copied_dest_path: string | null;
  copied_method: CopyMethod | null;
}

export interface AnalysisResponse<R> {
  report: R;
  updates: PhotoUpdateDelta[];
}

export interface CopyActionRecord {
  photo_id: number;
  source_path: string;
  dest_path: string;
  method: CopyMethod;
  bytes: number;
  created_new_file: boolean;
}

export interface SingleBurstCullResponse {
  updates: PhotoUpdateDelta[];
  copied_record: CopyActionRecord | null;
}

export interface UndoResponse {
  photo_id: number;
  dest_path: string;
  removed_file: boolean;
}

export interface FsCapabilityProbe {
  supports_reflink: boolean;
  supports_hardlink: boolean;
  same_volume_hint: boolean;
  recommended_label: string;
}

export interface BatchProxyReport {
  output_dir: string;
  exported_count: number;
  failed_count: number;
  total_original_bytes: number;
  total_proxy_bytes: number;
  saved_bytes: number;
  saved_pct: number;
  elapsed_ms: number;
}

export interface PackOptions {
  archive_rejects_as_proxy: boolean;
  include_unreviewed_as_keeper: boolean;
  include_rejects_as_keeper: boolean;
  proxy_max_dimension: number;
  proxy_quality: number;
  verify_lossless_roundtrip: boolean;
}

export interface ArchiveSavingsEstimate {
  total_photos: number;
  total_input_bytes: number;
  keeper_count: number;
  reject_count: number;
  unreviewed_count: number;
  /** How the photos end up in the archive; these four add up to total_photos. */
  full_count: number;
  small_count: number;
  left_out_count: number;
  duplicate_count: number;
  estimated_output_bytes: number;
  estimated_savings_bytes: number;
  estimated_savings_pct: number;
}

export interface PackReport {
  archive_path: string;
  total_input_files: number;
  archived_entries: number;
  skipped_rejects: number;
  keeper_lossless_count: number;
  keeper_raw_count: number;
  reject_proxy_count: number;
  deduplicated_count: number;
  total_original_bytes: number;
  final_archive_bytes: number;
  saved_bytes: number;
  saved_pct: number;
  elapsed_ms: number;
}

export interface ArchiveEntry {
  rel_path: string;
  file_name: string;
  format: PhotoFormat;
  role: "keeper_lossless" | "keeper_raw" | "reject_proxy" | "duplicate_ref";
  codec: "raw_pass_through" | "lepton_v1" | "jxl_lossless_v1" | "proxy_jpeg_v1";
  original_size: number;
  original_blake3: string;
  captured_ms: number | null;
  blob_offset: number;
  blob_size: number;
  blob_blake3: string;
  deduplicated: boolean;
}

export interface ArchiveManifest {
  format_version: number;
  created_utc: string;
  source_root: string;
  total_entries: number;
  unique_blobs: number;
  total_original_bytes: number;
  total_stored_blob_bytes: number;
  keeper_count: number;
  reject_proxy_count: number;
  duplicate_ref_count: number;
  entries: ArchiveEntry[];
}

export interface VerifyReport {
  archive_path: string;
  total_entries: number;
  verified_ok: number;
  failures: string[];
  elapsed_ms: number;
}

export interface RestoreReport {
  archive_path: string;
  output_dir: string;
  restored_files: number;
  bit_exact_restored: number;
  proxy_restored: number;
  total_restored_bytes: number;
  elapsed_ms: number;
}

export interface SingleExtractReport {
  entry_index: number;
  rel_path: string;
  dest_path: string;
  restored_bytes: number;
  bit_exact: boolean;
}

export type WorkspaceTab = "cull" | "bursts" | "duplicates" | "archive";
export type PhotoFilter =
  | "all"
  | "unreviewed"
  | "kept"
  | "rejected"
  | "copied"
  | "bursts"
  | "duplicates";

/** What the app was started for: normally, or by Explorer with an archive. */
export type LaunchRequest =
  | { kind: "normal" }
  | { kind: "open_archive"; path: string }
  | { kind: "extract_archive"; path: string };

/** Which photos get a small copy: everything, marked ones, or the best of each group. */
export type PhotoChoice = "all" | "kept" | "best_similar" | "best_duplicates";
