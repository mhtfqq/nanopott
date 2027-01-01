import { memo, useEffect, useState, type MouseEvent, type ReactNode, type SyntheticEvent } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Check,
  CopySimple,
  Crown,
  Export,
  Images,
  Info,
  MagnifyingGlassMinus,
  MagnifyingGlassPlus,
  StackSimple,
  X,
  type Icon,
} from "@phosphor-icons/react";
import { photoImageUrl } from "../api";
import { useText } from "../i18n";
import type { CullingState, PhotoEntry } from "../types";
import { PhotoInfo } from "./PhotoInfo";
import { formatBytes, formatTimestamp } from "../utils";

interface LoupeViewerProps {
  photo: PhotoEntry;
  neighbors: PhotoEntry[];
  indexInView: number;
  totalInView: number;
  zoomed: boolean;
  justCopiedFlash: boolean;
  infoShown: boolean;
  onToggleInfo: () => void;
  onToggleZoom: () => void;
  onPrev: () => void;
  onNext: () => void;
  onCopyM: () => void;
  onSetCulling: (state: CullingState) => void;
}

/** Shown when the filter or the search leaves nothing. */
export function NoPhotos({ searching }: { searching: boolean }) {
  const t = useText();
  return (
    <div className="flex-1 flex flex-col items-center justify-center text-zinc-400 gap-3">
      <Images size={44} weight="thin" aria-hidden="true" />
      <p className="text-sm">{searching ? t.nameSearch.none : t.viewer.empty}</p>
    </div>
  );
}

export const LoupeViewer = memo(function LoupeViewer({
  photo,
  neighbors,
  indexInView,
  totalInView,
  zoomed,
  justCopiedFlash,
  infoShown,
  onToggleInfo,
  onToggleZoom,
  onPrev,
  onNext,
  onCopyM,
  onSetCulling,
}: LoupeViewerProps) {
  const t = useText();
  const [panOrigin, setPanOrigin] = useState({ x: 50, y: 50 });

  const [pixelScale, setPixelScale] = useState(1);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setPanOrigin({ x: 50, y: 50 });
    setFailed(false);
  }, [photo.id, zoomed]);

  // Scale at which one photo pixel covers one screen pixel; small photos are never shrunk
  const measure = (e: SyntheticEvent<HTMLImageElement>) => {
    setFailed(false);
    const img = e.currentTarget;
    const pixels = Math.max(photo.width ?? 0, img.naturalWidth);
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

      <div className="shrink-0 h-10 px-4 border-b border-[#1E1E24] flex items-center justify-between gap-4 text-xs text-zinc-400">
        <div className="flex items-center gap-3 min-w-0">
          <span className="shrink-0">{t.viewer.of(indexInView + 1, totalInView)}</span>
          <span className="text-sm font-medium text-zinc-100 truncate">{photo.file_name}</span>
          <span className="shrink-0">{formatBytes(photo.size_bytes)}</span>
          {photo.width && photo.height && (
            <span className="shrink-0 hidden lg:inline">
              {photo.width}×{photo.height}
            </span>
          )}
        </div>
        <div className="flex items-center gap-4 shrink-0">
          {!infoShown && exifParts.length > 0 && (
            <span className="hidden xl:inline">{exifParts.join(" · ")}</span>
          )}
          <span>{formatTimestamp(photo.captured_ms ?? photo.modified_ms)}</span>
          <button
            type="button"
            aria-pressed={infoShown}
            title={t.info.hint}
            onClick={onToggleInfo}
            className={`cursor-pointer h-7 px-2 -mr-2 rounded-md flex items-center gap-1.5 hover:bg-[#28282F] ${
              infoShown ? "text-amber-300" : "text-zinc-200"
            }`}
          >
            <Info size={16} weight="bold" aria-hidden="true" />
            {t.info.button}
            <span className="kbd-cap">I</span>
          </button>
        </div>
      </div>

      <div className="flex-1 min-h-0 flex">
        {/* Main Darkroom Canvas */}
        <div
          onMouseMove={handleMouseMove}
          onDoubleClick={(e) => {
            // Clicking a button twice quickly is not a zoom request
            if (!(e.target as HTMLElement).closest("button")) onToggleZoom();
          }}
          className={`flex-1 min-w-0 min-h-0 relative flex items-center justify-center overflow-hidden p-4 ${
            zoomed ? "cursor-zoom-out" : "cursor-zoom-in"
          }`}
        >
          {/* Subtle emerald border flash when pressing M */}
          {justCopiedFlash && (
            <div className="pointer-events-none absolute inset-2 rounded-lg border-2 border-emerald-400/90 shadow-[0_0_32px_rgba(16,185,129,0.35)] z-20" />
          )}

          <div className="absolute top-3 left-4 z-10 flex flex-col items-start gap-1.5 pointer-events-none">
            {photo.copied_to_output && (
              <Badge icon={Export} className="bg-emerald-500 text-zinc-950">
                {t.marks.copied}
              </Badge>
            )}
            {photo.culling === "keeper" && (
              <Badge icon={Check} className="bg-sky-500 text-zinc-950">
                {t.marks.kept}
              </Badge>
            )}
            {photo.culling === "reject" && (
              <Badge icon={X} className="bg-rose-500 text-white">
                {t.marks.rejected}
              </Badge>
            )}
            {photo.burst_group_id !== null && (
              <Badge
                icon={photo.is_burst_best ? Crown : StackSimple}
                className={
                  photo.is_burst_best ? "bg-amber-500 text-zinc-950" : "bg-black/75 text-zinc-200"
                }
              >
                {photo.is_burst_best ? t.marks.sharpest : t.marks.similarGroup(photo.burst_group_id)}
              </Badge>
            )}
            {photo.is_duplicate_secondary && (
              <Badge icon={CopySimple} className="bg-orange-400 text-zinc-950">
                {t.marks.duplicate}
              </Badge>
            )}
          </div>

          {/* Left / Right Nav Chevrons */}
          <button
            type="button"
            onClick={onPrev}
            aria-label={t.viewer.previous}
            title={t.viewer.previous}
            className="cursor-pointer absolute left-3 top-1/2 -translate-y-1/2 z-10 w-9 h-14 rounded-lg bg-zinc-900/70 hover:bg-zinc-800/90 border border-zinc-700/60 text-zinc-200 flex items-center justify-center transition-colors"
          >
            <ArrowLeft size={18} aria-hidden="true" />
          </button>

          <button
            type="button"
            onClick={onNext}
            aria-label={t.viewer.next}
            title={t.viewer.next}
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
              <div className="max-w-sm rounded-lg border border-rose-500/40 bg-[#111114] px-4 py-3 text-center text-sm text-rose-200">
                {photo.format === "heif" ? t.viewer.brokenHeif : t.viewer.broken}
              </div>
            </div>
          )}
        </div>

        {infoShown && <PhotoInfo photo={photo} />}
      </div>

      {/* Below the photo, so that it never covers it */}
      <div className="shrink-0 h-14 px-4 border-t border-[#1E1E24] bg-[#0D0D10] flex items-center justify-center gap-2">
        <ActionButton
          icon={Check}
          label={t.marks.keep}
          hint={t.marks.keepHint}
          shortcut="K"
          active={photo.culling === "keeper"}
          activeClass="bg-sky-500 border-sky-500 text-zinc-950"
          onClick={() => onSetCulling(photo.culling === "keeper" ? "unreviewed" : "keeper")}
        />
        <ActionButton
          icon={X}
          label={t.marks.reject}
          hint={t.marks.rejectHint}
          shortcut="X"
          active={photo.culling === "reject"}
          activeClass="bg-rose-500 border-rose-500 text-white"
          onClick={() => onSetCulling(photo.culling === "reject" ? "unreviewed" : "reject")}
        />
        <ActionButton
          icon={Export}
          label={photo.copied_to_output ? t.viewer.copyAgain : t.viewer.copy}
          shortcut="M"
          active={!photo.copied_to_output}
          activeClass="bg-emerald-500 hover:bg-emerald-400 border-emerald-500 text-zinc-950 font-semibold"
          onClick={onCopyM}
        />
        <span className="w-px h-6 bg-[#2E2E36] mx-1" />
        <ActionButton
          icon={zoomed ? MagnifyingGlassMinus : MagnifyingGlassPlus}
          label={zoomed ? t.viewer.fit : t.viewer.actualSize}
          shortcut={t.viewer.space}
          active={false}
          onClick={onToggleZoom}
        />
      </div>
    </div>
  );
});

function Badge({
  icon: IconShape,
  className,
  children,
}: {
  icon: Icon;
  className: string;
  children: ReactNode;
}) {
  return (
    <span
      className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-semibold ${className}`}
    >
      <IconShape size={14} weight="bold" aria-hidden="true" />
      {children}
    </span>
  );
}

function ActionButton({
  icon: IconShape,
  label,
  hint,
  shortcut,
  active,
  activeClass = "",
  onClick,
}: {
  icon: Icon;
  label: string;
  hint?: string;
  shortcut: string;
  active: boolean;
  activeClass?: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      title={hint}
      className={`cursor-pointer h-10 px-3.5 rounded-lg border text-sm font-medium flex items-center gap-2 transition-colors ${
        active ? activeClass : "bg-[#18181B] hover:bg-[#28282F] border-[#33333B] text-zinc-100"
      }`}
    >
      <IconShape size={17} weight="bold" aria-hidden="true" />
      {label}
      <span className="kbd-cap">{shortcut}</span>
    </button>
  );
}
