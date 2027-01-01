import { ArrowCounterClockwise, FolderOpen, type Icon } from "@phosphor-icons/react";
import { useState } from "react";
import { useText } from "../i18n";
import { baseName } from "../utils";
import { Button, Dialog, Notice } from "./ui";

interface StartNewDialogProps {
  sourceDir: string;
  /** Photos that would lose their mark when this folder starts over. */
  markedCount: number;
  onOtherFolder: () => void;
  onStartOver: () => void;
  onClose: () => void;
}

/** Leave this folder for another one, or clear its marks and begin again. */
export function StartNewDialog({
  sourceDir,
  markedCount,
  onOtherFolder,
  onStartOver,
  onClose,
}: StartNewDialogProps) {
  const t = useText();
  const s = t.startNew;
  const [confirming, setConfirming] = useState(false);
  const folder = baseName(sourceDir);

  if (confirming) {
    return (
      <Dialog
        title={s.confirmTitle(folder)}
        onClose={onClose}
        footer={
          <>
            <Button onClick={() => setConfirming(false)}>{s.back}</Button>
            <Button tone="primary" icon={ArrowCounterClockwise} onClick={onStartOver}>
              {s.confirm}
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          <Notice tone="warn">{s.warning(markedCount)}</Notice>
          <Notice tone="good">{s.safe}</Notice>
        </div>
      </Dialog>
    );
  }

  return (
    <Dialog title={s.title} onClose={onClose}>
      <div className="space-y-4">
        <div className="space-y-2">
          <Option icon={FolderOpen} label={s.other} text={s.otherText(folder)} onClick={onOtherFolder} />
          <Option
            icon={ArrowCounterClockwise}
            label={s.again}
            text={s.againText(folder)}
            onClick={() => setConfirming(true)}
          />
        </div>
        <p className="text-sm text-zinc-400 leading-relaxed">{s.note}</p>
      </div>
    </Dialog>
  );
}

function Option({
  icon: IconShape,
  label,
  text,
  onClick,
}: {
  icon: Icon;
  label: string;
  text: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="cursor-pointer w-full p-4 flex items-start gap-3 text-left rounded-lg border border-[#2B2B32] bg-[#0E0E11] hover:border-amber-400/70 hover:bg-amber-500/10 transition-colors"
    >
      <IconShape size={20} className="text-amber-400 shrink-0 mt-0.5" aria-hidden="true" />
      <span className="min-w-0">
        <span className="block text-sm font-medium text-zinc-100">{label}</span>
        <span className="block text-sm text-zinc-400 mt-0.5 leading-relaxed">{text}</span>
      </span>
    </button>
  );
}
