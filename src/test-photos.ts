import type { PhotoEntry } from "./types";

/** A photo for tests; give only what matters to the test. */
export function testPhoto(id: number, changes: Partial<PhotoEntry> = {}): PhotoEntry {
  return {
    id,
    file_name: `P${id}.jpg`,
    rel_path: `P${id}.jpg`,
    format: "jpeg",
    size_bytes: 1000,
    modified_ms: 0,
    captured_ms: null,
    camera_model: null,
    width: null,
    height: null,
    iso: null,
    shutter_speed: null,
    aperture: null,
    focal_length: null,
    sharpness: null,
    judged_by_face: false,
    eyes_shut: false,
    highlight_clip_pct: null,
    burst_group_id: null,
    is_burst_best: false,
    duplicate_group_id: null,
    is_duplicate_secondary: false,
    culling: "unreviewed",
    copied_to_output: false,
    ...changes,
  };
}
