import { CheckCircle, CopySimple, MagnifyingGlass } from "@phosphor-icons/react";
import { photoImageUrl } from "../api";
import type { PhotoGroup } from "../groups";
import { useText } from "../i18n";
import { formatBytes } from "../utils";
import { Button, EmptyState, PageHeader } from "./ui";

interface DuplicatesPanelProps {
  groups: PhotoGroup[];
  scanned: boolean;
  isBusy: boolean;
  onFind: () => void;
  onRejectExtras: () => void;
  onShowPhoto: (id: number) => void;
}

export function DuplicatesPanel({
  groups,
  scanned,
  isBusy,
  onFind,
  onRejectExtras,
  onShowPhoto,
}: DuplicatesPanelProps) {
  const t = useText().duplicates;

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

      <div className="flex-1 min-h-0 overflow-y-auto p-5 space-y-3">
        {groups.map(({ id, best, photos }) => (
          <section
            key={id}
            className="rounded-xl border border-[#27272A] bg-[#111114] p-4 flex gap-4"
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
              <h2 className="text-sm font-medium text-zinc-100">
                {t.same(photos.length)}
                <span className="text-zinc-400 font-normal ml-2">
                  {t.each(formatBytes(best.size_bytes))}
                </span>
              </h2>
              <ul className="mt-2 divide-y divide-[#222228]">
                {photos.map((photo) => (
                  <li key={photo.id} className="py-1.5 flex items-center gap-3 text-sm">
                    <button
                      type="button"
                      onClick={() => onShowPhoto(photo.id)}
                      className="cursor-pointer flex-1 min-w-0 truncate text-left text-zinc-200 hover:text-amber-300"
                    >
                      {photo.rel_path}
                    </button>
                    <PhotoMark culling={photo.culling} />
                    <span
                      className={`text-xs shrink-0 ${
                        photo === best ? "text-emerald-300" : "text-orange-300"
                      }`}
                    >
                      {photo === best ? t.first : t.extra}
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          </section>
        ))}
      </div>
    </div>
  );
}

function PhotoMark({ culling }: { culling: string }) {
  const t = useText().marks;
  if (culling === "keeper") return <span className="text-xs text-sky-300">{t.kept}</span>;
  if (culling === "reject") return <span className="text-xs text-rose-300">{t.rejected}</span>;
  return null;
}
