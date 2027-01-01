import { useCallback, useEffect, useRef, useState } from "react";
import {
  cancelActiveOperation,
  closeFolder,
  forgetFotoyuLogin,
  forgetRecentDir,
  getConfig,
  isDemo,
  pickFolder,
  probeCopyCapability,
  saveConfig,
  scanSourceFolder,
  setOutputDir,
  showFolder,
  startFolderOver,
  uploadToFotoyu,
  warmThumbnailsCache,
} from "./api";
import { ArchivePanel } from "./components/ArchivePanel";
import { BurstPanel } from "./components/BurstPanel";
import { DuplicatesPanel } from "./components/DuplicatesPanel";
import { FilmstripGrid } from "./components/FilmstripGrid";
import { HelpDialog } from "./components/HelpDialog";
import { LoupeViewer, NoPhotos } from "./components/LoupeViewer";
import { NameSearch } from "./components/NameSearch";
import { ProgressBanner } from "./components/ProgressBanner";
import { SearchDialog } from "./components/SearchDialog";
import { SettingsModal } from "./components/SettingsModal";
import { SmallCopiesDialog } from "./components/SmallCopiesDialog";
import { StartNewDialog } from "./components/StartNewDialog";
import { StatusFooter } from "./components/StatusFooter";
import { Toast } from "./components/Toast";
import { TopBar } from "./components/TopBar";
import { Welcome } from "./components/Welcome";
import { useArchive } from "./hooks/useArchive";
import { useLibrary } from "./hooks/useLibrary";
import { useMarks } from "./hooks/useMarks";
import { useSearch } from "./hooks/useSearch";
import { useSmallCopies } from "./hooks/useSmallCopies";
import { useStable } from "./hooks/useStable";
import { useTasks } from "./hooks/useTasks";
import { setLanguage, text } from "./i18n";
import { language } from "./i18n/language";
import { compareFolders, indexInNextRow } from "./photos";
import { shortcutFor } from "./shortcuts";
import type {
  AppConfig,
  CullingState,
  FsCapabilityProbe,
  ScanResult,
  WorkspaceTab,
} from "./types";
import { errorText, formatBytes } from "./utils";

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

const INFO_KEY = "nanopott.info";
const rememberInfo = (shown: boolean) => localStorage.setItem(INFO_KEY, shown ? "on" : "off");

type OpenDialog = "start_new" | "help" | "settings" | null;

/** What a scan could not read, as the start of a message. */
function skippedText({ skipped }: ScanResult): string[] {
  return skipped.length > 0 ? [text().toast.skipped(skipped.length, skipped[0])] : [];
}

function isTypingIn(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName);
}

export default function App({ archiveToOpen }: { archiveToOpen: string | null }) {
  const [config, setConfig] = useState(DEFAULT_CONFIG);
  const [activeTab, setActiveTab] = useState<WorkspaceTab>("cull");
  const [gridMode, setGridMode] = useState(false);
  const [zoomed, setZoomed] = useState(false);
  const [infoShown, setInfoShown] = useState(() => localStorage.getItem(INFO_KEY) !== "off");
  const [dialog, setDialog] = useState<OpenDialog>(null);
  const [fsProbe, setFsProbe] = useState<FsCapabilityProbe | null>(null);

  const tasks = useTasks();
  const { isBusy, progress, pushToast, showFailure, runTask } = tasks;
  const library = useLibrary();
  const { sourceDir, photos, counts, shown, activeIndex, activePhoto } = library;

  /** Folder dialog that reports its own failures; `null` means nothing was chosen. */
  const chooseFolder = async (title: string): Promise<string | null> => {
    try {
      return await pickFolder(title);
    } catch (e) {
      showFailure(text().tasks.folder, e);
      return null;
    }
  };

  const pickOutput = async (): Promise<string | null> => {
    const picked = await chooseFolder(text().dialogs.copy);
    if (!picked) return null;
    try {
      setConfig(await setOutputDir(picked));
      pushToast("success", text().toast.copyFolderSaved(picked));
      return picked;
    } catch (e) {
      showFailure(text().tasks.settings, e);
      return null;
    }
  };

  const marks = useMarks(library, tasks, async () => config.output_dir ?? (await pickOutput()));
  const search = useSearch(library, tasks);
  const archive = useArchive({
    library,
    tasks,
    chooseFolder,
    isShown: activeTab === "archive",
  });
  const smallCopies = useSmallCopies(tasks, config.proxy_max_dimension, chooseFolder);

  /** Shows a folder from its first photo; `null` leads back to the start page. */
  const showPhotosOf = (scan: ScanResult | null) => {
    library.show(scan);
    search.forget();
    marks.forgetUndo();
    archive.packAgain();
    setZoomed(false);
  };

  /** What only a new piece of work resets, on top of `showPhotosOf`. */
  const clearWorkspace = () => {
    smallCopies.forgetDir();
    archive.close();
    setGridMode(false);
    setActiveTab("cull");
  };

  const loadFolder = (path: string) =>
    runTask(text().tasks.open, async () => {
      const scan = await scanSourceFolder(path);
      const t = text().toast;
      showPhotosOf(scan);
      const skipped = skippedText(scan);
      if (scan.photos.length === 0) {
        pushToast("error", [t.noPhotos(scan.source_dir), ...skipped].join(". "));
        return;
      }
      const marked = scan.photos.some((p) => p.culling !== "unreviewed" || p.copied_to_output);
      const opened = t.opened(scan.photos.length, formatBytes(scan.total_bytes));
      const message = [...skipped, opened, ...(marked ? [t.restoredMarks] : [])].join(". ");
      pushToast(skipped.length > 0 ? "error" : "info", message);
    });

  const pickSource = async () => {
    const picked = await chooseFolder(text().dialogs.photos);
    if (picked) await loadFolder(picked);
  };

  const forgetFolder = (dir: string) =>
    forgetRecentDir(dir).then(setConfig, (e) => showFailure(text().tasks.settings, e));

  const clearCookies = async () => {
    await forgetFotoyuLogin();
    // macOS can only clear everything that the web view stored
    setLanguage(language());
    rememberInfo(infoShown);
  };

  /** Reads the open folder again. Marks, the current photo and the filter stay as they are. */
  const refresh = () => {
    if (!sourceDir || isBusy) return;
    void runTask(text().tasks.refresh, async () => {
      const scan = await scanSourceFolder(sourceDir);
      const { added, removed } = compareFolders(photos, scan.photos);
      library.replace(scan.photos, activePhoto?.rel_path);
      const skipped = skippedText(scan);
      const message = [...skipped, text().toast.refreshed(added, removed)].join(". ");
      pushToast(skipped.length > 0 ? "error" : "info", message);
    });
  };

  const leaveFolder = () => {
    setDialog(null);
    void runTask(text().tasks.close, async () => {
      setConfig(await closeFolder());
      showPhotosOf(null);
      clearWorkspace();
    });
  };

  const startOver = () => {
    setDialog(null);
    if (!sourceDir) return;
    void runTask(text().tasks.startOver, async () => {
      const scan = await startFolderOver(sourceDir);
      setConfig(await getConfig());
      showPhotosOf(scan);
      clearWorkspace();
      pushToast("success", text().toast.startedOver(scan.photos.length));
    });
  };

  const prepareThumbnails = () => {
    setDialog(null);
    void runTask(text().tasks.thumbs, async () => {
      const count = await warmThumbnailsCache();
      pushToast("success", text().toast.thumbs(count));
    });
  };

  const saveSettings = async (next: AppConfig) => {
    try {
      const saved = await saveConfig(next);
      setConfig(saved);
      archive.applySettings(saved);
      setDialog(null);
      pushToast("success", text().toast.settingsSaved);
    } catch (e) {
      showFailure(text().tasks.settings, e);
    }
  };

  useEffect(() => {
    getConfig()
      .then((saved) => {
        setConfig(saved);
        archive.applySettings(saved);
        if (isDemo() && saved.last_source_dir) void loadFolder(saved.last_source_dir);
      })
      .catch((e) => pushToast("error", errorText(e)));
    // An archive that was double-clicked in the file manager
    if (archiveToOpen) {
      setActiveTab("archive");
      void archive.openFile(archiveToOpen);
    }
    // Only when the app starts
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Which kinds of copies are possible depends on both folders
  useEffect(() => {
    let outdated = false;
    const show = (probe: FsCapabilityProbe | null) => {
      if (!outdated) setFsProbe(probe);
    };
    if (sourceDir && config.output_dir) {
      probeCopyCapability(sourceDir, config.output_dir).then(show, () => show(null));
    } else {
      show(null);
    }
    return () => {
      outdated = true;
    };
  }, [sourceDir, config.output_dir]);

  const goTo = (index: number) => {
    if (shown.length === 0) return;
    library.setActiveId(shown[Math.max(0, Math.min(shown.length - 1, index))].id);
    setZoomed(false);
  };
  const step = (delta: number) => goTo(activeIndex + delta);
  const stepRow = (direction: 1 | -1) =>
    goTo(indexInNextRow(activeIndex, shown.length, direction));

  const searchInput = useRef<HTMLInputElement>(null);
  const openNameSearch = () => {
    if (library.nameQuery === null) library.searchName("");
    else searchInput.current?.select();
  };
  const closeNameSearch = () => {
    // Stay on the photo that was found
    if (activePhoto) library.setActiveId(activePhoto.id);
    library.searchName(null);
  };
  const markActive = (state: CullingState) => {
    if (activePhoto) void marks.mark(activePhoto.id, state);
  };
  const copyActive = () => {
    if (activePhoto) void marks.copy(activePhoto.id);
  };
  const toggleGrid = () => {
    setGridMode((on) => !on);
    setZoomed(false);
  };

  const toggleInfo = () => {
    rememberInfo(!infoShown);
    setInfoShown(!infoShown);
    // The enlargement was measured for the old width
    setZoomed(false);
  };

  const onKeyDown = useStable((e: KeyboardEvent) => {
    const shortcut = shortcutFor(e, { tab: activeTab, isTyping: isTypingIn(e.target) });
    if (!shortcut) return;
    const { kind } = shortcut;
    if (kind === "zoom" && (gridMode || !activePhoto)) return;
    if ((kind === "up" || kind === "down") && !gridMode) return;
    if (kind === "find" && photos.length === 0) return;
    if (kind === "close_search" && library.nameQuery === null) return;
    e.preventDefault();
    // A photo that was clicked before must not react to Space or Enter after the arrows moved on
    if (gridMode && e.key.startsWith("Arrow") && document.activeElement instanceof HTMLElement) {
      document.activeElement.blur();
    }
    switch (shortcut.kind) {
      case "refresh":
        return refresh();
      case "undo":
        return void marks.undo();
      case "tab":
        return setActiveTab(shortcut.tab);
      case "next":
        return step(1);
      case "previous":
        return step(-1);
      case "up":
        return stepRow(-1);
      case "down":
        return stepRow(1);
      case "find":
        return openNameSearch();
      case "close_search":
        return closeNameSearch();
      case "copy":
        return copyActive();
      case "toggle":
        return markActive(activePhoto?.culling === shortcut.mark ? "unreviewed" : shortcut.mark);
      case "unmark":
        return markActive("unreviewed");
      case "zoom":
        return setZoomed((on) => !on);
      case "grid":
        return toggleGrid();
      case "info":
        return gridMode ? undefined : toggleInfo();
      case "ignore":
        return;
    }
  });
  useEffect(() => {
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onKeyDown]);

  // These never change, so that a marked photo does not draw the whole window again
  const onPickSource = useStable(() => void pickSource());
  const onPickOutput = useStable(() => void pickOutput());
  const onRefresh = useStable(refresh);
  const onStartNew = useCallback(() => setDialog("start_new"), []);
  const onOpenHelp = useCallback(() => setDialog("help"), []);
  const onOpenSettings = useCallback(() => setDialog("settings"), []);
  const closeDialog = useCallback(() => setDialog(null), []);
  const onToggleZoom = useCallback(() => setZoomed((on) => !on), []);
  const onToggleInfo = useStable(toggleInfo);
  const onPrev = useStable(() => step(-1));
  const onNext = useStable(() => step(1));
  const onCopyActive = useStable(copyActive);
  const onMarkActive = useStable(markActive);
  const onSelect = useStable((id: number) => {
    library.setActiveId(id);
    setZoomed(false);
  });
  const onOpenFromGrid = useStable((id: number) => {
    library.setActiveId(id);
    setGridMode(false);
  });
  const onToggleGrid = useStable(toggleGrid);
  const onFindName = useStable(openNameSearch);
  const onUndo = useStable(() => void marks.undo());
  const onShowPhoto = useStable((id: number) => {
    library.setFilter("all");
    library.searchName(null);
    library.setActiveId(id);
    setGridMode(false);
    setActiveTab("cull");
  });
  const onFindSimilar = useStable(() => void search.find("similar"));
  const onFindDuplicates = useStable(() => void search.find("duplicates"));
  const onKeepAllBest = useStable(() => void marks.keepAllBest());
  const onRejectExtras = useStable(() => void marks.rejectExtras());
  const onKeepBest = useStable((id: number, copy: boolean) => void marks.keepBest(id, copy));
  const onCopyPhoto = useStable((id: number) => void marks.copy(id));
  const onMarkPhoto = useStable((id: number, state: CullingState) => void marks.mark(id, state));

  return (
    <div className="w-full h-full flex flex-col bg-[#09090B] text-zinc-100 overflow-hidden">
      <TopBar
        sourceDir={sourceDir}
        outputDir={config.output_dir}
        activeTab={activeTab}
        burstGroupCount={counts.similarGroups}
        duplicateGroupCount={counts.duplicateGroups}
        isBusy={isBusy}
        onStartNew={onStartNew}
        onPickSource={onPickSource}
        onRefresh={onRefresh}
        onPickOutput={onPickOutput}
        onSelectTab={setActiveTab}
        onOpenHelp={onOpenHelp}
        onOpenSettings={onOpenSettings}
      />

      <ProgressBanner
        progress={smallCopies.run || search.run ? null : progress}
        onCancel={() => {
          void cancelActiveOperation();
          pushToast("info", text().toast.stopping);
        }}
      />

      {photos.length === 0 && activeTab !== "archive" ? (
        <Welcome
          recentDirs={config.recent_dirs}
          isBusy={isBusy}
          onPickSource={onPickSource}
          onReopen={(dir) => void loadFolder(dir)}
          onForget={(dir) => void forgetFolder(dir)}
          onOpenArchive={() => setActiveTab("archive")}
        />
      ) : (
        <main className="flex-1 min-h-0 flex flex-col overflow-hidden">
          {activeTab === "cull" && (
            <>
              {library.nameQuery !== null && (
                <NameSearch
                  query={library.nameQuery}
                  found={shown.length}
                  input={searchInput}
                  onChange={library.searchName}
                  onClose={closeNameSearch}
                />
              )}
              {!activePhoto ? (
                <NoPhotos searching={Boolean(library.nameQuery?.trim())} />
              ) : gridMode ? (
                <FilmstripGrid
                  photos={shown}
                  activeIndex={activeIndex}
                  layout="grid"
                  onSelect={library.setActiveId}
                  onDoubleClickPhoto={onOpenFromGrid}
                />
              ) : (
                <>
                  <LoupeViewer
                    photo={activePhoto}
                    neighbors={library.neighbors}
                    indexInView={activeIndex}
                    totalInView={shown.length}
                    zoomed={zoomed}
                    justCopiedFlash={marks.justCopied}
                    infoShown={infoShown}
                    onToggleInfo={onToggleInfo}
                    onToggleZoom={onToggleZoom}
                    onPrev={onPrev}
                    onNext={onNext}
                    onCopyM={onCopyActive}
                    onSetCulling={onMarkActive}
                  />
                  <FilmstripGrid
                    photos={shown}
                    activeIndex={activeIndex}
                    layout="filmstrip"
                    onSelect={onSelect}
                  />
                </>
              )}
              <StatusFooter
                filter={library.filter}
                counts={counts.filters}
                gridMode={gridMode}
                undoCount={marks.undoCount}
                onFilterChange={library.setFilter}
                onFind={onFindName}
                onToggleGrid={onToggleGrid}
                onUndo={onUndo}
              />
            </>
          )}

          {activeTab === "bursts" && (
            <BurstPanel
              photos={photos}
              scanned={search.searched.similar}
              isBusy={isBusy}
              onFind={onFindSimilar}
              onKeepAllBest={onKeepAllBest}
              onKeepBest={onKeepBest}
              onShowPhoto={onShowPhoto}
              onCopyPhoto={onCopyPhoto}
              onSetCulling={onMarkPhoto}
            />
          )}

          {activeTab === "duplicates" && (
            <DuplicatesPanel
              photos={photos}
              scanned={search.searched.duplicates}
              isBusy={isBusy}
              onFind={onFindDuplicates}
              onRejectExtras={onRejectExtras}
              onShowPhoto={onShowPhoto}
            />
          )}

          {activeTab === "archive" && (
            <ArchivePanel
              hasPhotos={photos.length > 0}
              estimate={photos.length > 0 ? archive.estimate : null}
              packOptions={archive.options}
              packReport={archive.packReport}
              smallCounts={counts.choices}
              smallDir={smallCopies.dir}
              sourceDir={sourceDir}
              openArchive={archive.opened}
              isBusy={isBusy}
              onPickSource={onPickSource}
              onUpdatePackOptions={archive.setOptions}
              onPack={() => void archive.pack()}
              onPackAgain={archive.packAgain}
              onPickSmallDir={() => void smallCopies.chooseDir()}
              onExportSmall={(which, count) => void smallCopies.start(which, count)}
              onOpenArchive={() => void archive.chooseFile()}
              onSaveEntry={(index) => void archive.saveEntry(index)}
              onVerify={archive.verify}
              onRestore={archive.restore}
            />
          )}
        </main>
      )}

      {search.run && (
        <SearchDialog
          run={search.run}
          progress={progress}
          onStop={search.stop}
          onClose={search.close}
        />
      )}

      {smallCopies.run && (
        <SmallCopiesDialog
          run={smallCopies.run}
          progress={progress}
          onStop={() => void cancelActiveOperation()}
          onShowFolder={(dir) =>
            void showFolder(dir).catch((e) => pushToast("error", errorText(e)))
          }
          onFotoyu={(files) =>
            uploadToFotoyu(files).catch((e) => pushToast("error", errorText(e)))
          }
          onClose={smallCopies.close}
        />
      )}

      {tasks.toast && <Toast notice={tasks.toast} />}

      {dialog === "start_new" && sourceDir && (
        <StartNewDialog
          sourceDir={sourceDir}
          markedCount={photos.length - counts.filters.unreviewed}
          onOtherFolder={leaveFolder}
          onStartOver={startOver}
          onClose={closeDialog}
        />
      )}

      {dialog === "help" && <HelpDialog onClose={closeDialog} />}

      {dialog === "settings" && (
        <SettingsModal
          config={config}
          fsProbe={fsProbe}
          hasPhotos={photos.length > 0}
          onPickOutput={() => chooseFolder(text().dialogs.copy)}
          onPrepareThumbnails={prepareThumbnails}
          onClearCookies={clearCookies}
          onSave={(next) => void saveSettings(next)}
          onClose={closeDialog}
        />
      )}
    </div>
  );
}
