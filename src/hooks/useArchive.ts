import { useEffect, useState } from "react";
import {
  estimateSavings,
  extractNpotEntry,
  inspectNpotArchive,
  packNpotArchive,
  pickArchiveFile,
  pickSaveArchivePath,
  restoreNpotArchive,
  verifyNpotArchive,
} from "../api";
import type { OpenArchive } from "../components/archive/types";
import { text } from "../i18n";
import type { AppConfig, ArchiveSavingsEstimate, PackOptions, PackReport } from "../types";
import { baseName, errorText } from "../utils";
import type { PhotoLibrary } from "./useLibrary";
import type { Tasks } from "./useTasks";

const DEFAULT_OPTIONS: PackOptions = {
  archive_rejects_as_proxy: true,
  include_unreviewed_as_keeper: true,
  include_rejects_as_keeper: true,
  proxy_max_dimension: 1440,
  proxy_quality: 70,
  verify_lossless_roundtrip: true,
};

/** Making, opening and restoring archives. */
export function useArchive({
  library: { photos, sourceDir },
  tasks: { runTask, pushToast },
  chooseFolder,
  isShown,
}: {
  library: PhotoLibrary;
  tasks: Tasks;
  chooseFolder: (title: string) => Promise<string | null>;
  isShown: boolean;
}) {
  const [options, setOptions] = useState(DEFAULT_OPTIONS);
  const [estimate, setEstimate] = useState<ArchiveSavingsEstimate | null>(null);
  const [packReport, setPackReport] = useState<PackReport | null>(null);
  const [opened, setOpened] = useState<OpenArchive | null>(null);

  // Every mark changes the estimate, but it is only needed while it can be seen
  useEffect(() => {
    if (!isShown || photos.length === 0) return;
    let outdated = false;
    estimateSavings(options)
      .then((next) => {
        if (!outdated) setEstimate(next);
      })
      .catch(() => {});
    return () => {
      outdated = true;
    };
  }, [isShown, photos, options]);

  const show = async (path: string) => {
    setOpened({ path, manifest: await inspectNpotArchive(path) });
  };

  const pack = () =>
    runTask(text().tasks.pack, async () => {
      const name = `${sourceDir ? baseName(sourceDir) : "nanopott"}.npot`;
      const path = await pickSaveArchivePath(text().dialogs.saveArchive, name);
      if (!path) return;
      try {
        const report = await packNpotArchive(path, options);
        setPackReport(report);
        await show(report.archive_path);
        pushToast("success", text().toast.archiveReady);
      } catch (e) {
        if (!/already exists/.test(errorText(e))) throw e;
        pushToast("error", text().toast.archiveExists);
      }
    });

  const saveEntry = async (index: number) => {
    if (!opened) return;
    const outDir = await chooseFolder(text().dialogs.restore);
    if (!outDir) return;
    await runTask(text().tasks.restore, async () => {
      const saved = await extractNpotEntry(opened.path, index, outDir);
      const { savedOne, savedOneSmall } = text().toast;
      pushToast("success", (saved.bit_exact ? savedOne : savedOneSmall)(baseName(saved.dest_path)));
    });
  };

  const restore = async (fullQualityOnly: boolean) => {
    if (!opened) return null;
    const outDir = await chooseFolder(text().dialogs.restore);
    if (!outDir) return null;
    return runTask(text().tasks.restore, () =>
      restoreNpotArchive(opened.path, outDir, fullQualityOnly),
    );
  };

  return {
    options,
    setOptions,
    estimate,
    packReport,
    opened,
    pack,
    packAgain: () => setPackReport(null),
    openFile: (path: string) => runTask(text().tasks.openArchive, () => show(path)),
    chooseFile: () =>
      runTask(text().tasks.openArchive, async () => {
        const path = await pickArchiveFile(text().dialogs.openArchive);
        if (path) await show(path);
      }),
    saveEntry,
    verify: (path: string) => runTask(text().tasks.check, () => verifyNpotArchive(path)),
    restore,
    applySettings: ({ proxy_max_dimension, proxy_quality }: AppConfig) =>
      setOptions((before) => ({ ...before, proxy_max_dimension, proxy_quality })),
    close: () => setOpened(null),
  };
}
