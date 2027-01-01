import { memo, useState } from "react";
import { Archive, ArrowsInSimple, FolderOpen, Images, Package } from "@phosphor-icons/react";
import { useText } from "../i18n";
import { CreateArchive } from "./archive/CreateArchive";
import { OpenArchiveView } from "./archive/OpenArchive";
import { SmallCopies } from "./archive/SmallCopies";
import type { ArchivePanelProps } from "./archive/types";
import { Button, EmptyState } from "./ui";

type Mode = "create" | "open" | "small";

const MODES: { id: Mode; icon: typeof Archive }[] = [
  { id: "create", icon: Package },
  { id: "open", icon: FolderOpen },
  { id: "small", icon: ArrowsInSimple },
];

export const ArchivePanel = memo(function ArchivePanel(props: ArchivePanelProps) {
  const t = useText();
  const [mode, setMode] = useState<Mode>(props.hasPhotos ? "create" : "open");
  const needsPhotos = mode !== "open" && !props.hasPhotos;

  return (
    <div className="flex-1 min-h-0 overflow-y-auto p-5">
      <div className="max-w-3xl mx-auto space-y-5">
        <div role="tablist" className="grid grid-cols-3 gap-2.5">
          {MODES.map(({ id, icon: IconShape }) => {
            const [title, text] = t.archive.modes[id];
            const active = mode === id;
            return (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => setMode(id)}
                className={`cursor-pointer p-3.5 rounded-xl border text-left flex flex-col transition-colors ${
                  active
                    ? "border-amber-400/70 bg-amber-500/10"
                    : "border-[#27272A] bg-[#111114] hover:border-[#4A4A53]"
                }`}
              >
                <span className="flex items-center gap-2 text-sm font-semibold text-zinc-50">
                  <IconShape
                    size={18}
                    weight="duotone"
                    className={active ? "text-amber-400" : "text-zinc-400"}
                    aria-hidden="true"
                  />
                  {title}
                </span>
                <span className="block mt-1 text-xs text-zinc-400 leading-relaxed">{text}</span>
              </button>
            );
          })}
        </div>

        <section className="rounded-xl border border-[#27272A] bg-[#111114] p-6">
          {needsPhotos ? (
            <EmptyState
              icon={Images}
              title={t.archive.needPhotosTitle}
              text={t.archive.needPhotosText}
            >
              <Button tone="primary" icon={FolderOpen} onClick={props.onPickSource}>
                {t.top.openFolder}
              </Button>
            </EmptyState>
          ) : mode === "create" ? (
            <CreateArchive {...props} onLookInside={() => setMode("open")} />
          ) : mode === "open" ? (
            <OpenArchiveView key={props.openArchive?.path} {...props} />
          ) : (
            <SmallCopies {...props} />
          )}
        </section>
      </div>
    </div>
  );
});
