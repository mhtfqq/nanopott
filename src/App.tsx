import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { CheckCircle, WarningCircle } from "@phosphor-icons/react";
import {
  autoCullBursts,
  autoRejectDuplicates,
  cancelActiveOperation,
  closeFolder,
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
  showFolder,
  startFolderOver,
  subscribeProgress,
  undoLastCopy,
  verifyNpotArchive,
  warmThumbnailsCache,
} from "./api";
import { ArchivePanel, type OpenArchive } from "./components/ArchivePanel";
import { BurstPanel } from "./components/BurstPanel";
import { DuplicatesPanel } from "./components/DuplicatesPanel";
import { FilmstripGrid } from "./components/FilmstripGrid";
import { HelpDialog } from "./components/HelpDialog";
import { LoupeViewer } from "./components/LoupeViewer";
import { ProgressBanner } from "./components/ProgressBanner";
import { SearchDialog, type SearchRun, type SearchStep } from "./components/SearchDialog";
import { SettingsModal } from "./components/SettingsModal";
import { SmallCopiesDialog, type SmallCopiesRun } from "./components/SmallCopiesDialog";
import { StartNewDialog } from "./components/StartNewDialog";
import { StatusFooter } from "./components/StatusFooter";
import { TopBar } from "./components/TopBar";
import { Welcome } from "./components/Welcome";
import { PHOTO_CHOICES, burstGroups, duplicateGroups } from "./groups";
import { text } from "./i18n";
import type {
  AppConfig,
  ArchiveSavingsEstimate,
  CullingState,
  FsCapabilityProbe,
  PackOptions,
  PackReport,
  PhotoChoice,
  PhotoEntry,
  PhotoFilter,
  PhotoUpdateDelta,
  ProgressUpdate,
  ScanResult,
  WorkspaceTab,
} from "./types";
import { baseName, errorText, formatBytes } from "./utils";

interface ToastNotice {
  id: number;
  kind: "success" | "info" | "error";
  message: string;
}

const DEFAULT_CONFIG: AppConfig = {
  output_dir: null,
  last_source_dir: null,
  recent_dirs: [],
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

const FILTERS: Record<PhotoFilter, (p: PhotoEntry) => boolean> = {
  all: () => true,
  unreviewed: (p) => p.culling === "unreviewed",
  kept: (p) => p.culling === "keeper",
  rejected: (p) => p.culling === "reject",
  copied: (p) => p.copied_to_output,
  bursts: (p) => p.burst_group_id !== null,
  duplicates: (p) => p.duplicate_group_id !== null,
};

export default function App({ archiveToOpen }: { archiveToOpen: string | null }) {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [sourceDir, setSourceDir] = useState<string | null>(null);
  const [photos, setPhotos] = useState<PhotoEntry[]>([]);
  const [activeId, setActiveId] = useState<number | null>(null);
  const [activeTab, setActiveTab] = useState<WorkspaceTab>("cull");
  const [filter, setFilter] = useState<PhotoFilter>("all");
  const [gridMode, setGridMode] = useState(false);
  const [zoomed, setZoomed] = useState(false);
  const [justCopiedFlash, setJustCopiedFlash] = useState(false);

  // Whether a search ran for this folder, to tell "nothing found" from "not searched yet"
  const [burstsScanned, setBurstsScanned] = useState(false);
  const [duplicatesScanned, setDuplicatesScanned] = useState(false);
  const [fsProbe, setFsProbe] = useState<FsCapabilityProbe | null>(null);
  const [undoCount, setUndoCount] = useState(0);
  const [progress, setProgress] = useState<ProgressUpdate | null>(null);

  const [packOptions, setPackOptions] = useState<PackOptions>({
    archive_rejects_as_proxy: true,
    include_unreviewed_as_keeper: true,
    include_rejects_as_keeper: true,
    proxy_max_dimension: 1440,
    proxy_quality: 70,
    verify_lossless_roundtrip: true,
  });
  const [estimate, setEstimate] = useState<ArchiveSavingsEstimate | null>(null);
  const [lastPackReport, setLastPackReport] = useState<PackReport | null>(null);
  const [smallDir, setSmallDir] = useState<string | null>(null);
  const [smallRun, setSmallRun] = useState<SmallCopiesRun | null>(null);
  const [searchRun, setSearchRun] = useState<SearchRun | null>(null);
  const searchStopped = useRef(false);

  const [openArchive, setOpenArchive] = useState<OpenArchive | null>(null);

  const [startNewOpen, setStartNewOpen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [isBusy, setIsBusy] = useState(false);
  const [toast, setToast] = useState<ToastNotice | null>(null);

  const toastId = useRef(0);
  const pushToast = useCallback((kind: ToastNotice["kind"], message: string) => {
    const id = ++toastId.current;
    setToast({ id, kind, message });
    window.setTimeout(() => {
      setToast((curr) => (curr?.id === id ? null : curr));
    }, kind === "error" ? 9000 : 3600);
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
          archive_rejects_as_proxy: true,
          include_unreviewed_as_keeper: true,
          include_rejects_as_keeper: true,
          proxy_max_dimension: cfg.proxy_max_dimension,
          proxy_quality: cfg.proxy_quality,
          verify_lossless_roundtrip: true,
        });
        if (isDemo() && cfg.last_source_dir) {
          void handleLoadSourceFolder(cfg.last_source_dir);
        }
      })
      .catch((e) => pushToast("error", errorText(e)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // An archive that was double-clicked in the file manager
  useEffect(() => {
    if (!archiveToOpen) return;
    setActiveTab("archive");
    void runTask(text().tasks.openArchive, () => showArchive(archiveToOpen));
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

  const closeSmallRun = useCallback(() => setSmallRun(null), []);
  const closeSearchRun = useCallback(() => setSearchRun(null), []);
  const smallCounts = useMemo(() => {
    const result = {} as Record<PhotoChoice, number>;
    for (const which of Object.keys(PHOTO_CHOICES) as PhotoChoice[]) {
      result[which] = photos.filter(PHOTO_CHOICES[which]).length;
    }
    return result;
  }, [photos]);

  const photosById = useMemo(() => {
    const m = new Map<number, PhotoEntry>();
    for (const p of photos) m.set(p.id, p);
    return m;
  }, [photos]);

  const counts = useMemo(() => {
    const result = { all: photos.length } as Record<PhotoFilter, number>;
    for (const id of Object.keys(FILTERS) as PhotoFilter[]) {
      result[id] = photos.filter(FILTERS[id]).length;
    }
    return result;
  }, [photos]);

  const filteredPhotos = useMemo(
    () => (filter === "all" ? photos : photos.filter(FILTERS[filter])),
    [photos, filter],
  );
  const similarGroups = useMemo(() => burstGroups(photos), [photos]);
  const identicalGroups = useMemo(() => duplicateGroups(photos), [photos]);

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
      if (/cancell?ed/i.test(message)) pushToast("info", text().toast.stopped(label));
      else pushToast("error", text().toast.failed(label, message));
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
      pushToast("error", text().toast.failed(text().tasks.folder, errorText(e)));
      return null;
    }
  };

  /** Shows a folder from its first photo; `null` leads back to the start page. */
  const showPhotosOf = (scan: ScanResult | null) => {
    setSourceDir(scan?.source_dir ?? null);
    setPhotos(scan?.photos ?? []);
    setActiveId(scan?.photos[0]?.id ?? null);
    setBurstsScanned(false);
    setDuplicatesScanned(false);
    setLastPackReport(null);
    setUndoCount(0);
    setFilter("all");
    setZoomed(false);
  };

  /** What only a new piece of work resets, on top of `showPhotosOf`. */
  const clearWorkspace = () => {
    setSmallDir(null);
    setOpenArchive(null);
    setGridMode(false);
    setActiveTab("cull");
  };

  const handleCloseFolder = () => {
    setStartNewOpen(false);
    void runTask(text().tasks.close, async () => {
      setConfig(await closeFolder());
      showPhotosOf(null);
      clearWorkspace();
    });
  };

  const handleStartOver = () => {
    setStartNewOpen(false);
    if (!sourceDir) return;
    void runTask(text().tasks.startOver, async () => {
      const scan = await startFolderOver(sourceDir);
      setConfig(await getConfig());
      showPhotosOf(scan);
      clearWorkspace();
      pushToast("success", text().toast.startedOver(scan.photos.length));
    });
  };

  const handleLoadSourceFolder = (folderPath: string) =>
    runTask(text().tasks.open, async () => {
      const scan = await scanSourceFolder(folderPath);
      const t = text().toast;
      showPhotosOf(scan);
      if (scan.photos.length === 0) {
        pushToast("error", t.noPhotos(scan.source_dir));
        return;
      }
      const marked = scan.photos.some((p) => p.culling !== "unreviewed" || p.copied_to_output);
      const opened = t.opened(scan.photos.length, formatBytes(scan.total_bytes));
      pushToast("info", marked ? `${opened}. ${t.restoredMarks}` : opened);
    });

  /** Reads the open folder again. Marks, the current photo and the filter stay as they are. */
  const handleRefresh = () => {
    if (!sourceDir || isBusy) return;
    void runTask(text().tasks.refresh, async () => {
      const scan = await scanSourceFolder(sourceDir);
      const before = new Set(photos.map((p) => p.rel_path));
      const after = new Set(scan.photos.map((p) => p.rel_path));
      const added = scan.photos.filter((p) => !before.has(p.rel_path)).length;
      const removed = photos.filter((p) => !after.has(p.rel_path)).length;
      setPhotos(scan.photos);
      // An edited photo gets a new id; stay on the same file
      const activePath = activePhoto?.rel_path;
      setActiveId((current) =>
        scan.photos.some((p) => p.id === current)
          ? current
          : (scan.photos.find((p) => p.rel_path === activePath)?.id ?? null),
      );
      pushToast("info", text().toast.refreshed(added, removed));
    });
  };

  const handlePickSource = async () => {
    const picked = await chooseFolder(text().dialogs.photos);
    if (picked) await handleLoadSourceFolder(picked);
  };

  const handlePickOutput = async (): Promise<string | null> => {
    const picked = await chooseFolder(text().dialogs.copy);
    if (!picked) return null;
    try {
      setConfig(await setOutputDir(picked));
      pushToast("success", text().toast.copyFolderSaved(picked));
      return picked;
    } catch (e) {
      pushToast("error", text().toast.failed(text().tasks.settings, errorText(e)));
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
        const name = photosById.get(photoId)?.file_name ?? "";
        const t = text().toast;
        const say =
          record.method === "already_identical"
            ? t.already
            : record.method === "hardlink"
              ? t.linked
              : t.copied;
        pushToast("success", say(name));
      } catch (e) {
        pushToast("error", text().toast.failed(text().tasks.copy, errorText(e)));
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
        pushToast("info", text().toast.undoKept(baseName(res.dest_path)));
        return;
      }
      setPhotos((prev) =>
        prev.map((p) =>
          p.id === res.photo_id
            ? { ...p, copied_to_output: false, copied_dest_path: null, copied_method: null }
            : p,
        ),
      );
      pushToast("info", text().toast.undone(baseName(res.dest_path)));
    } catch (e) {
      pushToast("error", text().toast.failed(text().tasks.undo, errorText(e)));
    }
  }, [undoCount, pushToast]);

  const handleSetCulling = useCallback(
    async (photoId: number, culling: CullingState) => {
      try {
        await setPhotoCulling([photoId], culling);
        setPhotos((prev) => prev.map((p) => (p.id === photoId ? { ...p, culling } : p)));
      } catch (e) {
        pushToast("error", text().toast.failed(text().tasks.marks, errorText(e)));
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
      // Without this the web view reloads the whole page and forgets the open folder
      if (e.key === "F5" || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "r")) {
        e.preventDefault();
        handleRefresh();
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
  });

  /** Runs in its own dialog, which also shows what was found. */
  const handleSearch = async (kind: SearchStep) => {
    const steps: SearchStep[] = kind === "similar" ? ["duplicates", "similar"] : ["duplicates"];
    const run = { kind, steps, photoCount: photos.length };
    const startStep = (step: SearchStep) => {
      setProgress(null);
      setSearchRun({ ...run, result: { kind: "running", step } });
    };
    searchStopped.current = false;
    setIsBusy(true);
    startStep("duplicates");
    try {
      const duplicates = await runDedup();
      setDuplicatesScanned(true);
      applyDeltas(duplicates.updates);

      let groups = 0;
      let grouped = 0;
      if (kind === "similar") {
        // Stop may be pressed just when the first step ends
        if (searchStopped.current) throw new Error("cancelled");
        startStep("similar");
        const similar = await runBurstDetection();
        setBurstsScanned(true);
        applyDeltas(similar.updates);
        groups = similar.report.groups.length;
        grouped = similar.report.total_burst_photos;
      }
      setSearchRun({
        ...run,
        result: {
          kind: "done",
          extraCopies: duplicates.report.duplicate_file_count,
          wastedBytes: duplicates.report.total_wasted_bytes,
          groups,
          grouped,
        },
      });
    } catch (e) {
      const message = errorText(e);
      const stopped = /cancell?ed/i.test(message);
      setSearchRun({ ...run, result: stopped ? { kind: "stopped" } : { kind: "failed", message } });
    } finally {
      setIsBusy(false);
      setProgress(null);
    }
  };

  const handleKeepAllBest = () =>
    runTask(text().tasks.marks, async () => {
      const updates = await autoCullBursts();
      applyDeltas(updates);
      pushToast("success", text().toast.marked(updates.length));
    });

  const handleCullSingleBurst = async (groupId: number, copyBestToOutput: boolean) => {
    if (copyBestToOutput && !config.output_dir) {
      const picked = await handlePickOutput();
      if (!picked) return;
    }
    try {
      const res = await cullSingleBurst(groupId, copyBestToOutput);
      applyDeltas(res.updates);
      if (res.copied_record) setUndoCount((c) => c + 1);
      pushToast("success", res.copied_record ? text().toast.groupCopied : text().toast.groupDone);
    } catch (e) {
      pushToast("error", text().toast.failed(text().tasks.marks, errorText(e)));
    }
  };

  const handlePrepareThumbnails = () => {
    setSettingsOpen(false);
    void runTask(text().tasks.thumbs, async () => {
      const count = await warmThumbnailsCache();
      pushToast("success", text().toast.thumbs(count));
    });
  };

  const handleRejectExtras = () =>
    runTask(text().tasks.marks, async () => {
      const updates = await autoRejectDuplicates();
      applyDeltas(updates);
      pushToast("success", text().toast.marked(updates.length));
    });

  const handlePickSmallDir = async () => {
    const dir = await chooseFolder(text().dialogs.small);
    if (dir) setSmallDir(dir);
  };

  /** Runs in its own dialog, which also shows how it ended. */
  const handleExportSmall = async (which: PhotoChoice, count: number) => {
    if (!smallDir) return;
    const run = {
      which,
      count,
      outputDir: smallDir,
      maxDimension: packOptions.proxy_max_dimension,
    };
    setIsBusy(true);
    setProgress(null);
    setSmallRun({ ...run, result: { kind: "running" } });
    try {
      const report = await exportProxiesBatch(smallDir, which);
      setSmallRun({ ...run, result: { kind: "done", report } });
    } catch (e) {
      const message = errorText(e);
      const stopped = /cancell?ed/i.test(message);
      setSmallRun({ ...run, result: stopped ? { kind: "stopped" } : { kind: "failed", message } });
    } finally {
      setIsBusy(false);
      setProgress(null);
    }
  };

  const handlePackArchive = () =>
    runTask(text().tasks.pack, async () => {
      const path = await pickSaveArchivePath(
        text().dialogs.saveArchive,
        `${sourceDir ? baseName(sourceDir) : "nanopott"}.npot`,
      );
      if (!path) return;
      const report = await packNpotArchive(path, packOptions);
      setLastPackReport(report);
      setOpenArchive({
        path: report.archive_path,
        manifest: await inspectNpotArchive(report.archive_path),
      });
      pushToast("success", text().toast.archiveReady);
    });

  const showArchive = async (path: string) =>
    setOpenArchive({ path, manifest: await inspectNpotArchive(path) });

  const handleOpenArchive = () =>
    runTask(text().tasks.openArchive, async () => {
      const path = await pickArchiveFile(text().dialogs.openArchive);
      if (path) await showArchive(path);
    });

  const handleSaveEntry = async (entryIndex: number) => {
    if (!openArchive) return;
    const outDir = await chooseFolder(text().dialogs.restore);
    if (!outDir) return;
    await runTask(text().tasks.restore, async () => {
      const saved = await extractNpotEntry(openArchive.path, entryIndex, outDir);
      const say = saved.bit_exact ? text().toast.savedOne : text().toast.savedOneSmall;
      pushToast("success", say(baseName(saved.dest_path)));
    });
  };

  const handleVerifyArchive = (path: string) =>
    runTask(text().tasks.check, () => verifyNpotArchive(path));

  const handleRestoreArchive = async (fullQualityOnly: boolean) => {
    if (!openArchive) return null;
    const outDir = await chooseFolder(text().dialogs.restore);
    if (!outDir) return null;
    return runTask(text().tasks.restore, () =>
      restoreNpotArchive(openArchive.path, outDir, fullQualityOnly),
    );
  };

  const handleSaveSettings = async (next: AppConfig) => {
    try {
      const saved = await saveConfig(next);
      setConfig(saved);
      setPackOptions((prev) => ({
        ...prev,
        proxy_max_dimension: saved.proxy_max_dimension,
        proxy_quality: saved.proxy_quality,
      }));
      setSettingsOpen(false);
      pushToast("success", text().toast.settingsSaved);
    } catch (e) {
      pushToast("error", text().toast.failed(text().tasks.settings, errorText(e)));
    }
  };

  const closeStartNew = useCallback(() => setStartNewOpen(false), []);
  const closeHelp = useCallback(() => setHelpOpen(false), []);
  const closeSettings = useCallback(() => setSettingsOpen(false), []);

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
        outputDir={config.output_dir}
        activeTab={activeTab}
        burstGroupCount={similarGroups.length}
        duplicateGroupCount={identicalGroups.length}
        isBusy={isBusy}
        onStartNew={() => setStartNewOpen(true)}
        onPickSource={() => void handlePickSource()}
        onRefresh={handleRefresh}
        onPickOutput={() => void handlePickOutput()}
        onSelectTab={setActiveTab}
        onOpenHelp={() => setHelpOpen(true)}
        onOpenSettings={() => setSettingsOpen(true)}
      />

      <ProgressBanner
        progress={smallRun || searchRun ? null : progress}
        onCancel={() => {
          void cancelActiveOperation();
          pushToast("info", text().toast.stopping);
        }}
      />

      {photos.length === 0 && activeTab !== "archive" ? (
        <Welcome
          recentDirs={config.recent_dirs}
          isBusy={isBusy}
          onPickSource={() => void handlePickSource()}
          onReopen={(dir) => void handleLoadSourceFolder(dir)}
          onOpenArchive={() => setActiveTab("archive")}
        />
      ) : (
        <main className="flex-1 min-h-0 flex flex-col overflow-hidden">
          {activeTab === "cull" && (
            <>
              {gridMode ? (
                <FilmstripGrid
                  photos={filteredPhotos}
                  activeId={activePhoto?.id ?? null}
                  layout="grid"
                  onSelect={setActiveId}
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
                    onSetCulling={(state) => {
                      if (activePhoto) void handleSetCulling(activePhoto.id, state);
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
              groups={similarGroups}
              scanned={burstsScanned}
              isBusy={isBusy}
              onFind={() => void handleSearch("similar")}
              onKeepAllBest={() => void handleKeepAllBest()}
              onKeepBest={(groupId, copyBest) => void handleCullSingleBurst(groupId, copyBest)}
              onShowPhoto={handleInspectFromPanel}
              onCopyPhoto={(id) => void handleCopyPhotoM(id)}
              onSetCulling={(id, state) => void handleSetCulling(id, state)}
            />
          )}

          {activeTab === "duplicates" && (
            <DuplicatesPanel
              groups={identicalGroups}
              scanned={duplicatesScanned}
              isBusy={isBusy}
              onFind={() => void handleSearch("duplicates")}
              onRejectExtras={() => void handleRejectExtras()}
              onShowPhoto={handleInspectFromPanel}
            />
          )}

          {activeTab === "archive" && (
            <ArchivePanel
              hasPhotos={photos.length > 0}
              estimate={estimate}
              packOptions={packOptions}
              packReport={lastPackReport}
              smallCounts={smallCounts}
              smallDir={smallDir}
              sourceDir={sourceDir}
              openArchive={openArchive}
              isBusy={isBusy}
              onPickSource={() => void handlePickSource()}
              onUpdatePackOptions={setPackOptions}
              onPack={() => void handlePackArchive()}
              onPackAgain={() => setLastPackReport(null)}
              onPickSmallDir={() => void handlePickSmallDir()}
              onExportSmall={(which, count) => void handleExportSmall(which, count)}
              onOpenArchive={() => void handleOpenArchive()}
              onSaveEntry={(index) => void handleSaveEntry(index)}
              onVerify={handleVerifyArchive}
              onRestore={handleRestoreArchive}
            />
          )}
        </main>
      )}

      {searchRun && (
        <SearchDialog
          run={searchRun}
          progress={progress}
          onStop={() => {
            searchStopped.current = true;
            void cancelActiveOperation();
          }}
          onClose={closeSearchRun}
        />
      )}

      {smallRun && (
        <SmallCopiesDialog
          run={smallRun}
          progress={progress}
          onStop={() => void cancelActiveOperation()}
          onShowFolder={() =>
            void showFolder(smallRun.outputDir).catch((e) => pushToast("error", errorText(e)))
          }
          onClose={closeSmallRun}
        />
      )}

      {toast && (
        <div
          role="status"
          aria-live="polite"
          className={`fixed bottom-16 right-4 z-[60] max-w-md px-4 py-3 rounded-lg border shadow-2xl text-sm font-medium flex items-center gap-2 ${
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

      {startNewOpen && sourceDir && (
        <StartNewDialog
          sourceDir={sourceDir}
          markedCount={photos.length - counts.unreviewed}
          onOtherFolder={handleCloseFolder}
          onStartOver={handleStartOver}
          onClose={closeStartNew}
        />
      )}

      {helpOpen && <HelpDialog onClose={closeHelp} />}

      {settingsOpen && (
        <SettingsModal
          config={config}
          fsProbe={fsProbe}
          hasPhotos={photos.length > 0}
          onPickOutput={() => chooseFolder(text().dialogs.copy)}
          onPrepareThumbnails={handlePrepareThumbnails}
          onSave={(next) => void handleSaveSettings(next)}
          onClose={closeSettings}
        />
      )}
    </div>
  );
}
