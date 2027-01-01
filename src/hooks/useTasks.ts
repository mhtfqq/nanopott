import { useCallback, useEffect, useRef, useState } from "react";
import { subscribeProgress } from "../api";
import { text } from "../i18n";
import type { ProgressUpdate } from "../types";
import { errorText, isCancelled } from "../utils";

export interface ToastNotice {
  id: number;
  kind: "success" | "info" | "error";
  message: string;
}

/** Long operations, one at a time, and the short messages about how they ended. */
export function useTasks() {
  const [isBusy, setIsBusy] = useState(false);
  const [progress, setProgress] = useState<ProgressUpdate | null>(null);
  const [toast, setToast] = useState<ToastNotice | null>(null);

  const toastId = useRef(0);
  const pushToast = useCallback((kind: ToastNotice["kind"], message: string) => {
    const id = ++toastId.current;
    setToast({ id, kind, message });
    window.setTimeout(
      () => setToast((curr) => (curr?.id === id ? null : curr)),
      kind === "error" ? 9000 : 3600,
    );
  }, []);

  useEffect(() => {
    const subscription = subscribeProgress((update) => setProgress(update.done ? null : update));
    return () => {
      void subscription.then((unlisten) => unlisten());
    };
  }, []);

  const showFailure = useCallback(
    (task: string, error: unknown) =>
      pushToast("error", text().toast.failed(task, errorText(error))),
    [pushToast],
  );

  /** Marks the app as busy while `task` runs; failures are up to the caller. */
  const whileBusy = useCallback(async <T>(task: () => Promise<T>): Promise<T> => {
    setIsBusy(true);
    setProgress(null);
    try {
      return await task();
    } finally {
      setIsBusy(false);
      setProgress(null);
    }
  }, []);

  /** Runs a long operation and turns any failure into a message. */
  const runTask = useCallback(
    async <T>(label: string, task: () => Promise<T>): Promise<T | null> => {
      try {
        return await whileBusy(task);
      } catch (e) {
        if (isCancelled(e)) pushToast("info", text().toast.stopped(label));
        else showFailure(label, e);
        return null;
      }
    },
    [whileBusy, pushToast, showFailure],
  );

  return { isBusy, progress, setProgress, toast, pushToast, showFailure, whileBusy, runTask };
}

export type Tasks = ReturnType<typeof useTasks>;
