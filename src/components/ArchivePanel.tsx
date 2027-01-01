import { useEffect, useMemo, useState } from "react";
import {
  Archive,
  ArrowRight,
  ArrowsInSimple,
  FloppyDisk,
  FolderOpen,
  Images,
  MagnifyingGlass,
  Package,
  SealCheck,
} from "@phosphor-icons/react";
import { archiveEntryImageUrl, fileMenuStatus, setFileMenu } from "../api";
import { useText, type Text } from "../i18n";
import type {
  ArchiveEntry,
  ArchiveManifest,
  ArchiveSavingsEstimate,
  CullingState,
  PackOptions,
  PackReport,
  RestoreReport,
  VerifyReport,
} from "../types";
import { baseName, errorText, formatBytes, formatPercent, isInside } from "../utils";
import { Button, Choice, Dialog, EmptyState, Notice } from "./ui";

export interface OpenArchive {
  path: string;
  manifest: ArchiveManifest;
}

/** How many small copies each choice makes; extra copies of a photo are not repeated. */
export type SmallCounts = Record<"all" | "keeper" | "reject", number>;

type Mode = "create" | "open" | "small";

interface ArchivePanelProps {
  hasPhotos: boolean;
  estimate: ArchiveSavingsEstimate | null;
  packOptions: PackOptions;
  packReport: PackReport | null;
  smallCounts: SmallCounts;
  smallDir: string | null;
  sourceDir: string | null;
  openArchive: OpenArchive | null;
  isBusy: boolean;
  onPickSource: () => void;
  onUpdatePackOptions: (next: PackOptions) => void;
  onPack: () => void;
  onPackAgain: () => void;
  onPickSmallDir: () => void;
  onExportSmall: (only: CullingState | null, count: number) => void;
  onOpenArchive: () => void;
  onSaveEntry: (entryIndex: number) => void;
  onVerify: (path: string) => Promise<VerifyReport | null>;
  onRestore: (fullQualityOnly: boolean) => Promise<RestoreReport | null>;
}

const MODES: { id: Mode; icon: typeof Archive }[] = [
  { id: "create", icon: Package },
  { id: "open", icon: FolderOpen },
  { id: "small", icon: ArrowsInSimple },
];

export function ArchivePanel(props: ArchivePanelProps) {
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
}

function Heading({ title, text }: { title: string; text: string }) {
  return (
    <div>
      <h1 className="font-display text-lg font-semibold text-zinc-50">{title}</h1>
      <p className="text-sm text-zinc-400 mt-1 leading-relaxed">{text}</p>
    </div>
  );
}

type PackScope = "all" | "small" | "kept";

function CreateArchive({
  estimate,
  packOptions,
  packReport,
  isBusy,
  onUpdatePackOptions,
  onPack,
  onPackAgain,
  onVerify,
  onLookInside,
}: ArchivePanelProps & { onLookInside: () => void }) {
  const t = useText();
  const c = t.archive.create;
  const [verified, setVerified] = useState<VerifyReport | null>(null);

  // The next archive has not been checked yet
  const packAgain = () => {
    setVerified(null);
    onPackAgain();
  };

  if (packReport) {
    return (
      <div className="space-y-5">
        <Heading
          title={c.doneTitle}
          text={c.doneText(
            formatBytes(packReport.total_original_bytes),
            formatBytes(packReport.final_archive_bytes),
            formatPercent(packReport.saved_pct),
          )}
        />
        <p className="text-sm text-zinc-200 break-all select-text rounded-lg border border-[#2B2B32] bg-[#0E0E11] p-3">
          {packReport.archive_path}
        </p>
        {packReport.skipped_rejects > 0 && (
          <Notice tone="warn">{c.doneLeftOut(packReport.skipped_rejects)}</Notice>
        )}
        {packReport.reject_proxy_count > 0 && (
          <Notice tone="warn">{c.doneSmall(packReport.reject_proxy_count)}</Notice>
        )}
        {verified ? <VerifyResult report={verified} /> : <Notice tone="info">{c.keepOriginals}</Notice>}
        <div className="flex flex-wrap gap-2">
          {!verified && (
            <Button
              tone="primary"
              icon={SealCheck}
              disabled={isBusy}
              onClick={() => void onVerify(packReport.archive_path).then(setVerified)}
            >
              {c.check}
            </Button>
          )}
          <Button icon={FolderOpen} disabled={isBusy} onClick={onLookInside}>
            {c.look}
          </Button>
          <Button tone="quiet" disabled={isBusy} onClick={packAgain}>
            {c.another}
          </Button>
        </div>
      </div>
    );
  }

  const small = estimate?.small_count ?? 0;
  const leftOut = estimate?.left_out_count ?? 0;
  const isEmpty = estimate !== null && leftOut === estimate.total_photos;
  const savedPct = Math.max(0, estimate?.estimated_savings_pct ?? 0);
  const scope: PackScope = packOptions.include_rejects_as_keeper
    ? "all"
    : packOptions.archive_rejects_as_proxy
      ? "small"
      : "kept";

  const rows = [
    { n: estimate?.full_count ?? 0, dot: "bg-sky-400", title: c.full },
    { n: small, dot: "bg-amber-400", title: c.small },
    { n: leftOut, dot: "bg-rose-400", title: c.left },
    {
      n: estimate?.duplicate_count ?? 0,
      dot: "bg-zinc-400",
      title: c.duplicates,
    },
  ].filter((row) => row.n > 0);

  return (
    <div className="space-y-5">
      <Heading title={c.title} text={c.text} />

      <Choice<PackScope>
        question={c.question}
        columns={3}
        value={scope}
        onChange={(value) =>
          onUpdatePackOptions({
            ...packOptions,
            include_unreviewed_as_keeper: value === "all",
            include_rejects_as_keeper: value === "all",
            archive_rejects_as_proxy: value !== "kept",
          })
        }
        options={[
          { value: "all", label: c.all, text: c.allText, tag: c.recommended },
          { value: "small", label: c.smallRest, text: c.smallRestText },
          { value: "kept", label: c.keptOnly, text: c.keptOnlyText },
        ]}
      />

      {estimate && !isEmpty && (
        <div className="rounded-xl bg-[#0B0B0E] border border-[#27272A] p-4">
          <div className="flex items-center gap-5">
            <div>
              <div className="text-xs text-zinc-400">{c.now}</div>
              <div className="font-display text-2xl font-semibold text-zinc-300">
                {formatBytes(estimate.total_input_bytes)}
              </div>
            </div>
            <ArrowRight size={22} className="text-zinc-500" aria-hidden="true" />
            <div>
              <div className="text-xs text-zinc-400">{c.after}</div>
              <div className="font-display text-2xl font-semibold text-zinc-50">
                {formatBytes(estimate.estimated_output_bytes)}
              </div>
            </div>
          </div>
          {/* Leaving photos out is not a saving, so it is not praised as one */}
          {leftOut === 0 && (
            <p className="mt-2 text-sm text-emerald-300">
              {c.saves(
                formatBytes(Math.max(0, estimate.estimated_savings_bytes)),
                formatPercent(savedPct),
              )}
            </p>
          )}
        </div>
      )}

      <div>
        <h2 className="text-sm font-medium text-zinc-100 mb-2">{c.inside}</h2>
        <ul className="rounded-lg border border-[#27272A] divide-y divide-[#222228]">
          {rows.map((row) => (
            <li key={row.title} className="px-3.5 py-2 flex items-center gap-3">
              <span className={`w-2 h-2 rounded-full shrink-0 ${row.dot}`} aria-hidden />
              <div className="flex-1 min-w-0 text-sm text-zinc-100">{row.title}</div>
              <div className="text-sm text-zinc-200 shrink-0">{t.common.photos(row.n)}</div>
            </li>
          ))}
        </ul>
      </div>

      {isEmpty ? (
        <Notice tone="warn">{c.nothing}</Notice>
      ) : leftOut > 0 ? (
        <Notice tone="warn">{c.warnLeftOut(leftOut)}</Notice>
      ) : (
        small > 0 && <Notice tone="warn">{c.warnSmall(small)}</Notice>
      )}

      <Button
        tone="primary"
        size="lg"
        icon={Package}
        disabled={isBusy || isEmpty}
        onClick={onPack}
      >
        {isBusy ? t.common.working : c.button}
      </Button>
    </div>
  );
}

function VerifyResult({ report }: { report: VerifyReport }) {
  const t = useText();
  if (report.failures.length === 0) {
    return <Notice tone="good">{t.archive.open.ok(report.verified_ok)}</Notice>;
  }
  return (
    <Notice tone="bad">
      <p>{t.archive.open.damaged(report.failures.length)}</p>
      {report.failures.slice(0, 5).map((failure) => (
        <p key={failure} className="text-xs text-rose-200/80 break-all">
          {failure}
        </p>
      ))}
    </Notice>
  );
}

const LIST_LIMIT = 300;

function OpenArchiveView({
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
        {restored && (
          <Notice tone="good">
            <p>{o.restored(restored.restored_files)}</p>
            <p className="break-all select-text">{restored.output_dir}</p>
            {restored.proxy_restored > 0 && <p>{o.restoredSmall(restored.proxy_restored)}</p>}
          </Notice>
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

/** Adds or removes "Extract" in the right-click menu of Explorer; empty on other systems. */
function RightClickMenu() {
  const o = useText().archive.open;
  const [enabled, setEnabled] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    fileMenuStatus()
      .then(setEnabled)
      .catch(() => setEnabled(null));
  }, []);

  if (enabled === null) return null;
  const change = () => {
    setError(null);
    setFileMenu(!enabled, o.menuLabel)
      .then(setEnabled)
      .catch((e) => setError(errorText(e)));
  };
  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-4">
        <div>
          <h2 className="text-sm font-semibold text-zinc-50">{o.menuTitle}</h2>
          <p className="text-xs text-zinc-400 mt-0.5">
            {o.menuText} {o.menuTextWin11}
          </p>
        </div>
        <Button onClick={change}>{enabled ? o.menuOff : o.menuOn}</Button>
      </div>
      {error && <Notice tone="bad">{error}</Notice>}
    </div>
  );
}

function entryKind(entry: ArchiveEntry, t: Text): string {
  if (entry.codec === "proxy_jpeg_v1") return t.archive.open.small;
  if (entry.role === "duplicate_ref") return t.archive.open.duplicate;
  return t.archive.open.full;
}

function EntryViewer({
  entry,
  index,
  isBusy,
  onSave,
  onClose,
}: {
  entry: ArchiveEntry;
  index: number;
  isBusy: boolean;
  onSave: () => void;
  onClose: () => void;
}) {
  const t = useText();
  const [failed, setFailed] = useState(false);
  useEffect(() => setFailed(false), [index]);
  return (
    <Dialog
      wide
      title={`${entry.file_name} · ${entryKind(entry, t)}`}
      onClose={onClose}
      actions={
        <Button size="sm" tone="primary" icon={FloppyDisk} disabled={isBusy} onClick={onSave}>
          {t.archive.open.saveOne}
        </Button>
      }
    >
      <div className="flex-1 min-w-0 bg-black flex items-center justify-center p-4">
        {failed ? (
          <p className="text-sm text-rose-200">{t.viewer.broken}</p>
        ) : (
          <img
            src={archiveEntryImageUrl(index)}
            alt={entry.file_name}
            onError={() => setFailed(true)}
            className="max-w-full max-h-full object-contain"
          />
        )}
      </div>
    </Dialog>
  );
}

function SmallCopies({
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
  const [which, setWhich] = useState<keyof SmallCounts>("all");
  const count = smallCounts[which];
  const hint = count === 0 ? s.noPhotos : smallDir ? null : s.startHint;
  return (
    <div className="space-y-6">
      <Heading title={s.title} text={s.text(packOptions.proxy_max_dimension)} />
      <Choice
        question={s.which}
        columns={3}
        value={which}
        onChange={setWhich}
        options={[
          { value: "all", label: s.all, text: t.common.photos(smallCounts.all) },
          { value: "keeper", label: s.kept, text: t.common.photos(smallCounts.keeper) },
          { value: "reject", label: s.rejected, text: t.common.photos(smallCounts.reject) },
        ]}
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
          onClick={() => onExportSmall(which === "all" ? null : which, count)}
        >
          {s.start}
        </Button>
        {hint && <p className="text-sm text-zinc-400">{hint}</p>}
      </div>
    </div>
  );
}
