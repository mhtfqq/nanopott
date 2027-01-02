// What the UI works out from the list of photos. No React and no backend calls here, so that all
// of it can be tested on its own. Folders can hold 50,000 photos: nothing may run per photo and
// per key press more than once.

import type { PhotoChoice, PhotoEntry, PhotoFilter, PhotoUpdateDelta } from "./types";

export const PHOTO_FILTERS: Record<PhotoFilter, (p: PhotoEntry) => boolean> = {
  all: () => true,
  unreviewed: (p) => p.culling === "unreviewed",
  kept: (p) => p.culling === "keeper",
  rejected: (p) => p.culling === "reject",
  copied: (p) => p.copied_to_output,
  bursts: (p) => p.burst_group_id !== null,
  duplicates: (p) => p.duplicate_group_id !== null,
};

/** The same rules as `PhotoChoice::includes` in the backend. */
export const PHOTO_CHOICES: Record<PhotoChoice, (p: PhotoEntry) => boolean> = {
  all: () => true,
  kept: (p) => p.culling === "keeper",
  best_similar: (p) => p.burst_group_id !== null && p.is_burst_best,
  best_duplicates: (p) => p.duplicate_group_id !== null && !p.is_duplicate_secondary,
};

export interface PhotoCounts {
  filters: Record<PhotoFilter, number>;
  choices: Record<PhotoChoice, number>;
  similarGroups: number;
  duplicateGroups: number;
}

const FILTER_IDS = Object.keys(PHOTO_FILTERS) as PhotoFilter[];
const CHOICE_IDS = Object.keys(PHOTO_CHOICES) as PhotoChoice[];

function addToCounts({ filters, choices }: PhotoCounts, photo: PhotoEntry, amount: 1 | -1) {
  for (const id of FILTER_IDS) if (PHOTO_FILTERS[id](photo)) filters[id] += amount;
  for (const id of CHOICE_IDS) if (PHOTO_CHOICES[id](photo)) choices[id] += amount;
}

/** Everything that is counted, in one pass. */
export function countPhotos(photos: PhotoEntry[]): PhotoCounts {
  const counts: PhotoCounts = {
    filters: { all: 0, unreviewed: 0, kept: 0, rejected: 0, copied: 0, bursts: 0, duplicates: 0 },
    choices: { all: 0, kept: 0, best_similar: 0, best_duplicates: 0 },
    similarGroups: 0,
    duplicateGroups: 0,
  };
  const similar = new Set<number>();
  const duplicates = new Set<number>();
  for (const photo of photos) {
    addToCounts(counts, photo, 1);
    if (photo.burst_group_id !== null) similar.add(photo.burst_group_id);
    if (photo.duplicate_group_id !== null) duplicates.add(photo.duplicate_group_id);
  }
  counts.similarGroups = similar.size;
  counts.duplicateGroups = duplicates.size;
  return counts;
}

export interface Library {
  photos: PhotoEntry[];
  /** Place of every photo in `photos`. It stays the same when photos are only marked. */
  indexById: ReadonlyMap<number, number>;
  counts: PhotoCounts;
}

export function createLibrary(photos: PhotoEntry[]): Library {
  const indexById = new Map(photos.map((p, index) => [p.id, index]));
  return { photos, indexById, counts: countPhotos(photos) };
}

export const EMPTY_LIBRARY = createLibrary([]);

export type PhotoUpdate = Partial<PhotoUpdateDelta> & { id: number };

/** Changes some photos; every other photo stays the same object and is not drawn again. */
export function updatePhotos(library: Library, updates: PhotoUpdate[]): Library {
  const known = updates.filter((u) => library.indexById.has(u.id));
  if (known.length === 0) return library;
  const photos = library.photos.slice();
  const counts = {
    ...library.counts,
    filters: { ...library.counts.filters },
    choices: { ...library.counts.choices },
  };
  let sameGroups = true;
  for (const update of known) {
    const index = library.indexById.get(update.id)!;
    const before = photos[index];
    const after = { ...before, ...update };
    photos[index] = after;
    sameGroups &&=
      before.burst_group_id === after.burst_group_id &&
      before.duplicate_group_id === after.duplicate_group_id;
    addToCounts(counts, before, -1);
    addToCounts(counts, after, 1);
  }
  return { ...library, photos, counts: sameGroups ? counts : countPhotos(photos) };
}

/**
 * Photos whose file name contains one of the names, which are separated by commas. A name that is
 * complete, with or without its ending, finds only that file: "IMG_12" does not bring "IMG_120".
 */
export function findByName(photos: PhotoEntry[], query: string): PhotoEntry[] {
  const terms = query
    .toLowerCase()
    .replace(/^\s*\[(.*)\]\s*$/, "$1")
    .split(",")
    .map((term) => term.trim())
    .filter(Boolean);
  if (terms.length === 0) return photos;

  const names = photos.map((p) => p.file_name.toLowerCase());
  const withoutEnding = (name: string) => name.replace(/\.[^.]*$/, "");
  const wanted = new Set(terms);
  const complete = new Set<string>();
  for (const name of names) {
    for (const form of [name, withoutEnding(name)]) if (wanted.has(form)) complete.add(form);
  }
  const parts = [...wanted].filter((term) => !complete.has(term));
  return photos.filter((_, i) => {
    const name = names[i];
    return (
      complete.has(name) ||
      complete.has(withoutEnding(name)) ||
      parts.some((part) => name.includes(part))
    );
  });
}

export const GRID_COLUMNS = 6;

/** The photo above or below another one in the grid; the same one at the edge. */
export function indexInNextRow(index: number, total: number, direction: 1 | -1): number {
  const target = index + direction * GRID_COLUMNS;
  if (target < 0) return index;
  if (target < total) return target;
  // The last row can be shorter than the one above it
  const rowOf = (i: number) => Math.floor(i / GRID_COLUMNS);
  return rowOf(index) < rowOf(total - 1) ? total - 1 : index;
}

/** How many photos came and went between two readings of a folder. */
export function compareFolders(before: PhotoEntry[], after: PhotoEntry[]) {
  const old = new Set(before.map((p) => p.rel_path));
  const added = after.filter((p) => !old.delete(p.rel_path)).length;
  return { added, removed: old.size };
}

export interface PhotoGroup {
  id: number;
  /** The sharpest photo of similar shots (without shut eyes, if there is one), or the first file of duplicates */
  best: PhotoEntry;
  photos: PhotoEntry[];
}

/**
 * Groups as they are marked on the photos themselves, so that results found earlier are shown
 * again when a folder is reopened or refreshed.
 */
function groupBy(
  photos: PhotoEntry[],
  groupId: (p: PhotoEntry) => number | null,
  isBest: (p: PhotoEntry) => boolean,
): PhotoGroup[] {
  const groups = new Map<number, PhotoEntry[]>();
  for (const photo of photos) {
    const id = groupId(photo);
    if (id === null) continue;
    const members = groups.get(id);
    if (members) members.push(photo);
    else groups.set(id, [photo]);
  }
  return [...groups]
    .map(([id, members]) => ({ id, best: members.find(isBest) ?? members[0], photos: members }))
    .sort((a, b) => a.id - b.id);
}

export const burstGroups = (photos: PhotoEntry[]) =>
  groupBy(
    photos,
    (p) => p.burst_group_id,
    (p) => p.is_burst_best,
  );

/** The two photos of a group worth a closer look. Shut eyes come last, as in the search. */
export const sharpestTwo = ({ best, photos }: PhotoGroup): PhotoEntry[] =>
  [...photos]
    .sort(
      (a, b) =>
        Number(b === best) - Number(a === best) ||
        Number(a.eyes_shut) - Number(b.eyes_shut) ||
        (b.sharpness ?? 0) - (a.sharpness ?? 0),
    )
    .slice(0, 2);

export const duplicateGroups = (photos: PhotoEntry[]) =>
  groupBy(
    photos,
    (p) => p.duplicate_group_id,
    (p) => !p.is_duplicate_secondary,
  );
