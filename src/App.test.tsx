// The whole window with the sample data instead of the backend.
import { act, cleanup, configure, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import App from "./App";
import * as api from "./api";
import { setLanguage, text } from "./i18n";
import { isNewer } from "./utils";

vi.mock("./api", async (original) => ({ ...(await original<typeof import("./api")>()) }));

configure({ getElementError: (message) => new Error(message ?? "") });
const user = userEvent.setup();

/** The number on a filter button of the footer. */
function count(filter: "all" | "unreviewed" | "kept" | "rejected" | "copied"): number {
  const footer = within(screen.getByRole("contentinfo"));
  const button = footer.getByRole("button", { name: new RegExp(`^${text().footer[filter]}\\s*\\d`) });
  return Number(/\d+$/.exec(button.textContent ?? "")?.[0]);
}

async function openSampleFolder() {
  render(<App archiveToOpen={null} />);
  await waitFor(() => expect(count("all")).toBe(16));
}

beforeEach(async () => {
  setLanguage("en");
  await api.prepareRuntime();
  await api.closeFolder();
  await api.setOutputDir("D:/Photos/Selected_Output");
  // jsdom does not scroll
  Element.prototype.scrollTo = () => {};
});
afterEach(cleanup);

it("marks and unmarks the photo on the screen", async () => {
  await openSampleFolder();
  await user.keyboard("k");
  await waitFor(() => expect(count("kept")).toBe(1));
  await user.keyboard("{ArrowRight}x");
  await waitFor(() => expect(count("rejected")).toBe(1));
  expect(count("unreviewed")).toBe(14);
  await user.keyboard("x");
  await waitFor(() => expect(count("rejected")).toBe(0));
});

it("shows no mark that was not saved", async () => {
  await openSampleFolder();
  vi.spyOn(api, "setPhotoCulling").mockRejectedValue("disk full");
  await user.keyboard("k");
  expect(await screen.findByText(/disk full/)).toBeTruthy();
  expect(count("kept")).toBe(0);
});

it("stays at the same place when a photo leaves the filter", async () => {
  await openSampleFolder();
  const footer = within(screen.getByRole("contentinfo"));
  await user.click(footer.getByRole("button", { name: /^Not marked/ }));
  await user.keyboard("{ArrowRight}{ArrowRight}");
  const mark = vi.spyOn(api, "setPhotoCulling");
  await user.keyboard("k");
  await waitFor(() => expect(count("kept")).toBe(1));
  await user.keyboard("k");
  await waitFor(() => expect(count("kept")).toBe(2));
  expect(mark.mock.calls.map(([ids]) => ids)).toEqual([[3], [4]]);
});

it("copies a photo, keeps it, and can undo the copy", async () => {
  await openSampleFolder();
  await user.keyboard("m");
  await waitFor(() => expect(count("copied")).toBe(1));
  expect(count("kept")).toBe(1);
  await user.keyboard("{Control>}z{/Control}");
  await waitFor(() => expect(count("copied")).toBe(0));
  expect(count("kept")).toBe(1);
});

it("keeps photos and marks on the screen when starting over fails", async () => {
  await openSampleFolder();
  await user.keyboard("k");
  await waitFor(() => expect(count("kept")).toBe(1));
  vi.spyOn(api, "startFolderOver").mockRejectedValue("disk full");
  await user.click(screen.getByRole("button", { name: /Start new/ }));
  await user.click(screen.getByText(text().startNew.again));
  await user.click(screen.getByRole("button", { name: text().startNew.confirm }));
  expect(await screen.findByText(/disk full/)).toBeTruthy();
  expect(count("all")).toBe(16);
  expect(count("kept")).toBe(1);
});

it("says which photos could not be read", async () => {
  const scan = api.scanSourceFolder;
  vi.spyOn(api, "scanSourceFolder").mockImplementation(async (path) => ({
    ...(await scan(path)),
    skipped: ["broken.jpg: no access"],
  }));
  await openSampleFolder();
  expect(await screen.findByText(/broken\.jpg: no access/)).toBeTruthy();
});

it("explains that an archive is never replaced", async () => {
  await openSampleFolder();
  vi.spyOn(api, "pickSaveArchivePath").mockResolvedValue("D:/old.npot");
  vi.spyOn(api, "packNpotArchive").mockRejectedValue(
    "'D:/old.npot' already exists and is not replaced. Choose another name",
  );
  await user.keyboard("4");
  await user.click(await screen.findByRole("button", { name: text().archive.create.button }));
  expect(await screen.findByText(text().toast.archiveExists)).toBeTruthy();
});

it("asks for the archive estimate only while it can be seen", async () => {
  const estimate = vi.spyOn(api, "estimateSavings");
  await openSampleFolder();
  await user.keyboard("k");
  await waitFor(() => expect(count("kept")).toBe(1));
  expect(estimate).not.toHaveBeenCalled();
  await user.keyboard("4");
  await waitFor(() => expect(estimate).toHaveBeenCalledTimes(1));
});

it("finds duplicates and similar shots and shows both on their pages", async () => {
  await openSampleFolder();
  await user.keyboard("2");
  const find = screen.queryByRole("button", { name: text().bursts.find });
  await user.click(find ?? screen.getByRole("button", { name: text().bursts.findAgain }));
  const dialog = await screen.findByRole("dialog");
  await waitFor(() => expect(within(dialog).queryByRole("progressbar")).toBeNull());
  expect(dialog.textContent).toMatch(/\b2\b/);
});

it("ignores the photo keys while a dialog is open", async () => {
  await openSampleFolder();
  await user.click(screen.getByRole("button", { name: /Help/ }));
  await user.keyboard("x");
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(count("rejected")).toBe(0);
  await user.keyboard("x");
  await waitFor(() => expect(count("rejected")).toBe(1));
});

it("hands the new small copies over to FotoYu", async () => {
  const upload = vi.spyOn(api, "uploadToFotoyu");
  let tell: (news: api.FotoyuNews) => void = () => {};
  vi.spyOn(api, "subscribeFotoyu").mockImplementation(async (handler) => {
    tell = handler;
    return () => {};
  });
  await openSampleFolder();
  await user.keyboard("4");
  await user.click(await screen.findByRole("tab", { name: /^Make small copies/ }));
  await user.click(screen.getByRole("button", { name: "Choose folder…" }));
  await user.click(await screen.findByRole("button", { name: "Start" }));
  await user.click(await screen.findByRole("button", { name: "Upload to FotoYu" }));
  await waitFor(() => expect(upload.mock.calls[0][0]).toHaveLength(16));
  act(() => tell("login"));
  expect(screen.getByText(/Your photos are added after that/)).toBeTruthy();
  act(() => tell("added"));
  expect(screen.getByText(/16 photos added to the FotoYu upload page/)).toBeTruthy();
  act(() => tell("drag"));
  expect(screen.getByText(/drag them to the Photo box/)).toBeTruthy();
});

it("removes a folder from the recent ones", async () => {
  await openSampleFolder();
  await user.click(screen.getByRole("button", { name: /Start new/ }));
  await user.click(screen.getByText(text().startNew.other));
  await user.click(await screen.findByRole("button", { name: "Options for 2026_Family" }));
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("menu")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Options for 2026_Family" }));
  await user.click(screen.getByRole("menuitem", { name: "Remove from list" }));
  await waitFor(() => expect(screen.queryByText("2026_Family")).toBeNull());
  expect(screen.getByText("2026_Bali_Shoot_Demo")).toBeTruthy();
});

it("shows what the camera wrote about the photo, until it is hidden", async () => {
  await openSampleFolder();
  const info = await screen.findByRole("complementary", { name: text().info.title });
  expect(await within(info).findByText("Sony A7 IV")).toBeTruthy();
  expect(await within(info).findByText("+0.3 EV")).toBeTruthy();
  expect(within(info).getByText("Aperture priority")).toBeTruthy();
  await user.keyboard("i");
  expect(screen.queryByRole("complementary", { name: text().info.title })).toBeNull();
  await user.keyboard("i");
  expect(screen.getByRole("complementary", { name: text().info.title })).toBeTruthy();
});

it("offers a newer version and says so when there is none", async () => {
  await openSampleFolder();
  const latest = vi.spyOn(api, "latestVersion").mockRejectedValueOnce(new Error("offline"));
  const openPage = vi.spyOn(api, "openDownloadPage");
  await user.click(screen.getByRole("button", { name: text().top.settings }));
  const check = () => screen.findByRole("button", { name: text().settings.updateCheck });
  await user.click(await check());
  expect(await screen.findByText(text().settings.updateFailed)).toBeTruthy();
  latest.mockResolvedValueOnce("0.0.0");
  await user.click(await check());
  expect(await screen.findByText(text().settings.updateNone)).toBeTruthy();
  latest.mockResolvedValueOnce("0.10.0");
  await user.click(await check());
  await user.click(await screen.findByRole("button", { name: text().settings.updateDownload }));
  expect(openPage).toHaveBeenCalled();
});

it("clears the FotoYu cookies and keeps the language", async () => {
  const forget = vi.spyOn(api, "forgetFotoyuLogin").mockImplementation(async () => localStorage.clear());
  await openSampleFolder();
  await user.click(screen.getByRole("button", { name: text().top.settings }));
  await user.click(screen.getByRole("button", { name: text().settings.cookiesClear }));
  expect(await screen.findByText(text().settings.cookiesCleared)).toBeTruthy();
  expect(forget).toHaveBeenCalled();
  expect(localStorage.getItem("nanopott.language")).toBe("en");
});

it("compares versions as numbers", () => {
  expect(isNewer("0.10.0", "0.9.9")).toBe(true);
  expect(isNewer("1.0.0", "0.9.9")).toBe(true);
  expect(isNewer("0.2.0", "0.2.0")).toBe(false);
  expect(isNewer("0.1.9", "0.2.0")).toBe(false);
});

it("moves by rows among many photos, and not when one photo is shown", async () => {
  await openSampleFolder();
  const mark = vi.spyOn(api, "setPhotoCulling");
  mark.mockClear();
  await user.keyboard("{ArrowDown}k");
  await waitFor(() => expect(count("kept")).toBe(1));
  await user.keyboard("g{ArrowDown}{ArrowDown}{ArrowUp}k");
  await waitFor(() => expect(count("kept")).toBe(2));
  const [[first], [second]] = mark.mock.calls.map(([ids]) => ids);
  expect(second - first).toBe(6);
});

it("searches for several file names and stays on the photo that was found", async () => {
  await openSampleFolder();
  const names = (await api.scanSourceFolder("D:/x")).photos.map((p) => p.file_name);
  await user.keyboard("{Control>}f{/Control}");
  const field = screen.getByRole("textbox", { name: text().nameSearch.label });
  await user.type(field, `${names[9]}, ${names[4]}`);
  expect(screen.getByText(text().nameSearch.found(2))).toBeTruthy();
  expect(count("kept")).toBe(0);
  await user.keyboard("{Enter}{ArrowRight}");
  expect(screen.getByText(text().viewer.of(2, 2))).toBeTruthy();
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("textbox", { name: text().nameSearch.label })).toBeNull();
  expect(screen.getByText(text().viewer.of(10, 16))).toBeTruthy();
});

it("says when no file has the name", async () => {
  await openSampleFolder();
  await user.click(screen.getByRole("button", { name: /^Search/ }));
  await user.keyboard("nothing like this");
  expect(screen.getByText(text().nameSearch.none)).toBeTruthy();
  await user.keyboard("{Escape}");
  expect(screen.getByText(text().viewer.of(1, 16))).toBeTruthy();
});
