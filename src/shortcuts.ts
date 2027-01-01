import type { CullingState, WorkspaceTab } from "./types";

export type Shortcut =
  | { kind: "refresh" | "undo" | "previous" | "next" | "copy" | "zoom" | "grid" | "info" }
  | { kind: "up" | "down" | "find" | "close_search" }
  | { kind: "tab"; tab: WorkspaceTab }
  /** Sets the mark, or takes it away when the photo already has it. */
  | { kind: "toggle"; mark: CullingState }
  | { kind: "unmark" }
  /** Nothing happens, and the web view must not react either. */
  | { kind: "ignore" };

type Keys = Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "metaKey" | "altKey" | "repeat">;

const TABS: Record<string, WorkspaceTab> = {
  "1": "cull",
  "2": "bursts",
  "3": "duplicates",
  "4": "archive",
};

const PHOTO_KEYS: Record<string, Shortcut> = {
  arrowright: { kind: "next" },
  arrowleft: { kind: "previous" },
  arrowup: { kind: "up" },
  arrowdown: { kind: "down" },
  escape: { kind: "close_search" },
  m: { kind: "copy" },
  k: { kind: "toggle", mark: "keeper" },
  x: { kind: "toggle", mark: "reject" },
  u: { kind: "unmark" },
  g: { kind: "grid" },
  i: { kind: "info" },
};

/** What a key press asks for; `null` leaves it to the web view. */
export function shortcutFor(
  e: Keys,
  { tab, isTyping }: { tab: WorkspaceTab; isTyping: boolean },
): Shortcut | null {
  const key = e.key.toLowerCase();
  const command = e.ctrlKey || e.metaKey;
  // Without this the web view reloads the whole page and forgets the open folder
  if (key === "f5" || (command && key === "r")) return { kind: "refresh" };
  // Also from the search field itself, where it selects the text
  if (command && key === "f" && tab === "cull") return { kind: "find" };
  if (isTyping) return null;

  // Holding a key down steps through the photos, but must not mark, copy or undo again and again
  const held: Shortcut | null = e.repeat && !key.startsWith("arrow") ? { kind: "ignore" } : null;
  if (command && key === "z") return held ?? { kind: "undo" };
  if (command || e.altKey) return null;
  if (held) return held;
  if (key in TABS) return { kind: "tab", tab: TABS[key] };
  if (tab !== "cull") return null;
  return e.code === "Space" ? { kind: "zoom" } : (PHOTO_KEYS[key] ?? null);
}
