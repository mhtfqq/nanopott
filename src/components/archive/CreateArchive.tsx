import { useState } from "react";
import { ArrowRight, FolderOpen, Package, SealCheck } from "@phosphor-icons/react";
import { useText } from "../../i18n";
import type { VerifyReport } from "../../types";
import { formatBytes, formatPercent } from "../../utils";
import { Button, Choice, Notice } from "../ui";
import { Heading, VerifyResult } from "./parts";
import type { ArchivePanelProps } from "./types";

type PackScope = "all" | "small" | "kept";

export function CreateArchive({
  estimate,
  packOptions,
  packReport,
  isBusy,
  onUpdatePackOptions,
  onPack,
  onPackAgain,
  onVerify,
  onLookInside,
}: ArchivePanelProps & { onLookInside: () => void }) {
  const t = useText();
  const c = t.archive.create;
  const [verified, setVerified] = useState<VerifyReport | null>(null);

  // The next archive has not been checked yet
  const packAgain = () => {
    setVerified(null);
    onPackAgain();
  };

  if (packReport) {
    return (
      <div className="space-y-5">
        <Heading
          title={c.doneTitle}
          text={c.doneText(
            formatBytes(packReport.total_original_bytes),
            formatBytes(packReport.final_archive_bytes),
            formatPercent(packReport.saved_pct),
          )}
        />
        <p className="text-sm text-zinc-200 break-all select-text rounded-lg border border-[#2B2B32] bg-[#0E0E11] p-3">
          {packReport.archive_path}
        </p>
        {packReport.skipped_rejects > 0 && (
          <Notice tone="warn">{c.doneLeftOut(packReport.skipped_rejects)}</Notice>
        )}
        {packReport.reject_proxy_count > 0 && (
          <Notice tone="warn">{c.doneSmall(packReport.reject_proxy_count)}</Notice>
        )}
        {verified ? <VerifyResult report={verified} /> : <Notice tone="info">{c.keepOriginals}</Notice>}
        <div className="flex flex-wrap gap-2">
          {!verified && (
            <Button
              tone="primary"
              icon={SealCheck}
              disabled={isBusy}
              onClick={() => void onVerify(packReport.archive_path).then(setVerified)}
            >
              {c.check}
            </Button>
          )}
          <Button icon={FolderOpen} disabled={isBusy} onClick={onLookInside}>
            {c.look}
          </Button>
          <Button tone="quiet" disabled={isBusy} onClick={packAgain}>
            {c.another}
          </Button>
        </div>
      </div>
    );
  }

  const small = estimate?.small_count ?? 0;
  const leftOut = estimate?.left_out_count ?? 0;
  const isEmpty = estimate !== null && leftOut === estimate.total_photos;
  const savedPct = Math.max(0, estimate?.estimated_savings_pct ?? 0);
  const scope: PackScope = packOptions.include_rejects_as_keeper
    ? "all"
    : packOptions.archive_rejects_as_proxy
      ? "small"
      : "kept";

  const rows = [
    { n: estimate?.full_count ?? 0, dot: "bg-sky-400", title: c.full },
    { n: small, dot: "bg-amber-400", title: c.small },
    { n: leftOut, dot: "bg-rose-400", title: c.left },
    {
      n: estimate?.duplicate_count ?? 0,
      dot: "bg-zinc-400",
      title: c.duplicates,
    },
  ].filter((row) => row.n > 0);

  return (
    <div className="space-y-5">
      <Heading title={c.title} text={c.text} />

      <Choice<PackScope>
        question={c.question}
        columns={3}
        value={scope}
        onChange={(value) =>
          onUpdatePackOptions({
            ...packOptions,
            include_unreviewed_as_keeper: value === "all",
            include_rejects_as_keeper: value === "all",
            archive_rejects_as_proxy: value !== "kept",
          })
        }
        options={[
          { value: "all", label: c.all, text: c.allText, tag: c.recommended },
          { value: "small", label: c.smallRest, text: c.smallRestText },
          { value: "kept", label: c.keptOnly, text: c.keptOnlyText },
        ]}
      />

      {estimate && !isEmpty && (
        <div className="rounded-xl bg-[#0B0B0E] border border-[#27272A] p-4">
          <div className="flex items-center gap-5">
            <div>
              <div className="text-xs text-zinc-400">{c.now}</div>
              <div className="font-display text-2xl font-semibold text-zinc-300">
                {formatBytes(estimate.total_input_bytes)}
              </div>
            </div>
            <ArrowRight size={22} className="text-zinc-500" aria-hidden="true" />
            <div>
              <div className="text-xs text-zinc-400">{c.after}</div>
              <div className="font-display text-2xl font-semibold text-zinc-50">
                {formatBytes(estimate.estimated_output_bytes)}
              </div>
            </div>
          </div>
          {/* Leaving photos out is not a saving, so it is not praised as one */}
          {leftOut === 0 && (
            <p className="mt-2 text-sm text-emerald-300">
              {c.saves(
                formatBytes(Math.max(0, estimate.estimated_savings_bytes)),
                formatPercent(savedPct),
              )}
            </p>
          )}
        </div>
      )}

      <div>
        <h2 className="text-sm font-medium text-zinc-100 mb-2">{c.inside}</h2>
        <ul className="rounded-lg border border-[#27272A] divide-y divide-[#222228]">
          {rows.map((row) => (
            <li key={row.title} className="px-3.5 py-2 flex items-center gap-3">
              <span className={`w-2 h-2 rounded-full shrink-0 ${row.dot}`} aria-hidden />
              <div className="flex-1 min-w-0 text-sm text-zinc-100">{row.title}</div>
              <div className="text-sm text-zinc-200 shrink-0">{t.common.photos(row.n)}</div>
            </li>
          ))}
        </ul>
      </div>

      {isEmpty ? (
        <Notice tone="warn">{c.nothing}</Notice>
      ) : leftOut > 0 ? (
        <Notice tone="warn">{c.warnLeftOut(leftOut)}</Notice>
      ) : (
        small > 0 && <Notice tone="warn">{c.warnSmall(small)}</Notice>
      )}

      <Button
        tone="primary"
        size="lg"
        icon={Package}
        disabled={isBusy || isEmpty}
        onClick={onPack}
      >
        {isBusy ? t.common.working : c.button}
      </Button>
    </div>
  );
}
