import { useEffect, useState, type MouseEvent, type SyntheticEvent } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Camera,
  CheckCircle,
  CopySimple,
  Crown,
  Export,
  MagnifyingGlassMinus,
  MagnifyingGlassPlus,
  Sparkle,
  Star,
  Trash,
} from "@phosphor-icons/react";
import { photoImageUrl } from "../api";
import type { CullingState, PhotoEntry } from "../types";
import { copyMethodLabel, formatBytes, formatTimestamp } from "../utils";

interface LoupeViewerProps {
  photo: PhotoEntry | null;
  neighbors: PhotoEntry[];
  indexInView: number;
  totalInView: number;
  zoomed: boolean;
  justCopiedFlash: boolean;
  onToggleZoom: () => void;
  onPrev: () => void;
  onNext: () => void;
  onCopyM: () => void;
  onSetCulling: (state: CullingState) => void;
}

export function LoupeViewer({
  photo,
  neighbors,
  indexInView,
  totalInView,
  zoomed,
  justCopiedFlash,
  onToggleZoom,
  onPrev,
  onNext,
  onCopyM,
  onSetCulling,
}: LoupeViewerProps) {
  const [panOrigin, setPanOrigin] = useState({ x: 50, y: 50 });

  const [pixelScale, setPixelScale] = useState(1);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setPanOrigin({ x: 50, y: 50 });
    setFailed(false);
  }, [photo?.id, zoomed]);

  // Scale at which one photo pixel covers one screen pixel; small photos are never shrunk
  const measure = (e: SyntheticEvent<HTMLImageElement>) => {
    setFailed(false);
    const img = e.currentTarget;
    const pixels = Math.max(photo?.width ?? 0, img.naturalWidth);
    if (img.offsetWidth > 0) {
      setPixelScale(Math.max(1, pixels / (img.offsetWidth * window.devicePixelRatio)));
    }
  };

  const handleMouseMove = (e: MouseEvent<HTMLDivElement>) => {
    if (!zoomed) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const x = Math.max(0, Math.min(100, ((e.clientX - rect.left) / rect.width) * 100));
    const y = Math.max(0, Math.min(100, ((e.clientY - rect.top) / rect.height) * 100));
    setPanOrigin({ x, y });
  };

  if (!photo) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center bg-[#09090B] text-zinc-500 gap-2">
        <Camera size={40} weight="thin" aria-hidden="true" />
        <p className="text-sm">No photos match the active filter.</p>
      </div>
    );
  }

  const imageSrc = photoImageUrl(photo, zoomed ? "full" : "preview");
  const exifParts = [
    photo.camera_model,
    photo.focal_length,
    photo.aperture,
    photo.shutter_speed,
    photo.iso ? `ISO ${photo.iso}` : null,
  ].filter(Boolean);

  return (
    <div className="flex-1 min-h-0 flex flex-col bg-[#09090B] relative overflow-hidden">
      {/* Hidden preloader for N-1, N+1, N+2, N+3 so arrow switching is instant */}
      <div className="hidden" aria-hidden="true">
        {neighbors.map((n) => (
          <img key={n.id} src={photoImageUrl(n, "preview")} alt="" />
        ))}
      </div>

      {/* Top Metadata Strip */}
      <div className="shrink-0 h-10 px-4 border-b border-[#1E1E24] bg-[#0D0D10] flex items-center justify-between gap-4 text-xs">
        <div className="flex items-center gap-2.5 min-w-0">
          <span className="font-mono-tech text-zinc-400">
            {indexInView + 1} / {totalInView.toLocaleString()}
          </span>
          <span className="font-mono-tech font-semibold text-zinc-100 truncate">
            {photo.file_name}
          </span>
          <span
            className={`font-mono-tech text-[10px] px-1.5 py-0.5 rounded uppercase font-semibold ${
              photo.format === "jpeg"
                ? "bg-sky-950/70 text-sky-300 border border-sky-800/60"
                : "bg-violet-950/70 text-violet-300 border border-violet-800/60"
            }`}
          >
            {photo.format}
          </span>
          <span className="font-mono-tech text-zinc-400">{formatBytes(photo.size_bytes)}</span>
          {photo.width && photo.height && (
            <span className="font-mono-tech text-zinc-500">
              {photo.width}×{photo.height}
            </span>
          )}
        </div>

        <div className="flex items-center gap-3 shrink-0">
          {photo.sharpness !== null && (
            <span className="font-mono-tech text-[11px] text-zinc-300 flex items-center gap-1">
              <Sparkle size={12} className="text-amber-400" aria-hidden="true" />
              Focus {Math.round(photo.sharpness)}
            </span>
          )}
          {exifParts.length > 0 && (
            <span className="font-mono-tech text-[11px] text-zinc-400 hidden lg:inline">
              {exifParts.join(" · ")}
            </span>
          )}
          <span className="font-mono-tech text-[11px] text-zinc-500 hidden xl:inline">
            {formatTimestamp(photo.captured_ms ?? photo.modified_ms)}
          </span>
        </div>
      </div>

      {/* Main Darkroom Canvas */}
      <div
        onMouseMove={handleMouseMove}
        onDoubleClick={(e) => {
          // Clicking a button twice quickly is not a zoom request
          if (!(e.target as HTMLElement).closest("button")) onToggleZoom();
        }}
        className={`flex-1 min-h-0 relative flex items-center justify-center overflow-hidden p-4 ${
          zoomed ? "cursor-zoom-out" : "cursor-zoom-in"
        }`}
      >
        {/* Subtle emerald border flash when pressing M */}
        {justCopiedFlash && (
          <div className="pointer-events-none absolute inset-2 rounded-lg border-2 border-emerald-400/90 shadow-[0_0_32px_rgba(16,185,129,0.35)] z-20" />
        )}

        {/* Top-left Status Badges */}
        <div className="absolute top-3 left-4 z-10 flex flex-wrap items-center gap-1.5 pointer-events-none">
          {photo.copied_to_output && (
            <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-emerald-500 text-zinc-950 font-mono-tech text-[11px] font-bold shadow-lg">
              <CheckCircle size={14} weight="fill" aria-hidden="true" />
              {copyMethodLabel(photo.copied_method)}
            </span>
          )}
          {photo.culling === "keeper" && (
            <span className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-sky-500/20 border border-sky-400/60 text-sky-200 font-mono-tech text-[11px] font-semibold">
              <Star size={12} weight="fill" aria-hidden="true" />
              KEEPER · LOSSLESS
            </span>
          )}
          {photo.culling === "reject" && (
            <span className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-rose-500/20 border border-rose-400/60 text-rose-200 font-mono-tech text-[11px] font-semibold">
              <Trash size={12} weight="fill" aria-hidden="true" />
              REJECT · PROXY
            </span>
          )}
          {photo.burst_group_id !== null && (
            <span
              className={`inline-flex items-center gap-1 px-2 py-1 rounded-md font-mono-tech text-[11px] font-semibold border ${
                photo.is_burst_best
                  ? "bg-amber-500/20 border-amber-400/70 text-amber-200"
                  : "bg-zinc-900/85 border-zinc-700 text-zinc-300"
              }`}
            >
              {photo.is_burst_best && <Crown size={12} weight="fill" aria-hidden="true" />}
              BURST #{photo.burst_group_id}
              {photo.is_burst_best ? " · SHARPEST" : ""}
            </span>
          )}
          {photo.is_duplicate_secondary && (
            <span className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-orange-500/20 border border-orange-400/60 text-orange-200 font-mono-tech text-[11px] font-semibold">
              <CopySimple size={12} aria-hidden="true" />
              EXACT DUPLICATE #{photo.duplicate_group_id}
            </span>
          )}
        </div>

        {/* Left / Right Nav Chevrons */}
        <button
          type="button"
          onClick={onPrev}
          aria-label="Previous photo"
          className="cursor-pointer absolute left-3 top-1/2 -translate-y-1/2 z-10 w-9 h-14 rounded-lg bg-zinc-900/70 hover:bg-zinc-800/90 border border-zinc-700/60 text-zinc-200 flex items-center justify-center transition-colors"
        >
          <ArrowLeft size={18} aria-hidden="true" />
        </button>

        <button
          type="button"
          onClick={onNext}
          aria-label="Next photo"
          className="cursor-pointer absolute right-3 top-1/2 -translate-y-1/2 z-10 w-9 h-14 rounded-lg bg-zinc-900/70 hover:bg-zinc-800/90 border border-zinc-700/60 text-zinc-200 flex items-center justify-center transition-colors"
        >
          <ArrowRight size={18} aria-hidden="true" />
        </button>

        {/* The Photo */}
        <img
          src={imageSrc}
          alt={photo.file_name}
          draggable={false}
          onLoad={measure}
          onError={() => setFailed(true)}
          style={
            zoomed
              ? {
                  transform: `scale(${pixelScale})`,
                  transformOrigin: `${panOrigin.x}% ${panOrigin.y}%`,
                }
              : undefined
          }
          className={`max-h-full max-w-full object-contain rounded shadow-2xl transition-transform duration-75 ${
            photo.culling === "reject" ? "opacity-55 grayscale-[30%]" : "opacity-100"
          }`}
        />

        {failed && (
          <div className="absolute inset-0 flex items-center justify-center pointer-events-none">
            <div className="max-w-sm rounded-lg border border-rose-500/40 bg-[#111114] px-4 py-3 text-center text-xs text-rose-200">
              This photo cannot be displayed. The file may be damaged or moved
              {photo.format === "heif" &&
                ", or the HEIF and HEVC extensions from the Microsoft Store are missing"}
              .
            </div>
          </div>
        )}

        {/* Bottom Floating Action Bar */}
        <div className="absolute bottom-3 left-1/2 -translate-x-1/2 z-10 flex items-center gap-1.5 px-2.5 py-1.5 rounded-xl bg-[#111114]/92 backdrop-blur-md border border-[#2E2E36] shadow-2xl">
          <button
            type="button"
            onClick={onCopyM}
            className="cursor-pointer h-8 px-3 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-zinc-950 font-semibold text-xs flex items-center gap-1.5 transition-colors"
          >
            <Export size={15} weight="bold" aria-hidden="true" />
            <span>Copy to Output</span>
            <span className="font-mono-tech text-[10px] px-1.5 py-0.5 rounded bg-zinc-950/20">M</span>
          </button>

          <div className="w-px h-5 bg-[#2E2E36] mx-0.5" />

          <button
            type="button"
            onClick={() => onSetCulling(photo.culling === "keeper" ? "unreviewed" : "keeper")}
            className={`cursor-pointer h-8 px-2.5 rounded-lg text-xs font-medium flex items-center gap-1.5 border transition-colors ${
              photo.culling === "keeper"
                ? "bg-sky-500/25 border-sky-400/70 text-sky-200"
                : "bg-[#18181B] hover:bg-[#232329] border-[#2E2E36] text-zinc-200"
            }`}
          >
            <Star size={14} weight={photo.culling === "keeper" ? "fill" : "regular"} aria-hidden="true" />
            <span>Keeper</span>
            <span className="kbd-cap">K</span>
          </button>

          <button
            type="button"
            onClick={() => onSetCulling(photo.culling === "reject" ? "unreviewed" : "reject")}
            className={`cursor-pointer h-8 px-2.5 rounded-lg text-xs font-medium flex items-center gap-1.5 border transition-colors ${
              photo.culling === "reject"
                ? "bg-rose-500/25 border-rose-400/70 text-rose-200"
                : "bg-[#18181B] hover:bg-[#232329] border-[#2E2E36] text-zinc-200"
            }`}
          >
            <Trash size={14} weight={photo.culling === "reject" ? "fill" : "regular"} aria-hidden="true" />
            <span>Reject / Proxy</span>
            <span className="kbd-cap">X</span>
          </button>

          <button
            type="button"
            onClick={onToggleZoom}
            className={`cursor-pointer h-8 px-2.5 rounded-lg text-xs font-medium flex items-center gap-1.5 border transition-colors ${
              zoomed
                ? "bg-amber-500/25 border-amber-400/70 text-amber-200"
                : "bg-[#18181B] hover:bg-[#232329] border-[#2E2E36] text-zinc-200"
            }`}
          >
            {zoomed ? (
              <MagnifyingGlassMinus size={14} aria-hidden="true" />
            ) : (
              <MagnifyingGlassPlus size={14} aria-hidden="true" />
            )}
            <span>{zoomed ? "Fit" : "100%"}</span>
            <span className="kbd-cap">Space</span>
          </button>
        </div>
      </div>
    </div>
  );
}
