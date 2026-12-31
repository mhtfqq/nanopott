import {
  Aperture,
  Archive,
  CopySimple,
  FolderOpen,
  FolderSimpleStar,
  GearSix,
  Images,
  Lightning,
  StackSimple,
} from "@phosphor-icons/react";
import type { AppConfig, FsCapabilityProbe, WorkspaceTab } from "../types";
import { shortPath } from "../utils";

interface TopBarProps {
  sourceDir: string | null;
  photoCount: number;
  config: AppConfig;
  fsProbe: FsCapabilityProbe | null;
  activeTab: WorkspaceTab;
  burstGroupCount: number;
  duplicateGroupCount: number;
  copiedCount: number;
  isBusy: boolean;
  onPickSource: () => void;
  onPickOutput: () => void;
  onSelectTab: (tab: WorkspaceTab) => void;
  onOpenSettings: () => void;
}

export function TopBar({
  sourceDir,
  photoCount,
  config,
  fsProbe,
  activeTab,
  burstGroupCount,
  duplicateGroupCount,
  copiedCount,
  isBusy,
  onPickSource,
  onPickOutput,
  onSelectTab,
  onOpenSettings,
}: TopBarProps) {
  const tabs: {
    id: WorkspaceTab;
    label: string;
    keyHint: string;
    icon: typeof Images;
    badge?: number;
  }[] = [
    { id: "cull", label: "Cull & Select", keyHint: "1", icon: Images },
    { id: "bursts", label: "Bursts", keyHint: "2", icon: StackSimple, badge: burstGroupCount },
    { id: "duplicates", label: "Duplicates", keyHint: "3", icon: CopySimple, badge: duplicateGroupCount },
    { id: "archive", label: "Archive .npot", keyHint: "4", icon: Archive },
  ];

  const modeBadge = fsProbe?.supports_reflink
    ? "REFLINK"
    : fsProbe?.supports_hardlink && config.copy_strategy === "auto_reflink_hardlink_copy"
      ? "HARDLINK"
      : "COPY";

  return (
    <header className="h-13 shrink-0 border-b border-[#27272A] bg-[#111114] px-3 flex items-center justify-between gap-3">
      {/* Brand + Folder Controls */}
      <div className="flex items-center gap-2.5 min-w-0">
        <div className="flex items-center gap-2 pr-2 border-r border-[#27272A]">
          <div className="w-7 h-7 rounded-md bg-[#18181B] border border-[#3F3F46] flex items-center justify-center text-amber-400">
            <Aperture size={18} weight="duotone" aria-hidden="true" />
          </div>
          <div className="leading-none">
            <div className="font-display font-semibold text-sm tracking-tight text-zinc-50">
              NanoPott
            </div>
            <div className="font-mono-tech text-[10px] text-zinc-400 tracking-wider uppercase">
              Lossless Studio
            </div>
          </div>
        </div>

        {/* Source Folder Picker */}
        <button
          type="button"
          onClick={onPickSource}
          disabled={isBusy}
          title={sourceDir ?? "Select source folder containing JPG / JPEG / HEIF photos"}
          className="cursor-pointer h-8 px-2.5 rounded-md bg-[#18181B] hover:bg-[#222228] border border-[#2E2E35] hover:border-[#3F3F46] text-xs text-zinc-200 flex items-center gap-2 transition-colors disabled:opacity-50 max-w-[260px]"
        >
          <FolderOpen size={15} className="text-amber-400 shrink-0" aria-hidden="true" />
          <span className="truncate font-medium">
            {sourceDir ? shortPath(sourceDir, 26) : "Open Photo Folder"}
          </span>
          {photoCount > 0 && (
            <span className="font-mono-tech text-[10px] px-1.5 py-0.5 rounded bg-zinc-800 text-zinc-300 shrink-0">
              {photoCount.toLocaleString()}
            </span>
          )}
        </button>

        {/* Persistent Output Folder Pill (for 'M' Reflink/Copy) */}
        <button
          type="button"
          onClick={onPickOutput}
          title={
            config.output_dir
              ? `Saved Output Folder (Press M to send): ${config.output_dir}`
              : "Set Output Folder once (saved automatically for 'M' shortcut)"
          }
          className={`cursor-pointer h-8 px-2.5 rounded-md border text-xs flex items-center gap-2 transition-colors max-w-[290px] ${
            config.output_dir
              ? "bg-emerald-950/35 hover:bg-emerald-950/55 border-emerald-700/50 text-emerald-200"
              : "bg-amber-950/40 hover:bg-amber-950/60 border-amber-500/60 text-amber-200"
          }`}
        >
          <FolderSimpleStar
            size={15}
            weight="duotone"
            className={config.output_dir ? "text-emerald-400 shrink-0" : "text-amber-400 shrink-0"}
            aria-hidden="true"
          />
          <span className="truncate">
            <span className="text-zinc-400 mr-1">Out:</span>
            {config.output_dir ? shortPath(config.output_dir, 22) : "Set Output Folder"}
          </span>
          {config.output_dir && (
            <span className="font-mono-tech text-[10px] px-1.5 py-0.5 rounded bg-emerald-900/60 text-emerald-300 flex items-center gap-1 shrink-0">
              <Lightning size={10} weight="fill" aria-hidden="true" />
              {modeBadge}
            </span>
          )}
          {copiedCount > 0 && (
            <span className="font-mono-tech text-[10px] px-1.5 py-0.5 rounded bg-emerald-500 text-zinc-950 font-semibold shrink-0">
              {copiedCount}
            </span>
          )}
        </button>
      </div>

      {/* Mode Switcher */}
      <nav aria-label="Workspace modes" className="flex items-center gap-1 bg-[#09090B] p-1 rounded-lg border border-[#27272A]">
        {tabs.map((t) => {
          const Icon = t.icon;
          const active = activeTab === t.id;
          return (
            <button
              key={t.id}
              type="button"
              onClick={() => onSelectTab(t.id)}
              aria-pressed={active}
              className={`cursor-pointer h-7 px-2.5 rounded-md text-xs font-medium flex items-center gap-1.5 transition-colors ${
                active
                  ? "bg-[#222227] text-zinc-50 border border-[#3F3F46]"
                  : "text-zinc-400 hover:text-zinc-200 border border-transparent"
              }`}
            >
              <Icon
                size={14}
                weight={active ? "fill" : "regular"}
                className={active ? "text-amber-400" : "text-zinc-400"}
                aria-hidden="true"
              />
              <span>{t.label}</span>
              {typeof t.badge === "number" && t.badge > 0 && (
                <span className="font-mono-tech text-[10px] px-1.5 rounded-full bg-amber-500/20 text-amber-300">
                  {t.badge}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      {/* Settings */}
      <div className="flex items-center gap-2 shrink-0">
        <button
          type="button"
          onClick={onOpenSettings}
          aria-label="Open Settings"
          title="Settings (Output Folder, Reflink/Hardlink Strategy, Burst & Proxy Options)"
          className="cursor-pointer h-8 w-8 rounded-md bg-[#18181B] hover:bg-[#27272A] border border-[#27272A] text-zinc-300 hover:text-white flex items-center justify-center transition-colors"
        >
          <GearSix size={16} aria-hidden="true" />
        </button>
      </div>
    </header>
  );
}
