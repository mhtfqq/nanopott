import { FolderOpen, UploadSimple } from "@phosphor-icons/react";
import { useEffect, useState, type ReactNode } from "react";
import { subscribeFotoyu, type FotoyuNews } from "../api";
import { useText } from "../i18n";
import type { BatchProxyReport, PhotoChoice, ProgressUpdate } from "../types";
import { formatBytes } from "../utils";
import { Button, Dialog, Notice, ProgressBar } from "./ui";

/** One run of "Make small copies", from the moment Start is pressed. */
export interface SmallCopiesRun {
  which: PhotoChoice;
  count: number;
  outputDir: string;
  maxDimension: number;
  result:
    | { kind: "running" }
    | { kind: "done"; report: BatchProxyReport }
    | { kind: "stopped" }
    | { kind: "failed"; message: string };
}

interface SmallCopiesDialogProps {
  run: SmallCopiesRun;
  progress: ProgressUpdate | null;
  onStop: () => void;
  onShowFolder: (dir: string) => void;
  onFotoyu: (files: string[]) => Promise<void>;
  onClose: () => void;
}

export function SmallCopiesDialog({
  run,
  progress,
  onStop,
  onShowFolder,
  onFotoyu,
  onClose,
}: SmallCopiesDialogProps) {
  const t = useText();
  const s = t.archive.small;
  const { result } = run;
  const running = result.kind === "running";
  const [opening, setOpening] = useState(false);
  const [news, setNews] = useState<FotoyuNews>("closed");
  const files = result.kind === "done" ? result.report.files : [];

  useEffect(() => {
    const subscription = subscribeFotoyu(setNews);
    return () => void subscription.then((stop) => stop());
  }, []);

  const openFotoyu = async () => {
    setOpening(true);
    await onFotoyu(files);
    setOpening(false);
  };

  return (
    <Dialog
      title={s.dialogTitle[result.kind]}
      onClose={running ? undefined : onClose}
      footer={
        running ? (
          <Button onClick={onStop}>{t.common.stop}</Button>
        ) : (
          <>
            {files.length > 0 && (
              <Button
                tone="fotoyu"
                icon={UploadSimple}
                title={s.fotoyuHint}
                disabled={opening}
                className="mr-auto"
                onClick={() => void openFotoyu()}
              >
                {s.fotoyu}
              </Button>
            )}
            <Button onClick={onClose}>{t.common.close}</Button>
            {result.kind !== "failed" && (
              <Button tone="primary" icon={FolderOpen} onClick={() => onShowFolder(run.outputDir)}>
                {s.showFolder}
              </Button>
            )}
          </>
        )
      }
    >
      <div className="space-y-5">
        {result.kind === "running" && (
          <ProgressBar
            label={s.working}
            current={progress?.current ?? 0}
            total={progress?.total ?? run.count}
          />
        )}
        {result.kind === "done" && (
          <Notice tone={result.report.failed_count > 0 ? "warn" : "good"}>
            <p>{s.done(result.report.exported_count)}</p>
            {result.report.failed_count > 0 && <p>{s.failed(result.report.failed_count)}</p>}
          </Notice>
        )}
        {result.kind === "stopped" && <Notice tone="warn">{s.stopped}</Notice>}
        {result.kind === "failed" && (
          <Notice tone="bad">
            <p className="break-words select-text">{result.message}</p>
          </Notice>
        )}

        <dl className="rounded-lg border border-[#27272A] divide-y divide-[#222228] text-sm">
          <Row label={s.rowPhotos}>{`${s.choices[run.which].label} (${t.common.photos(run.count)})`}</Row>
          <Row label={s.rowPixels}>{s.pixels(run.maxDimension)}</Row>
          {result.kind === "done" && (
            <Row label={s.rowSize}>
              {s.sizeChange(
                formatBytes(result.report.total_original_bytes),
                formatBytes(result.report.total_proxy_bytes),
              )}
            </Row>
          )}
          <Row label={s.rowNames}>{s.names}</Row>
          <Row label={s.rowFolder}>
            <span className="break-all select-text">{run.outputDir}</span>
          </Row>
        </dl>

        {news !== "closed" && (
          <Notice tone={news === "added" ? "good" : "info"}>
            <p>{s.fotoyuNews[news](files.length)}</p>
          </Notice>
        )}
      </div>
    </Dialog>
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="px-3.5 py-2.5 flex gap-4">
      <dt className="w-32 shrink-0 text-zinc-400">{label}</dt>
      <dd className="flex-1 min-w-0 text-zinc-100">{children}</dd>
    </div>
  );
}
