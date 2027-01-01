import { locale, text } from "./i18n";

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let val = bytes;
  let i = 0;
  while (val >= 1024 && i < units.length - 1) {
    val /= 1024;
    i++;
  }
  const digits = i === 0 || val >= 100 ? 0 : 1;
  return `${val.toLocaleString(locale(), { maximumFractionDigits: digits })} ${units[i]}`;
}

export function formatPercent(value: number): string {
  return value.toLocaleString(locale(), { maximumFractionDigits: 0 });
}

export function formatTimestamp(ms: number | null, withSeconds = false): string {
  if (!ms) return text().noDate;
  const d = new Date(ms);
  return d.toLocaleString(locale(), {
    year: "numeric",
    month: "short",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: withSeconds ? "2-digit" : undefined,
    hour12: false,
  });
}

/** Last part of a path: the name of the file or folder. */
export function baseName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}

export function shortPath(path: string, maxLen = 36): string {
  if (path.length <= maxLen) return path;
  const parts = path.replace(/\\/g, "/").split("/").filter(Boolean);
  if (parts.length <= 2) return `...${path.slice(-(maxLen - 3))}`;
  return `${parts[0]}/.../${parts.slice(-2).join("/")}`;
}

/** Compares versions such as "0.10.1" and "0.9.0". */
export function isNewer(version: string, than: string): boolean {
  const [a, b] = [version, than].map((v) => v.split(".").map(Number));
  const different = a.findIndex((part, i) => part !== (b[i] ?? 0));
  return different >= 0 && a[different] > (b[different] ?? 0);
}

/** Tauri commands reject with a plain string, everything else with an `Error`. */
export function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** True when `dir` is `parent` itself or a folder in it. */
export function isInside(dir: string, parent: string): boolean {
  const plain = (path: string) => path.replace(/[\\/]+/g, "/").replace(/\/$/, "").toLowerCase();
  return `${plain(dir)}/`.startsWith(`${plain(parent)}/`);
}

/** Whether an operation ended because the user stopped it. */
export function isCancelled(error: unknown): boolean {
  return /^(operation was )?cancelled$/i.test(errorText(error));
}
