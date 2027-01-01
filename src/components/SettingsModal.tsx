import { useState } from "react";
import { useText } from "../i18n";
import type { AppConfig, CollisionPolicy, CopyStrategy, FsCapabilityProbe } from "../types";
import { AppCare } from "./AppCare";
import { Button, Choice, Dialog, Notice } from "./ui";

interface SettingsModalProps {
  config: AppConfig;
  fsProbe: FsCapabilityProbe | null;
  hasPhotos: boolean;
  onPickOutput: () => Promise<string | null>;
  onPrepareThumbnails: () => void;
  onClearCookies: () => Promise<void>;
  onSave: (next: AppConfig) => void;
  onClose: () => void;
}

const METHODS: CopyStrategy[] = ["auto_reflink_hardlink_copy", "reflink_then_copy", "always_copy"];
const COLLISIONS: CollisionPolicy[] = ["skip_if_identical_else_rename", "always_rename", "overwrite"];

export function SettingsModal({
  config,
  fsProbe,
  hasPhotos,
  onPickOutput,
  onPrepareThumbnails,
  onClearCookies,
  onSave,
  onClose,
}: SettingsModalProps) {
  const t = useText();
  const s = t.settings;
  const [draft, setDraft] = useState<AppConfig>({ ...config });
  const change = (part: Partial<AppConfig>) => setDraft((prev) => ({ ...prev, ...part }));

  // The probe answers for the folders that are in use now, not for a newly picked one
  const linked =
    draft.copy_strategy === "auto_reflink_hardlink_copy" &&
    fsProbe?.supports_hardlink &&
    !fsProbe.supports_reflink;
  const probeApplies = fsProbe !== null && draft.output_dir === config.output_dir;

  return (
    <Dialog
      title={s.title}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <Button tone="primary" onClick={() => onSave(draft)}>
            {t.common.save}
          </Button>
        </>
      }
    >
      <div className="space-y-6 text-sm">
        <div>
          <h3 className="font-medium text-zinc-100">{s.copyFolder}</h3>
          <p className="text-xs text-zinc-400 mt-0.5 mb-2">{s.copyFolderText}</p>
          <div className="flex items-center gap-2">
            <span className="flex-1 min-w-0 min-h-9 px-3 py-2 rounded-lg bg-[#09090B] border border-[#2E2E36] text-xs text-zinc-200 break-all">
              {draft.output_dir ?? s.notChosen}
            </span>
            <Button
              onClick={() =>
                void onPickOutput().then((dir) => dir && change({ output_dir: dir }))
              }
            >
              {t.common.browse}
            </Button>
          </div>
        </div>

        <label className="flex items-start gap-2.5 cursor-pointer">
          <input
            type="checkbox"
            checked={draft.recursive_scan}
            onChange={(e) => change({ recursive_scan: e.target.checked })}
            className="mt-0.5 accent-amber-400"
          />
          <span>
            <span className="text-zinc-100">{s.subfolders}</span>
            <span className="block text-xs text-zinc-400 mt-0.5">{s.subfoldersText}</span>
          </span>
        </label>

        <div className="space-y-2">
          <Choice
            question={s.method}
            value={draft.copy_strategy}
            onChange={(copy_strategy) => change({ copy_strategy })}
            options={METHODS.map((value) => ({
              value,
              label: s.methods[value][0],
              text: s.methods[value][1],
            }))}
          />
          {probeApplies && <Notice tone="info">{linked ? s.linked : s.notLinked}</Notice>}
        </div>

        <details className="group">
          <summary className="cursor-pointer text-zinc-300 hover:text-white">{s.advanced}</summary>
          <div className="mt-4 space-y-5">
            <label className="block space-y-1.5">
              <span className="text-zinc-100">{s.collision}</span>
              <select
                value={draft.collision_policy}
                onChange={(e) => change({ collision_policy: e.target.value as CollisionPolicy })}
                className="w-full h-9 px-2.5 rounded-lg bg-[#09090B] border border-[#2E2E36] text-zinc-100"
              >
                {COLLISIONS.map((value) => (
                  <option key={value} value={value}>
                    {s.collisions[value]}
                  </option>
                ))}
              </select>
            </label>
            <Slider
              label={s.gap(draft.burst_max_gap_secs.toFixed(1))}
              min={0.5}
              max={8}
              step={0.5}
              value={draft.burst_max_gap_secs}
              onChange={(burst_max_gap_secs) => change({ burst_max_gap_secs })}
            />
            <Slider
              label={s.smallSize(draft.proxy_max_dimension)}
              min={800}
              max={2080}
              step={160}
              value={draft.proxy_max_dimension}
              onChange={(proxy_max_dimension) => change({ proxy_max_dimension })}
            />
            <Slider
              label={s.smallQuality(draft.proxy_quality)}
              min={45}
              max={88}
              step={1}
              value={draft.proxy_quality}
              onChange={(proxy_quality) => change({ proxy_quality })}
            />
            {hasPhotos && (
              <div>
                <Button size="sm" onClick={onPrepareThumbnails}>
                  {s.prepare}
                </Button>
                <p className="text-xs text-zinc-400 mt-1.5">{s.prepareText}</p>
              </div>
            )}
          </div>
        </details>

        <AppCare onClearCookies={onClearCookies} />
      </div>
    </Dialog>
  );
}

function Slider({
  label,
  min,
  max,
  step,
  value,
  onChange,
}: {
  label: string;
  min: number;
  max: number;
  step: number;
  value: number;
  onChange: (value: number) => void;
}) {
  return (
    <label className="block space-y-1.5">
      <span className="text-zinc-100">{label}</span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="w-full accent-amber-400"
      />
    </label>
  );
}
