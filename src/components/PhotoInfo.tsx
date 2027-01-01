import { useEffect, useState, type ReactNode } from "react";
import { photoDetails } from "../api";
import { locale, useText } from "../i18n";
import type { PhotoDetails, PhotoEntry } from "../types";
import { formatBytes, formatTimestamp } from "../utils";

/** Everything that is known about a photo: the file, and what the camera wrote into it. */
export function PhotoInfo({ photo }: { photo: PhotoEntry }) {
  const t = useText().info;
  const [loaded, setLoaded] = useState<{ id: number; details: PhotoDetails | null } | null>(null);

  useEffect(() => {
    let outdated = false;
    const show = (details: PhotoDetails | null) => {
      if (!outdated) setLoaded({ id: photo.id, details });
    };
    photoDetails(photo.id).then(show, () => show(null));
    return () => {
      outdated = true;
    };
  }, [photo.id]);

  const ready = loaded?.id === photo.id;
  const more = ready ? loaded.details : null;
  const decimal = (n: number, digits: number) =>
    n.toLocaleString(locale(), { maximumFractionDigits: digits });

  const model = photo.camera_model;
  const make = more?.camera_make;
  const camera =
    make && !model?.toLowerCase().startsWith(make.toLowerCase())
      ? [make, model].filter(Boolean).join(" ")
      : model;
  const focalLength =
    photo.focal_length &&
    more?.focal_length_35mm &&
    photo.focal_length !== `${more.focal_length_35mm}mm`
      ? `${photo.focal_length} (${t.fullFrame(more.focal_length_35mm)})`
      : photo.focal_length;
  const bias = more?.exposure_bias;

  const shot: [string, string | null | undefined][] = [
    [t.camera, camera],
    [t.lens, more?.lens_model],
    [t.focalLength, focalLength],
    [t.aperture, photo.aperture],
    [t.shutter, photo.shutter_speed],
    [t.iso, photo.iso?.toString()],
    [t.bias, bias != null ? `${bias > 0 ? "+" : ""}${decimal(bias, 1)} EV` : null],
    [t.program, t.programs[more?.exposure_program ?? 0]],
    [t.metering, t.meterings[more?.metering_mode ?? 0]],
    [t.flash, more?.flash_fired != null ? t.flashFired(more.flash_fired) : null],
    [t.whiteBalance, t.whiteBalances[more?.white_balance ?? -1]],
  ];
  const other: [string, string | null | undefined][] = [
    [t.software, more?.software],
    [t.artist, more?.artist],
    [t.copyright, more?.copyright],
    [
      t.position,
      more?.latitude != null && more.longitude != null
        ? `${more.latitude.toFixed(5)}, ${more.longitude.toFixed(5)}`
        : null,
    ],
    [t.altitude, more?.altitude != null ? `${decimal(more.altitude, 0)} m` : null],
  ];
  const hasShot = shot.some(([, value]) => value);

  return (
    <aside
      aria-label={t.title}
      className="shrink-0 w-72 border-l border-[#1E1E24] bg-[#0D0D10] overflow-y-auto p-4 space-y-5"
    >
      <Group title={t.shot}>
        {shot.map(([label, value]) => value && <Row key={label} label={label}>{value}</Row>)}
        {ready && !hasShot && (
          <p className="text-zinc-400">{loaded.details ? t.nothing : t.unreadable}</p>
        )}
      </Group>

      <Group title={t.file}>
        <Row label={t.name}>{photo.file_name}</Row>
        <Row label={t.type}>{photo.format === "heif" ? "HEIC / HEIF" : "JPEG"}</Row>
        <Row label={t.size}>{formatBytes(photo.size_bytes)}</Row>
        {photo.width && photo.height && (
          <Row label={t.dimensions}>
            {photo.width} × {photo.height} ({decimal((photo.width * photo.height) / 1e6, 1)} MP)
          </Row>
        )}
        {photo.captured_ms !== null && (
          <Row label={t.taken}>{formatTimestamp(photo.captured_ms, true)}</Row>
        )}
        <Row label={t.modified}>{formatTimestamp(photo.modified_ms, true)}</Row>
        {more && <Row label={t.location}>{more.path}</Row>}
      </Group>

      {other.some(([, value]) => value) && (
        <Group title={t.other}>
          {other.map(([label, value]) => value && <Row key={label} label={label}>{value}</Row>)}
        </Group>
      )}
    </aside>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="space-y-2 text-xs">
      <h2 className="text-sm font-medium text-zinc-100">{title}</h2>
      <dl className="space-y-1.5">{children}</dl>
    </section>
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex gap-3">
      <dt className="w-24 shrink-0 text-zinc-400">{label}</dt>
      <dd className="min-w-0 flex-1 text-zinc-100 wrap-anywhere select-text">{children}</dd>
    </div>
  );
}
