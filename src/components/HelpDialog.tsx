import { useText } from "../i18n";
import { Button, Dialog, Notice } from "./ui";

export function HelpDialog({ onClose }: { onClose: () => void }) {
  const t = useText();
  return (
    <Dialog
      title={t.help.title}
      onClose={onClose}
      footer={
        <Button tone="primary" onClick={onClose}>
          {t.common.close}
        </Button>
      }
    >
      <div className="space-y-5">
        <dl className="space-y-3">
          {t.help.steps.map(([title, text]) => (
            <div key={title}>
              <dt className="text-sm font-semibold text-zinc-50">{title}</dt>
              <dd className="text-sm text-zinc-400 leading-relaxed">{text}</dd>
            </div>
          ))}
        </dl>
        <Notice tone="good">{t.help.safe}</Notice>
        <div>
          <h3 className="text-sm font-semibold text-zinc-50 mb-2">{t.help.shortcuts}</h3>
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 text-sm items-center">
            {t.help.keys.map(([key, meaning]) => (
              <div key={key} className="contents">
                <dt>
                  <span className="kbd-cap">{key}</span>
                </dt>
                <dd className="text-zinc-300">{meaning}</dd>
              </div>
            ))}
          </dl>
        </div>
      </div>
    </Dialog>
  );
}
