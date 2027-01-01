import type { RefObject } from "react";
import { MagnifyingGlass, X } from "@phosphor-icons/react";
import { useText } from "../i18n";

interface NameSearchProps {
  query: string;
  found: number;
  input: RefObject<HTMLInputElement | null>;
  onChange: (query: string) => void;
  onClose: () => void;
}

/** Narrows the photos down to some file names. */
export function NameSearch({ query, found, input, onChange, onClose }: NameSearchProps) {
  const t = useText();
  return (
    <search className="shrink-0 h-12 px-4 border-b border-[#1E1E24] bg-[#111114] flex items-center gap-3 text-sm">
      <MagnifyingGlass size={16} className="text-zinc-400 shrink-0" aria-hidden="true" />
      <input
        ref={input}
        autoFocus
        type="text"
        spellCheck={false}
        autoComplete="off"
        aria-label={t.nameSearch.label}
        placeholder={t.nameSearch.placeholder}
        value={query}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          // From here on the keys are for the photos again
          if (e.key === "Enter" || e.key === "ArrowDown") e.currentTarget.blur();
          if (e.key === "Escape") onClose();
        }}
        className="flex-1 min-w-0 h-8 px-3 rounded-lg border border-[#3F3F46] bg-[#09090B] text-zinc-100 placeholder:text-zinc-500 focus:border-amber-400 focus:outline-none"
      />
      {query.trim() && (
        <span role="status" className="shrink-0 text-xs text-zinc-300">
          {t.nameSearch.found(found)}
        </span>
      )}
      <button
        type="button"
        onClick={onClose}
        aria-label={t.nameSearch.close}
        title={t.nameSearch.close}
        className="cursor-pointer w-8 h-8 shrink-0 rounded-lg hover:bg-[#27272A] text-zinc-400 hover:text-white flex items-center justify-center"
      >
        <X size={17} aria-hidden="true" />
      </button>
    </search>
  );
}
