import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Aperture,
  Archive,
  CheckCircle,
  ClockCounterClockwise,
  FolderOpen,
  FolderSimpleStar,
  Lightning,
  WarningCircle,
} from "@phosphor-icons/react";
import {
  autoCullBursts,
  autoRejectDuplicates,
  cancelActiveOperation,
  copyPhotoM,
  cullSingleBurst,
  estimateSavings,
  exportProxiesBatch,
  extractNpotEntry,
  getConfig,
  inspectNpotArchive,
  isDemo,
  packNpotArchive,
  pickArchiveFile,
  pickFolder,
  pickSaveArchivePath,
  probeCopyCapability,
  restoreNpotArchive,
  runBurstDetection,
  runDedup,
  saveConfig,
  scanSourceFolder,
  setOutputDir,
  setPhotoCulling,
  subscribeProgress,
  undoLastCopy,
  verifyNpotArchive,
  warmThumbnailsCache,
} from "./api";
import { ArchivePanel } from "./components/ArchivePanel";
import { BurstPanel } from "./components/BurstPanel";
import { DuplicatesPanel } from "./components/DuplicatesPanel";
import { FilmstripGrid } from "./components/FilmstripGrid";
import { LoupeViewer } from "./components/LoupeViewer";
import { ProgressBanner } from "./components/ProgressBanner";
import { SettingsModal } from "./components/SettingsModal";
import { StatusFooter } from "./components/StatusFooter";
import { TopBar } from "./components/TopBar";
import type {
  AppConfig,
  ArchiveManifest,
  ArchiveSavingsEstimate,
  BatchProxyReport,
  BurstReport,
  CullingState,
  DedupReport,
  FsCapabilityProbe,
  PackOptions,
  PackReport,
  PhotoEntry,
  PhotoFilter,
  PhotoUpdateDelta,
  ProgressUpdate,
  WorkspaceTab,
} from "./types";
import { copyMethodLabel, errorText, formatBytes, shortPath } from "./utils";

interface ToastNotice {
  id: number;
  kind: "success" | "info" | "error";
  message: string;
}

const DEFAULT_CONFIG: AppConfig = {
  output_dir: null,
  last_source_dir: null,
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

export default function App() {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [sourceDir, setSourceDir] = useState<string | null>(null);
  const [photos, setPhotos] = useState<PhotoEntry[]>([]);
  const [activeId, setActiveId] = useState<number | null>(null);
  const [activeTab, setActiveTab] = useState<WorkspaceTab>("cull");
  const [filter, setFilter] = useState<PhotoFilter>("all");
  const [gridMode, setGridMode] = useState(false);
  const [zoomed, setZoomed] = useState(false);
  const [justCopiedFlash, setJustCopiedFlash] = useState(false);

  const [dedupReport, setDedupReport] = useState<DedupReport | null>(null);
  const [burstReport, setBurstReport] = useState<BurstReport | null>(null);
  const [fsProbe, setFsProbe] = useState<FsCapabilityProbe | null>(null);
  const [undoCount, setUndoCount] = useState(0);
  const [progress, setProgress] = useState<ProgressUpdate | null>(null);

  const [packOptions, setPackOptions] = useState<PackOptions>({
    archive_rejects_as_proxy: true,
    include_unreviewed_as_keeper: true,
    proxy_max_dimension: 1440,
    proxy_quality: 70,
    verify_lossless_roundtrip: true,
  });
  const [estimate, setEstimate] = useState<ArchiveSavingsEstimate | null>(null);
  const [lastPackReport, setLastPackReport] = useState<PackReport | null>(null);
  const [lastProxyReport, setLastProxyReport] = useState<BatchProxyReport | null>(null);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [isBusy, setIsBusy] = useState(false);
  const [toast, setToast] = useState<ToastNotice | null>(null);

  const toastId = useRef(0);
  const pushToast = useCallback((kind: ToastNotice["kind"], message: string) => {
    const id = ++toastId.current;
    setToast({ id, kind, message });
    window.setTimeout(() => {
      setToast((curr) => (curr?.id === id ? null : curr));
    }, 3600);
  }, []);

  // Subscribe to real-time Rust progress events (`nanopott://progress`)
  useEffect(() => {
    const subscription = subscribeProgress((update) => {
      setProgress(update.done ? null : update);
    });
    return () => {
      void subscription.then((unlisten) => unlisten());
    };
  }, []);

  // Load saved OS configuration on startup
  useEffect(() => {
    getConfig()
      .then((cfg) => {
        setConfig(cfg);
        setPackOptions({
          archive_rejects_as_proxy: cfg.archive_rejects_as_proxy,
          include_unreviewed_as_keeper: true,
          proxy_max_dimension: cfg.proxy_max_dimension,
          proxy_quality: cfg.proxy_quality,
          verify_lossless_roundtrip: cfg.verify_lossless_roundtrip,
        });
        if (isDemo() && cfg.last_source_dir) {
          void handleLoadSourceFolder(cfg.last_source_dir);
        }
      })
      .catch((e) => pushToast("error", `Could not load settings: ${errorText(e)}`));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Probe Reflink / Hardlink capability whenever source or output dir changes
  useEffect(() => {
    if (sourceDir && config.output_dir) {
      probeCopyCapability(sourceDir, config.output_dir)
        .then(setFsProbe)
        .catch(() => setFsProbe(null));
    } else {
      setFsProbe(null);
    }
  }, [sourceDir, config.output_dir]);

  // Recompute archive savings estimate whenever photos or packOptions change
  useEffect(() => {
    if (photos.length === 0) {
      setEstimate(null);
      return;
    }
    let outdated = false;
    estimateSavings(packOptions)
      .then((next) => {
        if (!outdated) setEstimate(next);
      })
      .catch(() => {});
    return () => {
      outdated = true;
    };
  }, [photos, packOptions]);

  const photosById = useMemo(() => {
    const m = new Map<number, PhotoEntry>();
    for (const p of photos) m.set(p.id, p);
    return m;
  }, [photos]);

  const counts = useMemo(() => {
    let keepers = 0;
    let copied = 0;
    let rejects = 0;
    let unreviewed = 0;
    let bursts = 0;
    let duplicates = 0;
    for (const p of photos) {
      if (p.culling === "keeper") keepers++;
      else if (p.culling === "reject") rejects++;
      else unreviewed++;
      if (p.copied_to_output) copied++;
      if (p.burst_group_id !== null) bursts++;
      if (p.duplicate_group_id !== null) duplicates++;
    }
    return {
      all: photos.length,
      keepers,
      copied,
      rejects,
      unreviewed,
      bursts,
      duplicates,
    };
  }, [photos]);

  const filteredPhotos = useMemo(() => {
    switch (filter) {
      case "keepers":
        return photos.filter((p) => p.culling === "keeper");
      case "copied":
        return photos.filter((p) => p.copied_to_output);
      case "rejects":
        return photos.filter((p) => p.culling === "reject");
      case "unreviewed":
        return photos.filter((p) => p.culling === "unreviewed");
      case "bursts":
        return photos.filter((p) => p.burst_group_id !== null);
      case "duplicates":
        return photos.filter((p) => p.duplicate_group_id !== null);
      default:
        return photos;
    }
  }, [photos, filter]);

  // When the active photo leaves the filtered list (for example after marking it under
  // "Rejects"), stay at the same place instead of jumping back to the first photo.
  const lastIndex = useRef(0);
  const activeIndex = useMemo(() => {
    const idx = filteredPhotos.findIndex((p) => p.id === activeId);
    return idx >= 0 ? idx : Math.min(lastIndex.current, filteredPhotos.length - 1);
  }, [filteredPhotos, activeId]);
  useEffect(() => {
    lastIndex.current = Math.max(0, activeIndex);
  }, [activeIndex]);

  const activePhoto = activeIndex >= 0 ? filteredPhotos[activeIndex] : null;

  const neighborPhotos = useMemo(() => {
    if (activeIndex < 0) return [];
    const offsets = [-1, 1, 2, 3];
    return offsets
      .map((o) => filteredPhotos[activeIndex + o])
      .filter((p): p is PhotoEntry => Boolean(p));
  }, [filteredPhotos, activeIndex]);

  const applyDeltas = useCallback((updates: PhotoUpdateDelta[]) => {
    if (updates.length === 0) return;
    const deltaMap = new Map(updates.map((u) => [u.id, u]));
    setPhotos((prev) =>
      prev.map((p) => {
        const d = deltaMap.get(p.id);
        return d ? { ...p, ...d } : p;
      }),
    );
  }, []);

  /** Runs one long operation at a time and turns any failure into a message. */
  const runTask = async <T,>(label: string, task: () => Promise<T>): Promise<T | null> => {
    setIsBusy(true);
    try {
      return await task();
    } catch (e) {
      const message = errorText(e);
      if (message.includes("cancelled")) pushToast("info", `${label} cancelled`);
      else pushToast("error", `${label} failed: ${message}`);
      return null;
    } finally {
      setIsBusy(false);
      setProgress(null);
    }
  };

  /** Folder dialog that reports its own failures; `null` means nothing was chosen. */
  const chooseFolder = async (title: string): Promise<string | null> => {
    try {
      return await pickFolder(title);
    } catch (e) {
      pushToast("error", `Could not open the folder dialog: ${errorText(e)}`);
      return null;
    }
  };

  const handleLoadSourceFolder = (folderPath: string) =>
    runTask("Opening the folder", async () => {
      const scan = await scanSourceFolder(folderPath);
      setSourceDir(scan.source_dir);
      setPhotos(scan.photos);
      setActiveId(scan.photos[0]?.id ?? null);
      setDedupReport(null);
      setBurstReport(null);
      setLastPackReport(null);
      setLastProxyReport(null);
      setUndoCount(0);
      setFilter("all");
      setZoomed(false);
      if (scan.photos.length === 0) {
        pushToast("error", `No JPG or HEIC photos in ${scan.source_dir}`);
        return;
      }
      const catNote =
        scan.restored_from_catalog > 0
          ? ` · restored ${scan.restored_from_catalog.toLocaleString()} saved decisions`
          : "";
      pushToast(
        "info",
        `Loaded ${scan.photos.length.toLocaleString()} photos (${formatBytes(scan.total_bytes)}) in ${scan.elapsed_ms} ms${catNote}`,
      );
    });

  const handlePickSource = async () => {
    const picked = await chooseFolder("Select Source Photo Folder (JPG / JPEG / HEIF)");
    if (picked) await handleLoadSourceFolder(picked);
  };

  const handlePickOutput = async (): Promise<string | null> => {
    const picked = await chooseFolder("Select Output Folder (Saved for 'M' Reflink/Copy)");
    if (!picked) return null;
    try {
      setConfig(await setOutputDir(picked));
      pushToast("success", `Output folder saved: ${picked}`);
      return picked;
    } catch (e) {
      pushToast("error", `Could not save the output folder: ${errorText(e)}`);
      return null;
    }
  };

  const handleCopyPhotoM = useCallback(
    async (targetId?: number) => {
      const photoId = targetId ?? activePhoto?.id;
      if (!photoId) return;

      if (!config.output_dir) {
        const picked = await handlePickOutput();
        if (!picked) return;
      }

      try {
        const record = await copyPhotoM(photoId);
        setPhotos((prev) =>
          prev.map((p) =>
            p.id === photoId
              ? {
                  ...p,
                  copied_to_output: true,
                  copied_dest_path: record.dest_path,
                  copied_method: record.method,
                  culling: p.culling === "unreviewed" ? "keeper" : p.culling,
                }
              : p,
          ),
        );
        setUndoCount((c) => c + 1);
        setJustCopiedFlash(true);
        window.setTimeout(() => setJustCopiedFlash(false), 260);
        const name = photosById.get(photoId)?.file_name ?? `Photo #${photoId}`;
        pushToast("success", `${name} → Output (${copyMethodLabel(record.method)})`);
      } catch (e) {
        pushToast("error", `Copy failed: ${errorText(e)}`);
      }
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [activePhoto?.id, config.output_dir, photosById, pushToast],
  );

  const handleUndo = useCallback(async () => {
    if (undoCount === 0) return;
    try {
      const res = await undoLastCopy();
      setUndoCount((c) => Math.max(0, c - 1));
      if (!res.removed_file) {
        pushToast("info", `Kept ${res.dest_path}: it was there before, was edited, or is the only copy left`);
        return;
      }
      setPhotos((prev) =>
        prev.map((p) =>
          p.id === res.photo_id
            ? { ...p, copied_to_output: false, copied_dest_path: null, copied_method: null }
            : p,
        ),
      );
      pushToast("info", `Undid copy: removed ${res.dest_path}`);
    } catch (e) {
      pushToast("error", `Undo failed: ${errorText(e)}`);
    }
  }, [undoCount, pushToast]);

  const handleSetCulling = useCallback(
    async (photoId: number, culling: CullingState) => {
      try {
        await setPhotoCulling([photoId], culling);
        setPhotos((prev) => prev.map((p) => (p.id === photoId ? { ...p, culling } : p)));
      } catch (e) {
        pushToast("error", `Failed to update status: ${errorText(e)}`);
      }
    },
    [pushToast],
  );

  const navigateDelta = useCallback(
    (delta: number) => {
      if (filteredPhotos.length === 0) return;
      const nextIdx = Math.max(0, Math.min(filteredPhotos.length - 1, activeIndex + delta));
      setActiveId(filteredPhotos[nextIdx].id);
      setZoomed(false);
    },
    [filteredPhotos, activeIndex],
  );

  // Global Photographer Keyboard Shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (settingsOpen) {
        if (e.key === "Escape") setSettingsOpen(false);
        return;
      }
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        void handleUndo();
        return;
      }

      if (e.ctrlKey || e.metaKey || e.altKey) return;

      const key = e.key.toLowerCase();
      if (key === "1") {
        setActiveTab("cull");
        return;
      }
      if (key === "2") {
        setActiveTab("bursts");
        return;
      }
      if (key === "3") {
        setActiveTab("duplicates");
        return;
      }
      if (key === "4") {
        setActiveTab("archive");
        return;
      }

      if (activeTab !== "cull") return;

      if (e.key === "ArrowRight") {
        e.preventDefault();
        navigateDelta(1);
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        navigateDelta(-1);
      } else if (key === "m") {
        e.preventDefault();
        void handleCopyPhotoM();
      } else if (key === "k" && activePhoto) {
        e.preventDefault();
        void handleSetCulling(
          activePhoto.id,
          activePhoto.culling === "keeper" ? "unreviewed" : "keeper",
        );
      } else if (key === "x" && activePhoto) {
        e.preventDefault();
        void handleSetCulling(
          activePhoto.id,
          activePhoto.culling === "reject" ? "unreviewed" : "reject",
        );
      } else if (key === "u" && activePhoto) {
        e.preventDefault();
        void handleSetCulling(activePhoto.id, "unreviewed");
      } else if (e.code === "Space" && activePhoto && !gridMode) {
        e.preventDefault();
        setZoomed((z) => !z);
      } else if (key === "g") {
        e.preventDefault();
        setGridMode((g) => !g);
        setZoomed(false);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    settingsOpen,
    activeTab,
    activePhoto,
    gridMode,
    navigateDelta,
    handleCopyPhotoM,
    handleSetCulling,
    handleUndo,
  ]);

  const handleRunDedup = () =>
    runTask("Duplicate scan", async () => {
      const { report, updates } = await runDedup();
      setDedupReport(report);
      applyDeltas(updates);
      pushToast(
        "info",
        `Found ${report.duplicate_file_count} exact copies (${formatBytes(report.total_wasted_bytes)} wasted)`,
      );
    });

  const handleRunBurstDetection = () =>
    runTask("Burst detection", async () => {
      const { report, updates } = await runBurstDetection();
      setBurstReport(report);
      applyDeltas(updates);
      pushToast(
        "info",
        `Detected ${report.groups.length} burst groups (${formatBytes(report.total_reclaimable_bytes)} cullable)`,
      );
    });

  const handleAutoCullBursts = () =>
    runTask("Burst culling", async () => {
      const updates = await autoCullBursts();
      applyDeltas(updates);
      pushToast(
        "success",
        `Auto-culled ${updates.length} burst frames (sharpest kept, rest marked Proxy)`,
      );
    });

  const handleCullSingleBurst = async (groupId: number, copyBestToOutput: boolean) => {
    if (copyBestToOutput && !config.output_dir) {
      const picked = await handlePickOutput();
      if (!picked) return;
    }
    try {
      const res = await cullSingleBurst(groupId, copyBestToOutput);
      applyDeltas(res.updates);
      if (res.copied_record) {
        setUndoCount((c) => c + 1);
        pushToast(
          "success",
          `Burst #${groupId}: sharpest copied (${copyMethodLabel(res.copied_record.method)}) & rest marked Proxy`,
        );
      } else {
        pushToast("success", `Burst #${groupId}: sharpest kept, rest marked Proxy`);
      }
    } catch (e) {
      pushToast("error", `Burst cull failed: ${errorText(e)}`);
    }
  };

  const handleWarmCache = () =>
    runTask("Thumbnail preparation", async () => {
      const count = await warmThumbnailsCache();
      pushToast("success", `Thumbnails ready for ${count.toLocaleString()} photos`);
    });

  const handleExportProxies = async (rejectsOnly: boolean) => {
    const outDir = await chooseFolder("Select Destination Folder for Compact Lossy Proxies");
    if (!outDir) return;
    await runTask("Proxy export", async () => {
      const rep = await exportProxiesBatch(outDir, rejectsOnly);
      setLastProxyReport(rep);
      const failed = rep.failed_count > 0 ? ` · ${rep.failed_count} could not be read` : "";
      pushToast(
        rep.failed_count > 0 ? "error" : "success",
        `Exported ${rep.exported_count} proxies — ${rep.saved_pct.toFixed(1)}% smaller${failed}`,
      );
    });
  };

  const handleAutoRejectDuplicates = () =>
    runTask("Marking duplicates", async () => {
      const updates = await autoRejectDuplicates();
      applyDeltas(updates);
      pushToast("success", `Marked ${updates.length} redundant copies as Reject`);
    });

  const handlePackArchive = (): Promise<ArchiveManifest | null> =>
    runTask("Packing", async () => {
      const outPath = await pickSaveArchivePath("nanopott-archive.npot");
      if (!outPath) return null;
      const report = await packNpotArchive(outPath, packOptions);
      setLastPackReport(report);
      pushToast(
        "success",
        `Packed .npot archive — saved ${report.saved_pct.toFixed(1)}% (${formatBytes(report.saved_bytes)})`,
      );
      return inspectNpotArchive(report.archive_path);
    });

  const handleSaveSettings = async (next: AppConfig) => {
    try {
      const saved = await saveConfig(next);
      setConfig(saved);
      setPackOptions((prev) => ({
        ...prev,
        archive_rejects_as_proxy: saved.archive_rejects_as_proxy,
        proxy_max_dimension: saved.proxy_max_dimension,
        proxy_quality: saved.proxy_quality,
        verify_lossless_roundtrip: saved.verify_lossless_roundtrip,
      }));
      setSettingsOpen(false);
      pushToast("success", "Settings saved");
    } catch (e) {
      pushToast("error", `Save failed: ${errorText(e)}`);
    }
  };

  const handleInspectFromPanel = (photoId: number) => {
    setFilter("all");
    setActiveId(photoId);
    setGridMode(false);
    setActiveTab("cull");
  };

  return (
    <div className="w-full h-full flex flex-col bg-[#09090B] text-zinc-100 overflow-hidden">
      <TopBar
        sourceDir={sourceDir}
        photoCount={photos.length}
        config={config}
        fsProbe={fsProbe}
        activeTab={activeTab}
        burstGroupCount={burstReport?.groups.length ?? 0}
        duplicateGroupCount={dedupReport?.groups.length ?? 0}
        copiedCount={counts.copied}
        isBusy={isBusy}
        onPickSource={handlePickSource}
        onPickOutput={handlePickOutput}
        onSelectTab={setActiveTab}
        onOpenSettings={() => setSettingsOpen(true)}
      />

      <ProgressBanner
        progress={progress}
        onCancel={() => {
          void cancelActiveOperation();
          pushToast("info", "Cancelling active operation...");
        }}
      />

      {photos.length === 0 && activeTab !== "archive" ? (
        <main className="flex-1 flex items-center justify-center p-8 bg-[#09090B]">
          <div className="max-w-lg w-full rounded-2xl border border-[#27272A] bg-[#111114] p-7 text-center space-y-5 shadow-2xl">
            <div className="w-14 h-14 mx-auto rounded-2xl bg-[#18181B] border border-[#3F3F46] flex items-center justify-center text-amber-400">
              <Aperture size={32} weight="duotone" aria-hidden="true" />
            </div>
            <div className="space-y-1.5">
              <h1 className="font-display text-xl font-bold tracking-tight text-zinc-50">
                NanoPott Photo Culler &amp; Lossless Archiver
              </h1>
              <p className="text-xs text-zinc-400 leading-relaxed">
                Cull tens of thousands of JPG/JPEG/HEIF photos with persistent Zstd session catalogs, send keepers via{" "}
                <span className="kbd-cap">M</span> zero-byte Reflink/Hardlink, compare bursts 2-Up, and pack streaming bit-exact{" "}
                <code className="font-mono-tech text-zinc-200">.npot</code> archives.
              </p>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5 pt-1">
              <button
                type="button"
                onClick={handlePickSource}
                disabled={isBusy}
                className="cursor-pointer h-10 px-4 rounded-xl bg-amber-500 hover:bg-amber-400 text-zinc-950 font-semibold text-xs flex items-center justify-center gap-2 transition-colors disabled:opacity-60"
              >
                <FolderOpen size={16} weight="bold" aria-hidden="true" />
                <span>{isBusy ? "Reading photos..." : "1. Open Photo Folder"}</span>
              </button>
              <button
                type="button"
                onClick={handlePickOutput}
                className="cursor-pointer h-10 px-4 rounded-xl bg-[#18181B] hover:bg-[#24242B] border border-[#3F3F46] text-zinc-100 font-medium text-xs flex items-center justify-center gap-2 transition-colors"
              >
                <FolderSimpleStar size={16} className="text-emerald-400" aria-hidden="true" />
                <span>2. Set Output Folder (M)</span>
              </button>
            </div>

            <div className="flex flex-wrap items-center justify-center gap-x-5 gap-y-2 text-xs">
              {config.last_source_dir && (
                <button
                  type="button"
                  onClick={() => void handleLoadSourceFolder(config.last_source_dir!)}
                  disabled={isBusy}
                  title={config.last_source_dir}
                  className="cursor-pointer text-amber-300 hover:text-amber-200 flex items-center gap-1.5 disabled:opacity-50"
                >
                  <ClockCounterClockwise size={14} aria-hidden="true" />
                  <span>Reopen {shortPath(config.last_source_dir, 34)}</span>
                </button>
              )}
              <button
                type="button"
                onClick={() => setActiveTab("archive")}
                className="cursor-pointer text-zinc-300 hover:text-white flex items-center gap-1.5"
              >
                <Archive size={14} aria-hidden="true" />
                <span>Open a .npot archive</span>
              </button>
            </div>

            <div className="pt-2 border-t border-[#22222A] grid grid-cols-3 gap-2 text-[11px] text-zinc-400 font-mono-tech">
              <div className="flex flex-col items-center gap-1">
                <Lightning size={15} className="text-emerald-400" aria-hidden="true" />
                <span>Reflink / Hardlink</span>
              </div>
              <div className="flex flex-col items-center gap-1">
                <CheckCircle size={15} className="text-sky-400" aria-hidden="true" />
                <span>Lepton Bit-Exact</span>
              </div>
              <div className="flex flex-col items-center gap-1">
                <Aperture size={15} className="text-amber-400" aria-hidden="true" />
                <span>2-Up Burst + Proxy</span>
              </div>
            </div>
          </div>
        </main>
      ) : (
        <main className="flex-1 min-h-0 flex flex-col overflow-hidden">
          {activeTab === "cull" && (
            <>
              {gridMode ? (
                <FilmstripGrid
                  photos={filteredPhotos}
                  activeId={activePhoto?.id ?? null}
                  layout="grid"
                  onSelect={(id) => setActiveId(id)}
                  onDoubleClickPhoto={(id) => {
                    setActiveId(id);
                    setGridMode(false);
                  }}
                />
              ) : (
                <>
                  <LoupeViewer
                    photo={activePhoto}
                    neighbors={neighborPhotos}
                    indexInView={activeIndex}
                    totalInView={filteredPhotos.length}
                    zoomed={zoomed}
                    justCopiedFlash={justCopiedFlash}
                    onToggleZoom={() => setZoomed((z) => !z)}
                    onPrev={() => navigateDelta(-1)}
                    onNext={() => navigateDelta(1)}
                    onCopyM={() => void handleCopyPhotoM()}
                    onSetCulling={(st) => {
                      if (activePhoto) void handleSetCulling(activePhoto.id, st);
                    }}
                  />
                  <FilmstripGrid
                    photos={filteredPhotos}
                    activeId={activePhoto?.id ?? null}
                    layout="filmstrip"
                    onSelect={(id) => {
                      setActiveId(id);
                      setZoomed(false);
                    }}
                  />
                </>
              )}
              <StatusFooter
                filter={filter}
                counts={counts}
                gridMode={gridMode}
                undoCount={undoCount}
                onFilterChange={setFilter}
                onToggleGrid={() => setGridMode((g) => !g)}
                onUndo={() => void handleUndo()}
              />
            </>
          )}

          {activeTab === "bursts" && (
            <BurstPanel
              photosById={photosById}
              burstReport={burstReport}
              isBusy={isBusy}
              onRunBurstDetection={() => void handleRunBurstDetection()}
              onAutoCullBursts={() => void handleAutoCullBursts()}
              onCullSingleBurst={(gid, copyBest) => void handleCullSingleBurst(gid, copyBest)}
              onWarmCache={() => void handleWarmCache()}
              onInspectPhoto={handleInspectFromPanel}
              onCopyPhoto={(id) => void handleCopyPhotoM(id)}
              onSetCulling={(id, st) => void handleSetCulling(id, st)}
            />
          )}

          {activeTab === "duplicates" && (
            <DuplicatesPanel
              photosById={photosById}
              dedupReport={dedupReport}
              isBusy={isBusy}
              onRunDedup={() => void handleRunDedup()}
              onAutoRejectDuplicates={() => void handleAutoRejectDuplicates()}
              onInspectPhoto={handleInspectFromPanel}
            />
          )}

          {activeTab === "archive" && (
            <ArchivePanel
              hasPhotos={photos.length > 0}
              estimate={estimate}
              packOptions={packOptions}
              lastPackReport={lastPackReport}
              lastProxyReport={lastProxyReport}
              isBusy={isBusy}
              onUpdatePackOptions={setPackOptions}
              onPackArchive={handlePackArchive}
              onExportProxies={(rejectsOnly) => void handleExportProxies(rejectsOnly)}
              onInspectArchive={async () => {
                const path = await pickArchiveFile("Open .npot Archive");
                if (!path) return null;
                const manifest = await inspectNpotArchive(path);
                return { path, manifest };
              }}
              onExtractEntry={async (archivePath, entryIndex) => {
                const out = await chooseFolder("Select Destination Folder for Single Photo Restore");
                if (!out) return null;
                const rep = await extractNpotEntry(archivePath, entryIndex, out);
                pushToast(
                  "success",
                  `Extracted ${rep.rel_path} (${rep.bit_exact ? "100% bit-exact" : "proxy"})`,
                );
                return rep;
              }}
              onVerifyArchive={async (path) => {
                setIsBusy(true);
                try {
                  return await verifyNpotArchive(path);
                } finally {
                  setIsBusy(false);
                  setProgress(null);
                }
              }}
              onRestoreArchive={async (path, keepersOnly) => {
                const out = await chooseFolder("Select Restore Destination Folder");
                if (!out) return null;
                setIsBusy(true);
                try {
                  return await restoreNpotArchive(path, out, keepersOnly);
                } finally {
                  setIsBusy(false);
                  setProgress(null);
                }
              }}
            />
          )}
        </main>
      )}

      {toast && (
        <div
          role="status"
          aria-live="polite"
          className={`fixed bottom-12 right-4 z-50 px-3.5 py-2 rounded-lg border shadow-2xl text-xs font-medium flex items-center gap-2 ${
            toast.kind === "success"
              ? "bg-emerald-950/95 border-emerald-500/60 text-emerald-100"
              : toast.kind === "error"
                ? "bg-rose-950/95 border-rose-500/60 text-rose-100"
                : "bg-[#18181B]/95 border-[#3F3F46] text-zinc-100"
          }`}
        >
          {toast.kind === "error" ? (
            <WarningCircle size={15} className="text-rose-400 shrink-0" aria-hidden="true" />
          ) : (
            <CheckCircle size={15} className="text-emerald-400 shrink-0" aria-hidden="true" />
          )}
          <span>{toast.message}</span>
        </div>
      )}

      {settingsOpen && (
        <SettingsModal
          config={config}
          fsProbe={fsProbe}
          onPickOutput={() => chooseFolder("Select Output Folder")}
          onSave={(next) => void handleSaveSettings(next)}
          onClose={() => setSettingsOpen(false)}
        />
      )}
    </div>
  );
}
