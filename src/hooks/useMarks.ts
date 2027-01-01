import { useState } from "react";
import {
  autoCullBursts,
  autoRejectDuplicates,
  copyPhotoM,
  cullSingleBurst,
  setPhotoCulling,
  undoLastCopy,
} from "../api";
import { text } from "../i18n";
import type { CopyMethod, CullingState, PhotoUpdateDelta } from "../types";
import { baseName } from "../utils";
import type { PhotoLibrary } from "./useLibrary";
import type { Tasks } from "./useTasks";

const FLASH_MS = 260;

/** Keeping, rejecting and copying photos. `getOutputDir` asks for a folder if there is none. */
export function useMarks(
  library: PhotoLibrary,
  tasks: Tasks,
  getOutputDir: () => Promise<string | null>,
) {
  const [undoCount, setUndoCount] = useState(0);
  const [justCopied, setJustCopied] = useState(false);
  const { pushToast, showFailure, runTask } = tasks;

  const mark = async (id: number, culling: CullingState) => {
    try {
      await setPhotoCulling([id], culling);
      library.update([{ id, culling }]);
    } catch (e) {
      showFailure(text().tasks.marks, e);
    }
  };

  const copy = async (id: number) => {
    if (!(await getOutputDir())) return;
    try {
      const record = await copyPhotoM(id);
      library.updateOne(id, ({ culling }) => ({
        copied_to_output: true,
        culling: culling === "unreviewed" ? "keeper" : culling,
      }));
      setUndoCount((count) => count + 1);
      setJustCopied(true);
      window.setTimeout(() => setJustCopied(false), FLASH_MS);
      pushToast("success", copiedText(record.method)(library.photo(id)?.file_name ?? ""));
    } catch (e) {
      showFailure(text().tasks.copy, e);
    }
  };

  const undo = async () => {
    if (undoCount === 0) return;
    try {
      const result = await undoLastCopy();
      setUndoCount((count) => Math.max(0, count - 1));
      const name = baseName(result.dest_path);
      if (result.removed_file) library.update([{ id: result.photo_id, copied_to_output: false }]);
      const { undone, undoKept } = text().toast;
      pushToast("info", result.removed_file ? undone(name) : undoKept(name));
    } catch (e) {
      showFailure(text().tasks.undo, e);
    }
  };

  const markMany = (change: () => Promise<PhotoUpdateDelta[]>) =>
    runTask(text().tasks.marks, async () => {
      const updates = await change();
      library.update(updates);
      pushToast("success", text().toast.marked(updates.length));
    });

  const keepBest = async (groupId: number, copyBest: boolean) => {
    if (copyBest && !(await getOutputDir())) return;
    try {
      const result = await cullSingleBurst(groupId, copyBest);
      library.update(result.updates);
      if (result.copied_record) setUndoCount((count) => count + 1);
      const { groupCopied, groupDone } = text().toast;
      pushToast("success", result.copied_record ? groupCopied : groupDone);
    } catch (e) {
      showFailure(text().tasks.marks, e);
    }
  };

  return {
    undoCount,
    justCopied,
    mark,
    copy,
    undo,
    keepBest,
    keepAllBest: () => markMany(autoCullBursts),
    rejectExtras: () => markMany(autoRejectDuplicates),
    forgetUndo: () => setUndoCount(0),
  };
}

function copiedText(method: CopyMethod): (name: string) => string {
  const { already, linked, copied } = text().toast;
  if (method === "already_identical") return already;
  return method === "hardlink" ? linked : copied;
}
