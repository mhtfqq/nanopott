import type { PhotoChoice, PhotoEntry } from "./types";

export interface PhotoGroup {
  id: number;
  /** The sharpest photo of similar shots, or the first file of duplicates */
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

export const duplicateGroups = (photos: PhotoEntry[]) =>
  groupBy(
    photos,
    (p) => p.duplicate_group_id,
    (p) => !p.is_duplicate_secondary,
  );

/** The same rules as `PhotoChoice::includes` in the backend. */
export const PHOTO_CHOICES: Record<PhotoChoice, (p: PhotoEntry) => boolean> = {
  all: () => true,
  kept: (p) => p.culling === "keeper",
  best_similar: (p) => p.burst_group_id !== null && p.is_burst_best,
  best_duplicates: (p) => p.duplicate_group_id !== null && !p.is_duplicate_secondary,
};
