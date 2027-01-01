import { useMemo, useState } from "react";
import { Archive, FloppyDisk, FolderOpen, MagnifyingGlass, SealCheck } from "@phosphor-icons/react";
import { useText } from "../../i18n";
import type { RestoreReport, VerifyReport } from "../../types";
import { baseName, formatBytes } from "../../utils";
import { Button, Choice, EmptyState, Notice } from "../ui";
import { EntryViewer } from "./EntryViewer";
import { Failures, VerifyResult, entryKind } from "./parts";
import { RightClickMenu } from "./RightClickMenu";
import type { ArchivePanelProps } from "./types";

const LIST_LIMIT = 300;

export function OpenArchiveView({
  openArchive,
  isBusy,
  onOpenArchive,
  onSaveEntry,
  onVerify,
  onRestore,
}: ArchivePanelProps) {
  const t = useText();
  const o = t.archive.open;
  const [which, setWhich] = useState<"all" | "full">("all");
  const [verified, setVerified] = useState<VerifyReport | null>(null);
  const [restored, setRestored] = useState<RestoreReport | null>(null);
  const [search, setSearch] = useState("");
  const [viewing, setViewing] = useState<number | null>(null);

  const entries = openArchive?.manifest.entries;
  const matches = useMemo(() => {
    const query = search.trim().toLowerCase();
    return (entries ?? [])
      .map((entry, index) => ({ entry, index }))
      .filter(({ entry }) => entry.rel_path.toLowerCase().includes(query));
  }, [entries, search]);

  if (!openArchive) {
    return (
      <div className="space-y-6">
        <EmptyState icon={Archive} title={o.title} text={o.text}>
          <Button
            tone="primary"
            size="lg"
            icon={FolderOpen}
            disabled={isBusy}
            onClick={onOpenArchive}
          >
            {o.button}
          </Button>
        </EmptyState>
        <RightClickMenu />
      </div>
    );
  }

  const { manifest, path } = openArchive;
  const total = manifest.entries.length;
  const small = manifest.entries.filter((e) => e.codec === "proxy_jpeg_v1").length;

  return (
    <div className="space-y-6">
      <div className="flex items-start justify-between gap-4">
        <div className="min-w-0">
          <h1 className="font-display text-lg font-semibold text-zinc-50 truncate" title={path}>
            {baseName(path)}
          </h1>
          <p className="text-sm text-zinc-300 mt-1">
            {o.contains(total, formatBytes(manifest.total_stored_blob_bytes))}
          </p>
          <p className="text-sm text-zinc-400">
            {small > 0 ? o.split(total - small, small) : o.allFull}
          </p>
        </div>
        <Button size="sm" disabled={isBusy} onClick={onOpenArchive}>
          {o.other}
        </Button>
      </div>

      <div className="rounded-xl border border-[#2B2B32] bg-[#0E0E11] p-4 space-y-4">
        <div>
          <h2 className="text-sm font-semibold text-zinc-50">{o.getBack}</h2>
          <p className="text-xs text-zinc-400 mt-0.5">{o.getBackText}</p>
        </div>
        {small > 0 && small < total && (
          <Choice
            question={o.which}
            columns={2}
            value={which}
            onChange={setWhich}
            options={[
              { value: "all", label: o.everything(total) },
              { value: "full", label: o.onlyFull(total - small) },
            ]}
          />
        )}
        <Button
          tone="primary"
          icon={FloppyDisk}
          disabled={isBusy}
          onClick={() => void onRestore(which === "full").then((r) => r && setRestored(r))}
        >
          {o.restore}
        </Button>
        {restored && restored.restored_files > 0 && (
          <Notice tone="good">
            <p>{o.restored(restored.restored_files)}</p>
            <p className="break-all select-text">{restored.output_dir}</p>
            {restored.proxy_restored > 0 && <p>{o.restoredSmall(restored.proxy_restored)}</p>}
          </Notice>
        )}
        {restored && restored.failures.length > 0 && (
          <Failures
            text={o.notRestored(restored.failures.length)}
            failures={restored.failures}
          />
        )}
      </div>

      <div className="space-y-3">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h2 className="text-sm font-semibold text-zinc-50">{o.checkTitle}</h2>
            <p className="text-xs text-zinc-400 mt-0.5">{o.checkText}</p>
          </div>
          <Button
            icon={SealCheck}
            disabled={isBusy}
            onClick={() => void onVerify(openArchive.path).then((r) => r && setVerified(r))}
          >
            {o.check}
          </Button>
        </div>
        {verified && <VerifyResult report={verified} />}
      </div>

      <RightClickMenu />

      <div className="space-y-2.5">
        <div className="flex items-center justify-between gap-4">
          <h2 className="text-sm font-semibold text-zinc-50">{o.list}</h2>
          <label className="relative">
            <MagnifyingGlass
              size={15}
              className="absolute left-2.5 top-1/2 -translate-y-1/2 text-zinc-500"
              aria-hidden="true"
            />
            <input
              type="search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={o.search}
              aria-label={o.search}
              className="h-9 w-56 pl-8 pr-3 rounded-lg bg-[#09090B] border border-[#2E2E36] text-sm text-zinc-100 focus:outline-none focus:border-amber-400"
            />
          </label>
        </div>
        <ul className="max-h-96 overflow-y-auto rounded-lg border border-[#27272A] divide-y divide-[#1D1D24]">
          {matches.slice(0, LIST_LIMIT).map(({ entry, index }) => (
            <li
              key={index}
              className="px-3.5 py-2 flex items-center gap-3 text-sm hover:bg-[#17171D]"
            >
              <span className="flex-1 min-w-0 truncate text-zinc-200" title={entry.rel_path}>
                {entry.rel_path}
              </span>
              <span
                className={`text-xs shrink-0 ${
                  entry.codec === "proxy_jpeg_v1" ? "text-amber-300" : "text-zinc-400"
                }`}
              >
                {entryKind(entry, t)}
              </span>
              <Button size="sm" tone="quiet" onClick={() => setViewing(index)}>
                {o.view}
              </Button>
              <Button size="sm" disabled={isBusy} onClick={() => onSaveEntry(index)}>
                {o.saveOne}
              </Button>
            </li>
          ))}
          {matches.length === 0 && (
            <li className="px-3.5 py-6 text-center text-sm text-zinc-400">{o.nothing}</li>
          )}
        </ul>
        {matches.length > LIST_LIMIT && (
          <p className="text-xs text-zinc-400">{o.more(LIST_LIMIT)}</p>
        )}
      </div>

      {viewing !== null && (
        <EntryViewer
          entry={manifest.entries[viewing]}
          index={viewing}
          isBusy={isBusy}
          onSave={() => onSaveEntry(viewing)}
          onClose={() => setViewing(null)}
        />
      )}
    </div>
  );
}
