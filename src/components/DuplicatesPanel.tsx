import { memo, useMemo } from "react";
import { CheckCircle, CopySimple, MagnifyingGlass } from "@phosphor-icons/react";
import { photoImageUrl } from "../api";
import { duplicateGroups } from "../photos";
import { useText } from "../i18n";
import type { PhotoEntry } from "../types";
import { formatBytes } from "../utils";
import { Button, EmptyState, PageHeader } from "./ui";
import { VirtualRows, type VirtualRow } from "./VirtualRows";

/** These fit next to the picture; longer lists go on below it. */
const FILES_BESIDE_PICTURE = 2;

interface DuplicatesPanelProps {
  photos: PhotoEntry[];
  scanned: boolean;
  isBusy: boolean;
  onFind: () => void;
  onRejectExtras: () => void;
  onShowPhoto: (id: number) => void;
}

export const DuplicatesPanel = memo(function DuplicatesPanel({
  photos,
  scanned,
  isBusy,
  onFind,
  onRejectExtras,
  onShowPhoto,
}: DuplicatesPanelProps) {
  const t = useText().duplicates;
  const groups = useMemo(() => duplicateGroups(photos), [photos]);

  if (groups.length === 0) {
    return (
      <EmptyState
        icon={scanned ? CheckCircle : CopySimple}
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

  const extras = groups.reduce((sum, g) => sum + g.photos.length - 1, 0);
  const wasted = groups.reduce((sum, g) => sum + (g.photos.length - 1) * g.best.size_bytes, 0);

  const file = (photo: PhotoEntry, first: boolean) => (
    <div key={photo.id} className="py-1.5 flex items-center gap-3 text-sm">
      <button
        type="button"
        onClick={() => onShowPhoto(photo.id)}
        className="cursor-pointer flex-1 min-w-0 truncate text-left text-zinc-200 hover:text-amber-300"
      >
        {photo.rel_path}
      </button>
      <PhotoMark culling={photo.culling} />
      <span className={`text-xs shrink-0 ${first ? "text-emerald-300" : "text-orange-300"}`}>
        {first ? t.first : t.extra}
      </span>
    </div>
  );

  // Every group is one card: the picture with the first files, then one row for each other file
  const rows = groups.flatMap(({ id, best, photos }): VirtualRow[] => {
    const below = photos.slice(FILES_BESIDE_PICTURE);
    const end = (last: boolean) => (last ? "border-b rounded-b-xl pb-4" : "");
    const top = {
      key: `${id}`,
      height: below.length ? 113 : 142,
      render: () => (
        <div className={below.length ? "" : "pb-3"}>
          <div
            className={`px-4 pt-4 border-x border-t rounded-t-xl border-[#27272A] bg-[#111114] flex gap-4 ${end(
              below.length === 0,
            )}`}
          >
            <button
              type="button"
              onClick={() => onShowPhoto(best.id)}
              className="cursor-pointer w-32 h-24 rounded-lg overflow-hidden bg-black shrink-0"
            >
              <img
                src={photoImageUrl(best, "thumb")}
                alt={best.file_name}
                loading="lazy"
                className="w-full h-full object-cover"
              />
            </button>
            <div className="flex-1 min-w-0">
              <h2 className="text-sm font-medium text-zinc-100 mb-2">
                {t.same(photos.length)}
                <span className="text-zinc-400 font-normal ml-2">
                  {t.each(formatBytes(best.size_bytes))}
                </span>
              </h2>
              <div className="divide-y divide-[#222228]">
                {photos.slice(0, FILES_BESIDE_PICTURE).map((p) => file(p, p === best))}
              </div>
            </div>
          </div>
        </div>
      ),
    };
    const others = below.map((photo, index) => {
      const last = index === below.length - 1;
      return {
        key: `${id}-${photo.id}`,
        height: last ? 62 : 33,
        render: () => (
          <div className={last ? "pb-3" : ""}>
            <div
              className={`pl-40 pr-4 border-x border-[#27272A] bg-[#111114] ${end(last)}`}
            >
              <div className="border-t border-[#222228]">{file(photo, photo === best)}</div>
            </div>
          </div>
        ),
      };
    });
    return [top, ...others];
  });

  return (
    <div className="flex-1 min-h-0 flex flex-col">
      <PageHeader title={t.title} text={t.text}>
        <span className="text-sm text-zinc-300 mr-1">
          {t.summary(extras, formatBytes(wasted))}
        </span>
        <Button icon={MagnifyingGlass} disabled={isBusy} onClick={onFind}>
          {t.findAgain}
        </Button>
        <Button tone="primary" disabled={isBusy} onClick={onRejectExtras}>
          {t.rejectAll}
        </Button>
      </PageHeader>

      <VirtualRows rows={rows} />
    </div>
  );
});

function PhotoMark({ culling }: { culling: string }) {
  const t = useText().marks;
  if (culling === "keeper") return <span className="text-xs text-sky-300">{t.kept}</span>;
  if (culling === "reject") return <span className="text-xs text-rose-300">{t.rejected}</span>;
  return null;
}
