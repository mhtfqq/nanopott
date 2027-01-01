import { useEffect, useState } from "react";
import { FloppyDisk } from "@phosphor-icons/react";
import { archiveEntryImageUrl } from "../../api";
import { useText } from "../../i18n";
import type { ArchiveEntry } from "../../types";
import { Button, Dialog } from "../ui";
import { entryKind } from "./parts";

export function EntryViewer({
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
