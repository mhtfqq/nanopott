import {
  Archive,
  ClockCounterClockwise,
  FolderOpen,
  ShieldCheck,
} from "@phosphor-icons/react";
import { useText } from "../i18n";
import { shortPath } from "../utils";
import { Button } from "./ui";

interface WelcomeProps {
  lastSourceDir: string | null;
  isBusy: boolean;
  onPickSource: () => void;
  onReopen: (dir: string) => void;
  onOpenArchive: () => void;
}

export function Welcome({
  lastSourceDir,
  isBusy,
  onPickSource,
  onReopen,
  onOpenArchive,
}: WelcomeProps) {
  const t = useText().welcome;
  return (
    <main className="flex-1 min-h-0 overflow-y-auto flex items-center justify-center p-8">
      <div className="max-w-md w-full space-y-7">
        <div className="space-y-2">
          <h1 className="font-display text-3xl font-semibold tracking-tight text-zinc-50">
            {t.title}
          </h1>
          <p className="text-base text-zinc-400 leading-relaxed">{t.text}</p>
        </div>

        <ol className="space-y-3">
          {t.steps.map((step, i) => (
            <li key={step} className="flex items-center gap-3 text-sm text-zinc-200">
              <span className="w-7 h-7 rounded-full border border-amber-400/60 text-amber-300 flex items-center justify-center text-xs font-semibold">
                {i + 1}
              </span>
              {step}
            </li>
          ))}
        </ol>

        <div className="flex flex-col items-stretch gap-2">
          <Button
            tone="primary"
            size="lg"
            icon={FolderOpen}
            disabled={isBusy}
            onClick={onPickSource}
          >
            {isBusy ? t.opening : t.open}
          </Button>
          {lastSourceDir && (
            <Button
              size="lg"
              icon={ClockCounterClockwise}
              disabled={isBusy}
              title={lastSourceDir}
              onClick={() => onReopen(lastSourceDir)}
            >
              {t.reopen(shortPath(lastSourceDir, 30))}
            </Button>
          )}
          <Button tone="quiet" icon={Archive} disabled={isBusy} onClick={onOpenArchive}>
            {t.openArchive}
          </Button>
        </div>

        <p className="flex items-center gap-2 text-sm text-zinc-400">
          <ShieldCheck size={18} className="text-emerald-400 shrink-0" aria-hidden="true" />
          {t.safe}
        </p>
      </div>
    </main>
  );
}
