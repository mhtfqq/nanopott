import { useEffect, useRef, useState } from "react";
import { Archive } from "@phosphor-icons/react";
import {
  cancelActiveOperation,
  closeApp,
  extractLaunchedArchive,
  showExtractedFolder,
  subscribeProgress,
} from "../api";
import { locale, useText } from "../i18n";
import type { ProgressUpdate, RestoreReport } from "../types";
import { baseName, errorText } from "../utils";
import { Button, Notice } from "./ui";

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
        await showExtractedFolder(result.output_dir);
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

  const current = progress?.current ?? 0;
  const total = progress?.total ?? 0;
  const pct = total > 0 ? Math.min(100, Math.round((current / total) * 100)) : 0;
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
          <div
            role="progressbar"
            aria-valuenow={pct}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-label={x.working}
            className="space-y-2 text-sm"
          >
            <div className="flex justify-between gap-3">
              <span>{x.working}</span>
              {total > 0 && (
                <span className="text-zinc-300">
                  {current.toLocaleString(locale())} / {total.toLocaleString(locale())}
                </span>
              )}
            </div>
            <div className="h-1.5 rounded-full bg-zinc-800 overflow-hidden">
              <div style={{ width: `${pct}%` }} className="h-full bg-amber-400 transition-all" />
            </div>
          </div>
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
