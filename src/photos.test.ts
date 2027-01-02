import { describe, expect, it } from "vitest";
import {
  burstGroups,
  compareFolders,
  countPhotos,
  createLibrary,
  duplicateGroups,
  findByName,
  indexInNextRow,
  sharpestTwo,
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

it("compares the best photo with the sharpest one that has open eyes", () => {
  const [group] = burstGroups([
    testPhoto(1, { burst_group_id: 1, sharpness: 90, eyes_shut: true }),
    testPhoto(2, { burst_group_id: 1, sharpness: 40 }),
    testPhoto(3, { burst_group_id: 1, sharpness: 60, is_burst_best: true }),
    testPhoto(4, { burst_group_id: 1, sharpness: 50 }),
  ]);
  expect(sharpestTwo(group).map((p) => p.id)).toEqual([3, 4]);
  expect(sharpestTwo({ ...group, photos: group.photos.slice(0, 1) })).toHaveLength(1);
});

it("tells how many photos came and went", () => {
  const edited = { ...photos[0], id: 77 };
  expect(compareFolders(photos, [edited, ...photos.slice(2), testPhoto(8), testPhoto(9)])).toEqual({
    added: 2,
    removed: 1,
  });
});

describe("findByName", () => {
  const files = ["DCIM12.JPG", "DCIM120.JPG", "DCIM13.jpg", "DCIM13_001.jpg", "Budi, lari.heic"];
  const list = files.map((file_name, id) => testPhoto(id, { file_name }));
  const find = (query: string) => findByName(list, query).map((p) => p.file_name);

  it("finds several complete names and nothing that only starts like them", () => {
    expect(find("DCIM12, DCIM13")).toEqual(["DCIM12.JPG", "DCIM13.jpg"]);
    expect(find(" [dcim13.JPG,dcim12] ")).toEqual(["DCIM12.JPG", "DCIM13.jpg"]);
  });

  it("finds parts of names, also next to a complete one", () => {
    expect(find("13")).toEqual(["DCIM13.jpg", "DCIM13_001.jpg"]);
    expect(find("dcim12, _00")).toEqual(["DCIM12.JPG", "DCIM13_001.jpg"]);
    expect(find("DCIM99")).toEqual([]);
  });

  it("changes nothing while no name is given", () => {
    for (const query of ["", "  ", " , ,", "[]"]) expect(findByName(list, query)).toBe(list);
  });
});

it("moves between rows of six and stops at the edges", () => {
  expect(indexInNextRow(1, 15, 1)).toBe(7);
  expect(indexInNextRow(7, 15, -1)).toBe(1);
  expect(indexInNextRow(1, 15, -1)).toBe(1);
  expect(indexInNextRow(11, 15, 1)).toBe(14);
  expect(indexInNextRow(13, 15, 1)).toBe(13);
});
