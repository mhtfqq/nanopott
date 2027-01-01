import { useEffect, useState } from "react";
import { fileMenuStatus, setFileMenu } from "../../api";
import { useText } from "../../i18n";
import { errorText } from "../../utils";
import { Button, Notice } from "../ui";

/** Adds or removes "Extract" in the right-click menu of Explorer; empty on other systems. */
export function RightClickMenu() {
  const o = useText().archive.open;
  const [enabled, setEnabled] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    fileMenuStatus()
      .then(setEnabled)
      .catch(() => setEnabled(null));
  }, []);

  if (enabled === null) return null;
  const change = () => {
    setError(null);
    setFileMenu(!enabled, o.menuLabel)
      .then(setEnabled)
      .catch((e) => setError(errorText(e)));
  };
  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-4">
        <div>
          <h2 className="text-sm font-semibold text-zinc-50">{o.menuTitle}</h2>
          <p className="text-xs text-zinc-400 mt-0.5">
            {o.menuText} {o.menuTextWin11}
          </p>
        </div>
        <Button onClick={change}>{enabled ? o.menuOff : o.menuOn}</Button>
      </div>
      {error && <Notice tone="bad">{error}</Notice>}
    </div>
  );
}
