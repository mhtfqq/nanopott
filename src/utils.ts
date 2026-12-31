import type { CopyMethod } from "./types";

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let val = bytes;
  let i = 0;
  while (val >= 1024 && i < units.length - 1) {
    val /= 1024;
    i++;
  }
  return i === 0 ? `${Math.round(val)} B` : `${val.toFixed(val >= 100 ? 1 : 2)} ${units[i]}`;
}

export function formatTimestamp(ms: number | null): string {
  if (!ms) return "No EXIF date";
  const d = new Date(ms);
  return d.toLocaleString(undefined, {
    year: "numeric",
    month: "short",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  });
}

export function shortPath(path: string | null, maxLen = 36): string {
  if (!path) return "Not set";
  if (path.length <= maxLen) return path;
  const parts = path.replace(/\\/g, "/").split("/").filter(Boolean);
  if (parts.length <= 2) return `...${path.slice(-(maxLen - 3))}`;
  return `${parts[0]}/.../${parts.slice(-2).join("/")}`;
}

export function copyMethodLabel(method: CopyMethod | null): string {
  switch (method) {
    case "reflink":
      return "REFLINK · 0 B";
    case "hardlink":
      return "HARDLINK · 0 B";
    case "full_copy":
      return "COPIED";
    case "already_identical":
      return "ALREADY IN OUTPUT";
    default:
      return "COPIED";
  }
}

/** Tauri commands reject with a plain string, everything else with an `Error`. */
export function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
