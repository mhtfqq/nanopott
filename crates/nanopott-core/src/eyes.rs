//! Tells open from shut eyes with open-closed-eye-0001 of the Open Model Zoo.

use crate::error::Result;
use crate::faces::Face;
use crate::network::Network;
use image::{Rgb, RgbImage};
use std::sync::LazyLock;

const MODEL: &[u8] = include_bytes!("../models/open-closed-eye-0001.onnx");
const INPUT: usize = 32;
const MEAN: f32 = 127.0;
const SCALE: f32 = 255.0;

/// A single picture of an eye is often read wrong, the mean of many seldom. Sides of the pictures
/// and how far they are moved down, as parts of the distance between the eyes.
const SIDES: [f32; 3] = [0.9, 1.1, 1.3];
const SHIFTS: [f32; 3] = [-0.08, 0.0, 0.08];
/// Smaller eyes, in pixels between them, have too little detail to say anything.
const MIN_DISTANCE: f32 = 16.0;
/// Eyes closer together than this part of the face width: seen from the side, or no face at all.
const MIN_DISTANCE_IN_FACE: f32 = 0.2;

/// Below this the eyes are more likely shut than open.
const SHUT: f32 = 0.0;
/// Narrow eyes can be read as shut in every photo. Shut ones differ from the open ones of the
/// same person by more than this.
const CLEAR_DIFFERENCE: f32 = 6.0;

/// Has to come with every copy of the model.
pub const MODEL_LICENSE: &str = include_str!("../models/open-closed-eye-0001.LICENSE");

/// Whether eyes are shut, compared with the `most_open` ones of similar photos. Looking down
/// counts as shut too: the lids hide the eyes.
pub fn are_shut(openness: f32, most_open: f32) -> bool {
    openness < SHUT && most_open > SHUT && most_open - openness >= CLEAR_DIFFERENCE
}

/// How open the eyes of a face are: above zero more likely open, below zero more likely shut
/// (log odds, the mean of both eyes). `None` when that cannot be read.
pub fn openness(img: &RgbImage, face: &Face) -> Option<f32> {
    static READER: LazyLock<Option<Network>> =
        LazyLock::new(|| Network::load(MODEL, [1, 3, INPUT, INPUT]).ok());
    let reader = READER.as_ref()?;
    let distance = face.eye_distance();
    if distance < MIN_DISTANCE.max(face.width * MIN_DISTANCE_IN_FACE) {
        return None;
    }
    let mut sum = 0.0;
    for eye in [0, 1] {
        for side in SIDES {
            for shift in SHIFTS {
                let cut = cut_eye(img, face, eye, side, shift)?;
                for mirrored in [false, true] {
                    sum += read(reader, &cut, mirrored).ok()?;
                }
            }
        }
    }
    Some(sum / (2 * SIDES.len() * SHIFTS.len() * 2) as f32)
}

fn read(reader: &Network, eye: &RgbImage, mirrored: bool) -> Result<f32> {
    let plane = INPUT * INPUT;
    let mut input = vec![0f32; 3 * plane];
    for (x, y, px) in eye.enumerate_pixels() {
        let (x, y) = (x as usize, y as usize);
        let column = if mirrored { INPUT - 1 - x } else { x };
        for (channel, value) in px.0.iter().rev().enumerate() {
            input[channel * plane + y * INPUT + column] = (f32::from(*value) - MEAN) / SCALE;
        }
    }
    let out = reader.run(&input)?;
    // The second value means open: the demo program of the model and real photos agree on that,
    // its documentation is wrong
    let [shut, open] = [0, 1].map(|i| out[0][i].max(1e-9).ln());
    Ok(open - shut)
}

/// Cuts out a square around an eye, with the line through both eyes made level. `side` and
/// `shift` are parts of the distance between the eyes. `None` when the square leaves the picture.
fn cut_eye(img: &RgbImage, face: &Face, eye: usize, side: f32, shift: f32) -> Option<RgbImage> {
    let [[ax, ay], [bx, by]] = face.eyes;
    let distance = face.eye_distance();
    let side = distance * side;
    let (cos, sin) = ((bx - ax) / distance, (by - ay) / distance);
    let down = distance * shift;
    let (cx, cy) = (
        face.eyes[eye][0] - down * sin,
        face.eyes[eye][1] + down * cos,
    );
    let reach = side / 2.0 * (cos.abs() + sin.abs());
    let (w, h) = (img.width() as f32, img.height() as f32);
    if cx < reach || cy < reach || cx + reach >= w || cy + reach >= h {
        return None;
    }
    // Every pixel is the mean of a small grid, which shrinks large eyes without noise
    let step = side / INPUT as f32;
    let grid = (step.ceil() as usize).clamp(1, 24);
    let at = |p: u32, g: usize| (p as f32 + (g as f32 + 0.5) / grid as f32) * step - side / 2.0;
    Some(RgbImage::from_fn(INPUT as u32, INPUT as u32, |px, py| {
        let mut sum = [0f32; 3];
        for gy in 0..grid {
            for gx in 0..grid {
                let (dx, dy) = (at(px, gx), at(py, gy));
                let sample = bilinear(img, cx + dx * cos - dy * sin, cy + dx * sin + dy * cos);
                sum.iter_mut().zip(sample).for_each(|(s, v)| *s += v);
            }
        }
        Rgb(sum.map(|s| (s / (grid * grid) as f32).round() as u8))
    }))
}

fn bilinear(img: &RgbImage, x: f32, y: f32) -> [f32; 3] {
    let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
    let (x0, y0) = (x as u32, y as u32);
    let (x1, y1) = (
        (x0 + 1).min(img.width() - 1),
        (y0 + 1).min(img.height() - 1),
    );
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| img.get_pixel(x, y).0);
    std::array::from_fn(|c| {
        let [a, b, d, e] = corners.map(|px| f32::from(px[c]));
        let (top, bottom) = (a * (1.0 - fx) + b * fx, d * (1.0 - fx) + e * fx);
        top * (1.0 - fy) + bottom * fy
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawn_face::{drawn_face, drawn_face_with_shut_eyes};
    use crate::faces::FaceFinder;

    fn read(img: &RgbImage) -> Option<f32> {
        let face = FaceFinder::default().find(img, 0.5).unwrap()[0];
        openness(img, &face)
    }

    #[test]
    fn open_and_shut_eyes_are_told_apart() {
        let open = read(&drawn_face(640, 448, 320.0, 230.0, 110.0)).unwrap();
        let shut = read(&drawn_face_with_shut_eyes(640, 448, 320.0, 230.0, 110.0)).unwrap();
        assert!(are_shut(shut, open), "{shut} {open}");
        assert!(!are_shut(open, shut));
    }

    #[test]
    fn nothing_is_claimed_about_eyes_that_cannot_be_read() {
        let img = drawn_face(640, 448, 400.0, 230.0, 110.0);
        let face = FaceFinder::default().find(&img, 0.5).unwrap()[0];
        assert!(openness(&img, &face).is_some());
        // An eye at the edge of the picture is not complete
        let cut = image::imageops::crop_imm(&img, 360, 0, 280, 448).to_image();
        let moved = Face {
            eyes: face.eyes.map(|[x, y]| [x - 360.0, y]),
            ..face
        };
        assert_eq!(openness(&cut, &moved), None);
        // Too small, and a face from the side
        let small = image::imageops::thumbnail(&img, 128, 90);
        assert_eq!(openness(&small, &face.scaled(0.2)), None);
        let wide = Face {
            width: face.eye_distance() * 6.0,
            ..face
        };
        assert_eq!(openness(&img, &wide), None);
    }

    #[test]
    fn eyes_are_shut_only_when_others_are_clearly_open() {
        assert!(are_shut(-4.0, 9.0));
        // Narrow eyes, the same in every photo
        assert!(!are_shut(-2.0, -1.0));
        assert!(!are_shut(-12.0, -3.0));
        assert!(!are_shut(-1.0, 3.0));
        assert!(!are_shut(2.0, 15.0));
    }
}
