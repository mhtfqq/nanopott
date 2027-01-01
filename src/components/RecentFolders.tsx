import { useEffect, useRef, useState } from "react";
import { ClockCounterClockwise, DotsThree, Trash } from "@phosphor-icons/react";
import { useText } from "../i18n";
import { baseName, shortPath } from "../utils";

interface RecentFoldersProps {
  /** Newest first. */
  dirs: string[];
  isBusy: boolean;
  onOpen: (dir: string) => void;
  onForget: (dir: string) => void;
}

export function RecentFolders({ dirs, isBusy, onOpen, onForget }: RecentFoldersProps) {
  const t = useText().welcome;
  const [menuOf, setMenuOf] = useState<string | null>(null);
  const menu = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!menuOf) return;
    const onPointerDown = (e: PointerEvent) => {
      if (!menu.current?.contains(e.target as Node)) setMenuOf(null);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMenuOf(null);
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [menuOf]);

  return (
    <section className="space-y-2">
      <h2 className="text-sm font-medium text-zinc-100">{t.recent}</h2>
      <ul className="rounded-lg border border-[#2B2B32] bg-[#0E0E11] divide-y divide-[#222228]">
        {dirs.map((dir) => (
          <li key={dir} className="relative flex items-center first:rounded-t-lg last:rounded-b-lg hover:bg-[#1C1C21] transition-colors">
            <button
              type="button"
              disabled={isBusy}
              title={dir}
              onClick={() => onOpen(dir)}
              className="cursor-pointer disabled:opacity-45 flex-1 min-w-0 h-10 pl-3 flex items-center gap-2.5 text-left text-sm"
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
            <div ref={menuOf === dir ? menu : undefined} className="shrink-0 px-1">
              <button
                type="button"
                disabled={isBusy}
                aria-label={t.more(baseName(dir))}
                aria-haspopup="menu"
                aria-expanded={menuOf === dir}
                title={t.more(baseName(dir))}
                onClick={() => setMenuOf(menuOf === dir ? null : dir)}
                className="cursor-pointer disabled:opacity-45 w-8 h-8 rounded-md text-zinc-400 hover:text-white hover:bg-[#2E2E36] flex items-center justify-center"
              >
                <DotsThree size={20} weight="bold" aria-hidden="true" />
              </button>
              {menuOf === dir && (
                <div
                  role="menu"
                  className="absolute right-1 top-full z-20 -mt-1 min-w-44 rounded-lg border border-[#3F3F46] bg-[#1C1C21] p-1 shadow-2xl"
                >
                  <button
                    type="button"
                    role="menuitem"
                    autoFocus
                    title={t.forgetHint}
                    onClick={() => {
                      setMenuOf(null);
                      onForget(dir);
                    }}
                    className="cursor-pointer w-full h-9 px-2.5 rounded-md flex items-center gap-2 text-sm text-rose-300 hover:bg-[#2E2E36]"
                  >
                    <Trash size={16} aria-hidden="true" />
                    {t.forget}
                  </button>
                </div>
              )}
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}
