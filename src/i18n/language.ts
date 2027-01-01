import { useSyncExternalStore } from "react";

export type Language = "en" | "id";

const STORAGE_KEY = "nanopott.language";

function initialLanguage(): Language {
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved === "en" || saved === "id") return saved;
  return navigator.language.toLowerCase().startsWith("id") ? "id" : "en";
}

let current: Language = initialLanguage();
document.documentElement.lang = current;
const listeners = new Set<() => void>();

export function setLanguage(next: Language): void {
  current = next;
  localStorage.setItem(STORAGE_KEY, next);
  document.documentElement.lang = next;
  listeners.forEach((notify) => notify());
}

/** For code outside components. */
export const language = () => current;

/** Number and date format of the chosen language. */
export function locale(): string {
  return current === "id" ? "id-ID" : "en-GB";
}

export function useLanguage(): Language {
  return useSyncExternalStore(
    (notify) => {
      listeners.add(notify);
      return () => listeners.delete(notify);
    },
    () => current,
  );
}

export const num = (n: number) => n.toLocaleString(locale());
