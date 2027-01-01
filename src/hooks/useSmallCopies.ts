import { useCallback, useState } from "react";
import { exportProxiesBatch } from "../api";
import type { SmallCopiesRun } from "../components/SmallCopiesDialog";
import { text } from "../i18n";
import type { PhotoChoice } from "../types";
import { errorText, isCancelled } from "../utils";
import type { Tasks } from "./useTasks";

/** Making small copies. It has its own dialog, which also shows how it ended. */
export function useSmallCopies(
  tasks: Tasks,
  maxDimension: number,
  chooseFolder: (title: string) => Promise<string | null>,
) {
  const [dir, setDir] = useState<string | null>(null);
  const [run, setRun] = useState<SmallCopiesRun | null>(null);

  const start = async (which: PhotoChoice, count: number) => {
    if (!dir) return;
    const common = { which, count, outputDir: dir, maxDimension };
    setRun({ ...common, result: { kind: "running" } });
    try {
      const report = await tasks.whileBusy(() => exportProxiesBatch(dir, which));
      setRun({ ...common, result: { kind: "done", report } });
    } catch (e) {
      setRun({
        ...common,
        result: isCancelled(e) ? { kind: "stopped" } : { kind: "failed", message: errorText(e) },
      });
    }
  };

  return {
    dir,
    run,
    start,
    chooseDir: async () => {
      const chosen = await chooseFolder(text().dialogs.small);
      if (chosen) setDir(chosen);
    },
    forgetDir: () => setDir(null),
    close: useCallback(() => setRun(null), []),
  };
}
