import { memo } from "react";
import {
  Aperture,
  Archive,
  ArrowsClockwise,
  CopySimple,
  Export,
  FolderOpen,
  GearSix,
  Images,
  Plus,
  Question,
  StackSimple,
  type Icon,
} from "@phosphor-icons/react";
import { setLanguage, useLanguage, useText, type Language } from "../i18n";
import type { WorkspaceTab } from "../types";
import { baseName } from "../utils";

interface TopBarProps {
  sourceDir: string | null;
  outputDir: string | null;
  activeTab: WorkspaceTab;
  burstGroupCount: number;
  duplicateGroupCount: number;
  isBusy: boolean;
  onStartNew: () => void;
  onPickSource: () => void;
  onRefresh: () => void;
  onPickOutput: () => void;
  onSelectTab: (tab: WorkspaceTab) => void;
  onOpenHelp: () => void;
  onOpenSettings: () => void;
}

const LANGUAGES: Language[] = ["id", "en"];

export const TopBar = memo(function TopBar({
  sourceDir,
  outputDir,
  activeTab,
  burstGroupCount,
  duplicateGroupCount,
  isBusy,
  onStartNew,
  onPickSource,
  onRefresh,
  onPickOutput,
  onSelectTab,
  onOpenHelp,
  onOpenSettings,
}: TopBarProps) {
  const t = useText();
  const language = useLanguage();
  const tabs: { id: WorkspaceTab; icon: Icon; badge?: number }[] = [
    { id: "cull", icon: Images },
    { id: "bursts", icon: StackSimple, badge: burstGroupCount },
    { id: "duplicates", icon: CopySimple, badge: duplicateGroupCount },
    { id: "archive", icon: Archive },
  ];
  const folderButton =
    "cursor-pointer h-9 px-3 rounded-lg bg-[#18181B] hover:bg-[#25252B] border border-[#303037] text-xs text-zinc-100 flex items-center gap-2 min-w-0 transition-colors disabled:opacity-50";

  return (
    <header className="h-14 shrink-0 border-b border-[#27272A] bg-[#111114] px-3 flex items-center justify-between gap-3">
      <div className="flex-1 flex items-center gap-2 min-w-0">
        <Aperture
          size={24}
          weight="duotone"
          className="text-amber-400 shrink-0"
          aria-label="NanoPott"
        />
        {sourceDir && (
          <button
            type="button"
            onClick={onStartNew}
            disabled={isBusy}
            title={t.top.startNewHint}
            className={`${folderButton} shrink-0`}
          >
            <Plus size={16} className="text-amber-400 shrink-0" aria-hidden="true" />
            {t.top.startNew}
          </button>
        )}
        <button
          type="button"
          onClick={onPickSource}
          disabled={isBusy}
          title={sourceDir ? t.top.changeFolder(sourceDir) : undefined}
          className={folderButton}
        >
          <FolderOpen size={16} className="text-amber-400 shrink-0" aria-hidden="true" />
          <span className="truncate">{sourceDir ? baseName(sourceDir) : t.top.openFolder}</span>
        </button>
        {sourceDir && (
          <>
            <button
              type="button"
              onClick={onRefresh}
              disabled={isBusy}
              title={t.top.refreshHint}
              aria-label={t.top.refresh}
              className={`${folderButton} shrink-0`}
            >
              <ArrowsClockwise size={16} className="shrink-0" aria-hidden="true" />
              <span className="hidden xl:inline">{t.top.refresh}</span>
            </button>
            <button
              type="button"
              onClick={onPickOutput}
              title={outputDir ? t.top.copyFolderHint(outputDir) : t.top.noCopyFolderHint}
              className={folderButton}
            >
              <Export size={16} className="text-emerald-400 shrink-0" aria-hidden="true" />
              <span className="truncate">
                {outputDir ? (
                  <>
                    <span className="text-zinc-400 hidden xl:inline">{t.top.copyTo} </span>
                    {baseName(outputDir)}
                  </>
                ) : (
                  t.top.chooseCopyFolder
                )}
              </span>
            </button>
          </>
        )}
      </div>

      <nav className="shrink-0 flex items-center gap-1">
        {tabs.map(({ id, icon: IconShape, badge }) => {
          const active = activeTab === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => onSelectTab(id)}
              aria-current={active ? "page" : undefined}
              className={`cursor-pointer h-9 px-3 rounded-lg text-xs font-medium flex items-center gap-1.5 transition-colors ${
                active
                  ? "bg-[#2A2A31] text-zinc-50"
                  : "text-zinc-400 hover:text-zinc-100 hover:bg-[#1C1C21]"
              }`}
            >
              <IconShape
                size={16}
                weight={active ? "fill" : "regular"}
                className={`hidden xl:block ${active ? "text-amber-400" : ""}`}
                aria-hidden="true"
              />
              {t.top.tabs[id]}
              {!!badge && (
                <span className="px-1.5 rounded-full bg-amber-500/20 text-amber-300">{badge}</span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="shrink-0 xl:flex-1 flex items-center justify-end gap-1">
        <div
          role="group"
          aria-label={t.top.language}
          className="flex rounded-lg border border-[#303037] overflow-hidden mr-1"
        >
          {LANGUAGES.map((option) => (
            <button
              key={option}
              type="button"
              onClick={() => setLanguage(option)}
              aria-pressed={language === option}
              title={option === "id" ? "Bahasa Indonesia" : "English"}
              className={`cursor-pointer h-8 px-2 text-xs font-medium uppercase ${
                language === option
                  ? "bg-zinc-200 text-zinc-950"
                  : "bg-[#18181B] text-zinc-400 hover:text-zinc-100"
              }`}
            >
              {option}
            </button>
          ))}
        </div>
        <IconButton icon={Question} label={t.top.help} onClick={onOpenHelp} />
        <IconButton icon={GearSix} label={t.top.settings} onClick={onOpenSettings} />
      </div>
    </header>
  );
});

function IconButton({
  icon: IconShape,
  label,
  onClick,
}: {
  icon: Icon;
  label: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-label={label}
      title={label}
      className="cursor-pointer w-9 h-9 rounded-lg text-zinc-300 hover:text-white hover:bg-[#25252B] flex items-center justify-center transition-colors"
    >
      <IconShape size={19} aria-hidden="true" />
    </button>
  );
}
