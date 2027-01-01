import { expect, it } from "vitest";
import { shortcutFor } from "./shortcuts";
import type { WorkspaceTab } from "./types";

function press(
  key: string,
  options: Partial<KeyboardEvent> = {},
  context: { tab?: WorkspaceTab; isTyping?: boolean } = {},
) {
  const keys = { key, code: "", ctrlKey: false, metaKey: false, altKey: false, repeat: false };
  return shortcutFor({ ...keys, ...options }, { tab: "cull", isTyping: false, ...context });
}

it("knows the keys for photos", () => {
  expect(press("K")).toEqual({ kind: "toggle", mark: "keeper" });
  expect(press("x")).toEqual({ kind: "toggle", mark: "reject" });
  expect(press("ArrowRight")).toEqual({ kind: "next" });
  expect(press(" ", { code: "Space" })).toEqual({ kind: "zoom" });
  expect(press("q")).toBeNull();
});

it("does nothing to photos while another page is open", () => {
  for (const key of ["k", "x", "u", "m", "g", "ArrowLeft"]) {
    expect(press(key, {}, { tab: "archive" })).toBeNull();
  }
  expect(press("1", {}, { tab: "archive" })).toEqual({ kind: "tab", tab: "cull" });
});

it("searches from the photos and from the search field, but not on other pages", () => {
  expect(press("f", { ctrlKey: true })).toEqual({ kind: "find" });
  expect(press("F", { metaKey: true }, { isTyping: true })).toEqual({ kind: "find" });
  expect(press("f", { ctrlKey: true }, { tab: "archive" })).toBeNull();
  expect(press("ArrowDown")).toEqual({ kind: "down" });
  expect(press("ArrowDown", {}, { isTyping: true })).toBeNull();
});

it("leaves typing and system shortcuts alone", () => {
  expect(press("k", {}, { isTyping: true })).toBeNull();
  expect(press("z", { ctrlKey: true }, { isTyping: true })).toBeNull();
  expect(press("x", { ctrlKey: true })).toBeNull();
  expect(press("m", { altKey: true })).toBeNull();
});

it("never lets the web view reload the page", () => {
  for (const context of [{}, { isTyping: true }, { tab: "archive" as const }]) {
    expect(press("F5", {}, context)).toEqual({ kind: "refresh" });
    expect(press("r", { ctrlKey: true }, context)).toEqual({ kind: "refresh" });
  }
});

it("steps while a key is held, but does not mark, copy or undo again", () => {
  expect(press("ArrowRight", { repeat: true })).toEqual({ kind: "next" });
  for (const key of ["k", "m", "u", "g"]) {
    expect(press(key, { repeat: true })).toEqual({ kind: "ignore" });
  }
  expect(press("z", { repeat: true, ctrlKey: true })).toEqual({ kind: "ignore" });
});
