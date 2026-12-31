import { SpinnerGap } from "@phosphor-icons/react";
import { locale, useText } from "../i18n";
import type { ProgressUpdate } from "../types";
import { Button } from "./ui";

interface ProgressBannerProps {
  progress: ProgressUpdate | null;
  onCancel: () => void;
}

export function ProgressBanner({ progress, onCancel }: ProgressBannerProps) {
  const t = useText();
  if (!progress || progress.done) return null;

  const { current, total, operation } = progress;
  const pct = total > 0 ? Math.min(100, Math.round((current / total) * 100)) : 0;
  const label = t.progress[operation] ?? t.common.working;

  return (
    <div className="shrink-0 border-b border-amber-500/35 bg-[#151310] px-4 py-2.5 flex items-center gap-4 text-sm">
      <SpinnerGap size={18} className="text-amber-400 animate-spin shrink-0" aria-hidden="true" />
      <div
        role="progressbar"
        aria-valuenow={pct}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-label={label}
        className="flex-1 space-y-1.5"
      >
        <div className="flex justify-between gap-3">
          <span className="text-zinc-100">{label}</span>
          <span className="text-zinc-300">
            {current.toLocaleString(locale())} / {total.toLocaleString(locale())}
          </span>
        </div>
        <div className="h-1.5 rounded-full bg-zinc-800 overflow-hidden">
          <div style={{ width: `${pct}%` }} className="h-full bg-amber-400 transition-all" />
        </div>
      </div>
      <Button size="sm" onClick={onCancel}>
        {t.common.stop}
      </Button>
    </div>
  );
}
