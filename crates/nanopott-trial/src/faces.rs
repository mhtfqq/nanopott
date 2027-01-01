//! Finds faces with YuNet. Input and output are handled like in OpenCV's `FaceDetectorYN`.

use crate::network::Network;
use anyhow::Result;
use image::RgbImage;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

const MODEL: &[u8] = include_bytes!("../models/face_detection_yunet_2023mar.onnx");
const STRIDES: [usize; 3] = [8, 16, 32];
/// Width and height of the input must be multiples of this.
const DIVISOR: usize = 32;
const MAX_OVERLAP: f32 = 0.3;

#[derive(Debug, Clone, Copy)]
pub struct Face {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// The right eye of the person, then the left eye
    pub eyes: [[f32; 2]; 2],
    pub score: f32,
}

impl Face {
    pub fn scaled(self, by: f32) -> Self {
        Self {
            x: self.x * by,
            y: self.y * by,
            width: self.width * by,
            height: self.height * by,
            eyes: self.eyes.map(|eye| eye.map(|v| v * by)),
            score: self.score,
        }
    }

    pub fn area(&self) -> f32 {
        self.width * self.height
    }

    fn overlap(&self, other: &Self) -> f32 {
        let side = |a: f32, a_len: f32, b: f32, b_len: f32| {
            ((a + a_len).min(b + b_len) - a.max(b)).max(0.0)
        };
        let shared = side(self.x, self.width, other.x, other.width)
            * side(self.y, self.height, other.y, other.height);
        shared / (self.area() + other.area() - shared)
    }
}

/// The network is prepared once for every picture size: a shoot only has a few of them.
#[derive(Default)]
pub struct FaceFinder {
    prepared: Mutex<HashMap<(usize, usize), Arc<Network>>>,
}

impl FaceFinder {
    fn network(&self, width: usize, height: usize) -> Result<Arc<Network>> {
        let mut prepared = self.prepared.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(network) = prepared.get(&(width, height)) {
            return Ok(network.clone());
        }
        let network = Arc::new(Network::load(MODEL, [1, 3, height, width])?);
        prepared.insert((width, height), network.clone());
        Ok(network)
    }

    /// Faces with at least `min_score`, the surest first, in pixels of `img`.
    pub fn find(&self, img: &RgbImage, min_score: f32) -> Result<Vec<Face>> {
        let (width, height) = (img.width() as usize, img.height() as usize);
        let (padded_width, padded_height) = (
            width.next_multiple_of(DIVISOR),
            height.next_multiple_of(DIVISOR),
        );
        // Blue, green, red from 0 to 255; black fills the right and the bottom
        let plane = padded_width * padded_height;
        let mut input = vec![0f32; 3 * plane];
        for (y, row) in img.as_raw().chunks_exact(width * 3).enumerate() {
            for (x, px) in row.as_chunks::<3>().0.iter().enumerate() {
                for (channel, value) in px.iter().rev().enumerate() {
                    input[channel * plane + y * padded_width + x] = f32::from(*value);
                }
            }
        }
        let out = self.network(padded_width, padded_height)?.run(&input)?;

        let mut found = Vec::new();
        for (level, stride) in STRIDES.into_iter().enumerate() {
            let [class, object, boxes, points] = [0, 3, 6, 9].map(|kind| &out[kind + level]);
            let columns = padded_width / stride;
            for (i, (class, object)) in class.iter().zip(object).enumerate() {
                let score = (class.clamp(0.0, 1.0) * object.clamp(0.0, 1.0)).sqrt();
                if score < min_score {
                    continue;
                }
                let (column, row, step) =
                    ((i % columns) as f32, (i / columns) as f32, stride as f32);
                let (bbox, points) = (&boxes[i * 4..][..4], &points[i * 10..][..10]);
                let (w, h) = (bbox[2].exp() * step, bbox[3].exp() * step);
                let eye = |n: usize| {
                    [
                        (points[2 * n] + column) * step,
                        (points[2 * n + 1] + row) * step,
                    ]
                };
                found.push(Face {
                    x: (column + bbox[0]) * step - w / 2.0,
                    y: (row + bbox[1]) * step - h / 2.0,
                    width: w,
                    height: h,
                    eyes: [eye(0), eye(1)],
                    score,
                });
            }
        }

        found.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut faces: Vec<Face> = Vec::new();
        for face in found {
            if faces.iter().all(|kept| kept.overlap(&face) <= MAX_OVERLAP) {
                faces.push(face);
            }
        }
        Ok(faces)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eyes::{EyeReader, cut_eye};
    use image::Rgb;

    /// A drawn face: no photo of a real person has to be in the repository.
    fn drawn_face(width: u32, height: u32, cx: f32, cy: f32, size: f32) -> RgbImage {
        let parts: &[([f32; 4], f32, [f32; 3])] = &[
            ([0.0, -0.25, 1.02, 1.25], 3.0, [40.0, 30.0, 28.0]),
            ([0.0, 0.0, 0.8, 1.08], 6.0, [214.0, 170.0, 140.0]),
            ([-0.34, -0.32, 0.2, 0.035], 3.0, [60.0, 42.0, 36.0]),
            ([0.34, -0.32, 0.2, 0.035], 3.0, [60.0, 42.0, 36.0]),
            ([-0.34, -0.12, 0.17, 0.085], 3.0, [60.0, 40.0, 35.0]),
            ([0.34, -0.12, 0.17, 0.085], 3.0, [60.0, 40.0, 35.0]),
            ([-0.34, -0.12, 0.15, 0.07], 3.0, [240.0, 238.0, 235.0]),
            ([0.34, -0.12, 0.15, 0.07], 3.0, [240.0, 238.0, 235.0]),
            ([-0.34, -0.12, 0.072, 0.072], 3.0, [35.0, 25.0, 22.0]),
            ([0.34, -0.12, 0.072, 0.072], 3.0, [35.0, 25.0, 22.0]),
            ([0.0, 0.22, 0.13, 0.07], 8.0, [180.0, 130.0, 105.0]),
            ([0.0, 0.52, 0.28, 0.075], 3.0, [165.0, 75.0, 75.0]),
        ];
        RgbImage::from_fn(width, height, |x, y| {
            let mut color = [150.0, 160.0, 170.0];
            for (ellipse, blur, paint) in parts {
                let [dx, dy, a, b] = ellipse.map(|v| v * size);
                let (px, py) = (x as f32 + 0.5 - cx - dx, y as f32 + 0.5 - cy - dy);
                let outside = ((px / a).hypot(py / b) - 1.0) * a.min(b);
                let cover = (0.5 - outside / blur).clamp(0.0, 1.0);
                for (c, p) in color.iter_mut().zip(paint) {
                    *c = *c * (1.0 - cover) + p * cover;
                }
            }
            Rgb(color.map(|c| c.round() as u8))
        })
    }

    #[test]
    fn finds_the_same_face_as_opencv() {
        let img = drawn_face(640, 448, 400.0, 230.0, 110.0);
        let faces = FaceFinder::default().find(&img, 0.5).unwrap();
        let [face] = faces[..] else {
            panic!("{faces:?}")
        };
        // What FaceDetectorYN of OpenCV 5.0 returns for this picture
        let expected = [317.6, 124.6, 167.3, 220.4, 371.0, 208.5, 447.5, 214.3];
        let [[ax, ay], [bx, by]] = face.eyes;
        let found = [face.x, face.y, face.width, face.height, ax, ay, bx, by];
        for (found, expected) in found.iter().zip(expected) {
            assert!((found - expected).abs() < 1.0, "{face:?}");
        }
        assert!((face.score - 0.934).abs() < 0.01);
    }

    #[test]
    fn works_for_any_picture_shape_and_without_a_face() {
        let finder = FaceFinder::default();
        for (width, height) in [(427, 640), (640, 361)] {
            let (cx, cy) = (width as f32 * 0.6, height as f32 * 0.5);
            let img = drawn_face(width, height, cx, cy, 90.0);
            let faces = finder.find(&img, 0.7).unwrap();
            assert_eq!(faces.len(), 1);
            let [[ax, _], [bx, _]] = faces[0].eyes;
            assert!(ax < cx && cx < bx, "{faces:?}");
        }
        let empty = RgbImage::from_pixel(640, 480, Rgb([90, 120, 150]));
        assert!(finder.find(&empty, 0.5).unwrap().is_empty());
    }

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
