import { ArrowCounterClockwise, GridFour, Monitor } from "@phosphor-icons/react";
import type { PhotoFilter } from "../types";

interface StatusFooterProps {
  filter: PhotoFilter;
  counts: {
    all: number;
    keepers: number;
    copied: number;
    rejects: number;
    unreviewed: number;
    bursts: number;
    duplicates: number;
  };
  gridMode: boolean;
  undoCount: number;
  onFilterChange: (f: PhotoFilter) => void;
  onToggleGrid: () => void;
  onUndo: () => void;
}

export function StatusFooter({
  filter,
  counts,
  gridMode,
  undoCount,
  onFilterChange,
  onToggleGrid,
  onUndo,
}: StatusFooterProps) {
  const pills: { id: PhotoFilter; label: string; count: number }[] = [
    { id: "all", label: "All", count: counts.all },
    { id: "copied", label: "Copied (M)", count: counts.copied },
    { id: "keepers", label: "Keepers", count: counts.keepers },
    { id: "rejects", label: "Reject/Proxy", count: counts.rejects },
    { id: "bursts", label: "Bursts", count: counts.bursts },
    { id: "duplicates", label: "Duplicates", count: counts.duplicates },
  ];

  return (
    <footer className="h-10 shrink-0 border-t border-[#27272A] bg-[#111114] px-3 flex items-center justify-between gap-3 text-xs">
      {/* Filter Pills */}
      <div className="flex items-center gap-1 overflow-x-auto">
        {pills.map((p) => {
          const active = filter === p.id;
          return (
            <button
              key={p.id}
              type="button"
              onClick={() => onFilterChange(p.id)}
              className={`cursor-pointer h-6 px-2 rounded text-[11px] flex items-center gap-1.5 transition-colors shrink-0 ${
                active
                  ? "bg-zinc-200 text-zinc-950 font-semibold"
                  : "bg-[#18181B] text-zinc-400 hover:text-zinc-100 border border-[#27272A]"
              }`}
            >
              <span>{p.label}</span>
              <span className={`font-mono-tech text-[10px] ${active ? "text-zinc-700" : "text-zinc-500"}`}>
                {p.count.toLocaleString()}
              </span>
            </button>
          );
        })}
      </div>

      {/* Keyboard Legend & Controls */}
      <div className="flex items-center gap-3 shrink-0">
        <div className="hidden xl:flex items-center gap-2.5 text-[11px] text-zinc-400">
          <span className="flex items-center gap-1">
            <span className="kbd-cap">←</span>
            <span className="kbd-cap">→</span>
            Browse
          </span>
          <span className="flex items-center gap-1 text-emerald-300">
            <span className="kbd-cap">M</span>
            Copy Out
          </span>
          <span className="flex items-center gap-1">
            <span className="kbd-cap">K</span>
            Keeper
          </span>
          <span className="flex items-center gap-1">
            <span className="kbd-cap">X</span>
            Reject
          </span>
          <span className="flex items-center gap-1">
            <span className="kbd-cap">Space</span>
            100%
          </span>
        </div>

        <button
          type="button"
          onClick={onUndo}
          disabled={undoCount === 0}
          className="cursor-pointer h-6 px-2 rounded bg-[#18181B] hover:bg-[#27272A] border border-[#2E2E36] text-zinc-200 text-[11px] flex items-center gap-1.5 disabled:opacity-40 transition-colors"
          title="Undo last 'M' copy (Ctrl+Z / Cmd+Z)"
        >
          <ArrowCounterClockwise size={12} aria-hidden="true" />
          <span>Undo</span>
          {undoCount > 0 && (
            <span className="font-mono-tech text-[10px] text-amber-400">({undoCount})</span>
          )}
        </button>

        <button
          type="button"
          onClick={onToggleGrid}
          className="cursor-pointer h-6 px-2 rounded bg-[#18181B] hover:bg-[#27272A] border border-[#2E2E36] text-zinc-200 text-[11px] flex items-center gap-1.5 transition-colors"
          title="Toggle Contact Sheet Grid vs Loupe View (G)"
        >
          {gridMode ? (
            <>
              <Monitor size={12} aria-hidden="true" />
              <span>Loupe</span>
            </>
          ) : (
            <>
              <GridFour size={12} aria-hidden="true" />
              <span>Grid</span>
            </>
          )}
          <span className="kbd-cap">G</span>
        </button>
      </div>
    </footer>
  );
}
