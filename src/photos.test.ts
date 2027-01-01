import { describe, expect, it } from "vitest";
import {
  burstGroups,
  compareFolders,
  countPhotos,
  createLibrary,
  duplicateGroups,
  updatePhotos,
  type PhotoUpdate,
} from "./photos";
import { testPhoto } from "./test-photos";

const photos = [
  testPhoto(1, { burst_group_id: 2, culling: "reject" }),
  testPhoto(2, { burst_group_id: 2, is_burst_best: true, culling: "keeper" }),
  testPhoto(3, { duplicate_group_id: 1, copied_to_output: true }),
  testPhoto(4, { duplicate_group_id: 1, is_duplicate_secondary: true }),
  testPhoto(5, { burst_group_id: 1 }),
  testPhoto(6),
];

describe("updatePhotos", () => {
  it("replaces only the photos that changed", () => {
    const before = createLibrary(photos);
    const after = updatePhotos(before, [
      { id: 3, culling: "keeper" },
      { id: 99, culling: "reject" },
    ]);
    expect(after.photos[2]).toEqual({ ...photos[2], culling: "keeper" });
    expect(before.photos[2].culling).toBe("unreviewed");
    for (const index of [0, 1, 3, 4, 5]) expect(after.photos[index]).toBe(photos[index]);
    expect(after.indexById).toBe(before.indexById);
  });

  it("keeps the same library when no photo is known", () => {
    const library = createLibrary(photos);
    expect(updatePhotos(library, [{ id: 99, culling: "keeper" }])).toBe(library);
    expect(updatePhotos(library, [])).toBe(library);
  });
});

it("keeps the counts right through every kind of change", () => {
  let library = createLibrary(photos);
  const steps: PhotoUpdate[][] = [
    [{ id: 1, culling: "keeper" }],
    [
      { id: 2, culling: "unreviewed", copied_to_output: true },
      { id: 2, culling: "reject" },
    ],
    [{ id: 6, burst_group_id: 9, is_burst_best: true }],
    [{ id: 4, duplicate_group_id: null, is_duplicate_secondary: false }],
    [{ id: 3, is_duplicate_secondary: true }],
  ];
  for (const updates of steps) {
    library = updatePhotos(library, updates);
    expect(library.counts).toEqual(countPhotos(library.photos));
  }
});

it("counts filters, choices and groups in one pass", () => {
  expect(countPhotos(photos)).toEqual({
    filters: { all: 6, unreviewed: 4, kept: 1, rejected: 1, copied: 1, bursts: 3, duplicates: 2 },
    choices: { all: 6, kept: 1, best_similar: 1, best_duplicates: 1 },
    similarGroups: 2,
    duplicateGroups: 1,
  });
});

it("sorts groups and finds the best photo of each", () => {
  const similar = burstGroups(photos).map((g) => [g.id, g.best.id, g.photos.map((p) => p.id)]);
  expect(similar).toEqual([
    [1, 5, [5]],
    [2, 2, [1, 2]],
  ]);
  expect(duplicateGroups(photos).map((g) => g.best.id)).toEqual([3]);
});

it("tells how many photos came and went", () => {
  const edited = { ...photos[0], id: 77 };
  expect(compareFolders(photos, [edited, ...photos.slice(2), testPhoto(8), testPhoto(9)])).toEqual({
    added: 2,
    removed: 1,
  });
});
