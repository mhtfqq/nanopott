import { useCallback, useRef, useState } from "react";
import { cancelActiveOperation, runBurstDetection, runDedup } from "../api";
import type { SearchRun, SearchStep } from "../components/SearchDialog";
import { errorText, isCancelled } from "../utils";
import type { PhotoLibrary } from "./useLibrary";
import type { Tasks } from "./useTasks";

/** Searching for duplicates and similar shots. It has its own dialog, which also shows the result. */
export function useSearch(library: PhotoLibrary, tasks: Tasks) {
  const [run, setRun] = useState<SearchRun | null>(null);
  // Whether a search ran for this folder, to tell "nothing found" from "not searched yet"
  const [searched, setSearched] = useState({ similar: false, duplicates: false });
  const stopped = useRef(false);

  const find = async (kind: SearchStep) => {
    const steps: SearchStep[] = kind === "similar" ? ["duplicates", "similar"] : ["duplicates"];
    const common = { kind, steps, photoCount: library.photos.length };
    const startStep = (step: SearchStep) => {
      tasks.setProgress(null);
      setRun({ ...common, result: { kind: "running", step } });
    };
    stopped.current = false;
    try {
      await tasks.whileBusy(async () => {
        startStep("duplicates");
        const { report, updates } = await runDedup();
        setSearched((before) => ({ ...before, duplicates: true }));
        library.update(updates);

        let groups = 0;
        let grouped = 0;
        if (kind === "similar") {
          // Stop may be pressed just when the first step ends
          if (stopped.current) throw new Error("cancelled");
          startStep("similar");
          const similar = await runBurstDetection();
          setSearched((before) => ({ ...before, similar: true }));
          library.update(similar.updates);
          groups = similar.report.groups.length;
          grouped = similar.report.total_burst_photos;
        }
        const extraCopies = report.duplicate_file_count;
        const wastedBytes = report.total_wasted_bytes;
        setRun({
          ...common,
          result: { kind: "done", extraCopies, wastedBytes, groups, grouped },
        });
      });
    } catch (e) {
      setRun({
        ...common,
        result: isCancelled(e) ? { kind: "stopped" } : { kind: "failed", message: errorText(e) },
      });
    }
  };

  const stop = () => {
    stopped.current = true;
    void cancelActiveOperation();
  };

  return {
    run,
    searched,
    find,
    stop,
    close: useCallback(() => setRun(null), []),
    forget: () => setSearched({ similar: false, duplicates: false }),
  };
}
