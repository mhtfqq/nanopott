import { useState } from "react";
import { ArrowsInSimple, FolderOpen } from "@phosphor-icons/react";
import { useText } from "../../i18n";
import type { PhotoChoice } from "../../types";
import { isInside } from "../../utils";
import { Button, Choice, Notice } from "../ui";
import { Heading } from "./parts";
import type { ArchivePanelProps } from "./types";

const CHOICE_ORDER: PhotoChoice[] = ["all", "kept", "best_similar", "best_duplicates"];

export function SmallCopies({
  packOptions,
  smallCounts,
  smallDir,
  sourceDir,
  isBusy,
  onPickSmallDir,
  onExportSmall,
}: ArchivePanelProps) {
  const t = useText();
  const s = t.archive.small;
  const [which, setWhich] = useState<PhotoChoice>("all");
  const count = smallCounts[which];
  const hint = count === 0 ? s.choices[which].none : smallDir ? null : s.startHint;
  return (
    <div className="space-y-6">
      <Heading title={s.title} text={s.text(packOptions.proxy_max_dimension)} />
      <Choice
        question={s.which}
        columns={2}
        value={which}
        onChange={setWhich}
        options={CHOICE_ORDER.map((choice) => ({
          value: choice,
          label: s.choices[choice].label,
          text: `${t.common.photos(smallCounts[choice])} · ${s.choices[choice].text}`,
        }))}
      />
      <div className="space-y-2">
        <h2 className="text-sm font-medium text-zinc-100">{s.folder}</h2>
        <div className="rounded-lg border border-[#2B2B32] bg-[#0E0E11] p-3 flex items-center gap-3">
          <FolderOpen size={18} className="shrink-0 text-zinc-400" aria-hidden="true" />
          <span
            className={`flex-1 min-w-0 text-sm break-all ${
              smallDir ? "text-zinc-100 select-text" : "text-zinc-400"
            }`}
          >
            {smallDir ?? s.noFolder}
          </span>
          <Button disabled={isBusy} onClick={onPickSmallDir}>
            {smallDir ? s.change : s.pick}
          </Button>
        </div>
        {smallDir && sourceDir && isInside(smallDir, sourceDir) && (
          <Notice tone="warn">{s.sameFolder}</Notice>
        )}
      </div>
      <div className="flex items-center gap-4 border-t border-[#27272A] pt-5">
        <Button
          tone="primary"
          size="lg"
          icon={ArrowsInSimple}
          disabled={isBusy || hint !== null}
          onClick={() => onExportSmall(which, count)}
        >
          {s.start}
        </Button>
        {hint && <p className="text-sm text-zinc-400">{hint}</p>}
      </div>
    </div>
  );
}
