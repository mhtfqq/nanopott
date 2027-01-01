//! Tells open from closed eyes with open-closed-eye-0001 of the Open Model Zoo.

use anyhow::Result;
use image::RgbImage;
use nanopott_core::faces::Face;
use nanopott_core::network::Network;

const MODEL: &[u8] = include_bytes!("../models/open-closed-eye-0001.onnx");
pub const EYE_INPUT: usize = 32;
const MEAN: f32 = 127.0;
const SCALE: f32 = 255.0;

pub struct EyeReader(Network);

impl EyeReader {
    pub fn new() -> Result<Self> {
        Ok(Self(Network::load(MODEL, [1, 3, EYE_INPUT, EYE_INPUT])?))
    }

    /// How sure the model is that the eye is open, from 0 to 1. This is its second output: the
    /// demo program of the model and real photos agree on that, its documentation is wrong.
    pub fn openness(&self, eye: &RgbImage) -> Result<f32> {
        let plane = EYE_INPUT * EYE_INPUT;
        let mut input = vec![0f32; 3 * plane];
        for (i, px) in eye.pixels().enumerate() {
            for (channel, value) in px.0.iter().rev().enumerate() {
                input[channel * plane + i] = (f32::from(*value) - MEAN) / SCALE;
            }
        }
        let out = self.0.run(&input)?;
        Ok(out[0][1])
    }
}

/// Distance between the eyes in pixels.
pub fn eye_distance(face: &Face) -> f32 {
    let [[ax, ay], [bx, by]] = face.eyes;
    (bx - ax).hypot(by - ay)
}

/// Cuts out a square around an eye, with the line through both eyes made level. The side is
/// `part` of the distance between the eyes. `None` when the square leaves the picture.
pub fn cut_eye(img: &RgbImage, face: &Face, eye: usize, part: f32) -> Option<RgbImage> {
    let [[ax, ay], [bx, by]] = face.eyes;
    let distance = eye_distance(face);
    let side = distance * part;
    let (cos, sin) = ((bx - ax) / distance, (by - ay) / distance);
    let [cx, cy] = face.eyes[eye];
    let reach = side * 0.75;
    let (w, h) = (img.width() as f32, img.height() as f32);
    if cx < reach || cy < reach || cx + reach >= w || cy + reach >= h {
        return None;
    }
    // Every pixel is the mean of a small grid, which shrinks large eyes without noise
    let step = side / EYE_INPUT as f32;
    let grid = (step.ceil() as usize).clamp(1, 24);
    Some(RgbImage::from_fn(
        EYE_INPUT as u32,
        EYE_INPUT as u32,
        |px, py| {
            let mut sum = [0f32; 3];
            for gy in 0..grid {
                for gx in 0..grid {
                    let at = |p: u32, g: usize| {
                        (p as f32 + (g as f32 + 0.5) / grid as f32) * step - side / 2.0
                    };
                    let (dx, dy) = (at(px, gx), at(py, gy));
                    let sample = bilinear(img, cx + dx * cos - dy * sin, cy + dx * sin + dy * cos);
                    sum.iter_mut().zip(sample).for_each(|(s, v)| *s += v);
                }
            }
            image::Rgb(sum.map(|s| (s / (grid * grid) as f32).round() as u8))
        },
    ))
}

fn bilinear(img: &RgbImage, x: f32, y: f32) -> [f32; 3] {
    let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
    let (x0, y0) = (x as u32, y as u32);
    let (x1, y1) = (
        (x0 + 1).min(img.width() - 1),
        (y0 + 1).min(img.height() - 1),
    );
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    std::array::from_fn(|c| {
        let at = |x, y| f32::from(img.get_pixel(x, y)[c]);
        let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
        let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
        top * (1.0 - fy) + bottom * fy
    })
}

#[cfg(test)]
#[path = "../../nanopott-core/src/drawn_face.rs"]
mod drawn_face;

#[cfg(test)]
mod tests {
    use super::*;
    use drawn_face::drawn_face;
    use nanopott_core::faces::FaceFinder;

    #[test]
    fn open_eyes_are_read_as_open() {
        let img = drawn_face(640, 448, 400.0, 230.0, 110.0);
        let face = FaceFinder::default().find(&img, 0.5).unwrap()[0];
        let reader = EyeReader::new().unwrap();
        for eye in [0, 1] {
            let cut = cut_eye(&img, &face, eye, 1.1).unwrap();
            assert!(reader.openness(&cut).unwrap() > 0.9);
        }
        // An eye at the edge is not complete: nothing is claimed about it
        let at_the_edge = image::imageops::crop_imm(&img, 360, 0, 280, 448).to_image();
        let moved = Face {
            eyes: face.eyes.map(|[x, y]| [x - 360.0, y]),
            ..face
        };
        assert!(cut_eye(&at_the_edge, &moved, 0, 1.1).is_none());
    }
}
