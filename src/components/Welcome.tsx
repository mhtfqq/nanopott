import {
  Archive,
  ClockCounterClockwise,
  FolderOpen,
  ShieldCheck,
} from "@phosphor-icons/react";
import { useText } from "../i18n";
import { baseName, shortPath } from "../utils";
import { Button } from "./ui";

interface WelcomeProps {
  /** Newest first. */
  recentDirs: string[];
  isBusy: boolean;
  onPickSource: () => void;
  onReopen: (dir: string) => void;
  onOpenArchive: () => void;
}

export function Welcome({
  recentDirs,
  isBusy,
  onPickSource,
  onReopen,
  onOpenArchive,
}: WelcomeProps) {
  const t = useText().welcome;
  return (
    <main className="flex-1 min-h-0 overflow-y-auto flex p-8">
      <div className="m-auto max-w-md w-full space-y-7">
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
          <Button tone="quiet" icon={Archive} disabled={isBusy} onClick={onOpenArchive}>
            {t.openArchive}
          </Button>
        </div>

        {recentDirs.length > 0 && (
          <section className="space-y-2">
            <h2 className="text-sm font-medium text-zinc-100">{t.recent}</h2>
            <ul className="rounded-lg border border-[#2B2B32] bg-[#0E0E11] divide-y divide-[#222228] overflow-hidden">
              {recentDirs.map((dir) => (
                <li key={dir}>
                  <button
                    type="button"
                    disabled={isBusy}
                    title={dir}
                    onClick={() => onReopen(dir)}
                    className="cursor-pointer disabled:opacity-45 w-full h-10 px-3 flex items-center gap-2.5 text-left text-sm hover:bg-[#1C1C21] transition-colors"
                  >
                    <ClockCounterClockwise
                      size={16}
                      className="text-zinc-400 shrink-0"
                      aria-hidden="true"
                    />
                    <span className="text-zinc-100 truncate">{baseName(dir)}</span>
                    <span className="ml-auto pl-3 shrink-0 text-xs text-zinc-400">
                      {shortPath(dir, 32)}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          </section>
        )}

        <p className="flex items-center gap-2 text-sm text-zinc-400">
          <ShieldCheck size={18} className="text-emerald-400 shrink-0" aria-hidden="true" />
          {t.safe}
        </p>
      </div>
    </main>
  );
}
