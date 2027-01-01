import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { PHOTO_FILTERS, EMPTY_LIBRARY, createLibrary, findByName, updatePhotos } from "../photos";
import type { PhotoUpdate } from "../photos";
import type { PhotoEntry, PhotoFilter, ScanResult } from "../types";

/** These are loaded ahead, so that the next photos appear at once. */
const PRELOADED = [-1, 1, 2, 3];

/** The photos of the open folder, and which of them is on the screen. */
export function useLibrary() {
  const [sourceDir, setSourceDir] = useState<string | null>(null);
  const [library, setLibrary] = useState(EMPTY_LIBRARY);
  const [activeId, setActiveId] = useState<number | null>(null);
  const [filter, setFilter] = useState<PhotoFilter>("all");
  /** What is typed into the search for file names; `null` while it is closed. */
  const [nameQuery, setNameQuery] = useState<string | null>(null);
  const { photos, indexById, counts } = library;

  const named = useMemo(() => findByName(photos, nameQuery ?? ""), [photos, nameQuery]);
  const shown = useMemo(
    () => (filter === "all" ? named : named.filter(PHOTO_FILTERS[filter])),
    [named, filter],
  );

  // When the active photo leaves the filtered list (for example after marking it under
  // "Rejects"), stay at the same place instead of jumping back to the first photo.
  const lastIndex = useRef(0);
  const activeIndex = useMemo(() => {
    const index =
      shown === photos
        ? (activeId !== null ? indexById.get(activeId) : undefined) ?? -1
        : shown.findIndex((p) => p.id === activeId);
    return index >= 0 ? index : Math.min(lastIndex.current, shown.length - 1);
  }, [shown, photos, indexById, activeId]);
  useEffect(() => {
    lastIndex.current = Math.max(0, activeIndex);
  }, [activeIndex]);

  const neighbors = useMemo(
    () =>
      activeIndex < 0
        ? []
        : PRELOADED.map((offset) => shown[activeIndex + offset]).filter((p) => p !== undefined),
    [shown, activeIndex],
  );

  const searchName = useCallback((query: string | null) => {
    // Start with the first photo that is found
    lastIndex.current = 0;
    setNameQuery(query);
  }, []);

  const update = useCallback(
    (updates: PhotoUpdate[]) => setLibrary((current) => updatePhotos(current, updates)),
    [],
  );

  /** A change that depends on the photo as it is at that moment. */
  const updateOne = useCallback(
    (id: number, change: (photo: PhotoEntry) => Partial<PhotoUpdate>) =>
      setLibrary((current) => {
        const index = current.indexById.get(id);
        if (index === undefined) return current;
        return updatePhotos(current, [{ ...change(current.photos[index]), id }]);
      }),
    [],
  );

  /** Shows a folder from its first photo; `null` shows none. */
  const show = useCallback((scan: ScanResult | null) => {
    setSourceDir(scan?.source_dir ?? null);
    setLibrary(scan ? createLibrary(scan.photos) : EMPTY_LIBRARY);
    setActiveId(scan?.photos[0]?.id ?? null);
    setFilter("all");
    setNameQuery(null);
  }, []);

  /** Shows the same folder after it was read again, and stays on the same file. */
  const replace = useCallback((next: PhotoEntry[], activePath: string | undefined) => {
    const library = createLibrary(next);
    setLibrary(library);
    // An edited photo gets a new id
    setActiveId((current) =>
      current !== null && library.indexById.has(current)
        ? current
        : (next.find((p) => p.rel_path === activePath)?.id ?? null),
    );
  }, []);

  return {
    sourceDir,
    photos,
    photo: (id: number) => {
      const index = indexById.get(id);
      return index === undefined ? undefined : photos[index];
    },
    counts,
    filter,
    setFilter,
    nameQuery,
    searchName,
    shown,
    activeIndex,
    activePhoto: activeIndex >= 0 ? shown[activeIndex] : null,
    setActiveId,
    neighbors,
    update,
    updateOne,
    show,
    replace,
  };
}

export type PhotoLibrary = ReturnType<typeof useLibrary>;
