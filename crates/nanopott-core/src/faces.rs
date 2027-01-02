//! Finds faces with YuNet. Input and output are handled like in OpenCV's `FaceDetectorYN`.

use crate::decoder::resize_longest_edge;
use crate::error::Result;
use crate::memory::reserve;
use crate::network::Network;
use image::{DynamicImage, RgbImage};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

const MODEL: &[u8] = include_bytes!("../models/face_detection_yunet_2023mar.onnx");
const STRIDES: [usize; 3] = [8, 16, 32];
/// Width and height of the input must be multiples of this.
const DIVISOR: usize = 32;
const MAX_OVERLAP: f32 = 0.3;
/// Surer than the 0.6 that OpenCV suggests: a wrong face would decide which photo is the best.
const MIN_SCORE: f32 = 0.7;
/// Faces are searched in a smaller picture. That takes less than half the time of 1024 px and
/// still finds faces that are only 65 px high at 1024 px.
const SEARCH_EDGE: u32 = 640;
/// What one search needs, for the memory budget.
const SEARCH_BYTES: u64 = 24 * 1024 * 1024;

/// Has to come with every copy of the model.
pub const MODEL_LICENSE: &str = include_str!("../models/face_detection_yunet.LICENSE");

/// The largest face, which is most likely the person the photo is about. `None` when there is
/// no face.
pub fn main_face(img: &DynamicImage) -> Option<Face> {
    static FINDER: LazyLock<FaceFinder> = LazyLock::new(FaceFinder::default);
    let _memory = reserve(SEARCH_BYTES);
    let small = resize_longest_edge(img, SEARCH_EDGE).ok()?.into_rgb8();
    let up = img.width() as f32 / small.width() as f32;
    let faces = FINDER.find(&small, MIN_SCORE).ok()?;
    faces
        .into_iter()
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        .map(|face| face.scaled(up))
}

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

    /// Pixels between the eyes.
    pub fn eye_distance(&self) -> f32 {
        let [[ax, ay], [bx, by]] = self.eyes;
        (bx - ax).hypot(by - ay)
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
    use crate::drawn_face::drawn_face;
    use image::Rgb;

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
    fn the_largest_face_counts_in_pixels_of_the_picture() {
        let mut img = drawn_face(1600, 900, 1100.0, 450.0, 240.0);
        let small = drawn_face(300, 300, 150.0, 150.0, 80.0);
        image::imageops::replace(&mut img, &small, 100, 100);
        let img = DynamicImage::ImageRgb8(img);
        let face = main_face(&img).unwrap();
        assert!(face.x > 800.0 && face.width > 300.0, "{face:?}");
        let empty = RgbImage::from_pixel(1600, 900, Rgb([90, 120, 150]));
        assert!(main_face(&DynamicImage::ImageRgb8(empty)).is_none());
    }
}
