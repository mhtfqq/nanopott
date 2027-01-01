import { SpinnerGap } from "@phosphor-icons/react";
import { useText } from "../i18n";
import type { ProgressUpdate } from "../types";
import { Button, ProgressBar } from "./ui";

interface ProgressBannerProps {
  progress: ProgressUpdate | null;
  onCancel: () => void;
}

export function ProgressBanner({ progress, onCancel }: ProgressBannerProps) {
  const t = useText();
  if (!progress || progress.done) return null;

  const { current, total, operation } = progress;
  const label = t.progress[operation] ?? t.common.working;

  return (
    <div className="shrink-0 border-b border-amber-500/35 bg-[#151310] px-4 py-2.5 flex items-center gap-4 text-sm">
      <SpinnerGap size={18} className="text-amber-400 animate-spin shrink-0" aria-hidden="true" />
      <ProgressBar label={label} current={current} total={total} />
      <Button size="sm" onClick={onCancel}>
        {t.common.stop}
      </Button>
    </div>
  );
}
