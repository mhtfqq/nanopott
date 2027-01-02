import { useEffect, useState, type ReactNode } from "react";
import faceModelLicense from "../../crates/nanopott-core/models/face_detection_yunet.LICENSE?raw";
import eyeModelLicense from "../../crates/nanopott-core/models/open-closed-eye-0001.LICENSE?raw";
import { appVersion, latestVersion, openDownloadPage } from "../api";
import { useText } from "../i18n";
import { errorText, isNewer } from "../utils";
import { Button, Notice } from "./ui";

type Result = { tone: "good" | "bad" | "info"; text: string } | null;

/** New versions, and logging out of FotoYu. Nothing here waits for "Save". */
export function AppCare({ onClearCookies }: { onClearCookies: () => Promise<void> }) {
  const t = useText().settings;
  const [version, setVersion] = useState("");
  const [busy, setBusy] = useState<"update" | "cookies" | null>(null);
  const [newer, setNewer] = useState<string | null>(null);
  const [update, setUpdate] = useState<Result>(null);
  const [cookies, setCookies] = useState<Result>(null);

  useEffect(() => {
    void appVersion().then(setVersion, () => {});
  }, []);

  const checkUpdate = async () => {
    setBusy("update");
    setUpdate(null);
    try {
      const latest = await latestVersion();
      const found = isNewer(latest, await appVersion());
      setNewer(found ? latest : null);
      setUpdate(
        found
          ? { tone: "info", text: t.updateFound(latest) }
          : { tone: "good", text: t.updateNone },
      );
    } catch {
      setUpdate({ tone: "bad", text: t.updateFailed });
    }
    setBusy(null);
  };

  const download = () =>
    openDownloadPage().catch((e) => setUpdate({ tone: "bad", text: errorText(e) }));

  const clearCookies = async () => {
    setBusy("cookies");
    setCookies(null);
    try {
      await onClearCookies();
      setCookies({ tone: "good", text: t.cookiesCleared });
    } catch (e) {
      setCookies({ tone: "bad", text: `${t.cookiesFailed} ${errorText(e)}` });
    }
    setBusy(null);
  };

  return (
    <div className="space-y-5 border-t border-[#27272A] pt-5">
      <Item title={t.update} text={t.updateText(version)} result={update}>
        {newer ? (
          <Button tone="primary" onClick={() => void download()}>
            {t.updateDownload}
          </Button>
        ) : (
          <Button disabled={busy !== null} onClick={() => void checkUpdate()}>
            {busy === "update" ? t.updateChecking : t.updateCheck}
          </Button>
        )}
      </Item>
      <Item title={t.cookies} text={t.cookiesText} result={cookies}>
        <Button disabled={busy !== null} onClick={() => void clearCookies()}>
          {t.cookiesClear}
        </Button>
      </Item>
      <details className="text-xs text-zinc-400">
        <summary className="cursor-pointer text-zinc-300 hover:text-white">{t.faceModel}</summary>
        <p className="mt-2">{t.faceModelText}</p>
        {[
          ["YuNet", faceModelLicense],
          ["open-closed-eye-0001", eyeModelLicense],
        ].map(([name, license]) => (
          <section key={name} className="mt-3">
            <h4 className="font-medium text-zinc-300">{name}</h4>
            <pre className="mt-1 whitespace-pre-wrap font-sans">{license}</pre>
          </section>
        ))}
      </details>
    </div>
  );
}

function Item({
  title,
  text,
  result,
  children,
}: {
  title: string;
  text: string;
  result: Result;
  children: ReactNode;
}) {
  return (
    <section className="space-y-2">
      <div className="flex items-start justify-between gap-4">
        <div>
          <h3 className="font-medium text-zinc-100">{title}</h3>
          <p className="text-xs text-zinc-400 mt-0.5">{text}</p>
        </div>
        {children}
      </div>
      {result && <Notice tone={result.tone}>{result.text}</Notice>}
    </section>
  );
}
