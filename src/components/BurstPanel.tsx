import { memo, useMemo,
  useCallback,
  useState,
  useSyncExternalStore,
  type MouseEvent,
  type ReactNode,
} from "react";
import {
  Check,
  CheckCircle,
  Columns,
  Crown,
  Export,
  MagnifyingGlass,
  MagnifyingGlassMinus,
  MagnifyingGlassPlus,
  StackSimple,
  X,
} from "@phosphor-icons/react";
import { photoImageUrl } from "../api";
import { burstGroups, sharpestTwo, type PhotoGroup } from "../photos";
import { useText } from "../i18n";
import type { CullingState, PhotoEntry } from "../types";
import { formatTimestamp } from "../utils";
import { Button, ConfirmButton, Dialog, EmptyState, PageHeader } from "./ui";
import { VirtualRows, type VirtualRow } from "./VirtualRows";

interface BurstPanelProps {
  photos: PhotoEntry[];
  scanned: boolean;
  isBusy: boolean;
  onFind: () => void;
  onKeepAllBest: () => void;
  onKeepBest: (groupId: number, copyBest: boolean) => void;
  onShowPhoto: (id: number) => void;
  onCopyPhoto: (id: number) => void;
  onSetCulling: (id: number, state: CullingState) => void;
}

/** Above this share of pure white pixels a photo is called too bright. */
const OVEREXPOSED_PCT = 15;

export const BurstPanel = memo(function BurstPanel({
  photos,
  scanned,
  isBusy,
  onFind,
  onKeepAllBest,
  onKeepBest,
  onShowPhoto,
  onCopyPhoto,
  onSetCulling,
}: BurstPanelProps) {
  const text = useText();
  const groups = useMemo(() => burstGroups(photos), [photos]);
  const t = text.bursts;
  const [comparing, setComparing] = useState<number | null>(null);
  const columns = useColumns();
  const closeCompare = useCallback(() => setComparing(null), []);

  if (groups.length === 0) {
    return (
      <EmptyState
        icon={scanned ? CheckCircle : StackSimple}
        title={scanned ? t.noneTitle : t.emptyTitle}
        text={scanned ? t.noneText : t.emptyText}
      >
        <Button
          tone={scanned ? "secondary" : "primary"}
          size="lg"
          icon={MagnifyingGlass}
          disabled={isBusy}
          onClick={onFind}
        >
          {scanned ? t.findAgain : t.find}
        </Button>
      </EmptyState>
    );
  }

  const photoCount = groups.reduce((sum, g) => sum + g.photos.length, 0);
  const compared = groups.find((g) => g.id === comparing);

  // Every group is one card: a title row, then rows of photos
  const rows = groups.flatMap((group): VirtualRow[] => {
    const title = {
      key: `${group.id}`,
      height: 58,
      render: () => (
        <div className="px-4 py-3 rounded-t-xl border border-[#27272A] border-b-[#222228] bg-[#111114] flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-sm font-semibold text-zinc-50">
            {t.group(group.id)}
            <span className="font-normal text-zinc-400 ml-2">
              {text.common.photos(group.photos.length)}
              {" · "}
              {formatTimestamp(group.photos[0].captured_ms ?? group.photos[0].modified_ms)}
            </span>
          </h2>
          <div className="flex flex-wrap items-center gap-1.5">
            <Button size="sm" tone="quiet" icon={Columns} onClick={() => setComparing(group.id)}>
              {t.compare}
            </Button>
            <Button size="sm" disabled={isBusy} onClick={() => onKeepBest(group.id, false)}>
              {t.keepBest}
            </Button>
            <Button
              size="sm"
              disabled={isBusy}
              title={t.copyBestHint}
              onClick={() => onKeepBest(group.id, true)}
            >
              {t.copyBest}
            </Button>
          </div>
        </div>
      ),
    };
    const photoRows = Array.from(
      { length: Math.ceil(group.photos.length / columns) },
      (_, row) => {
        const start = row * columns;
        const last = start + columns >= group.photos.length;
        return {
          key: `${group.id}-${group.photos[start].id}`,
          height: last ? 315 : 283,
          render: () => (
            <div className={last ? "pb-5" : ""}>
              <div
                style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}
                className={`grid gap-3 px-3 pt-3 border-x border-[#27272A] bg-[#111114] ${
                  last ? "pb-3 border-b rounded-b-xl" : ""
                }`}
              >
                {group.photos.slice(start, start + columns).map((photo) => (
                  <BurstTile
                    key={photo.id}
                    photo={photo}
                    best={group.best}
                    onShow={() => onShowPhoto(photo.id)}
                  >
                    <PhotoActions
                      photo={photo}
                      onCopy={() => onCopyPhoto(photo.id)}
                      onSetCulling={(state) => onSetCulling(photo.id, state)}
                    />
                  </BurstTile>
                ))}
              </div>
            </div>
          ),
        };
      },
    );
    return [title, ...photoRows];
  });

  return (
    <div className="flex-1 min-h-0 flex flex-col">
      <PageHeader title={t.title} text={t.text}>
        <span className="text-sm text-zinc-300 mr-1">{t.summary(groups.length)}</span>
        <Button icon={MagnifyingGlass} disabled={isBusy} onClick={onFind}>
          {t.findAgain}
        </Button>
        <ConfirmButton
          tone="primary"
          icon={Crown}
          disabled={isBusy}
          confirm={t.keepAllConfirm(photoCount)}
          onClick={onKeepAllBest}
        >
          {t.keepAll}
        </ConfirmButton>
      </PageHeader>

      <VirtualRows rows={rows} />

      {compared && (
        <Compare
          group={compared}
          onClose={closeCompare}
          onCopyPhoto={onCopyPhoto}
          onSetCulling={onSetCulling}
        />
      )}
    </div>
  );
});

const COLUMNS = [
  { minWidth: 1536, columns: 6 },
  { minWidth: 1280, columns: 5 },
  { minWidth: 1024, columns: 4 },
];

/** Photos per row for the current window width. */
function useColumns(): number {
  return useSyncExternalStore(
    (onChange) => {
      window.addEventListener("resize", onChange);
      return () => window.removeEventListener("resize", onChange);
    },
    () => COLUMNS.find((c) => window.innerWidth >= c.minWidth)?.columns ?? 3,
  );
}

/** The two sharpest photos next to each other; zoomed in, both show the same spot. */
function Compare({
  group,
  onClose,
  onCopyPhoto,
  onSetCulling,
}: {
  group: PhotoGroup;
  onClose: () => void;
  onCopyPhoto: (id: number) => void;
  onSetCulling: (id: number, state: CullingState) => void;
}) {
  const t = useText();
  const [zoomed, setZoomed] = useState(false);
  const [spot, setSpot] = useState({ x: 50, y: 50 });
  const [scale, setScale] = useState(1);

  const followMouse = (e: MouseEvent<HTMLDivElement>) => {
    if (!zoomed) return;
    const box = e.currentTarget.getBoundingClientRect();
    setSpot({
      x: ((e.clientX - box.left) / box.width) * 100,
      y: ((e.clientY - box.top) / box.height) * 100,
    });
  };
  const pair = sharpestTwo(group);

  return (
    <Dialog
      wide
      title={t.bursts.compareTitle(group.id)}
      onClose={onClose}
      actions={
        <Button
          size="sm"
          icon={zoomed ? MagnifyingGlassMinus : MagnifyingGlassPlus}
          onClick={() => setZoomed((z) => !z)}
        >
          {zoomed ? t.viewer.fit : t.viewer.actualSize}
        </Button>
      }
    >
      <div className="flex-1 min-w-0 grid grid-cols-2 gap-3 p-3">
        {pair.map((photo) => (
          <div key={photo.id} className="min-w-0 min-h-0 flex flex-col gap-2">
            <div
              onMouseMove={followMouse}
              onClick={() => setZoomed((z) => !z)}
              className={`flex-1 min-h-0 bg-black rounded-lg overflow-hidden flex items-center justify-center ${
                zoomed ? "cursor-zoom-out" : "cursor-zoom-in"
              }`}
            >
              <img
                src={photoImageUrl(photo, zoomed ? "full" : "preview")}
                alt={photo.file_name}
                onLoad={({ currentTarget: img }) => {
                  const pixels = Math.max(photo.width ?? 0, img.naturalWidth);
                  setScale(Math.max(1, pixels / (img.offsetWidth * window.devicePixelRatio)));
                }}
                style={
                  zoomed
                    ? { transform: `scale(${scale})`, transformOrigin: `${spot.x}% ${spot.y}%` }
                    : undefined
                }
                className="max-w-full max-h-full object-contain"
              />
            </div>
            <Sharpness photo={photo} best={group.best} />
            <PhotoActions
              photo={photo}
              onCopy={() => onCopyPhoto(photo.id)}
              onSetCulling={(state) => onSetCulling(photo.id, state)}
            />
          </div>
        ))}
      </div>
    </Dialog>
  );
}

function BurstTile({
  photo,
  best,
  onShow,
  children,
}: {
  photo: PhotoEntry;
  best: PhotoEntry;
  onShow: () => void;
  children: ReactNode;
}) {
  const t = useText();
  const clipped = photo.highlight_clip_pct ?? 0;
  return (
    <div
      className={`rounded-lg overflow-hidden border bg-[#0D0D10] ${
        photo === best ? "border-amber-400/80" : "border-[#27272A]"
      }`}
    >
      <button
        type="button"
        onClick={onShow}
        className="cursor-pointer relative block aspect-[3/2] w-full bg-black"
      >
        <img
          src={photoImageUrl(photo, "thumb")}
          alt={photo.file_name}
          loading="lazy"
          className={`w-full h-full object-contain ${
            photo.culling === "reject" ? "opacity-40" : ""
          }`}
        />
        <span className="absolute top-1.5 left-1.5 flex flex-col items-start gap-1">
          {photo === best && (
            <span className="px-1.5 py-0.5 rounded bg-amber-500 text-zinc-950 text-xs font-semibold flex items-center gap-1">
              <Crown size={12} weight="fill" aria-hidden="true" />
              {t.marks.sharpest}
            </span>
          )}
          {photo.eyes_shut && (
            <span
              title={t.bursts.eyesShutHint}
              className="px-1.5 py-0.5 rounded bg-black/75 text-orange-200 text-xs"
            >
              {t.bursts.eyesShut}
            </span>
          )}
          {clipped > OVEREXPOSED_PCT && (
            <span
              title={t.bursts.overexposedHint(clipped.toFixed(0))}
              className="px-1.5 py-0.5 rounded bg-black/75 text-orange-200 text-xs"
            >
              {t.bursts.overexposed}
            </span>
          )}
        </span>
      </button>
      <div className="p-2 space-y-2">
        <Sharpness photo={photo} best={best} />
        {children}
      </div>
    </div>
  );
}

function Sharpness({ photo, best }: { photo: PhotoEntry; best: PhotoEntry }) {
  const t = useText().bursts;
  const top = Math.max(best.sharpness ?? 0, 0.001);
  const pct = Math.min(100, Math.round(((photo.sharpness ?? 0) / top) * 100));
  return (
    <div className="space-y-1 text-xs">
      <div className="truncate text-zinc-200" title={photo.file_name}>
        {photo.file_name}
      </div>
      <div className="flex items-center gap-2 text-zinc-400">
        <span>{photo.judged_by_face ? t.faceSharpness : t.sharpness}</span>
        <span className="flex-1 h-1.5 rounded-full bg-zinc-800 overflow-hidden">
          <span
            style={{ width: `${pct}%` }}
            className={`block h-full ${photo === best ? "bg-amber-400" : "bg-zinc-500"}`}
          />
        </span>
        <span>{pct}%</span>
      </div>
    </div>
  );
}

function PhotoActions({
  photo,
  onCopy,
  onSetCulling,
}: {
  photo: PhotoEntry;
  onCopy: () => void;
  onSetCulling: (state: CullingState) => void;
}) {
  const t = useText().marks;
  const kept = photo.culling === "keeper";
  const rejected = photo.culling === "reject";
  const base =
    "cursor-pointer flex-1 min-w-0 h-8 rounded-md text-xs font-medium flex items-center justify-center gap-1 border transition-colors";
  const idle = "bg-[#18181B] hover:bg-[#28282F] border-[#33333B] text-zinc-200";
  return (
    <div className="flex gap-1">
      <button
        type="button"
        title={t.keepHint}
        aria-pressed={kept}
        onClick={() => onSetCulling(kept ? "unreviewed" : "keeper")}
        className={`${base} ${kept ? "bg-sky-500 border-sky-500 text-zinc-950" : idle}`}
      >
        <Check size={13} weight="bold" aria-hidden="true" />
        {t.keep}
      </button>
      <button
        type="button"
        title={t.rejectHint}
        aria-pressed={rejected}
        onClick={() => onSetCulling(rejected ? "unreviewed" : "reject")}
        className={`${base} ${rejected ? "bg-rose-500 border-rose-500 text-white" : idle}`}
      >
        <X size={13} weight="bold" aria-hidden="true" />
        {t.reject}
      </button>
      <button
        type="button"
        onClick={onCopy}
        aria-pressed={photo.copied_to_output}
        className={`${base} ${
          photo.copied_to_output ? "bg-emerald-500 border-emerald-500 text-zinc-950" : idle
        }`}
      >
        <Export size={13} weight="bold" aria-hidden="true" />
        {photo.copied_to_output ? t.copied : t.copy}
      </button>
    </div>
  );
}
