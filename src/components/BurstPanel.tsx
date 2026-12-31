import { useState } from "react";
import {
  CheckCircle,
  Columns,
  Crown,
  Export,
  Lightning,
  MagicWand,
  MagnifyingGlassMinus,
  MagnifyingGlassPlus,
  Sparkle,
  StackSimple,
  Star,
  SunHorizon,
  Trash,
  X,
} from "@phosphor-icons/react";
import { photoImageUrl } from "../api";
import type { BurstGroup, BurstReport, CullingState, PhotoEntry } from "../types";
import { formatBytes, formatTimestamp } from "../utils";

interface BurstPanelProps {
  photosById: Map<number, PhotoEntry>;
  burstReport: BurstReport | null;
  isBusy: boolean;
  onRunBurstDetection: () => void;
  onAutoCullBursts: () => void;
  onCullSingleBurst: (groupId: number, copyBestToOutput: boolean) => void;
  onWarmCache: () => void;
  onInspectPhoto: (id: number) => void;
  onCopyPhoto: (id: number) => void;
  onSetCulling: (id: number, state: CullingState) => void;
}

export function BurstPanel({
  photosById,
  burstReport,
  isBusy,
  onRunBurstDetection,
  onAutoCullBursts,
  onCullSingleBurst,
  onWarmCache,
  onInspectPhoto,
  onCopyPhoto,
  onSetCulling,
}: BurstPanelProps) {
  const [comparePair, setComparePair] = useState<[number, number] | null>(null);
  const [compareZoom, setCompareZoom] = useState(false);

  const openTopTwoCompare = (group: BurstGroup) => {
    const frames = group.photo_ids
      .map((id) => photosById.get(id))
      .filter((p): p is PhotoEntry => Boolean(p))
      .sort((a, b) => (b.sharpness ?? 0) - (a.sharpness ?? 0));
    if (frames.length >= 2) {
      setComparePair([frames[0].id, frames[1].id]);
      setCompareZoom(false);
    }
  };

  const leftPhoto = comparePair ? photosById.get(comparePair[0]) ?? null : null;
  const rightPhoto = comparePair ? photosById.get(comparePair[1]) ?? null : null;

  return (
    <div className="flex-1 min-h-0 flex flex-col bg-[#09090B]">
      {/* Action Header */}
      <div className="shrink-0 px-5 py-3.5 border-b border-[#27272A] bg-[#111114] flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="font-display text-sm font-semibold text-zinc-100 flex items-center gap-2">
            <StackSimple size={17} className="text-amber-400" weight="duotone" aria-hidden="true" />
            Burst Sequence Culling &amp; Focus Ranking
          </h2>
          <p className="text-xs text-zinc-400 mt-0.5">
            EXIF + 64-bit dHash burst clustering with Laplacian sharpness, highlight-clipping penalty, and 2-Up focus compare.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {burstReport && burstReport.groups.length > 0 && (
            <div className="px-3 py-1.5 rounded-lg bg-[#18181B] border border-[#27272A] text-xs font-mono-tech text-zinc-300">
              {burstReport.groups.length} bursts ·{" "}
              <span className="text-amber-400 font-semibold">
                {formatBytes(burstReport.total_reclaimable_bytes)}
              </span>{" "}
              cullable
            </div>
          )}

          <button
            type="button"
            onClick={onWarmCache}
            disabled={isBusy}
            title="Pre-generate disk thumbnails in parallel for instant 60fps browsing"
            className="cursor-pointer h-8 px-3 rounded-lg bg-[#18181B] hover:bg-[#27272A] border border-[#2E2E36] text-xs font-medium text-zinc-300 flex items-center gap-1.5 transition-colors disabled:opacity-50"
          >
            <Lightning size={14} className="text-sky-400" aria-hidden="true" />
            <span>Pre-warm Cache</span>
          </button>

          <button
            type="button"
            onClick={onRunBurstDetection}
            disabled={isBusy}
            className="cursor-pointer h-8 px-3 rounded-lg bg-[#18181B] hover:bg-[#27272A] border border-[#3F3F46] text-xs font-medium text-zinc-100 flex items-center gap-1.5 transition-colors disabled:opacity-50"
          >
            <Sparkle size={14} className="text-amber-400" aria-hidden="true" />
            <span>{burstReport ? "Re-scan Bursts" : "Detect Bursts"}</span>
          </button>

          {burstReport && burstReport.groups.length > 0 && (
            <button
              type="button"
              onClick={onAutoCullBursts}
              disabled={isBusy}
              className="cursor-pointer h-8 px-3 rounded-lg bg-amber-500 hover:bg-amber-400 text-zinc-950 text-xs font-semibold flex items-center gap-1.5 transition-colors disabled:opacity-50"
            >
              <MagicWand size={14} weight="bold" aria-hidden="true" />
              <span>Keep Sharpest &amp; Proxy All</span>
            </button>
          )}
        </div>
      </div>

      {/* Content */}
      <div className="flex-1 min-h-0 overflow-y-auto p-5 space-y-4">
        {!burstReport ? (
          <div className="h-full min-h-[280px] flex flex-col items-center justify-center text-center gap-3">
            <StackSimple size={44} weight="thin" className="text-zinc-600" aria-hidden="true" />
            <div>
              <p className="text-sm text-zinc-200 font-medium">No burst analysis run yet</p>
              <p className="text-xs text-zinc-400 mt-1 max-w-md">
                Click <strong className="text-zinc-200">Detect Bursts</strong> to cluster rapid shutter shots, score focus sharpness, flag blown highlights, and compare top frames 2-Up.
              </p>
            </div>
            <button
              type="button"
              onClick={onRunBurstDetection}
              disabled={isBusy}
              className="cursor-pointer h-9 px-4 rounded-lg bg-amber-500 hover:bg-amber-400 text-zinc-950 text-xs font-semibold flex items-center gap-2 transition-colors"
            >
              <Sparkle size={15} weight="fill" aria-hidden="true" />
              <span>Run Parallel Burst Detection</span>
            </button>
          </div>
        ) : burstReport.groups.length === 0 ? (
          <div className="h-64 flex flex-col items-center justify-center text-zinc-400 gap-2">
            <CheckCircle size={36} className="text-emerald-400" weight="duotone" aria-hidden="true" />
            <p className="text-sm text-zinc-200">No burst sequences detected with current sensitivity.</p>
            <p className="text-xs text-zinc-500">
              You can widen the timestamp gap or dHash distance in Settings.
            </p>
          </div>
        ) : (
          burstReport.groups.map((group) => {
            const frames = group.photo_ids
              .map((id) => photosById.get(id))
              .filter((p): p is PhotoEntry => Boolean(p));
            const maxSharp = Math.max(...frames.map((f) => f.sharpness ?? 1), 1);

            return (
              <section
                key={group.group_id}
                className="rounded-xl border border-[#27272A] bg-[#111114] overflow-hidden"
              >
                <div className="px-4 py-2.5 border-b border-[#222228] bg-[#141418] flex flex-wrap items-center justify-between gap-2 text-xs">
                  <div className="flex items-center gap-2.5">
                    <span className="font-mono-tech font-semibold text-amber-400">
                      Burst #{group.group_id}
                    </span>
                    <span className="text-zinc-400">{frames.length} frames</span>
                    <span className="font-mono-tech text-zinc-500">
                      {formatTimestamp(group.start_ms)}
                    </span>
                    <span className="font-mono-tech text-emerald-400 hidden sm:inline">
                      Reclaim ~{formatBytes(group.reclaimable_bytes)}
                    </span>
                  </div>

                  {/* Per-Burst Pro Actions */}
                  <div className="flex items-center gap-1.5">
                    {frames.length >= 2 && (
                      <button
                        type="button"
                        onClick={() => openTopTwoCompare(group)}
                        className="cursor-pointer h-7 px-2.5 rounded-md bg-[#1C1C22] hover:bg-[#27272F] border border-[#32323C] text-zinc-200 text-[11px] font-medium flex items-center gap-1.5 transition-colors"
                      >
                        <Columns size={13} className="text-amber-400" aria-hidden="true" />
                        <span>Compare Top 2</span>
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => onCullSingleBurst(group.group_id, false)}
                      className="cursor-pointer h-7 px-2.5 rounded-md bg-sky-500/15 hover:bg-sky-500/25 border border-sky-500/40 text-sky-200 text-[11px] font-medium flex items-center gap-1 transition-colors"
                    >
                      <Star size={12} weight="fill" aria-hidden="true" />
                      <span>Keep Best</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => onCullSingleBurst(group.group_id, true)}
                      title="Copy sharpest frame to Output (M) via Reflink/Hardlink and mark all other frames in this burst as Reject/Proxy"
                      className="cursor-pointer h-7 px-2.5 rounded-md bg-emerald-500 hover:bg-emerald-400 text-zinc-950 text-[11px] font-semibold flex items-center gap-1 transition-colors"
                    >
                      <Export size={12} weight="bold" aria-hidden="true" />
                      <span>Copy Best (M) &amp; Proxy Rest</span>
                    </button>
                  </div>
                </div>

                <div className="p-3 grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3">
                  {frames.map((frame) => {
                    const sharpPct = Math.round(((frame.sharpness ?? 0) / maxSharp) * 100);
                    const blownHighlights = (frame.highlight_clip_pct ?? 0) > 15;
                    return (
                      <div
                        key={frame.id}
                        className={`rounded-lg overflow-hidden border bg-[#0D0D10] flex flex-col ${
                          frame.is_burst_best
                            ? "border-amber-400/80"
                            : frame.culling === "reject"
                              ? "border-rose-500/40"
                              : "border-[#27272A]"
                        }`}
                      >
                        <button
                          type="button"
                          onClick={() => onInspectPhoto(frame.id)}
                          className="cursor-pointer relative aspect-[3/2] w-full bg-black overflow-hidden"
                        >
                          <img
                            src={photoImageUrl(frame, "thumb")}
                            alt={frame.file_name}
                            loading="lazy"
                            className={`w-full h-full object-cover ${
                              frame.culling === "reject" ? "opacity-45 grayscale-[40%]" : ""
                            }`}
                          />
                          {frame.is_burst_best && (
                            <span className="absolute top-1.5 left-1.5 px-1.5 py-0.5 rounded bg-amber-500 text-zinc-950 font-mono-tech text-[10px] font-bold flex items-center gap-1 shadow">
                              <Crown size={11} weight="fill" aria-hidden="true" />
                              BEST
                            </span>
                          )}
                          {blownHighlights && (
                            <span
                              title={`${frame.highlight_clip_pct?.toFixed(1)}% blown highlights`}
                              className="absolute bottom-1.5 left-1.5 px-1.5 py-0.5 rounded bg-orange-500/90 text-zinc-950 font-mono-tech text-[9px] font-bold flex items-center gap-0.5"
                            >
                              <SunHorizon size={10} weight="fill" aria-hidden="true" />
                              CLIP {Math.round(frame.highlight_clip_pct ?? 0)}%
                            </span>
                          )}
                          {frame.copied_to_output && (
                            <span className="absolute top-1.5 right-1.5 px-1.5 py-0.5 rounded bg-emerald-500 text-zinc-950 font-mono-tech text-[10px] font-bold">
                              M
                            </span>
                          )}
                        </button>

                        <div className="p-2 space-y-1.5">
                          <div className="flex items-center justify-between text-[11px] font-mono-tech">
                            <span className="text-zinc-200 truncate">{frame.file_name}</span>
                            <span className="text-zinc-500 shrink-0 ml-1">
                              {formatBytes(frame.size_bytes)}
                            </span>
                          </div>

                          <div className="space-y-0.5">
                            <div className="flex justify-between text-[10px] font-mono-tech text-zinc-400">
                              <span>Sharpness</span>
                              <span>
                                {Math.round(frame.sharpness ?? 0)} ({sharpPct}%)
                              </span>
                            </div>
                            <div className="h-1.5 rounded-full bg-zinc-800 overflow-hidden">
                              <div
                                style={{ width: `${sharpPct}%` }}
                                className={`h-full rounded-full ${
                                  frame.is_burst_best ? "bg-amber-400" : "bg-zinc-500"
                                }`}
                              />
                            </div>
                          </div>

                          <div className="flex items-center gap-1 pt-1">
                            <button
                              type="button"
                              onClick={() => onCopyPhoto(frame.id)}
                              title="Copy to Output Folder (M)"
                              className="cursor-pointer flex-1 h-6 rounded bg-emerald-500/15 hover:bg-emerald-500/30 border border-emerald-500/40 text-emerald-300 text-[10px] font-semibold flex items-center justify-center gap-1 transition-colors"
                            >
                              <Export size={11} aria-hidden="true" />
                              M
                            </button>
                            <button
                              type="button"
                              onClick={() => onSetCulling(frame.id, "keeper")}
                              title="Mark Keeper (Lossless Archive)"
                              className={`cursor-pointer flex-1 h-6 rounded text-[10px] font-semibold flex items-center justify-center border transition-colors ${
                                frame.culling === "keeper"
                                  ? "bg-sky-500 text-zinc-950 border-sky-400"
                                  : "bg-[#18181B] hover:bg-[#232329] border-[#2E2E36] text-zinc-300"
                              }`}
                            >
                              <Star
                                size={11}
                                weight={frame.culling === "keeper" ? "fill" : "regular"}
                                aria-hidden="true"
                              />
                            </button>
                            <button
                              type="button"
                              onClick={() => onSetCulling(frame.id, "reject")}
                              title="Mark Reject (Store as Small Proxy)"
                              className={`cursor-pointer flex-1 h-6 rounded text-[10px] font-semibold flex items-center justify-center border transition-colors ${
                                frame.culling === "reject"
                                  ? "bg-rose-500 text-white border-rose-400"
                                  : "bg-[#18181B] hover:bg-[#232329] border-[#2E2E36] text-zinc-300"
                              }`}
                            >
                              <Trash
                                size={11}
                                weight={frame.culling === "reject" ? "fill" : "regular"}
                                aria-hidden="true"
                              />
                            </button>
                          </div>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </section>
            );
          })
        )}
      </div>

      {/* 2-Up Side-by-Side Burst Focus Comparator Modal */}
      {leftPhoto && rightPhoto && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="2-Up Burst Focus Comparison"
          className="fixed inset-0 z-50 bg-black/85 backdrop-blur-md flex flex-col p-4"
        >
          <div className="h-11 shrink-0 flex items-center justify-between px-3 border-b border-[#27272A] bg-[#111114] rounded-t-xl">
            <div className="flex items-center gap-2 text-xs">
              <Columns size={16} className="text-amber-400" aria-hidden="true" />
              <span className="font-display font-semibold text-zinc-100">
                2-Up Focus Comparison — Burst #{leftPhoto.burst_group_id}
              </span>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setCompareZoom((z) => !z)}
                className={`cursor-pointer h-7 px-2.5 rounded-md text-xs font-medium border flex items-center gap-1.5 ${
                  compareZoom
                    ? "bg-amber-500/25 border-amber-400 text-amber-200"
                    : "bg-[#18181B] border-[#3F3F46] text-zinc-200"
                }`}
              >
                {compareZoom ? (
                  <MagnifyingGlassMinus size={14} aria-hidden="true" />
                ) : (
                  <MagnifyingGlassPlus size={14} aria-hidden="true" />
                )}
                <span>{compareZoom ? "Fit Frame" : "Zoom 200% Center"}</span>
              </button>
              <button
                type="button"
                onClick={() => setComparePair(null)}
                aria-label="Close comparison"
                className="cursor-pointer w-7 h-7 rounded-md hover:bg-[#27272A] text-zinc-400 hover:text-white flex items-center justify-center"
              >
                <X size={16} aria-hidden="true" />
              </button>
            </div>
          </div>

          <div className="flex-1 min-h-0 grid grid-cols-2 gap-3 p-3 bg-[#09090B] rounded-b-xl border-x border-b border-[#27272A]">
            {[leftPhoto, rightPhoto].map((p, idx) => (
              <div
                key={p.id}
                className="min-h-0 flex flex-col rounded-lg border border-[#27272A] bg-[#111114] overflow-hidden"
              >
                <div className="px-3 py-2 border-b border-[#222228] flex items-center justify-between text-xs font-mono-tech">
                  <div className="flex items-center gap-2 truncate">
                    <span className="text-zinc-400">#{idx + 1}</span>
                    <span className="text-zinc-100 font-semibold truncate">{p.file_name}</span>
                    {p.is_burst_best && (
                      <span className="px-1.5 py-0.5 rounded bg-amber-500 text-zinc-950 text-[10px] font-bold">
                        SHARPEST
                      </span>
                    )}
                  </div>
                  <div className="flex items-center gap-3 shrink-0">
                    <span className="text-amber-300">Focus {Math.round(p.sharpness ?? 0)}</span>
                    {p.highlight_clip_pct !== null && (
                      <span
                        className={
                          p.highlight_clip_pct > 15 ? "text-orange-400" : "text-zinc-400"
                        }
                      >
                        Clip {p.highlight_clip_pct.toFixed(1)}%
                      </span>
                    )}
                  </div>
                </div>

                <div className="flex-1 min-h-0 bg-black flex items-center justify-center overflow-hidden p-2">
                  <img
                    src={photoImageUrl(p, compareZoom ? "full" : "preview")}
                    alt={p.file_name}
                    style={compareZoom ? { transform: "scale(2.2)" } : undefined}
                    className="max-w-full max-h-full object-contain transition-transform duration-150"
                  />
                </div>

                <div className="p-2.5 border-t border-[#222228] flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => onCopyPhoto(p.id)}
                    className="cursor-pointer flex-1 h-8 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-zinc-950 font-semibold text-xs flex items-center justify-center gap-1.5"
                  >
                    <Export size={14} weight="bold" aria-hidden="true" />
                    <span>{p.copied_to_output ? "Copied (M)" : "Copy to Output (M)"}</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => onSetCulling(p.id, "keeper")}
                    className={`cursor-pointer h-8 px-3 rounded-lg text-xs font-medium border flex items-center gap-1 ${
                      p.culling === "keeper"
                        ? "bg-sky-500 text-zinc-950 border-sky-400 font-semibold"
                        : "bg-[#18181B] border-[#3F3F46] text-zinc-200"
                    }`}
                  >
                    <Star size={13} weight="fill" aria-hidden="true" />
                    <span>Keeper</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => onSetCulling(p.id, "reject")}
                    className={`cursor-pointer h-8 px-3 rounded-lg text-xs font-medium border flex items-center gap-1 ${
                      p.culling === "reject"
                        ? "bg-rose-500 text-white border-rose-400 font-semibold"
                        : "bg-[#18181B] border-[#3F3F46] text-zinc-200"
                    }`}
                  >
                    <Trash size={13} weight="fill" aria-hidden="true" />
                    <span>Reject</span>
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
