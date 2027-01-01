import { useText, type Text } from "../../i18n";
import type { ArchiveEntry, VerifyReport } from "../../types";
import { Notice } from "../ui";

export function Heading({ title, text }: { title: string; text: string }) {
  return (
    <div>
      <h1 className="font-display text-lg font-semibold text-zinc-50">{title}</h1>
      <p className="text-sm text-zinc-400 mt-1 leading-relaxed">{text}</p>
    </div>
  );
}

/** The photos that are damaged in the archive; the first ones by name. */
export function Failures({ text, failures }: { text: string; failures: string[] }) {
  return (
    <Notice tone="bad">
      <p>{text}</p>
      {failures.slice(0, 5).map((failure) => (
        <p key={failure} className="text-xs text-rose-200/80 break-all">
          {failure}
        </p>
      ))}
    </Notice>
  );
}

export function VerifyResult({ report }: { report: VerifyReport }) {
  const t = useText();
  if (report.failures.length === 0) {
    return <Notice tone="good">{t.archive.open.ok(report.verified_ok)}</Notice>;
  }
  return (
    <Failures
      text={t.archive.open.damaged(report.failures.length)}
      failures={report.failures}
    />
  );
}

export function entryKind(entry: ArchiveEntry, t: Text): string {
  if (entry.codec === "proxy_jpeg_v1") return t.archive.open.small;
  if (entry.role === "duplicate_ref") return t.archive.open.duplicate;
  return t.archive.open.full;
}
