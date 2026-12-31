import { SpinnerGap, StopCircle } from "@phosphor-icons/react";
import type { ProgressUpdate } from "../types";
import { formatBytes } from "../utils";

interface ProgressBannerProps {
  progress: ProgressUpdate | null;
  onCancel: () => void;
}

const OP_LABELS: Record<string, string> = {
  burst: "Burst & Focus Analysis",
  proxy: "Batch Proxy Generator",
  warm_cache: "Pre-warming Thumbnail Cache",
  pack: "Packing .npot Archive (Streaming)",
  verify: "Parallel Integrity Verification",
  restore: "Parallel Archive Restore",
};

export function ProgressBanner({ progress, onCancel }: ProgressBannerProps) {
  if (!progress || progress.done) return null;

  const pct =
    progress.total > 0
      ? Math.min(100, Math.round((progress.current / progress.total) * 100))
      : 0;
  const label = OP_LABELS[progress.operation] ?? progress.operation;
  const hasBytes = progress.bytes_processed > 0 && progress.bytes_output > 0;
  const savedPct = hasBytes
    ? Math.max(
        0,
        ((progress.bytes_processed - progress.bytes_output) / progress.bytes_processed) * 100,
      )
    : null;

  return (
    <div
      role="progressbar"
      aria-valuenow={pct}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-label={label}
      className="shrink-0 border-b border-amber-500/35 bg-[#151310] px-4 py-2 flex items-center justify-between gap-4 text-xs"
    >
      <div className="flex items-center gap-3 min-w-0 flex-1">
        <SpinnerGap size={16} className="text-amber-400 animate-spin shrink-0" aria-hidden="true" />
        <div className="min-w-0 flex-1 space-y-1">
          <div className="flex items-center justify-between gap-3">
            <span className="font-medium text-zinc-100 truncate">
              {label} — <span className="text-zinc-400 font-normal">{progress.message}</span>
            </span>
            <div className="flex items-center gap-3 font-mono-tech text-[11px] shrink-0">
              {hasBytes && savedPct !== null && (
                <span className="text-emerald-400">
                  {formatBytes(progress.bytes_processed)} → {formatBytes(progress.bytes_output)} (
                  {savedPct.toFixed(1)}% saved)
                </span>
              )}
              <span className="text-amber-300 font-semibold">
                {progress.current.toLocaleString()} / {progress.total.toLocaleString()} ({pct}%)
              </span>
            </div>
          </div>
          <div className="h-1.5 w-full rounded-full bg-zinc-800 overflow-hidden">
            <div
              style={{ width: `${pct}%` }}
              className="h-full rounded-full bg-amber-400 transition-all duration-150"
            />
          </div>
        </div>
      </div>

      <button
        type="button"
        onClick={onCancel}
        className="cursor-pointer h-7 px-2.5 rounded-md bg-rose-500/20 hover:bg-rose-500/35 border border-rose-500/50 text-rose-200 font-medium flex items-center gap-1.5 shrink-0 transition-colors"
      >
        <StopCircle size={14} weight="fill" aria-hidden="true" />
        <span>Cancel</span>
      </button>
    </div>
  );
}
