import type { ReactNode } from "react";
import { CheckCircle, WarningCircle, X, type Icon } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { locale, useText } from "../i18n";

type Tone = "primary" | "secondary" | "copy" | "quiet" | "fotoyu";

const TONES: Record<Tone, string> = {
  primary: "bg-amber-500 hover:bg-amber-400 text-zinc-950 font-semibold",
  secondary: "bg-[#1C1C21] hover:bg-[#28282F] border border-[#3F3F46] text-zinc-100 font-medium",
  copy: "bg-emerald-500 hover:bg-emerald-400 text-zinc-950 font-semibold",
  quiet: "text-zinc-300 hover:text-white hover:bg-[#1F1F25] font-medium",
  fotoyu: "bg-[#7E4890] hover:bg-[#9257A5] text-white font-semibold",
};

interface ButtonProps {
  children: ReactNode;
  onClick: () => void;
  tone?: Tone;
  icon?: Icon;
  size?: "sm" | "md" | "lg";
  disabled?: boolean;
  title?: string;
  className?: string;
}

const SIZES = { sm: "h-8 px-3 text-xs", md: "h-9 px-3.5 text-sm", lg: "h-11 px-5 text-sm" };

export function Button({
  children,
  onClick,
  tone = "secondary",
  icon: IconShape,
  size = "md",
  disabled,
  title,
  className = "",
}: ButtonProps) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      title={title}
      className={`cursor-pointer disabled:cursor-not-allowed disabled:opacity-45 rounded-lg inline-flex items-center justify-center gap-2 whitespace-nowrap transition-colors ${SIZES[size]} ${TONES[tone]} ${className}`}
    >
      {IconShape && <IconShape size={size === "sm" ? 14 : 17} weight="bold" aria-hidden="true" />}
      {children}
    </button>
  );
}

/** For actions that change many photos and cannot be undone: the first click only asks. */
export function ConfirmButton({ confirm, ...props }: ButtonProps & { confirm: string }) {
  const t = useText();
  const [asking, setAsking] = useState(false);
  if (!asking) return <Button {...props} onClick={() => setAsking(true)} />;
  return (
    <div className="flex items-center gap-1.5">
      <Button
        {...props}
        onClick={() => {
          setAsking(false);
          props.onClick();
        }}
      >
        {confirm}
      </Button>
      <Button tone="quiet" size={props.size} onClick={() => setAsking(false)}>
        {t.common.cancel}
      </Button>
    </div>
  );
}

export interface ChoiceOption<T extends string> {
  value: T;
  label: string;
  text?: string;
  tag?: string;
}

/** Radio buttons as cards, with the question above them. */
export function Choice<T extends string>({
  question,
  options,
  value,
  onChange,
  columns = 1,
}: {
  question: string;
  options: ChoiceOption<T>[];
  value: T;
  onChange: (value: T) => void;
  columns?: 1 | 2 | 3;
}) {
  const grid = { 1: "", 2: "sm:grid-cols-2", 3: "sm:grid-cols-3" }[columns];
  return (
    <fieldset className="space-y-2">
      <legend className="text-sm font-medium text-zinc-100 mb-2">{question}</legend>
      <div className={`grid gap-2 ${grid}`}>
        {options.map((option) => {
          const selected = option.value === value;
          return (
            <label
              key={option.value}
              className={`flex items-start gap-2.5 p-3 rounded-lg border cursor-pointer transition-colors ${
                selected
                  ? "border-amber-400/70 bg-amber-500/10"
                  : "border-[#2B2B32] bg-[#0E0E11] hover:border-[#4A4A53]"
              }`}
            >
              <input
                type="radio"
                name={question}
                checked={selected}
                onChange={() => onChange(option.value)}
                className="mt-1 shrink-0 accent-amber-400"
              />
              <span className="min-w-0 leading-5">
                <span className="text-sm leading-5 text-zinc-100">{option.label}</span>
                {option.tag && (
                  <span className="ml-2 text-xs text-emerald-300">{option.tag}</span>
                )}
                {option.text && (
                  <span className="block text-xs text-zinc-400 mt-0.5 leading-relaxed">
                    {option.text}
                  </span>
                )}
              </span>
            </label>
          );
        })}
      </div>
    </fieldset>
  );
}

export function Notice({
  tone,
  children,
}: {
  tone: "good" | "bad" | "warn" | "info";
  children: ReactNode;
}) {
  const look = {
    good: "border-emerald-500/40 bg-emerald-950/30 text-emerald-100",
    bad: "border-rose-500/50 bg-rose-950/30 text-rose-100",
    warn: "border-amber-400/50 bg-amber-950/30 text-amber-100",
    info: "border-[#2B2B32] bg-[#0E0E11] text-zinc-300",
  }[tone];
  return (
    <div role="status" className={`rounded-lg border p-3 text-sm flex items-start gap-2.5 ${look}`}>
      {tone === "good" && (
        <CheckCircle size={18} weight="fill" className="shrink-0 mt-px text-emerald-400" aria-hidden />
      )}
      {tone === "bad" && (
        <WarningCircle size={18} weight="fill" className="shrink-0 mt-px text-rose-400" aria-hidden />
      )}
      {tone === "warn" && (
        <WarningCircle size={18} weight="fill" className="shrink-0 mt-px text-amber-400" aria-hidden />
      )}
      <div className="min-w-0 space-y-1 leading-relaxed">{children}</div>
    </div>
  );
}

export function ProgressBar({
  label,
  current,
  total,
}: {
  label: string;
  current: number;
  total: number;
}) {
  const pct = total > 0 ? Math.min(100, Math.round((current / total) * 100)) : 0;
  return (
    <div
      role="progressbar"
      aria-valuenow={total > 0 ? pct : undefined}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-label={label}
      className="flex-1 space-y-1.5 text-sm"
    >
      <div className="flex justify-between gap-3">
        <span className="text-zinc-100">{label}</span>
        {total > 0 && (
          <span className="text-zinc-300">
            {current.toLocaleString(locale())} / {total.toLocaleString(locale())}
          </span>
        )}
      </div>
      <div className="h-1.5 rounded-full bg-zinc-800 overflow-hidden">
        {total > 0 ? (
          <div style={{ width: `${pct}%` }} className="h-full bg-amber-400 transition-all" />
        ) : (
          <div className="h-full bg-amber-400/50 animate-pulse" />
        )}
      </div>
    </div>
  );
}

export function EmptyState({
  icon: IconShape,
  title,
  text,
  children,
}: {
  icon: Icon;
  title: string;
  text: string;
  children?: ReactNode;
}) {
  return (
    <div className="flex-1 min-h-72 flex flex-col items-center justify-center text-center gap-4 p-8">
      <IconShape size={48} weight="thin" className="text-zinc-500" aria-hidden="true" />
      <div className="space-y-1.5 max-w-md">
        <h2 className="font-display text-lg font-semibold text-zinc-50">{title}</h2>
        <p className="text-sm text-zinc-400 leading-relaxed">{text}</p>
      </div>
      {children}
    </div>
  );
}

export function PageHeader({
  title,
  text,
  children,
}: {
  title: string;
  text: string;
  children?: ReactNode;
}) {
  return (
    <div className="shrink-0 px-5 py-3.5 border-b border-[#27272A] bg-[#111114] flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 className="font-display text-base font-semibold text-zinc-50">{title}</h1>
        <p className="text-xs text-zinc-400 mt-0.5">{text}</p>
      </div>
      <div className="flex flex-wrap items-center gap-2">{children}</div>
    </div>
  );
}

export function Dialog({
  title,
  onClose,
  children,
  footer,
  actions,
  wide = false,
}: {
  title: string;
  /** Left out while the dialog must stay open. */
  onClose?: () => void;
  children: ReactNode;
  footer?: ReactNode;
  actions?: ReactNode;
  wide?: boolean;
}) {
  const t = useText();
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      // Keys pressed in a dialog must not mark or copy photos behind it
      e.stopImmediatePropagation();
      if (e.key === "Escape") onClose?.();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [onClose]);

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={title}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose?.();
      }}
      className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4"
    >
      <div
        className={`w-full rounded-2xl border border-[#2E2E36] bg-[#111114] shadow-2xl overflow-hidden flex flex-col ${
          wide ? "h-full" : "max-w-xl max-h-[90vh]"
        }`}
      >
        <div className="shrink-0 px-5 py-3 border-b border-[#27272A] flex items-center justify-between gap-3">
          <h2 className="font-display text-base font-semibold text-zinc-50 truncate">{title}</h2>
          <div className="flex items-center gap-2 shrink-0">
            {actions}
            {onClose && (
              <button
                type="button"
                onClick={onClose}
                aria-label={t.common.close}
                title={t.common.close}
                className="cursor-pointer w-8 h-8 rounded-lg hover:bg-[#27272A] text-zinc-400 hover:text-white flex items-center justify-center"
              >
                <X size={17} aria-hidden="true" />
              </button>
            )}
          </div>
        </div>
        <div className={`flex-1 min-h-0 ${wide ? "flex" : "overflow-y-auto p-5"}`}>{children}</div>
        {footer && (
          <div className="shrink-0 px-5 py-3 border-t border-[#27272A] flex justify-end gap-2">
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}
