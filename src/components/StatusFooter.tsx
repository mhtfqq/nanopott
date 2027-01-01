import { memo } from "react";
import { ArrowCounterClockwise, GridFour, MagnifyingGlass, Square } from "@phosphor-icons/react";
import { locale, useText } from "../i18n";
import type { PhotoFilter } from "../types";
import { Button } from "./ui";

interface StatusFooterProps {
  filter: PhotoFilter;
  counts: Record<PhotoFilter, number>;
  gridMode: boolean;
  undoCount: number;
  onFilterChange: (f: PhotoFilter) => void;
  onFind: () => void;
  onToggleGrid: () => void;
  onUndo: () => void;
}

const ALWAYS_SHOWN: PhotoFilter[] = ["all", "unreviewed", "kept", "rejected", "copied"];

export const StatusFooter = memo(function StatusFooter({
  filter,
  counts,
  gridMode,
  undoCount,
  onFilterChange,
  onFind,
  onToggleGrid,
  onUndo,
}: StatusFooterProps) {
  const t = useText().footer;
  const shown = [...ALWAYS_SHOWN, "bursts" as const, "duplicates" as const].filter(
    (id) => ALWAYS_SHOWN.includes(id) || counts[id] > 0 || filter === id,
  );

  return (
    <footer className="h-12 shrink-0 border-t border-[#27272A] bg-[#111114] px-3 flex items-center justify-between gap-3">
      <div className="flex items-center gap-1 min-w-0 overflow-x-auto text-xs">
        <span className="text-zinc-400 mr-1 hidden lg:inline">{t.show}</span>
        {shown.map((id) => {
          const active = filter === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => onFilterChange(id)}
              aria-pressed={active}
              className={`cursor-pointer h-8 px-2.5 rounded-lg flex items-center gap-1.5 shrink-0 transition-colors ${
                active
                  ? "bg-zinc-200 text-zinc-950 font-semibold"
                  : "text-zinc-300 hover:bg-[#1F1F25]"
              }`}
            >
              {t[id]}
              <span className={active ? "text-zinc-600" : "text-zinc-500"}>
                {counts[id].toLocaleString(locale())}
              </span>
            </button>
          );
        })}
      </div>

      <div className="flex items-center gap-2 shrink-0">
        {undoCount > 0 && (
          <Button size="sm" icon={ArrowCounterClockwise} title={t.undoHint} onClick={onUndo}>
            {t.undo}
          </Button>
        )}
        <Button size="sm" icon={MagnifyingGlass} title={t.findHint} onClick={onFind}>
          {t.find}
          <span className="hidden xl:inline">
            <span className="kbd-cap">Ctrl+F</span>
          </span>
        </Button>
        <Button size="sm" icon={gridMode ? Square : GridFour} onClick={onToggleGrid}>
          {gridMode ? t.single : t.grid}
          <span className="kbd-cap">G</span>
        </Button>
      </div>
    </footer>
  );
});
