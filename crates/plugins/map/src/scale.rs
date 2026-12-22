//! Scaling part of a picture, smoothly (Lanczos). To the pixel what `image::imageops::resize` makes,
//! so the maps already on people's pages don't change, but a row at a time: most of the time a page
//! map takes is this, and the image crate goes down the columns.

use image::RgbaImage;

/// How far the filter looks, in pixels of whichever side is coarser.
const REACH: f32 = 3.0;

/// A part of a picture: left, top, width and height.
pub type Window = [u32; 4];

/// For each pixel of a side `to` long, the first pixel of a side `from` long it is made of, and how
/// much of each from there on.
fn weights(from: u32, to: u32) -> Vec<(usize, Vec<f32>)> {
    // The sine in double, then rounded: a single one differs in its last digit between systems, and
    // the sandbox would draw other pictures than the app.
    let sinc = |t: f32| {
        let a = t * std::f32::consts::PI;
        if t == 0.0 {
            1.0
        } else {
            (a as f64).sin() as f32 / a
        }
    };
    let ratio = from as f32 / to as f32;
    let coarse = ratio.max(1.0);
    let reach = REACH * coarse;
    (0..to)
        .map(|out| {
            let at = (out as f32 + 0.5) * ratio;
            let first = ((at - reach).floor() as i64).clamp(0, from as i64 - 1);
            let end = ((at + reach).ceil() as i64).clamp(first + 1, from as i64);
            let at = at - 0.5;
            let mut ws: Vec<f32> = (first..end)
                .map(|i| {
                    let x = (i as f32 - at) / coarse;
                    if x.abs() < REACH {
                        sinc(x) * sinc(x / REACH)
                    } else {
                        0.0
                    }
                })
                .collect();
            let sum: f32 = ws.iter().sum();
            ws.iter_mut().for_each(|w| *w /= sum);
            (first as usize, ws)
        })
        .collect()
}

/// `part` of `image`, `w` by `h`. The part is cut to what is on the picture, and is at least a pixel.
pub fn scale(image: &RgbaImage, part: Window, w: u32, h: u32) -> RgbaImage {
    let [x, y, pw, ph] = part;
    let (x, y) = (x.min(image.width() - 1), y.min(image.height() - 1));
    let (pw, ph) = (pw.clamp(1, image.width() - x), ph.clamp(1, image.height() - y));
    if (pw, ph) == (w, h) {
        return image::imageops::crop_imm(image, x, y, w, h).to_image();
    }
    let (across, down) = (weights(pw, w), weights(ph, h));
    let stride = image.width() as usize * 4;
    let mut out = RgbaImage::new(w, h);
    let mut sums = vec![0f32; pw as usize * 4];
    let rows = out.as_flat_samples_mut().samples.chunks_exact_mut(w as usize * 4);
    for (row, (first, ws)) in rows.zip(&down) {
        sums.fill(0.0);
        for (i, weight) in ws.iter().enumerate() {
            let from = (y as usize + first + i) * stride + x as usize * 4;
            add(&mut sums, &image.as_raw()[from..from + pw as usize * 4], *weight);
        }
        mix(row, &sums, &across);
    }
    out
}

/// Add a row of the picture to the sums, by its weight.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
fn add(sums: &mut [f32], row: &[u8], weight: f32) {
    for (sum, v) in sums.iter_mut().zip(row) {
        *sum += *v as f32 * weight;
    }
}

/// Make a finished row out of the sums.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
fn mix(row: &mut [u8], sums: &[f32], across: &[(usize, Vec<f32>)]) {
    for (out, (first, ws)) in row.as_chunks_mut::<4>().0.iter_mut().zip(across) {
        let mut t = [0f32; 4];
        for (p, w) in sums.as_chunks::<4>().0[*first..].iter().zip(ws) {
            for c in 0..4 {
                t[c] += p[c] * w;
            }
        }
        for c in 0..4 {
            // To the nearest, halves up. `round` is a call in WebAssembly, for each value.
            let v = t[c].clamp(0.0, 255.0);
            let whole = v as i32;
            out[c] = (whole + (v - whole as f32 >= 0.5) as i32) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, imageops};

    #[test]
    fn as_the_image_crate_scales_it() {
        // Noise, which shows every wrong weight.
        let mut n = 7u32;
        let picture = RgbaImage::from_fn(90, 70, |_, _| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            Rgba((n | 0xff).to_be_bytes())
        });
        for (part, w, h) in [
            ([0, 0, 90, 70], 31, 24),
            ([0, 0, 90, 70], 200, 150),
            ([10, 5, 40, 30], 96, 64),
            ([60, 50, 30, 20], 30, 20),
            ([89, 69, 1, 1], 8, 8),
            ([50, 40, 80, 80], 33, 90),
        ] {
            let [x, y, pw, ph] = part;
            let cut = imageops::crop_imm(&picture, x, y, pw, ph).to_image();
            let theirs = imageops::resize(&cut, w, h, imageops::FilterType::Lanczos3);
            assert!(scale(&picture, part, w, h) == theirs, "{part:?} to {w}x{h}");
        }
    }
}
