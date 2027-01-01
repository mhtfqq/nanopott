//! Large preview pictures that cameras store behind the photo ("Multi-Picture Format", CIPA
//! DC-007). Sony for example adds a 1440 or 1616 px JPEG made from the same exposure. Reading
//! only that one is about ten times less work than decoding the photo.

use crate::decoder::decode_jpeg_bytes_fast;
use image::DynamicImage;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// EXIF and maker notes come first, so the index usually starts after about 100 KB.
const HEAD_BYTES: u64 = 192 * 1024;
const MAX_PREVIEW_BYTES: u32 = 16 * 1024 * 1024;

const TAG_ENTRIES: u16 = 0xB002;
const ENTRY_BYTES: usize = 16;
const LARGE_THUMBNAIL_CLASSES: [u32; 2] = [0x01_0001, 0x01_0002];

struct Picture {
    class: u32,
    size: u32,
    offset: u64,
}

struct Head {
    photo_size: (u32, u32),
    pictures: Vec<Picture>,
}

/// The smallest stored preview with at least `min_edge` pixels on its longest side, not rotated
/// yet. `None` whenever anything looks odd: the caller then decodes the photo itself.
pub(crate) fn large_preview(path: &Path, min_edge: u32) -> Option<DynamicImage> {
    let mut file = File::open(path).ok()?;
    let mut head = Vec::with_capacity(HEAD_BYTES as usize);
    file.by_ref().take(HEAD_BYTES).read_to_end(&mut head).ok()?;
    let head = parse_head(&head)?;

    // An editor that saved new pixels but copied the old index would leave a stale preview.
    // The photo then no longer ends exactly where the index says.
    let (photo, others) = head.pictures.split_first()?;
    let mut end = [0u8; 2];
    file.seek(SeekFrom::Start(u64::from(photo.size).checked_sub(2)?))
        .ok()?;
    file.read_exact(&mut end).ok()?;
    if photo.offset != 0 || end != [0xFF, 0xD9] {
        return None;
    }

    let mut previews: Vec<&Picture> = others
        .iter()
        .filter(|p| LARGE_THUMBNAIL_CLASSES.contains(&p.class))
        .filter(|p| p.size <= MAX_PREVIEW_BYTES && p.offset >= u64::from(photo.size))
        .collect();
    previews.sort_by_key(|p| p.size);

    previews.into_iter().find_map(|p| {
        file.seek(SeekFrom::Start(p.offset)).ok()?;
        let mut jpeg = vec![0u8; p.size as usize];
        file.read_exact(&mut jpeg).ok()?;
        if !jpeg.starts_with(&[0xFF, 0xD8]) {
            return None;
        }
        let img = decode_jpeg_bytes_fast(&jpeg).ok()?;
        let size = (img.width(), img.height());
        (size.0.max(size.1) >= min_edge && same_shape(size, head.photo_size)).then_some(img)
    })
}

/// Rejects previews with black bars and previews of a photo that was cropped later.
fn same_shape(preview: (u32, u32), photo: (u32, u32)) -> bool {
    let (w, h) = (f64::from(preview.0), f64::from(preview.1));
    let (pw, ph) = (f64::from(photo.0), f64::from(photo.1));
    if pw >= ph {
        (w * ph / pw - h).abs() <= 1.5
    } else {
        (h * pw / ph - w).abs() <= 1.5
    }
}

/// Walks the JPEG segments up to the picture size, which follows all metadata.
fn parse_head(bytes: &[u8]) -> Option<Head> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut pictures = Vec::new();
    let mut at = 2usize;
    loop {
        let &[0xFF, marker, len_hi, len_lo] = bytes.get(at..at + 4)? else {
            return None;
        };
        let len = usize::from(u16::from_be_bytes([len_hi, len_lo]));
        let body = bytes.get(at + 4..at + 2 + len)?;
        match marker {
            0xE2 if body.starts_with(b"MPF\0") && pictures.is_empty() => {
                pictures = parse_index(&body[4..], (at + 8) as u64)?;
            }
            0xC0..=0xC2 => {
                let size = |i: usize| {
                    Some(u32::from(u16::from_be_bytes([
                        *body.get(i)?,
                        *body.get(i + 1)?,
                    ])))
                };
                let (height, width) = (size(1)?, size(3)?);
                return (width > 0 && height > 0 && pictures.len() > 1).then_some(Head {
                    photo_size: (width, height),
                    pictures,
                });
            }
            0xD8..=0xDA => return None,
            _ => {}
        }
        at += 2 + len;
    }
}

/// Reads the picture list. Offsets count from `base`, the start of the index in the file, except
/// for the photo itself, which is stored as 0.
fn parse_index(tiff: &[u8], base: u64) -> Option<Vec<Picture>> {
    let little = match tiff.get(..4)? {
        b"II*\0" => true,
        b"MM\0*" => false,
        _ => return None,
    };
    let u16_at = |i: usize| {
        let b = tiff.get(i..i.checked_add(2)?)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let u32_at = |i: usize| {
        let b = tiff.get(i..i.checked_add(4)?)?.try_into().ok()?;
        Some(if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };

    let ifd = u32_at(4)? as usize;
    let fields = usize::from(u16_at(ifd)?);
    let field = (0..fields)
        .map(|i| ifd + 2 + i * 12)
        .find(|&f| u16_at(f) == Some(TAG_ENTRIES))?;
    let count = u32_at(field + 4)? as usize / ENTRY_BYTES;
    let list = u32_at(field + 8)? as usize;
    (0..count)
        .map(|i| {
            let entry = list.checked_add(i.checked_mul(ENTRY_BYTES)?)?;
            let offset = u64::from(u32_at(entry + 8)?);
            Some(Picture {
                class: u32_at(entry)? & 0xFF_FFFF,
                size: u32_at(entry + 4)?,
                offset: if offset == 0 { 0 } else { base + offset },
            })
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::encode_proxy_jpeg;
    use image::{DynamicImage, Rgb, RgbImage};
    use std::fs;
    use tempfile::tempdir;

    pub(crate) fn plain(width: u32, height: u32, color: [u8; 3]) -> Vec<u8> {
        let img = RgbImage::from_pixel(width, height, Rgb(color));
        encode_proxy_jpeg(&DynamicImage::ImageRgb8(img), 90).unwrap()
    }

    /// Puts `preview` behind `photo` the way cameras do.
    pub(crate) fn with_preview(photo: &[u8], preview: &[u8]) -> Vec<u8> {
        const INDEX: usize = 8 + 2 + 12 + 4 + 2 * ENTRY_BYTES;
        let segment = 4 + 4 + INDEX;
        let photo_size = (photo.len() + segment) as u32;
        let mut out = vec![0xFF, 0xD8, 0xFF, 0xE2];
        out.extend(((2 + 4 + INDEX) as u16).to_be_bytes());
        out.extend(b"MPF\0II*\0");
        out.extend(8u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(TAG_ENTRIES.to_le_bytes());
        out.extend(7u16.to_le_bytes());
        out.extend((2 * ENTRY_BYTES as u32).to_le_bytes());
        out.extend(26u32.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        for (class, size, offset) in [
            (0x2003_0000, photo_size, 0),
            (0x4001_0002, preview.len() as u32, photo_size - 10),
        ] {
            for value in [class, size, offset, 0u32] {
                out.extend(value.to_le_bytes());
            }
        }
        out.extend(&photo[2..]);
        assert_eq!(out.len(), photo_size as usize);
        out.extend(preview);
        out
    }

    #[test]
    fn finds_the_preview_only_when_it_is_large_enough_and_belongs_to_the_photo() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("a.jpg");
        let photo = plain(1200, 800, [200, 30, 30]);
        let preview = plain(600, 400, [30, 30, 200]);

        let good = with_preview(&photo, &preview);
        fs::write(&path, &good).unwrap();
        let found = large_preview(&path, 600).unwrap();
        assert_eq!((found.width(), found.height()), (600, 400));
        assert!(large_preview(&path, 601).is_none(), "too small");

        // Cropped photo with the old preview
        fs::write(&path, with_preview(&plain(800, 800, [9, 9, 9]), &preview)).unwrap();
        assert!(large_preview(&path, 600).is_none());

        // New pixels under the old index: the photo ends somewhere else
        let mut edited = good[..70].to_vec();
        edited.extend(&plain(1200, 800, [1, 250, 90])[2..]);
        edited.extend([0u8; 7]);
        edited.extend(&preview);
        fs::write(&path, &edited).unwrap();
        assert!(large_preview(&path, 600).is_none());

        fs::write(&path, &photo).unwrap();
        assert!(large_preview(&path, 600).is_none(), "no index");
    }

    #[test]
    fn damaged_files_never_panic() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("a.jpg");
        let good = with_preview(&plain(120, 80, [1, 2, 3]), &plain(60, 40, [1, 2, 3]));
        for len in (0..good.len()).step_by(11) {
            fs::write(&path, &good[..len]).unwrap();
            let _ = large_preview(&path, 60);
        }
        for i in 0..90 {
            for value in [0x00, 0x7F, 0xFF] {
                let mut bad = good.clone();
                bad[i] = value;
                fs::write(&path, &bad).unwrap();
                let _ = large_preview(&path, 60);
            }
        }
    }
}
