import { CheckCircle, WarningCircle } from "@phosphor-icons/react";
import type { ToastNotice } from "../hooks/useTasks";

const LOOKS: Record<ToastNotice["kind"], string> = {
  success: "bg-emerald-950/95 border-emerald-500/60 text-emerald-100",
  error: "bg-rose-950/95 border-rose-500/60 text-rose-100",
  info: "bg-[#18181B]/95 border-[#3F3F46] text-zinc-100",
};

export function Toast({ notice: { kind, message } }: { notice: ToastNotice }) {
  return (
    <div
      role="status"
      aria-live="polite"
      className={`fixed bottom-16 right-4 z-[60] max-w-md px-4 py-3 rounded-lg border shadow-2xl text-sm font-medium flex items-center gap-2 ${LOOKS[kind]}`}
    >
      {kind === "error" ? (
        <WarningCircle size={15} className="text-rose-400 shrink-0" aria-hidden="true" />
      ) : (
        <CheckCircle size={15} className="text-emerald-400 shrink-0" aria-hidden="true" />
      )}
      <span>{message}</span>
    </div>
  );
}
