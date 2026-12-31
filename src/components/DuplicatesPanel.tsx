import {
  CheckCircle,
  CopySimple,
  Fingerprint,
  ShieldCheck,
  Trash,
} from "@phosphor-icons/react";
import { photoImageUrl } from "../api";
import type { DedupReport, PhotoEntry } from "../types";
import { formatBytes } from "../utils";

interface DuplicatesPanelProps {
  photosById: Map<number, PhotoEntry>;
  dedupReport: DedupReport | null;
  isBusy: boolean;
  onRunDedup: () => void;
  onAutoRejectDuplicates: () => void;
  onInspectPhoto: (id: number) => void;
}

export function DuplicatesPanel({
  photosById,
  dedupReport,
  isBusy,
  onRunDedup,
  onAutoRejectDuplicates,
  onInspectPhoto,
}: DuplicatesPanelProps) {
  return (
    <div className="flex-1 min-h-0 flex flex-col bg-[#09090B]">
      {/* Header */}
      <div className="shrink-0 px-5 py-3.5 border-b border-[#27272A] bg-[#111114] flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="font-display text-sm font-semibold text-zinc-100 flex items-center gap-2">
            <CopySimple size={17} className="text-orange-400" weight="duotone" aria-hidden="true" />
            Exact File Deduplication (BLAKE3)
          </h2>
          <p className="text-xs text-zinc-400 mt-0.5">
            3-stage pipeline: file size bucketing → 64 KB head/tail hash → full cryptographic BLAKE3 verification.
          </p>
        </div>

        <div className="flex items-center gap-2">
          {dedupReport && (
            <div className="px-3 py-1.5 rounded-lg bg-[#18181B] border border-[#27272A] text-xs font-mono-tech text-zinc-300">
              {dedupReport.duplicate_file_count} redundant files ·{" "}
              <span className="text-emerald-400 font-semibold">
                {formatBytes(dedupReport.total_wasted_bytes)}
              </span>{" "}
              wasted ({dedupReport.elapsed_ms} ms)
            </div>
          )}

          <button
            type="button"
            onClick={onRunDedup}
            disabled={isBusy}
            className="cursor-pointer h-8 px-3 rounded-lg bg-[#18181B] hover:bg-[#27272A] border border-[#3F3F46] text-xs font-medium text-zinc-100 flex items-center gap-1.5 transition-colors disabled:opacity-50"
          >
            <Fingerprint size={14} className="text-orange-400" aria-hidden="true" />
            <span>{dedupReport ? "Re-scan Duplicates" : "Scan Exact Duplicates"}</span>
          </button>

          {dedupReport && dedupReport.duplicate_file_count > 0 && (
            <button
              type="button"
              onClick={onAutoRejectDuplicates}
              disabled={isBusy}
              className="cursor-pointer h-8 px-3 rounded-lg bg-orange-500 hover:bg-orange-400 text-zinc-950 text-xs font-semibold flex items-center gap-1.5 transition-colors disabled:opacity-50"
            >
              <Trash size={14} weight="bold" aria-hidden="true" />
              <span>Reject All Redundant Copies</span>
            </button>
          )}
        </div>
      </div>

      {/* Content */}
      <div className="flex-1 min-h-0 overflow-y-auto p-5 space-y-3">
        {!dedupReport ? (
          <div className="h-full min-h-[280px] flex flex-col items-center justify-center text-center gap-3">
            <Fingerprint size={44} weight="thin" className="text-zinc-600" aria-hidden="true" />
            <div>
              <p className="text-sm text-zinc-200 font-medium">Find byte-identical photo copies</p>
              <p className="text-xs text-zinc-400 mt-1 max-w-md">
                NanoPott also automatically deduplicates identical blobs inside <code className="font-mono-tech text-zinc-200">.npot</code> archives at 0 extra bytes.
              </p>
            </div>
            <button
              type="button"
              onClick={onRunDedup}
              disabled={isBusy}
              className="cursor-pointer h-9 px-4 rounded-lg bg-orange-500 hover:bg-orange-400 text-zinc-950 text-xs font-semibold flex items-center gap-2 transition-colors"
            >
              <Fingerprint size={15} weight="bold" aria-hidden="true" />
              <span>Run BLAKE3 Deduplication Scan</span>
            </button>
          </div>
        ) : dedupReport.groups.length === 0 ? (
          <div className="h-64 flex flex-col items-center justify-center text-zinc-400 gap-2">
            <CheckCircle size={36} className="text-emerald-400" weight="duotone" aria-hidden="true" />
            <p className="text-sm text-zinc-200">Zero exact duplicate files found!</p>
            <p className="text-xs text-zinc-500">
              All {dedupReport.total_scanned.toLocaleString()} scanned photos are byte-unique.
            </p>
          </div>
        ) : (
          dedupReport.groups.map((group) => {
            const members = group.photo_ids
              .map((id) => photosById.get(id))
              .filter((p): p is PhotoEntry => Boolean(p));
            const previewPhoto = members[0];

            return (
              <div
                key={group.group_id}
                className="rounded-xl border border-[#27272A] bg-[#111114] p-3.5 flex gap-4 items-start"
              >
                {previewPhoto && (
                  <button
                    type="button"
                    onClick={() => onInspectPhoto(previewPhoto.id)}
                    className="cursor-pointer w-28 h-20 rounded-lg overflow-hidden bg-black border border-[#2E2E36] shrink-0"
                  >
                    <img
                      src={photoImageUrl(previewPhoto, "thumb")}
                      alt={previewPhoto.file_name}
                      className="w-full h-full object-cover"
                    />
                  </button>
                )}

                <div className="flex-1 min-w-0 space-y-2">
                  <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                    <div className="flex items-center gap-2">
                      <span className="font-mono-tech font-semibold text-orange-400">
                        Group #{group.group_id}
                      </span>
                      <span className="font-mono-tech text-[11px] text-zinc-400 px-1.5 py-0.5 rounded bg-[#18181B] border border-[#27272A]">
                        BLAKE3 {group.blake3_hash.slice(0, 14)}…
                      </span>
                      <span className="font-mono-tech text-zinc-400">
                        {formatBytes(group.file_size)} each
                      </span>
                    </div>
                    <span className="font-mono-tech text-emerald-400 font-semibold">
                      Save {formatBytes(group.wasted_bytes)}
                    </span>
                  </div>

                  <div className="divide-y divide-[#1F1F26] rounded-lg border border-[#23232B] bg-[#0C0C0F]">
                    {members.map((m) => (
                      <div
                        key={m.id}
                        className="px-3 py-1.5 flex items-center justify-between gap-3 text-xs"
                      >
                        <button
                          type="button"
                          onClick={() => onInspectPhoto(m.id)}
                          className="cursor-pointer font-mono-tech text-zinc-200 hover:text-amber-300 truncate text-left"
                        >
                          {m.rel_path}
                        </button>
                        {m.id === group.primary_photo_id ? (
                          <span className="shrink-0 inline-flex items-center gap-1 px-2 py-0.5 rounded bg-emerald-500/15 border border-emerald-500/40 text-emerald-300 font-mono-tech text-[10px] font-semibold">
                            <ShieldCheck size={12} aria-hidden="true" />
                            PRIMARY
                          </span>
                        ) : (
                          <span className="shrink-0 inline-flex items-center gap-1 px-2 py-0.5 rounded bg-rose-500/15 border border-rose-500/40 text-rose-300 font-mono-tech text-[10px] font-semibold">
                            DUPLICATE · 0 B IN ARCHIVE
                          </span>
                        )}
                      </div>
                    ))}
                  </div>
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
