//! For tests: no photo of a real person has to be in the repository.

use image::{Rgb, RgbImage};

/// An ellipse, how soft its edge is, and its color.
type Part = ([f32; 4], f32, [f32; 3]);

/// A face of `size` pixels from its middle to its chin, looking at the camera.
pub fn drawn_face(width: u32, height: u32, cx: f32, cy: f32, size: f32) -> RgbImage {
    let eyes = [
        ([-0.34, -0.12, 0.17, 0.085], 3.0, [60.0, 40.0, 35.0]),
        ([0.34, -0.12, 0.17, 0.085], 3.0, [60.0, 40.0, 35.0]),
        ([-0.34, -0.12, 0.15, 0.07], 3.0, [240.0, 238.0, 235.0]),
        ([0.34, -0.12, 0.15, 0.07], 3.0, [240.0, 238.0, 235.0]),
        ([-0.34, -0.12, 0.072, 0.072], 3.0, [35.0, 25.0, 22.0]),
        ([0.34, -0.12, 0.072, 0.072], 3.0, [35.0, 25.0, 22.0]),
    ];
    draw(width, height, cx, cy, size, &eyes)
}

/// The same face with its lids down.
pub fn drawn_face_with_shut_eyes(width: u32, height: u32, cx: f32, cy: f32, size: f32) -> RgbImage {
    let eyes = [
        ([-0.34, -0.09, 0.17, 0.045], 3.0, [50.0, 34.0, 30.0]),
        ([0.34, -0.09, 0.17, 0.045], 3.0, [50.0, 34.0, 30.0]),
        ([-0.34, -0.13, 0.19, 0.06], 3.0, [205.0, 160.0, 130.0]),
        ([0.34, -0.13, 0.19, 0.06], 3.0, [205.0, 160.0, 130.0]),
    ];
    draw(width, height, cx, cy, size, &eyes)
}

fn draw(width: u32, height: u32, cx: f32, cy: f32, size: f32, eyes: &[Part]) -> RgbImage {
    let head: [Part; 4] = [
        ([0.0, -0.25, 1.02, 1.25], 3.0, [40.0, 30.0, 28.0]),
        ([0.0, 0.0, 0.8, 1.08], 6.0, [214.0, 170.0, 140.0]),
        ([-0.34, -0.32, 0.2, 0.035], 3.0, [60.0, 42.0, 36.0]),
        ([0.34, -0.32, 0.2, 0.035], 3.0, [60.0, 42.0, 36.0]),
    ];
    let nose_and_mouth: [Part; 2] = [
        ([0.0, 0.22, 0.13, 0.07], 8.0, [180.0, 130.0, 105.0]),
        ([0.0, 0.52, 0.28, 0.075], 3.0, [165.0, 75.0, 75.0]),
    ];
    RgbImage::from_fn(width, height, |x, y| {
        let mut color = [150.0, 160.0, 170.0];
        for (ellipse, blur, paint) in head.iter().chain(eyes).chain(&nose_and_mouth) {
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
