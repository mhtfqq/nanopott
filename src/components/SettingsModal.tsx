import { useState } from "react";
import { FolderSimpleStar, Lightning, X } from "@phosphor-icons/react";
import type { AppConfig, CollisionPolicy, CopyStrategy, FsCapabilityProbe } from "../types";

interface SettingsModalProps {
  config: AppConfig;
  fsProbe: FsCapabilityProbe | null;
  onPickOutput: () => Promise<string | null>;
  onSave: (next: AppConfig) => void;
  onClose: () => void;
}

export function SettingsModal({
  config,
  fsProbe,
  onPickOutput,
  onSave,
  onClose,
}: SettingsModalProps) {
  const [draft, setDraft] = useState<AppConfig>({ ...config });

  const handleBrowseOutput = async () => {
    const picked = await onPickOutput();
    if (picked) {
      setDraft((prev) => ({ ...prev, output_dir: picked }));
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="settings-title"
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4"
    >
      <div className="w-full max-w-xl rounded-2xl border border-[#2E2E36] bg-[#111114] shadow-2xl overflow-hidden flex flex-col max-h-[88vh]">
        <div className="px-5 py-4 border-b border-[#27272A] flex items-center justify-between">
          <div>
            <h2 id="settings-title" className="font-display text-base font-semibold text-zinc-50">
              NanoPott Settings
            </h2>
            <p className="text-xs text-zinc-400">
              Saved automatically in your OS configuration directory (Windows &amp; macOS).
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close settings"
            className="cursor-pointer w-8 h-8 rounded-lg hover:bg-[#222228] text-zinc-400 hover:text-white flex items-center justify-center"
          >
            <X size={16} aria-hidden="true" />
          </button>
        </div>

        <div className="p-5 overflow-y-auto space-y-5 text-xs">
          {/* Output Folder */}
          <div className="space-y-2">
            <label className="font-semibold text-zinc-200 block">
              Saved Output Folder (Target for pressing <span className="kbd-cap">M</span>)
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={draft.output_dir ?? ""}
                onChange={(e) =>
                  setDraft({ ...draft, output_dir: e.target.value.trim() || null })
                }
                placeholder="Choose destination folder..."
                className="flex-1 h-9 px-3 rounded-lg bg-[#09090B] border border-[#2E2E36] text-zinc-100 font-mono-tech text-xs focus:outline-none focus:border-amber-400"
              />
              <button
                type="button"
                onClick={handleBrowseOutput}
                className="cursor-pointer h-9 px-3 rounded-lg bg-[#18181B] hover:bg-[#27272A] border border-[#3F3F46] text-zinc-100 flex items-center gap-1.5"
              >
                <FolderSimpleStar size={15} className="text-emerald-400" aria-hidden="true" />
                <span>Browse</span>
              </button>
            </div>
            {fsProbe && (
              <div className="px-3 py-2 rounded-lg bg-emerald-950/25 border border-emerald-700/40 text-emerald-200 flex items-center gap-2 font-mono-tech text-[11px]">
                <Lightning size={14} weight="fill" className="text-emerald-400 shrink-0" aria-hidden="true" />
                <span>{fsProbe.recommended_label}</span>
              </div>
            )}
          </div>

          {/* 3-tier Copy Strategy */}
          <div className="space-y-2">
            <div className="font-semibold text-zinc-200">
              Reflink / Copy-on-Write Strategy (<span className="kbd-cap">M</span> key)
            </div>
            {(
              [
                {
                  id: "auto_reflink_hardlink_copy",
                  title: "Automatic: Reflink → Hardlink (Win NTFS) → Full Copy (Recommended)",
                  desc: "Instant 0-byte copy-on-write on macOS APFS & Win ReFS; instant 0-byte hardlink on Windows NTFS same drive; background full copy across drives.",
                },
                {
                  id: "reflink_then_copy",
                  title: "Reflink → Independent Full Copy (No Hardlinks)",
                  desc: "Uses Reflink on APFS/ReFS, otherwise copies independent bytes on Windows NTFS.",
                },
                {
                  id: "always_copy",
                  title: "Always Full Copy",
                  desc: "Always writes an independent file copy regardless of filesystem.",
                },
              ] as { id: CopyStrategy; title: string; desc: string }[]
            ).map((opt) => (
              <label
                key={opt.id}
                className={`block p-3 rounded-lg border cursor-pointer transition-colors ${
                  draft.copy_strategy === opt.id
                    ? "border-amber-400/70 bg-amber-500/10"
                    : "border-[#27272A] bg-[#0C0C0F] hover:border-[#3F3F46]"
                }`}
              >
                <div className="flex items-start gap-2.5">
                  <input
                    type="radio"
                    name="copy_strategy"
                    checked={draft.copy_strategy === opt.id}
                    onChange={() => setDraft({ ...draft, copy_strategy: opt.id })}
                    className="mt-0.5 accent-amber-400"
                  />
                  <div>
                    <div className="font-medium text-zinc-100">{opt.title}</div>
                    <div className="text-zinc-400 mt-0.5">{opt.desc}</div>
                  </div>
                </div>
              </label>
            ))}
          </div>

          {/* Collision Policy */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
            <div className="space-y-1.5">
              <label className="font-semibold text-zinc-200 block">Filename Collision Policy</label>
              <select
                value={draft.collision_policy}
                onChange={(e) =>
                  setDraft({ ...draft, collision_policy: e.target.value as CollisionPolicy })
                }
                className="w-full h-9 px-2.5 rounded-lg bg-[#09090B] border border-[#2E2E36] text-zinc-100 text-xs"
              >
                <option value="skip_if_identical_else_rename">
                  Skip if BLAKE3 identical, else rename (_2)
                </option>
                <option value="always_rename">Always rename (_2, _3)</option>
                <option value="overwrite">Overwrite existing</option>
              </select>
            </div>

            <div className="space-y-1.5">
              <label className="font-semibold text-zinc-200 block">
                Burst Max Time Gap ({draft.burst_max_gap_secs.toFixed(1)}s)
              </label>
              <input
                type="range"
                min={0.5}
                max={8.0}
                step={0.5}
                value={draft.burst_max_gap_secs}
                onChange={(e) =>
                  setDraft({ ...draft, burst_max_gap_secs: Number(e.target.value) })
                }
                className="w-full accent-amber-400 mt-2"
              />
            </div>
          </div>

          {/* Proxy Tuning */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
            <div className="space-y-1.5">
              <label className="font-semibold text-zinc-200 block">
                Proxy Longest Edge ({draft.proxy_max_dimension} px)
              </label>
              <input
                type="range"
                min={720}
                max={2048}
                step={160}
                value={draft.proxy_max_dimension}
                onChange={(e) =>
                  setDraft({ ...draft, proxy_max_dimension: Number(e.target.value) })
                }
                className="w-full accent-amber-400"
              />
            </div>

            <div className="space-y-1.5">
              <label className="font-semibold text-zinc-200 block">
                Proxy Quality (Q{draft.proxy_quality})
              </label>
              <input
                type="range"
                min={45}
                max={88}
                step={1}
                value={draft.proxy_quality}
                onChange={(e) =>
                  setDraft({ ...draft, proxy_quality: Number(e.target.value) })
                }
                className="w-full accent-amber-400"
              />
            </div>
          </div>

          <label className="flex items-center gap-2 text-zinc-200 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.recursive_scan}
              onChange={(e) => setDraft({ ...draft, recursive_scan: e.target.checked })}
              className="accent-amber-400"
            />
            <span>Scan subfolders recursively</span>
          </label>
        </div>

        <div className="px-5 py-3.5 border-t border-[#27272A] bg-[#0D0D10] flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="cursor-pointer h-8 px-3.5 rounded-lg bg-[#18181B] hover:bg-[#27272A] border border-[#2E2E36] text-xs text-zinc-200"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={() => onSave(draft)}
            className="cursor-pointer h-8 px-4 rounded-lg bg-amber-500 hover:bg-amber-400 text-zinc-950 font-semibold text-xs"
          >
            Save Settings
          </button>
        </div>
      </div>
    </div>
  );
}
