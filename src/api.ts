import { getVersion } from "@tauri-apps/api/app";
import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import type {
  AnalysisResponse,
  AppConfig,
  ArchiveManifest,
  ArchiveSavingsEstimate,
  BatchProxyReport,
  BurstReport,
  CopyActionRecord,
  CullingState,
  DedupReport,
  FsCapabilityProbe,
  LaunchRequest,
  PackOptions,
  PackReport,
  PhotoChoice,
  PhotoDetails,
  PhotoEntry,
  PhotoUpdateDelta,
  ProgressUpdate,
  RestoreReport,
  ScanResult,
  SingleBurstCullResponse,
  SingleExtractReport,
  UndoResponse,
  VerifyReport,
} from "./types";

const inTauri = isTauri();
let demo: typeof import("./demo") | null = null;

/** Loads the sample data when the UI runs in a browser instead of the desktop app. */
export async function prepareRuntime(): Promise<void> {
  if (import.meta.env.DEV && !inTauri) demo = await import("./demo");
}

export const isDemo = () => demo !== null;

function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  return demo ? demo.demoInvoke<T>(command, args) : invoke<T>(command, args);
}

/**
 * Address on the `npimg` protocol, spelled the way the current system expects it. Pictures are
 * cached for good, so raise `v` when they are generated differently.
 */
function imageUrl(mode: string, id: number): string {
  return convertFileSrc("", "npimg") + `${mode}/${id}?v=2`;
}

export function photoImageUrl(photo: PhotoEntry, mode: "thumb" | "preview" | "full"): string {
  return demo ? demo.makeDemoPhotoDataUrl(photo.id, photo) : imageUrl(mode, photo.id);
}

export function archiveEntryImageUrl(entryIndex: number): string {
  return demo ? demo.makeDemoPhotoDataUrl(entryIndex + 1) : imageUrl("archive-entry", entryIndex);
}

export async function subscribeProgress(
  handler: (update: ProgressUpdate) => void,
): Promise<UnlistenFn> {
  if (demo) return () => {};
  return listen<ProgressUpdate>("nanopott://progress", (event) => handler(event.payload));
}

/** Waiting for the login, photos added, photos to be dragged by the user, window closed. */
export type FotoyuNews = "login" | "added" | "drag" | "closed";

export async function subscribeFotoyu(handler: (news: FotoyuNews) => void): Promise<UnlistenFn> {
  if (demo) return () => {};
  return listen<FotoyuNews>("nanopott://fotoyu", (event) => handler(event.payload));
}

export const appVersion = async () => (demo ? "0.0.0" : getVersion());

/** Asks GitHub for the newest version, such as "0.2.0". Nothing about the user is sent. */
export async function latestVersion(): Promise<string> {
  const answer = await fetch("https://api.github.com/repos/mhtfqq/nanopott/releases/latest", {
    credentials: "omit",
    referrerPolicy: "no-referrer",
    cache: "no-store",
    signal: AbortSignal.timeout(15_000),
  });
  const { tag_name } = (await answer.json()) as { tag_name?: string };
  const version = /^v(\d+\.\d+\.\d+)$/.exec(tag_name ?? "")?.[1];
  if (!version) throw new Error(`No version in the answer (${answer.status})`);
  return version;
}

const ARCHIVE_FILTER = [{ name: "NanoPott Archive", extensions: ["npot"] }];

export async function pickFolder(title: string): Promise<string | null> {
  if (demo) return demo.demoFolder(title);
  return openDialog({ title, directory: true, multiple: false });
}

export async function pickArchiveFile(title: string): Promise<string | null> {
  if (demo) return "D:/Archives/2026_Bali_Shoot.npot";
  return openDialog({ title, multiple: false, directory: false, filters: ARCHIVE_FILTER });
}

export async function pickSaveArchivePath(
  title: string,
  defaultPath: string,
): Promise<string | null> {
  if (demo) return `D:/Archives/${defaultPath}`;
  return saveDialog({ title, defaultPath, filters: ARCHIVE_FILTER });
}

// --- Commands of the Rust backend (src-tauri/src/commands.rs) ---

export const getConfig = () => call<AppConfig>("get_config");
export const saveConfig = (config: AppConfig) => call<AppConfig>("save_config", { config });
export const setOutputDir = (path: string) => call<AppConfig>("set_output_dir", { path });
export const probeCopyCapability = (sourceDir: string, outputDir: string) => call<FsCapabilityProbe>("probe_copy_capability", { sourceDir, outputDir });
export const scanSourceFolder = (path: string) => call<ScanResult>("scan_source_folder", { path });
export const closeFolder = () => call<AppConfig>("close_folder");
export const startFolderOver = (path: string) => call<ScanResult>("start_folder_over", { path });
export const runDedup = () => call<AnalysisResponse<DedupReport>>("run_dedup");
export const runBurstDetection = () => call<AnalysisResponse<BurstReport>>("run_burst_detection");
export const setPhotoCulling = (photoIds: number[], culling: CullingState) => call<number>("set_photo_culling", { photoIds, culling });
export const autoCullBursts = () => call<PhotoUpdateDelta[]>("auto_cull_bursts");
export const cullSingleBurst = (groupId: number, copyBestToOutput: boolean) => call<SingleBurstCullResponse>("cull_single_burst", { groupId, copyBestToOutput });
export const autoRejectDuplicates = () => call<PhotoUpdateDelta[]>("auto_reject_duplicates");
export const exportProxiesBatch = (outputDir: string, which: PhotoChoice) =>
  call<BatchProxyReport>("export_proxies_batch", { outputDir, which });
export const warmThumbnailsCache = () => call<number>("warm_thumbnails_cache");
export const copyPhotoM = (photoId: number) => call<CopyActionRecord>("copy_photo_m", { photoId });
export const undoLastCopy = () => call<UndoResponse>("undo_last_copy");
export const estimateSavings = (opts: PackOptions) => call<ArchiveSavingsEstimate>("estimate_savings", { opts });
export const packNpotArchive = (archivePath: string, opts: PackOptions) => call<PackReport>("pack_npot_archive", { archivePath, opts });
export const inspectNpotArchive = (archivePath: string) => call<ArchiveManifest>("inspect_npot_archive", { archivePath });
export const extractNpotEntry = (archivePath: string, entryIndex: number, outputDir: string) => call<SingleExtractReport>("extract_npot_entry", { archivePath, entryIndex, outputDir });
export const verifyNpotArchive = (archivePath: string) => call<VerifyReport>("verify_npot_archive", { archivePath });
export const restoreNpotArchive = (archivePath: string, outputDir: string, keepersOnly: boolean) => call<RestoreReport>("restore_npot_archive", { archivePath, outputDir, keepersOnly });
export const cancelActiveOperation = () => call<void>("cancel_active_operation");
export const launchRequest = () => call<LaunchRequest>("launch_request");
export const extractLaunchedArchive = () => call<RestoreReport>("extract_launched_archive");
export const showFolder = (path: string) => call<void>("show_folder", { path });
export const uploadToFotoyu = (files: string[]) => call<void>("upload_to_fotoyu", { files });
export const forgetFotoyuLogin = () => call<void>("forget_fotoyu_login");
export const openDownloadPage = () => call<void>("open_download_page");
export const forgetRecentDir = (path: string) => call<AppConfig>("forget_recent_dir", { path });
export const photoDetails = (photoId: number) => call<PhotoDetails>("photo_details", { photoId });
export const closeApp = () => call<void>("close_app");
export const fileMenuStatus = () => call<boolean | null>("file_menu_status");
export const setFileMenu = (enabled: boolean, label: string) => call<boolean | null>("set_file_menu", { enabled, label });
