use crate::model::{PhotoEntry, PhotoFormat};
use chrono::{Local, NaiveDateTime};
use exif::{Exif, In, Reader, Tag, Value};
use serde::Serialize;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct ExifSummary {
    pub captured_ms: Option<i64>,
    pub camera_model: Option<String>,
    pub lens_model: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub orientation: u16,
    pub iso: Option<u32>,
    pub shutter_speed: Option<String>,
    pub aperture: Option<String>,
    pub focal_length: Option<String>,
}

impl ExifSummary {
    /// What an earlier scan read from the same file.
    pub(crate) fn of(photo: &PhotoEntry) -> Self {
        Self {
            captured_ms: photo.captured_ms,
            camera_model: photo.camera_model.clone(),
            lens_model: photo.lens_model.clone(),
            width: photo.width,
            height: photo.height,
            orientation: photo.orientation,
            iso: photo.iso,
            shutter_speed: photo.shutter_speed.clone(),
            aperture: photo.aperture.clone(),
            focal_length: photo.focal_length.clone(),
        }
    }
}

/// Reads EXIF metadata quickly without decoding image pixels.
/// Works natively on both JPEG and HEIF/HEIC (ISOBMFF) via `kamadak-exif`.
pub fn read_exif_summary(path: &Path, format: PhotoFormat) -> ExifSummary {
    let mut summary = ExifSummary {
        orientation: 1,
        ..Default::default()
    };

    let Ok(file) = File::open(path) else {
        return summary;
    };
    let mut reader = BufReader::new(file);

    if let Ok(exif_data) = Reader::new().read_from_container(&mut reader) {
        // Capture timestamp: DateTimeOriginal -> DateTimeDigitized -> DateTime
        for tag in [Tag::DateTimeOriginal, Tag::DateTimeDigitized, Tag::DateTime] {
            if let Some(field) = exif_data.get_field(tag, In::PRIMARY) {
                let raw = field.display_value().to_string();
                if let Some(ms) = parse_exif_datetime(&raw) {
                    summary.captured_ms = Some(ms);
                    break;
                }
            }
        }

        if let Some(field) = exif_data.get_field(Tag::Model, In::PRIMARY) {
            let model = clean_exif_str(&field.display_value().to_string());
            if !model.is_empty() {
                summary.camera_model = Some(model);
            }
        }

        if let Some(field) = exif_data.get_field(Tag::LensModel, In::PRIMARY) {
            let lens = clean_exif_str(&field.display_value().to_string());
            if !lens.is_empty() {
                summary.lens_model = Some(lens);
            }
        }

        if let Some(field) = exif_data.get_field(Tag::Orientation, In::PRIMARY)
            && let Some(v) = field.value.get_uint(0)
            && (1..=8).contains(&v)
        {
            summary.orientation = v as u16;
        }

        if let Some(field) = exif_data.get_field(Tag::PixelXDimension, In::PRIMARY) {
            summary.width = field.value.get_uint(0);
        }
        if let Some(field) = exif_data.get_field(Tag::PixelYDimension, In::PRIMARY) {
            summary.height = field.value.get_uint(0);
        }

        if let Some(field) = exif_data.get_field(Tag::PhotographicSensitivity, In::PRIMARY) {
            summary.iso = field.value.get_uint(0);
        }

        if let Some(field) = exif_data.get_field(Tag::ExposureTime, In::PRIMARY) {
            summary.shutter_speed = Some(format_exposure(&field.value));
        }

        if let Some(field) = exif_data.get_field(Tag::FNumber, In::PRIMARY) {
            summary.aperture = Some(format_fnumber(&field.value));
        }

        if let Some(field) = exif_data.get_field(Tag::FocalLength, In::PRIMARY) {
            summary.focal_length = Some(format_focal_length(&field.value));
        }
    }

    // Fallback for JPEG dimensions by reading SOF marker header (< 64KB scan, no pixel decode)
    if (summary.width.is_none() || summary.height.is_none())
        && format == PhotoFormat::Jpeg
        && let Some((w, h)) = read_jpeg_dimensions(path)
    {
        summary.width = Some(w);
        summary.height = Some(h);
    }

    // Swap display dimensions if EXIF orientation rotates 90/270 degrees
    if matches!(summary.orientation, 5..=8) {
        std::mem::swap(&mut summary.width, &mut summary.height);
    }

    summary
}

/// What the camera wrote about a photo beyond the `ExifSummary`. Read for one photo at a time, when
/// somebody looks at it. Codes are those of the EXIF standard.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PhotoDetails {
    pub camera_make: Option<String>,
    pub lens_model: Option<String>,
    pub focal_length_35mm: Option<u32>,
    pub exposure_bias: Option<f64>,
    pub exposure_program: Option<u32>,
    pub metering_mode: Option<u32>,
    pub flash_fired: Option<bool>,
    /// 0 is automatic, 1 is manual
    pub white_balance: Option<u32>,
    pub software: Option<String>,
    pub artist: Option<String>,
    pub copyright: Option<String>,
    /// Degrees; negative values are south and west
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    /// Metres above the sea
    pub altitude: Option<f64>,
}

/// A photo without EXIF data has no details, which is not an error.
pub fn read_photo_details(path: &Path) -> std::io::Result<PhotoDetails> {
    let mut reader = BufReader::new(File::open(path)?);
    Ok(Reader::new()
        .read_from_container(&mut reader)
        .map(|exif| details_of(&exif))
        .unwrap_or_default())
}

fn details_of(exif: &Exif) -> PhotoDetails {
    let value = |tag| exif.get_field(tag, In::PRIMARY).map(|field| &field.value);
    let code = |tag| value(tag)?.get_uint(0);
    let text = |tag| {
        let Value::Ascii(lines) = value(tag)? else {
            return None;
        };
        // Cameras fill unused fields with zeros or spaces
        let text = String::from_utf8_lossy(lines.first()?);
        let text = text.trim_matches(|c: char| c.is_whitespace() || c == '\0');
        (!text.is_empty()).then(|| text.to_string())
    };
    let numbers = |tag| -> Option<Vec<f64>> {
        let numbers: Vec<f64> = match value(tag)? {
            Value::Rational(v) => v.iter().map(|r| r.to_f64()).collect(),
            Value::SRational(v) => v.iter().map(|r| r.to_f64()).collect(),
            _ => return None,
        };
        // Zero divided by zero means "unknown"
        (!numbers.is_empty() && numbers.iter().all(|n| n.is_finite())).then_some(numbers)
    };
    let degrees = |tag, reference, negative: &str, limit: f64| {
        let parts = numbers(tag)?;
        let [d, m, s] = parts[..] else { return None };
        let degrees = d + m / 60.0 + s / 3600.0;
        let sign = if text(reference)?.eq_ignore_ascii_case(negative) {
            -1.0
        } else {
            1.0
        };
        (degrees <= limit).then_some(sign * degrees)
    };
    let position = degrees(Tag::GPSLatitude, Tag::GPSLatitudeRef, "S", 90.0).zip(degrees(
        Tag::GPSLongitude,
        Tag::GPSLongitudeRef,
        "W",
        180.0,
    ));
    let below_sea =
        matches!(value(Tag::GPSAltitudeRef), Some(Value::Byte(v)) if v.first() == Some(&1));

    PhotoDetails {
        camera_make: text(Tag::Make),
        lens_model: text(Tag::LensModel),
        focal_length_35mm: code(Tag::FocalLengthIn35mmFilm).filter(|&mm| mm > 0),
        exposure_bias: numbers(Tag::ExposureBiasValue).map(|v| v[0]),
        exposure_program: code(Tag::ExposureProgram),
        metering_mode: code(Tag::MeteringMode),
        flash_fired: code(Tag::Flash).map(|bits| bits & 1 == 1),
        white_balance: code(Tag::WhiteBalance),
        software: text(Tag::Software),
        artist: text(Tag::Artist),
        copyright: text(Tag::Copyright),
        latitude: position.map(|(latitude, _)| latitude),
        longitude: position.map(|(_, longitude)| longitude),
        altitude: position
            .and(numbers(Tag::GPSAltitude))
            .map(|v| if below_sea { -v[0] } else { v[0] }),
    }
}

/// EXIF orientation (1..=8) of a JPEG in memory; 1 when it has none.
#[cfg(target_os = "macos")]
pub(crate) fn jpeg_orientation(jpeg: &[u8]) -> u16 {
    Reader::new()
        .read_from_container(&mut std::io::Cursor::new(jpeg))
        .ok()
        .and_then(|exif| {
            exif.get_field(Tag::Orientation, In::PRIMARY)?
                .value
                .get_uint(0)
        })
        .filter(|v| (1..=8).contains(v))
        .map_or(1, |v| v as u16)
}

/// Extracts an embedded EXIF JPEG thumbnail (IFD1) if present — takes <0.1ms and makes
/// browsing tens of thousands of camera JPEGs instantaneous.
pub fn extract_embedded_exif_thumbnail(path: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(path).ok()?;
    let mut header = vec![0u8; 131_072]; // first 128 KB usually contains APP1 EXIF + thumbnail
    let n = file.read(&mut header).ok()?;
    header.truncate(n);

    // Must start with JPEG SOI (FF D8)
    if header.len() < 4 || header[0] != 0xFF || header[1] != 0xD8 {
        return None;
    }

    // Walk JPEG markers to locate APP1 "Exif\0\0"
    let mut pos = 2usize;
    while pos + 4 <= header.len() {
        if header[pos] != 0xFF {
            break;
        }
        let marker = header[pos + 1];
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        let seg_len = u16::from_be_bytes([header[pos + 2], header[pos + 3]]) as usize;
        if seg_len < 2 || pos + 2 + seg_len > header.len() {
            break;
        }
        if marker == 0xE1 && seg_len > 8 && &header[pos + 4..pos + 10] == b"Exif\0\0" {
            let tiff = &header[pos + 10..pos + 2 + seg_len];
            // Search inside EXIF APP1 payload for embedded JPEG SOI..EOI thumbnail
            if let Some(soi_rel) = find_bytes(tiff, &[0xFF, 0xD8, 0xFF]) {
                let slice = &tiff[soi_rel..];
                if let Some(eoi_rel) = find_bytes(slice, &[0xFF, 0xD9]) {
                    let thumb = &slice[..eoi_rel + 2];
                    if thumb.len() >= 1024 {
                        return Some(thumb.to_vec());
                    }
                }
            }
        }
        pos += 2 + seg_len;
    }
    None
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn read_jpeg_dimensions(path: &Path) -> Option<(u32, u32)> {
    let mut file = File::open(path).ok()?;
    let mut buf = [0u8; 2];
    file.read_exact(&mut buf).ok()?;
    if buf != [0xFF, 0xD8] {
        return None;
    }

    loop {
        let mut marker = [0u8; 2];
        if file.read_exact(&mut marker).is_err() {
            return None;
        }
        while marker[0] != 0xFF {
            marker[0] = marker[1];
            let mut next = [0u8; 1];
            if file.read_exact(&mut next).is_err() {
                return None;
            }
            marker[1] = next[0];
        }
        while marker[1] == 0xFF {
            let mut next = [0u8; 1];
            if file.read_exact(&mut next).is_err() {
                return None;
            }
            marker[1] = next[0];
        }

        let m = marker[1];
        if m == 0xD9 || m == 0xDA {
            return None;
        }
        let mut len_bytes = [0u8; 2];
        file.read_exact(&mut len_bytes).ok()?;
        let seg_len = u16::from_be_bytes(len_bytes) as i64;
        if seg_len < 2 {
            return None;
        }

        // SOF0..SOF3, SOF5..SOF7, SOF9..SOF11, SOF13..SOF15
        let is_sof = matches!(
            m,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if is_sof {
            let mut sof = [0u8; 5];
            file.read_exact(&mut sof).ok()?;
            let height = u16::from_be_bytes([sof[1], sof[2]]) as u32;
            let width = u16::from_be_bytes([sof[3], sof[4]]) as u32;
            return Some((width, height));
        } else {
            file.seek(SeekFrom::Current(seg_len - 2)).ok()?;
        }
    }
}

fn clean_exif_str(raw: &str) -> String {
    raw.trim().trim_matches('"').trim().to_string()
}

fn parse_exif_datetime(raw: &str) -> Option<i64> {
    let cleaned = raw.trim().trim_matches('"').trim();
    for fmt in [
        "%Y-%m-%d %H:%M:%S",
        "%Y:%m:%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S",
    ] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(cleaned, fmt) {
            // EXIF stores the local time of the camera without a zone. Read as local time it is
            // shown as taken and sorts correctly next to file modification times.
            let ms = dt
                .and_local_timezone(Local)
                .earliest()
                .map_or_else(|| dt.and_utc().timestamp_millis(), |t| t.timestamp_millis());
            return Some(ms);
        }
    }
    None
}

fn format_exposure(val: &Value) -> String {
    if let Value::Rational(ref v) = *val
        && let Some(r) = v.first()
    {
        if r.num == 0 || r.denom == 0 {
            return String::new();
        }
        let secs = r.to_f64();
        if secs >= 1.0 {
            return format!("{:.1}s", secs);
        }
        let inv = (1.0 / secs).round() as u64;
        return format!("1/{inv}s");
    }
    String::new()
}

fn format_fnumber(val: &Value) -> String {
    if let Value::Rational(ref v) = *val
        && let Some(r) = v.first()
        && r.denom != 0
    {
        return format!("f/{:.1}", r.to_f64());
    }
    String::new()
}

fn format_focal_length(val: &Value) -> String {
    if let Value::Rational(ref v) = *val
        && let Some(r) = v.first()
        && r.denom != 0
    {
        return format!("{}mm", r.to_f64().round() as u32);
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Timelike};

    /// A JPEG that holds nothing but these fields.
    fn jpeg_with(fields: &[(Tag, Value)]) -> tempfile::NamedTempFile {
        let fields: Vec<exif::Field> = fields
            .iter()
            .map(|(tag, value)| exif::Field {
                tag: *tag,
                ifd_num: In::PRIMARY,
                value: value.clone(),
            })
            .collect();
        let mut writer = exif::experimental::Writer::new();
        fields.iter().for_each(|field| writer.push_field(field));
        let mut tiff = std::io::Cursor::new(Vec::new());
        writer.write(&mut tiff, false).unwrap();
        let tiff = tiff.into_inner();

        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        jpeg.extend((tiff.len() as u16 + 8).to_be_bytes());
        jpeg.extend(b"Exif\0\0");
        jpeg.extend(tiff);
        jpeg.extend([0xFF, 0xD9]);
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), jpeg).unwrap();
        file
    }

    fn rationals<const N: usize>(values: [(u32, u32); N]) -> Value {
        Value::Rational(
            values
                .map(|(num, denom)| exif::Rational { num, denom })
                .into(),
        )
    }

    fn ascii(text: &str) -> Value {
        Value::Ascii(vec![text.as_bytes().to_vec()])
    }

    #[test]
    fn details_are_read_as_the_camera_wrote_them() {
        let file = jpeg_with(&[
            (Tag::Make, ascii("SONY  ")),
            (Tag::Artist, ascii("    ")),
            (Tag::ExposureProgram, Value::Short(vec![1])),
            (Tag::Flash, Value::Short(vec![16])),
            (Tag::FocalLengthIn35mmFilm, Value::Short(vec![0])),
            (
                Tag::ExposureBiasValue,
                Value::SRational(vec![exif::SRational { num: -7, denom: 10 }]),
            ),
            (Tag::GPSLatitudeRef, ascii("S")),
            (Tag::GPSLatitude, rationals([(8, 1), (30, 1), (0, 1)])),
            (Tag::GPSLongitudeRef, ascii("E")),
            (Tag::GPSLongitude, rationals([(115, 1), (15, 1), (36, 1)])),
        ]);
        let details = read_photo_details(file.path()).unwrap();
        let expected = PhotoDetails {
            camera_make: Some("SONY".into()),
            exposure_program: Some(1),
            flash_fired: Some(false),
            exposure_bias: Some(-0.7),
            latitude: Some(-8.5),
            longitude: Some(115.26),
            ..Default::default()
        };
        assert_eq!(details, expected);
    }

    #[test]
    fn an_unknown_position_is_not_shown_as_a_place() {
        let file = jpeg_with(&[
            (Tag::GPSLatitudeRef, ascii("N")),
            (Tag::GPSLatitude, rationals([(0, 0), (0, 0), (0, 0)])),
            (Tag::GPSLongitudeRef, ascii("E")),
            (Tag::GPSLongitude, rationals([(115, 1), (15, 1), (36, 1)])),
        ]);
        let details = read_photo_details(file.path()).unwrap();
        assert_eq!(details, PhotoDetails::default());
    }

    #[test]
    fn a_photo_without_exif_has_no_details_but_a_missing_one_is_an_error() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), [0xFF, 0xD8, 0xFF, 0xD9]).unwrap();
        let details = read_photo_details(file.path()).unwrap();
        assert_eq!(details, PhotoDetails::default());
        assert!(read_photo_details(&file.path().join("gone.jpg")).is_err());
    }

    #[test]
    fn capture_time_is_shown_as_the_camera_recorded_it() {
        let ms = parse_exif_datetime("2026:12:20 10:15:30").unwrap();
        let shown = Local.timestamp_millis_opt(ms).unwrap();
        assert_eq!((shown.hour(), shown.minute(), shown.second()), (10, 15, 30));
    }
}
