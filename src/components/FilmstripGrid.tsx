import { memo, useCallback, useEffect, useRef } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Check, CopySimple, Crown, Export, StackSimple, X } from "@phosphor-icons/react";
import { photoImageUrl } from "../api";
import { GRID_COLUMNS } from "../photos";
import type { PhotoEntry } from "../types";
import { useText } from "../i18n";
import { formatBytes } from "../utils";

interface FilmstripGridProps {
  photos: PhotoEntry[];
  activeIndex: number;
  layout: "filmstrip" | "grid";
  onSelect: (photoId: number) => void;
  onDoubleClickPhoto?: (photoId: number) => void;
}

export const FilmstripGrid = memo(function FilmstripGrid({
  photos,
  activeIndex,
  layout,
  onSelect,
  onDoubleClickPhoto,
}: FilmstripGridProps) {
  const parentRef = useRef<HTMLDivElement>(null);

  if (layout === "filmstrip") {
    return (
      <FilmstripHorizontal
        photos={photos}
        activeIndex={activeIndex}
        parentRef={parentRef}
        onSelect={onSelect}
      />
    );
  }

  return (
    <VirtualizedContactSheet
      photos={photos}
      activeIndex={activeIndex}
      parentRef={parentRef}
      onSelect={onSelect}
      onDoubleClickPhoto={onDoubleClickPhoto}
    />
  );
});

function FilmstripHorizontal({
  photos,
  activeIndex,
  parentRef,
  onSelect,
}: {
  photos: PhotoEntry[];
  activeIndex: number;
  parentRef: React.RefObject<HTMLDivElement | null>;
  onSelect: (id: number) => void;
}) {
  const virtualizer = useVirtualizer({
    horizontal: true,
    count: photos.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 136,
    overscan: 8,
  });

  useEffect(() => {
    if (activeIndex >= 0) {
      virtualizer.scrollToIndex(activeIndex, { align: "auto" });
    }
  }, [activeIndex, virtualizer]);

  return (
    <div
      ref={parentRef}
      className="h-[132px] shrink-0 border-t border-[#27272A] bg-[#0D0D10] overflow-x-auto overflow-y-hidden px-3 py-2"
    >
      <div
        style={{
          width: `${virtualizer.getTotalSize()}px`,
          height: "100%",
          position: "relative",
        }}
      >
        {virtualizer.getVirtualItems().map((item) => {
          const photo = photos[item.index];
          const selected = item.index === activeIndex;
          return (
            <div
              key={photo.id}
              style={{
                position: "absolute",
                top: 0,
                left: 0,
                width: `${item.size - 8}px`,
                height: "100%",
                transform: `translateX(${item.start}px)`,
              }}
            >
              <PhotoTile
                photo={photo}
                selected={selected}
                compact
                onSelect={onSelect}
              />
            </div>
          );
        })}
      </div>
    </div>
  );
}

function VirtualizedContactSheet({
  photos,
  activeIndex,
  parentRef,
  onSelect,
  onDoubleClickPhoto,
}: {
  photos: PhotoEntry[];
  activeIndex: number;
  parentRef: React.RefObject<HTMLDivElement | null>;
  onSelect: (id: number) => void;
  onDoubleClickPhoto?: (id: number) => void;
}) {
  const columns = GRID_COLUMNS;
  const activeId = photos[activeIndex]?.id;
  const rowCount = Math.ceil(photos.length / columns);

  const virtualizer = useVirtualizer({
    count: rowCount,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 204,
    overscan: 4,
    paddingStart: 16,
    paddingEnd: 4,
    scrollPaddingStart: 16,
    scrollPaddingEnd: 4,
  });

  // The list follows the photo, except after a click: if it moved then, the second click of a
  // double-click would hit another photo.
  const clickedId = useRef<number | null>(null);
  const select = useCallback(
    (id: number) => {
      clickedId.current = id;
      onSelect(id);
    },
    [onSelect],
  );
  useEffect(() => {
    const clicked = clickedId.current === activeId;
    clickedId.current = null;
    if (activeIndex >= 0 && !clicked) {
      virtualizer.scrollToIndex(Math.floor(activeIndex / columns), { align: "auto" });
    }
  }, [activeIndex, activeId, columns, virtualizer]);

  return (
    <div
      ref={parentRef}
      className="flex-1 min-h-0 overflow-y-auto bg-[#09090B] px-4"
    >
      <div
        style={{
          height: `${virtualizer.getTotalSize()}px`,
          width: "100%",
          position: "relative",
        }}
      >
        {virtualizer.getVirtualItems().map((row) => {
          const startIdx = row.index * columns;
          const rowPhotos = photos.slice(startIdx, startIdx + columns);
          return (
            <div
              key={row.index}
              style={{
                position: "absolute",
                top: 0,
                left: 0,
                width: "100%",
                height: `${row.size - 12}px`,
                transform: `translateY(${row.start}px)`,
              }}
              className="grid grid-cols-6 gap-3"
            >
              {rowPhotos.map((photo, column) => (
                <PhotoTile
                  key={photo.id}
                  photo={photo}
                  selected={startIdx + column === activeIndex}
                  compact={false}
                  onSelect={select}
                  onDoubleClick={onDoubleClickPhoto}
                />
              ))}
            </div>
          );
        })}
      </div>
    </div>
  );
}

const PhotoTile = memo(function PhotoTile({
  photo,
  selected,
  compact,
  onSelect,
  onDoubleClick,
}: {
  photo: PhotoEntry;
  selected: boolean;
  compact: boolean;
  onSelect: (photoId: number) => void;
  onDoubleClick?: (photoId: number) => void;
}) {
  const t = useText().marks;
  const accentColor = photo.copied_to_output
    ? "bg-emerald-400"
    : photo.culling === "keeper"
      ? "bg-sky-400"
      : photo.culling === "reject"
        ? "bg-rose-500"
        : "bg-transparent";

  return (
    <button
      type="button"
      onClick={() => onSelect(photo.id)}
      onDoubleClick={() => onDoubleClick?.(photo.id)}
      className={`cursor-pointer w-full h-full rounded-lg overflow-hidden relative flex flex-col bg-[#141418] border transition-colors text-left ${
        selected
          ? "border-amber-400 ring-2 ring-amber-400/50"
          : "border-[#27272A] hover:border-[#3F3F46]"
      }`}
    >
      {/* Top status bar */}
      <div className={`h-1 w-full shrink-0 ${accentColor}`} />

      <div className="flex-1 min-h-0 w-full bg-[#0A0A0C] relative overflow-hidden">
        <img
          src={photoImageUrl(photo, "thumb")}
          alt={photo.file_name}
          loading="lazy"
          draggable={false}
          className={`w-full h-full object-contain ${
            photo.culling === "reject" ? "opacity-45 grayscale-[45%]" : ""
          }`}
        />

        {/* Compact badges overlay */}
        <div className="absolute top-1.5 right-1.5 flex items-center gap-1">
          {photo.copied_to_output && (
            <span title={t.copied} className="w-5 h-5 rounded bg-emerald-500 text-zinc-950 flex items-center justify-center shadow">
              <Export size={12} weight="bold" aria-hidden="true" />
            </span>
          )}
          {photo.culling === "keeper" && !photo.copied_to_output && (
            <span title={t.kept} className="w-5 h-5 rounded bg-sky-500/90 text-zinc-950 flex items-center justify-center shadow">
              <Check size={12} weight="bold" aria-hidden="true" />
            </span>
          )}
          {photo.culling === "reject" && (
            <span title={t.rejected} className="w-5 h-5 rounded bg-rose-500/90 text-white flex items-center justify-center shadow">
              <X size={12} weight="bold" aria-hidden="true" />
            </span>
          )}
        </div>

        <div className="absolute top-1.5 left-1.5 flex items-center gap-1">
          {photo.is_burst_best && (
            <span
              title={`${t.similarGroup(photo.burst_group_id ?? 0)}: ${t.sharpest}`}
              className="px-1.5 py-0.5 rounded bg-amber-500 text-zinc-950 text-[11px] font-semibold flex items-center gap-1"
            >
              <Crown size={10} weight="fill" aria-hidden="true" />
              {photo.burst_group_id}
            </span>
          )}
          {photo.burst_group_id !== null && !photo.is_burst_best && (
            <span
              title={t.similarGroup(photo.burst_group_id)}
              className="px-1.5 py-0.5 rounded bg-black/75 text-zinc-200 text-[11px] flex items-center gap-1"
            >
              <StackSimple size={11} aria-hidden="true" />
              {photo.burst_group_id}
            </span>
          )}
          {photo.is_duplicate_secondary && (
            <span
              title={t.duplicate}
              className="px-1.5 py-0.5 rounded bg-orange-400 text-zinc-950 text-[11px] font-semibold flex items-center gap-1">
              <CopySimple size={9} weight="bold" aria-hidden="true" />
              {!compact && t.duplicate}
            </span>
          )}
        </div>
      </div>

      <div className="px-2 py-1 bg-[#141418] flex items-center justify-between gap-1 shrink-0">
        <span className="text-xs text-zinc-300 truncate">
          {photo.file_name}
        </span>
        {!compact && (
          <span className="text-xs text-zinc-500 shrink-0">
            {formatBytes(photo.size_bytes)}
          </span>
        )}
      </div>
    </button>
  );
});
