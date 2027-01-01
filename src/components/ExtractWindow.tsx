import { useEffect, useRef, useState } from "react";
import { Archive } from "@phosphor-icons/react";
import {
  cancelActiveOperation,
  closeApp,
  extractLaunchedArchive,
  showFolder,
  subscribeProgress,
} from "../api";
import { useText } from "../i18n";
import type { ProgressUpdate, RestoreReport } from "../types";
import { baseName, errorText } from "../utils";
import { Button, Notice, ProgressBar } from "./ui";

/** The small window behind "Extract" in the right-click menu of an archive. */
export function ExtractWindow({ path }: { path: string }) {
  const t = useText();
  const x = t.extract;
  const [progress, setProgress] = useState<ProgressUpdate | null>(null);
  const [report, setReport] = useState<RestoreReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const started = useRef(false);

  useEffect(() => {
    // Development mode runs effects twice, but the photos must be extracted once
    if (started.current) return;
    started.current = true;
    void (async () => {
      try {
        await subscribeProgress(setProgress);
        const result = await extractLaunchedArchive();
        await showFolder(result.output_dir);
        // Small copies need an explanation, otherwise the folder says enough
        if (result.proxy_restored > 0) setReport(result);
        else await closeApp();
      } catch (e) {
        const message = errorText(e);
        if (/cancell?ed/i.test(message)) await closeApp();
        else setError(message);
      }
    })();
  }, []);

  const finished = report !== null || error !== null;

  return (
    <div className="h-screen bg-[#09090B] text-zinc-100 p-5 flex flex-col gap-4">
      <div className="flex items-center gap-2.5 min-w-0">
        <Archive size={22} weight="duotone" className="text-amber-400 shrink-0" aria-hidden />
        <h1 className="font-display font-semibold truncate" title={path}>
          {baseName(path)}
        </h1>
      </div>
      <div className="flex-1 min-h-0 overflow-y-auto">
        {error !== null ? (
          <Notice tone="bad">
            <p>{x.failed}</p>
            <p className="text-xs break-words select-text">{error}</p>
          </Notice>
        ) : report ? (
          <Notice tone="warn">
            <p>{x.done(report.restored_files)}</p>
            <p>{x.small(report.proxy_restored)}</p>
          </Notice>
        ) : (
          <ProgressBar
            label={x.working}
            current={progress?.current ?? 0}
            total={progress?.total ?? 0}
          />
        )}
      </div>
      <div className="flex justify-end">
        <Button onClick={() => void (finished ? closeApp() : cancelActiveOperation())}>
          {finished ? t.common.close : t.common.stop}
        </Button>
      </div>
    </div>
  );
}
