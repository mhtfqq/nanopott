import { useMemo, useState } from "react";
import {
  Archive,
  ArrowCounterClockwise,
  CheckCircle,
  DownloadSimple,
  Eye,
  FileArchive,
  HardDrives,
  Images,
  MagnifyingGlass,
  SealCheck,
  Sparkle,
  WarningCircle,
  X,
} from "@phosphor-icons/react";
import { archiveEntryImageUrl } from "../api";
import type {
  ArchiveEntry,
  ArchiveManifest,
  ArchiveSavingsEstimate,
  BatchProxyReport,
  PackOptions,
  PackReport,
  RestoreReport,
  SingleExtractReport,
  VerifyReport,
} from "../types";
import { formatBytes } from "../utils";

interface ArchivePanelProps {
  hasPhotos: boolean;
  estimate: ArchiveSavingsEstimate | null;
  packOptions: PackOptions;
  lastPackReport: PackReport | null;
  lastProxyReport: BatchProxyReport | null;
  isBusy: boolean;
  onUpdatePackOptions: (next: PackOptions) => void;
  onPackArchive: () => Promise<ArchiveManifest | null>;
  onExportProxies: (rejectsOnly: boolean) => void;
  onInspectArchive: () => Promise<{ path: string; manifest: ArchiveManifest } | null>;
  onExtractEntry: (archivePath: string, entryIndex: number) => Promise<SingleExtractReport | null>;
  onVerifyArchive: (path: string) => Promise<VerifyReport | null>;
  onRestoreArchive: (path: string, keepersOnly: boolean) => Promise<RestoreReport | null>;
}

type RoleFilter = "all" | "keeper_lossless" | "keeper_raw" | "reject_proxy" | "duplicate_ref";

export function ArchivePanel({
  hasPhotos,
  estimate,
  packOptions,
  lastPackReport,
  lastProxyReport,
  isBusy,
  onUpdatePackOptions,
  onPackArchive,
  onExportProxies,
  onInspectArchive,
  onExtractEntry,
  onVerifyArchive,
  onRestoreArchive,
}: ArchivePanelProps) {
  const [inspectedPath, setInspectedPath] = useState<string | null>(null);
  const [manifest, setManifest] = useState<ArchiveManifest | null>(null);
  const [verifyReport, setVerifyReport] = useState<VerifyReport | null>(null);
  const [restoreReport, setRestoreReport] = useState<RestoreReport | null>(null);
  const [extractReport, setExtractReport] = useState<SingleExtractReport | null>(null);
  const [restoreKeepersOnly, setRestoreKeepersOnly] = useState(true);
  const [inspectorErr, setInspectorErr] = useState<string | null>(null);

  const [entrySearch, setEntrySearch] = useState("");
  const [roleFilter, setRoleFilter] = useState<RoleFilter>("all");
  const [previewEntry, setPreviewEntry] = useState<{ index: number; entry: ArchiveEntry } | null>(
    null,
  );

  const activeArchivePath = inspectedPath ?? lastPackReport?.archive_path ?? null;

  const handlePack = async () => {
    setInspectorErr(null);
    const m = await onPackArchive();
    if (m) {
      setManifest(m);
      setInspectedPath(null);
    }
  };

  const handleOpenInspect = async () => {
    setInspectorErr(null);
    setVerifyReport(null);
    setRestoreReport(null);
    setExtractReport(null);
    try {
      const res = await onInspectArchive();
      if (res) {
        setInspectedPath(res.path);
        setManifest(res.manifest);
      }
    } catch (err) {
      setInspectorErr(String(err));
    }
  };

  const handleVerifyPath = async (archivePath: string) => {
    setInspectorErr(null);
    try {
      const rep = await onVerifyArchive(archivePath);
      setVerifyReport(rep);
    } catch (err) {
      setInspectorErr(String(err));
    }
  };

  const handleRestorePath = async (archivePath: string) => {
    setInspectorErr(null);
    try {
      const rep = await onRestoreArchive(archivePath, restoreKeepersOnly);
      setRestoreReport(rep);
    } catch (err) {
      setInspectorErr(String(err));
    }
  };

  const handleExtractSingle = async (idx: number) => {
    if (!activeArchivePath) return;
    setInspectorErr(null);
    try {
      const rep = await onExtractEntry(activeArchivePath, idx);
      if (rep) setExtractReport(rep);
    } catch (err) {
      setInspectorErr(String(err));
    }
  };

  const indexedEntries = useMemo(() => {
    if (!manifest) return [];
    const q = entrySearch.trim().toLowerCase();
    return manifest.entries
      .map((entry, index) => ({ entry, index }))
      .filter(({ entry }) => (roleFilter === "all" ? true : entry.role === roleFilter))
      .filter(({ entry }) =>
        q.length === 0 ? true : entry.rel_path.toLowerCase().includes(q),
      );
  }, [manifest, entrySearch, roleFilter]);

  const savingsPct = estimate ? Math.min(99.9, Math.max(0, estimate.estimated_savings_pct)) : 0;

  return (
    <div className="flex-1 min-h-0 overflow-y-auto bg-[#09090B] p-5 space-y-5">
      <div className="max-w-7xl mx-auto grid grid-cols-1 lg:grid-cols-12 gap-5">
        {/* Left: Pack New .npot Archive */}
        <section className="lg:col-span-7 rounded-xl border border-[#27272A] bg-[#111114] p-5 flex flex-col gap-5">
          <div>
            <h2 className="font-display text-base font-semibold text-zinc-100 flex items-center gap-2">
              <Archive size={19} className="text-amber-400" weight="duotone" aria-hidden="true" />
              Pack Streaming Lossless + Proxy Archive (.npot)
            </h2>
            <p className="text-xs text-zinc-400 mt-1">
              Chunked streaming pipeline keeps RAM bounded across 50,000+ photos: JPEG keepers compress via{" "}
              <span className="text-sky-300 font-medium">Lepton bit-exact lossless</span>, HEIF keepers store verbatim, exact duplicates take 0 B, and rejects shrink to compact proxies.
            </p>
          </div>

          {/* Live Savings Projection */}
          <div className="rounded-xl border border-[#27272A] bg-[#0B0B0E] p-4 space-y-3">
            <div className="flex items-end justify-between gap-3">
              <div>
                <div className="text-[11px] uppercase tracking-wider text-zinc-400 font-mono-tech">
                  Projected Archive Footprint
                </div>
                <div className="mt-1 flex items-baseline gap-2.5">
                  <span className="font-display text-2xl font-bold text-zinc-50 font-mono-tech">
                    {estimate ? formatBytes(estimate.estimated_output_bytes) : "—"}
                  </span>
                  <span className="text-xs font-mono-tech text-zinc-500">
                    from {estimate ? formatBytes(estimate.total_input_bytes) : "—"}
                  </span>
                </div>
              </div>
              <div className="text-right">
                <div className="font-display text-2xl font-bold text-emerald-400 font-mono-tech">
                  {savingsPct.toFixed(1)}%
                </div>
                <div className="text-[11px] font-mono-tech text-emerald-300/80">
                  {estimate
                    ? `${formatBytes(estimate.estimated_savings_bytes)} saved`
                    : "Open folder first"}
                </div>
              </div>
            </div>

            <div className="h-2.5 rounded-full bg-[#1C1C22] overflow-hidden flex">
              <div
                style={{ width: `${Math.max(2, 100 - savingsPct)}%` }}
                className="h-full bg-gradient-to-r from-sky-400 to-amber-400 transition-all duration-300"
              />
              <div style={{ width: `${savingsPct}%` }} className="h-full bg-emerald-500/20" />
            </div>

            {estimate && (
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 pt-1 text-xs font-mono-tech">
                <div className="p-2 rounded-lg bg-[#141418] border border-[#22222A]">
                  <div className="text-[10px] text-zinc-400">JPEG Keepers</div>
                  <div className="text-sky-300 font-semibold mt-0.5">
                    {estimate.keeper_jpeg_count.toLocaleString()}{" "}
                    <span className="text-[10px] text-zinc-500">Lepton</span>
                  </div>
                </div>
                <div className="p-2 rounded-lg bg-[#141418] border border-[#22222A]">
                  <div className="text-[10px] text-zinc-400">HEIF Keepers</div>
                  <div className="text-violet-300 font-semibold mt-0.5">
                    {estimate.keeper_heif_count.toLocaleString()}{" "}
                    <span className="text-[10px] text-zinc-500">Raw</span>
                  </div>
                </div>
                <div className="p-2 rounded-lg bg-[#141418] border border-[#22222A]">
                  <div className="text-[10px] text-zinc-400">Rejects</div>
                  <div className="text-rose-300 font-semibold mt-0.5">
                    {estimate.reject_count.toLocaleString()}{" "}
                    <span className="text-[10px] text-zinc-500">
                      {packOptions.archive_rejects_as_proxy ? "Proxy" : "Drop"}
                    </span>
                  </div>
                </div>
                <div className="p-2 rounded-lg bg-[#141418] border border-[#22222A]">
                  <div className="text-[10px] text-zinc-400">Exact Dups</div>
                  <div className="text-orange-300 font-semibold mt-0.5">
                    {estimate.duplicate_secondary_count.toLocaleString()}{" "}
                    <span className="text-[10px] text-zinc-500">0 B</span>
                  </div>
                </div>
              </div>
            )}
          </div>

          {/* Options */}
          <div className="space-y-2 text-xs">
            <label className="flex items-start gap-2.5 p-2.5 rounded-lg bg-[#16161B] border border-[#24242D] cursor-pointer">
              <input
                type="checkbox"
                checked={packOptions.archive_rejects_as_proxy}
                onChange={(e) =>
                  onUpdatePackOptions({
                    ...packOptions,
                    archive_rejects_as_proxy: e.target.checked,
                  })
                }
                className="mt-0.5 accent-amber-500"
              />
              <div>
                <div className="font-medium text-zinc-100">
                  Soft-archive rejected burst frames as tiny lossy proxies (~95% smaller)
                </div>
                <div className="text-zinc-400 mt-0.5">
                  Stores a {packOptions.proxy_max_dimension}px Q{packOptions.proxy_quality} visual copy so rejected moments remain browsable.
                </div>
              </div>
            </label>

            <label className="flex items-start gap-2.5 p-2.5 rounded-lg bg-[#16161B] border border-[#24242D] cursor-pointer">
              <input
                type="checkbox"
                checked={packOptions.include_unreviewed_as_keeper}
                onChange={(e) =>
                  onUpdatePackOptions({
                    ...packOptions,
                    include_unreviewed_as_keeper: e.target.checked,
                  })
                }
                className="mt-0.5 accent-amber-500"
              />
              <div>
                <div className="font-medium text-zinc-100">
                  Treat unreviewed photos as Keepers (safe default)
                </div>
                <div className="text-zinc-400 mt-0.5">
                  Uncheck to archive only explicitly chosen Keepers / Copied (M) frames bit-exact and proxy everything else.
                </div>
              </div>
            </label>

            <label className="flex items-start gap-2.5 p-2.5 rounded-lg bg-[#16161B] border border-[#24242D] cursor-pointer">
              <input
                type="checkbox"
                checked={packOptions.verify_lossless_roundtrip}
                onChange={(e) =>
                  onUpdatePackOptions({
                    ...packOptions,
                    verify_lossless_roundtrip: e.target.checked,
                  })
                }
                className="mt-0.5 accent-amber-500"
              />
              <div>
                <div className="font-medium text-zinc-100">
                  Verify 100% bit-exact Lepton roundtrip on every keeper JPEG
                </div>
                <div className="text-zinc-400 mt-0.5">
                  Automatically falls back to raw bytes if a non-standard JPEG cannot roundtrip bit-for-bit.
                </div>
              </div>
            </label>
          </div>

          <button
            type="button"
            onClick={() => void handlePack()}
            disabled={!hasPhotos || isBusy}
            className="cursor-pointer h-10 px-4 rounded-lg bg-amber-500 hover:bg-amber-400 text-zinc-950 font-semibold text-sm flex items-center justify-center gap-2 transition-colors disabled:opacity-40"
          >
            <FileArchive size={18} weight="bold" aria-hidden="true" />
            <span>{isBusy ? "Working..." : "Pack .npot Archive Now"}</span>
          </button>

          {lastPackReport && (
            <div className="rounded-lg border border-emerald-500/40 bg-emerald-950/25 p-3.5 text-xs space-y-1.5">
              <div className="flex items-center gap-2 text-emerald-300 font-semibold">
                <CheckCircle size={16} weight="fill" aria-hidden="true" />
                <span>
                  Packed cleanly — saved {formatBytes(lastPackReport.saved_bytes)} (
                  {lastPackReport.saved_pct.toFixed(1)}%) in {lastPackReport.elapsed_ms} ms
                </span>
              </div>
              <div className="font-mono-tech text-[11px] text-zinc-300 break-all">
                {lastPackReport.archive_path}
              </div>
              <div className="font-mono-tech text-[11px] text-zinc-400">
                {formatBytes(lastPackReport.total_original_bytes)} →{" "}
                <span className="text-zinc-100 font-semibold">
                  {formatBytes(lastPackReport.final_archive_bytes)}
                </span>{" "}
                · {lastPackReport.keeper_lossless_count} Lepton · {lastPackReport.reject_proxy_count}{" "}
                proxies · {lastPackReport.deduplicated_count} deduped
              </div>
            </div>
          )}
        </section>

        {/* Right: Standalone Batch Proxy Export + Inspect/Verify/Restore */}
        <div className="lg:col-span-5 flex flex-col gap-5">
          {/* Standalone Batch Proxy Exporter */}
          <section className="rounded-xl border border-[#27272A] bg-[#111114] p-4 space-y-3">
            <div>
              <h3 className="font-display text-sm font-semibold text-zinc-100 flex items-center gap-2">
                <Images size={17} className="text-emerald-400" weight="duotone" aria-hidden="true" />
                Standalone Compact Proxy Export
              </h3>
              <p className="text-xs text-zinc-400 mt-0.5">
                Export lightweight {packOptions.proxy_max_dimension}px Q{packOptions.proxy_quality}{" "}
                JPEG proxies (~95% smaller) to a separate folder for fast client preview or mobile backup.
              </p>
            </div>
            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                onClick={() => onExportProxies(true)}
                disabled={!hasPhotos || isBusy}
                className="cursor-pointer h-8 px-3 rounded-lg bg-[#18181B] hover:bg-[#27272A] border border-[#3F3F46] text-xs font-medium text-zinc-100 disabled:opacity-40"
              >
                Export Rejects Only
              </button>
              <button
                type="button"
                onClick={() => onExportProxies(false)}
                disabled={!hasPhotos || isBusy}
                className="cursor-pointer h-8 px-3 rounded-lg bg-emerald-500/20 hover:bg-emerald-500/30 border border-emerald-500/50 text-xs font-semibold text-emerald-200 disabled:opacity-40"
              >
                Export All Photos
              </button>
            </div>
            {lastProxyReport && (
              <div className="rounded-lg border border-emerald-500/30 bg-emerald-950/20 p-2.5 text-[11px] font-mono-tech text-emerald-200">
                Exported {lastProxyReport.exported_count} proxies ({formatBytes(lastProxyReport.total_original_bytes)} →{" "}
                {formatBytes(lastProxyReport.total_proxy_bytes)}, saved{" "}
                {lastProxyReport.saved_pct.toFixed(1)}%) in {lastProxyReport.elapsed_ms} ms
              </div>
            )}
          </section>

          {/* Inspect, Verify & Restore */}
          <section className="rounded-xl border border-[#27272A] bg-[#111114] p-4 flex-1 flex flex-col gap-3.5">
            <div>
              <h2 className="font-display text-sm font-semibold text-zinc-100 flex items-center gap-2">
                <HardDrives size={18} className="text-sky-400" weight="duotone" aria-hidden="true" />
                Inspect, Verify &amp; Parallel Restore
              </h2>
              <p className="text-xs text-zinc-400 mt-0.5">
                Open any <code className="font-mono-tech text-zinc-200">.npot</code> container to browse its Zstd manifest, verify BLAKE3 integrity in parallel, or restore bit-exact keepers.
              </p>
            </div>

            <button
              type="button"
              onClick={handleOpenInspect}
              disabled={isBusy}
              className="cursor-pointer h-9 px-3.5 rounded-lg bg-[#18181B] hover:bg-[#27272A] border border-[#3F3F46] text-xs font-medium text-zinc-100 flex items-center justify-center gap-2 transition-colors"
            >
              <Sparkle size={15} className="text-sky-400" aria-hidden="true" />
              <span>Open .npot Archive File</span>
            </button>

            {inspectorErr && (
              <div className="rounded-lg border border-rose-500/40 bg-rose-950/30 p-3 text-xs text-rose-200 flex items-start gap-2">
                <WarningCircle size={16} className="shrink-0 mt-0.5 text-rose-400" aria-hidden="true" />
                <span>{inspectorErr}</span>
              </div>
            )}

            {manifest && (
              <div className="rounded-lg border border-[#27272A] bg-[#0C0C0F] p-3 space-y-1.5 text-xs font-mono-tech">
                <div className="flex justify-between">
                  <span className="text-zinc-400">Entries / Unique Blobs</span>
                  <span className="text-zinc-100">
                    {manifest.total_entries.toLocaleString()} /{" "}
                    {manifest.unique_blobs.toLocaleString()}
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="text-zinc-400">Keepers · Proxies · Dups</span>
                  <span className="text-zinc-100">
                    {manifest.keeper_count} · {manifest.reject_proxy_count} ·{" "}
                    {manifest.duplicate_ref_count}
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="text-zinc-400">Original → Stored</span>
                  <span className="text-emerald-400">
                    {formatBytes(manifest.total_original_bytes)} →{" "}
                    {formatBytes(manifest.total_stored_blob_bytes)}
                  </span>
                </div>
              </div>
            )}

            {activeArchivePath && (
              <div className="space-y-2.5 pt-2 border-t border-[#22222A]">
                <div className="text-[11px] font-mono-tech text-zinc-400 break-all">
                  Active: <span className="text-zinc-200">{activeArchivePath}</span>
                </div>

                <label className="flex items-center gap-2 text-xs text-zinc-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={restoreKeepersOnly}
                    onChange={(e) => setRestoreKeepersOnly(e.target.checked)}
                    className="accent-sky-400"
                  />
                  <span>Restore bit-exact Keepers only (skip proxies)</span>
                </label>

                <div className="grid grid-cols-2 gap-2">
                  <button
                    type="button"
                    onClick={() => void handleVerifyPath(activeArchivePath)}
                    disabled={isBusy}
                    className="cursor-pointer h-9 px-3 rounded-lg bg-[#18181B] hover:bg-[#27272A] border border-[#3F3F46] text-xs font-medium text-zinc-100 flex items-center justify-center gap-1.5 transition-colors"
                  >
                    <SealCheck size={15} className="text-emerald-400" aria-hidden="true" />
                    <span>Verify Parallel</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleRestorePath(activeArchivePath)}
                    disabled={isBusy}
                    className="cursor-pointer h-9 px-3 rounded-lg bg-sky-500 hover:bg-sky-400 text-zinc-950 text-xs font-semibold flex items-center justify-center gap-1.5 transition-colors"
                  >
                    <ArrowCounterClockwise size={15} weight="bold" aria-hidden="true" />
                    <span>Restore All</span>
                  </button>
                </div>
              </div>
            )}

            {verifyReport && (
              <div
                className={`rounded-lg p-3 text-xs border ${
                  verifyReport.failures.length === 0
                    ? "border-emerald-500/40 bg-emerald-950/25 text-emerald-200"
                    : "border-rose-500/40 bg-rose-950/25 text-rose-200"
                }`}
              >
                Verified {verifyReport.verified_ok}/{verifyReport.total_entries} entries bit-exact
                in {verifyReport.elapsed_ms} ms.
                {verifyReport.failures.length > 0 && (
                  <div className="mt-1 font-mono-tech text-[11px] text-rose-300">
                    {verifyReport.failures.slice(0, 3).join("; ")}
                  </div>
                )}
              </div>
            )}

            {restoreReport && (
              <div className="rounded-lg border border-sky-500/40 bg-sky-950/25 p-3 text-xs text-sky-200 space-y-1">
                <div className="font-semibold">
                  Restored {restoreReport.restored_files} files ({restoreReport.bit_exact_restored}{" "}
                  bit-exact keepers, {restoreReport.proxy_restored} proxies) in{" "}
                  {restoreReport.elapsed_ms} ms
                </div>
                <div className="font-mono-tech text-[11px] text-sky-300/80 break-all">
                  {restoreReport.output_dir}
                </div>
              </div>
            )}

            {extractReport && (
              <div className="rounded-lg border border-emerald-500/40 bg-emerald-950/25 p-3 text-xs text-emerald-200">
                Extracted <span className="font-mono-tech">{extractReport.rel_path}</span> (
                {formatBytes(extractReport.restored_bytes)},{" "}
                {extractReport.bit_exact ? "100% bit-exact" : "proxy"}) →{" "}
                <span className="font-mono-tech break-all">{extractReport.dest_path}</span>
              </div>
            )}
          </section>
        </div>
      </div>

      {/* Random-Access .npot Archive Browser */}
      {manifest && (
        <section className="max-w-7xl mx-auto rounded-xl border border-[#27272A] bg-[#111114] overflow-hidden">
          <div className="px-4 py-3 border-b border-[#22222A] bg-[#141418] flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="font-display text-sm font-semibold text-zinc-100">
                Archive Explorer ({indexedEntries.length.toLocaleString()} shown of{" "}
                {manifest.total_entries.toLocaleString()})
              </h3>
              <p className="text-[11px] text-zinc-400">
                Instant random-access preview &amp; single-file bit-exact extraction without unpacking the entire archive.
              </p>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <div className="relative">
                <MagnifyingGlass
                  size={14}
                  className="absolute left-2.5 top-1/2 -translate-y-1/2 text-zinc-500"
                  aria-hidden="true"
                />
                <input
                  type="text"
                  value={entrySearch}
                  onChange={(e) => setEntrySearch(e.target.value)}
                  placeholder="Filter filename..."
                  className="h-7 pl-8 pr-3 rounded-md bg-[#09090B] border border-[#2E2E36] text-xs text-zinc-100 font-mono-tech focus:outline-none focus:border-amber-400"
                />
              </div>

              {(
                [
                  ["all", "All"],
                  ["keeper_lossless", "Lepton"],
                  ["keeper_raw", "Raw"],
                  ["reject_proxy", "Proxies"],
                  ["duplicate_ref", "Dedup"],
                ] as [RoleFilter, string][]
              ).map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => setRoleFilter(id)}
                  className={`cursor-pointer h-7 px-2.5 rounded-md text-[11px] font-medium border transition-colors ${
                    roleFilter === id
                      ? "bg-zinc-200 text-zinc-950 border-zinc-200 font-semibold"
                      : "bg-[#18181B] text-zinc-400 border-[#27272A] hover:text-zinc-100"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          <div className="max-h-80 overflow-y-auto divide-y divide-[#1D1D24]">
            {indexedEntries.slice(0, 300).map(({ entry, index }) => {
              const ratio =
                entry.original_size > 0
                  ? Math.max(0, (1 - entry.blob_size / entry.original_size) * 100)
                  : 0;
              return (
                <div
                  key={`${entry.rel_path}-${index}`}
                  className="px-4 py-2 flex items-center justify-between gap-3 text-xs hover:bg-[#17171D]"
                >
                  <div className="min-w-0 flex items-center gap-2.5">
                    <span className="font-mono-tech text-[10px] text-zinc-500 w-9 shrink-0">
                      #{index}
                    </span>
                    <span className="font-mono-tech text-zinc-200 truncate">{entry.rel_path}</span>
                    <RoleBadge role={entry.role} />
                  </div>

                  <div className="flex items-center gap-3 shrink-0 font-mono-tech text-[11px]">
                    <span className="text-zinc-400 hidden sm:inline">
                      {formatBytes(entry.original_size)} →{" "}
                      <span className="text-zinc-100">
                        {entry.deduplicated ? "0 B (ref)" : formatBytes(entry.blob_size)}
                      </span>
                      {!entry.deduplicated && (
                        <span className="text-emerald-400 ml-1">(-{ratio.toFixed(0)}%)</span>
                      )}
                    </span>

                    <button
                      type="button"
                      onClick={() => setPreviewEntry({ index, entry })}
                      title="Random-access preview straight from .npot"
                      className="cursor-pointer h-6 px-2 rounded bg-[#18181B] hover:bg-[#27272A] border border-[#32323C] text-zinc-200 flex items-center gap-1"
                    >
                      <Eye size={12} aria-hidden="true" />
                      <span>View</span>
                    </button>

                    <button
                      type="button"
                      onClick={() => void handleExtractSingle(index)}
                      disabled={isBusy}
                      title="Extract this single photo bit-exact"
                      className="cursor-pointer h-6 px-2 rounded bg-sky-500/20 hover:bg-sky-500/35 border border-sky-500/40 text-sky-200 flex items-center gap-1"
                    >
                      <DownloadSimple size={12} aria-hidden="true" />
                      <span>Extract</span>
                    </button>
                  </div>
                </div>
              );
            })}
            {indexedEntries.length > 300 && (
              <div className="px-4 py-2 text-center text-[11px] font-mono-tech text-zinc-500">
                Showing first 300 matching entries — refine search to locate specific files out of{" "}
                {indexedEntries.length.toLocaleString()}.
              </div>
            )}
          </div>
        </section>
      )}

      {/* Random-Access Single Entry Preview Modal */}
      {previewEntry && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label={`Archive preview ${previewEntry.entry.file_name}`}
          className="fixed inset-0 z-50 bg-black/85 backdrop-blur-md flex items-center justify-center p-6"
        >
          <div className="max-w-4xl w-full max-h-[88vh] rounded-2xl border border-[#2E2E36] bg-[#111114] overflow-hidden flex flex-col shadow-2xl">
            <div className="px-4 py-3 border-b border-[#27272A] flex items-center justify-between gap-3 text-xs">
              <div className="flex items-center gap-2 font-mono-tech min-w-0">
                <span className="text-zinc-100 font-semibold truncate">
                  {previewEntry.entry.rel_path}
                </span>
                <RoleBadge role={previewEntry.entry.role} />
                <span className="text-zinc-400">
                  {formatBytes(previewEntry.entry.original_size)} →{" "}
                  {formatBytes(previewEntry.entry.blob_size)}
                </span>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => void handleExtractSingle(previewEntry.index)}
                  className="cursor-pointer h-7 px-3 rounded-md bg-sky-500 hover:bg-sky-400 text-zinc-950 font-semibold flex items-center gap-1.5"
                >
                  <DownloadSimple size={14} weight="bold" aria-hidden="true" />
                  <span>Extract File</span>
                </button>
                <button
                  type="button"
                  onClick={() => setPreviewEntry(null)}
                  aria-label="Close preview"
                  className="cursor-pointer w-7 h-7 rounded-md hover:bg-[#27272A] text-zinc-400 hover:text-white flex items-center justify-center"
                >
                  <X size={16} aria-hidden="true" />
                </button>
              </div>
            </div>
            <div className="flex-1 min-h-0 bg-black flex items-center justify-center p-4 overflow-hidden">
              <img
                src={archiveEntryImageUrl(previewEntry.index)}
                alt={previewEntry.entry.file_name}
                className="max-w-full max-h-[72vh] object-contain rounded"
              />
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function RoleBadge({ role }: { role: ArchiveEntry["role"] }) {
  switch (role) {
    case "keeper_lossless":
      return (
        <span className="px-1.5 py-0.5 rounded bg-sky-500/20 border border-sky-500/40 text-sky-300 font-mono-tech text-[10px]">
          LEPTON LOSSLESS
        </span>
      );
    case "keeper_raw":
      return (
        <span className="px-1.5 py-0.5 rounded bg-violet-500/20 border border-violet-500/40 text-violet-300 font-mono-tech text-[10px]">
          BIT-EXACT RAW
        </span>
      );
    case "reject_proxy":
      return (
        <span className="px-1.5 py-0.5 rounded bg-rose-500/20 border border-rose-500/40 text-rose-300 font-mono-tech text-[10px]">
          COMPACT PROXY
        </span>
      );
    case "duplicate_ref":
      return (
        <span className="px-1.5 py-0.5 rounded bg-orange-500/20 border border-orange-500/40 text-orange-300 font-mono-tech text-[10px]">
          DEDUP 0 B
        </span>
      );
  }
}
