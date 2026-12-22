//! Drawing a crop of the world map around one place: it in red, its neighbours labelled, and a
//! small world inset showing where the crop is.

use std::collections::BTreeMap;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{Rgba, RgbaImage, imageops};
use imageproc::drawing::{Blend, Canvas, draw_filled_circle_mut, draw_polygon_mut, text_size};
use imageproc::pixelops::weighted_sum;
use imageproc::point::Point;

use crate::map::{Feature, Pt};
use crate::scale::scale;

pub const PAGE: (u32, u32) = (960, 640);
static FONT: &[u8] = include_bytes!("../../../../assets/fonts/DejaVuSerif-Bold.ttf");

pub fn colour(traits: &[String]) -> [u8; 3] {
    for t in traits {
        let c = match t.as_str() {
            "settlement" => [138, 59, 18],
            "landmark" => [91, 58, 138],
            "region" => [47, 107, 47],
            "continent" => [31, 78, 121],
            "range" => [107, 91, 69],
            "waterway" => [29, 111, 165],
            "feature" => [63, 125, 63],
            _ => continue,
        };
        return c;
    }
    [90, 90, 90]
}

fn rgba(c: [u8; 3], a: u8) -> Rgba<u8> {
    Rgba([c[0], c[1], c[2], a])
}

/// A filled circle as a run of pixels a row, worked out once for a whole stroke.
struct Brush {
    r: i32,
    /// How far each row reaches either side of the middle, from the top row down.
    reach: Vec<i32>,
}

impl Brush {
    fn new(r: i32) -> Brush {
        let side = 2 * r as u32 + 1;
        let mut dot = image::GrayImage::new(side, side);
        draw_filled_circle_mut(&mut dot, (r, r), r, image::Luma([255]));
        let reach = dot
            .rows()
            .map(|row| (row.filter(|p| p.0[0] > 0).count() as i32 - 1) / 2)
            .collect();
        Brush { r, reach }
    }

    fn dab(&self, mask: &mut image::GrayImage, (x, y): (i32, i32)) {
        let (w, h) = (mask.width() as i32, mask.height() as i32);
        for (row, reach) in (y - self.r..).zip(&self.reach) {
            let (from, to) = ((x - reach).max(0), (x + reach + 1).min(w));
            if (0..h).contains(&row) && from < to {
                let start = row * w;
                mask.as_flat_samples_mut().samples[(start + from) as usize..(start + to) as usize].fill(255);
            }
        }
    }
}

/// Draw a polyline once at `col`'s alpha, so overlapping strokes don't build up darker.
fn stroke(img: &mut Blend<RgbaImage>, pts: &[(f32, f32)], closed: bool, w: f32, col: Rgba<u8>) {
    if pts.len() < 2 {
        return;
    }
    let pad = w + 2.0;
    let (iw, ih) = (img.0.width() as f32, img.0.height() as f32);
    let x0 = (pts.iter().map(|p| p.0).fold(f32::MAX, f32::min) - pad).clamp(0.0, iw) as u32;
    let y0 = (pts.iter().map(|p| p.1).fold(f32::MAX, f32::min) - pad).clamp(0.0, ih) as u32;
    let x1 = (pts.iter().map(|p| p.0).fold(f32::MIN, f32::max) + pad).clamp(0.0, iw) as u32;
    let y1 = (pts.iter().map(|p| p.1).fold(f32::MIN, f32::max) + pad).clamp(0.0, ih) as u32;
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let mut mask = image::GrayImage::new(x1 - x0, y1 - y0);
    let r = (w / 2.0).max(0.5);
    let brush = Brush::new(r.round() as i32);
    let mut last = None;
    let n = pts.len();
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let steps = (len / (r / 2.0).max(0.5)).ceil().max(1.0) as i32;
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let (x, y) = (
                a.0 + (b.0 - a.0) * t - x0 as f32,
                a.1 + (b.1 - a.1) * t - y0 as f32,
            );
            let at = (x.round() as i32, y.round() as i32);
            if last != Some(at) {
                brush.dab(&mut mask, at);
                last = Some(at);
            }
        }
    }
    for (mx, my, px) in mask.enumerate_pixels() {
        if px.0[0] > 0 {
            img.draw_pixel(x0 + mx, y0 + my, col);
        }
    }
}

fn polygon(img: &mut Blend<RgbaImage>, pts: &[(f32, f32)], fill: Rgba<u8>, outline: Rgba<u8>, w: f32) {
    let mut ps: Vec<Point<i32>> = pts
        .iter()
        .map(|p| Point::new(p.0.round() as i32, p.1.round() as i32))
        .collect();
    ps.dedup();
    if ps.len() > 2 && ps.first() == ps.last() {
        ps.pop();
    }
    if ps.len() > 2 {
        draw_polygon_mut(img, &ps, fill);
    }
    stroke(img, pts, true, w, outline);
}

fn label(img: &mut Blend<RgbaImage>, at: (i32, i32), text: &str, size: f32, fill: Rgba<u8>, font: &FontRef) {
    let ink = ink(text, size, font);
    let halo = Rgba([255, 250, 240, 255]);
    for dx in -2..=2 {
        for dy in -2..=2 {
            if dx * dx + dy * dy <= 5 && (dx, dy) != (0, 0) {
                write(img, halo, (at.0 + dx, at.1 + dy), &ink);
            }
        }
    }
    write(img, fill, at, &ink);
}

/// The pixels a text covers, from its top left corner, and how much of each. Working the letters'
/// outlines out is the slow part of a label, and its halo draws them twenty times.
fn ink(text: &str, size: f32, font: &FontRef) -> Vec<(i32, i32, f32)> {
    let scaled = font.as_scaled(PxScale::from(size));
    let mut out = Vec::new();
    let (mut x, mut last) = (0.0, None);
    for c in text.chars() {
        let id = scaled.glyph_id(c);
        let glyph = id.with_scale_and_position(size, ab_glyph::point(x, scaled.ascent()));
        x += scaled.h_advance(id);
        if let Some(g) = scaled.outline_glyph(glyph) {
            // Laid out as `text_size` measures it, so that a label fits the room found for it.
            if let Some(last) = last {
                x += scaled.kern(id, last);
            }
            last = Some(id);
            let min = g.px_bounds().min;
            let (left, top) = (min.x.round() as i32, min.y.round() as i32);
            g.draw(|gx, gy, cover| {
                if cover > 0.0 {
                    out.push((gx as i32 + left, gy as i32 + top, cover.min(1.0)));
                }
            });
        }
    }
    out
}

fn write(img: &mut Blend<RgbaImage>, colour: Rgba<u8>, at: (i32, i32), ink: &[(i32, i32, f32)]) {
    let (w, h) = (img.0.width() as i32, img.0.height() as i32);
    for (x, y, cover) in ink {
        let (x, y) = (x + at.0, y + at.1);
        if (0..w).contains(&x) && (0..h).contains(&y) {
            let (x, y) = (x as u32, y as u32);
            let mixed = weighted_sum(*img.0.get_pixel(x, y), colour, 1.0 - cover, *cover);
            img.draw_pixel(x, y, mixed);
        }
    }
}

/// The whole map, ready to draw many places from.
pub struct Base {
    pub image: RgbaImage,
    /// The small map in the corner, the same on every page.
    inset: RgbaImage,
}

impl Base {
    pub fn new(image: RgbaImage) -> Base {
        let w = 200;
        let h = (w as f64 * image.height() as f64 / image.width() as f64).round() as u32;
        let inset = imageops::resize(&image, w, h, imageops::FilterType::Triangle);
        Base { image, inset }
    }
}

/// The page map for `name`. `base` is the whole world map; `traits` gives each placed name's traits.
pub fn place(
    name: &str,
    feats: &BTreeMap<String, Feature>,
    traits: &dyn Fn(&str) -> Vec<String>,
    whole: &Base,
) -> RgbaImage {
    let base = &whole.image;
    let font = FontRef::try_from_slice(FONT).expect("bundled font");
    let (w, h) = (base.width() as f64, base.height() as f64);
    let (ow, oh) = (PAGE.0 as f64, PAGE.1 as f64);
    let f = &feats[name];
    let (x0, y0, x1, y1) = f.bbox();
    let sw = (0.16f64)
        .max((x1 - x0) * 1.3)
        .max((y1 - y0) * 1.3 * (h / w) * (ow / oh))
        .min(1.0);
    let sh = (sw * (w * oh / ow) / h).min(1.0);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let l = (cx - sw / 2.0).max(0.0).min(1.0 - sw);
    let t = (cy - sh / 2.0).max(0.0).min(1.0 - sh);
    let part = [
        (l * w).round() as u32,
        (t * h).round() as u32,
        ((sw * w).round() as u32).max(1),
        ((sh * h).round() as u32).max(1),
    ];
    let mut img = Blend(scale(base, part, PAGE.0, PAGE.1));
    let xy = |p: Pt| (((p[0] - l) / sw * ow) as f32, ((p[1] - t) / sh * oh) as f32);
    let red = [190, 25, 25];

    let mut shown: Vec<&String> = feats
        .iter()
        .filter(|(_, g)| {
            let (a, b, c, d) = g.bbox();
            c >= l && a <= l + sw && d >= t && b <= t + sh
        })
        .map(|(k, _)| k)
        .collect();
    shown.sort_by_key(|o| (o.as_str() == name, feats[*o].rank()));
    for other in &shown {
        let g = &feats[*other];
        let me = other.as_str() == name;
        let col = if me { red } else { colour(&traits(other)) };
        match g {
            Feature::Area { parts, .. } => {
                for part in parts {
                    let pts: Vec<_> = part.iter().map(|p| xy(*p)).collect();
                    polygon(
                        &mut img,
                        &pts,
                        rgba(col, if me { 55 } else { 22 }),
                        rgba(col, 255),
                        if me { 4.0 } else { 2.0 },
                    );
                }
            }
            Feature::Line { parts, .. } => {
                for part in parts {
                    let pts: Vec<_> = part.iter().map(|p| xy(*p)).collect();
                    stroke(
                        &mut img,
                        &pts,
                        false,
                        if me { 6.0 } else { 3.0 },
                        rgba(col, if me { 255 } else { 160 }),
                    );
                }
            }
            Feature::Point { at } => {
                let (x, y) = xy(*at);
                let r = if me { 10 } else { 5 };
                draw_filled_circle_mut(
                    &mut img,
                    (x as i32, y as i32),
                    r + if me { 3 } else { 2 },
                    Rgba([255, 255, 255, 255]),
                );
                draw_filled_circle_mut(&mut img, (x as i32, y as i32), r, rgba(col, 255));
            }
        }
    }
    // Labels: the place first, then neighbours where they fit without colliding.
    let mut taken: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut order = shown.clone();
    order.sort_by_key(|o| (o.as_str() != name, matches!(feats[*o], Feature::Area { .. })));
    for other in order {
        let me = other.as_str() == name;
        let (x, y) = xy(feats[other].label_at());
        let size = if me { 21.0 } else { 15.0 };
        let (tw, th) = text_size(PxScale::from(size), &font, other);
        let (tw, th) = (tw as f32 + 4.0, th as f32 + 4.0);
        let mut spot = None;
        for (dx, dy) in [
            (12.0, -th / 2.0),
            (-12.0 - tw, -th / 2.0),
            (-tw / 2.0, 10.0),
            (-tw / 2.0, -10.0 - th),
        ] {
            let r = (x + dx, y + dy, x + dx + tw, y + dy + th);
            let inside = r.0 >= 2.0 && r.1 >= 2.0 && r.2 <= ow as f32 - 2.0 && r.3 <= oh as f32 - 2.0;
            let clear = !taken
                .iter()
                .any(|q| r.0 < q.2 && q.0 < r.2 && r.1 < q.3 && q.1 < r.3);
            if inside && clear {
                spot = Some(r);
                break;
            }
        }
        let r = match (spot, me) {
            (Some(r), _) => r,
            (None, true) => (x + 12.0, y - th / 2.0, x + 12.0 + tw, y + th / 2.0),
            (None, false) => continue,
        };
        taken.push(r);
        let fill = if me {
            Rgba([115, 10, 10, 255])
        } else {
            Rgba([25, 20, 15, 255])
        };
        label(
            &mut img,
            (r.0 as i32 + 2, r.1 as i32 + 2),
            other,
            size,
            fill,
            &font,
        );
    }
    let mut img = img.0;
    // A world inset in the corner that hides least of the place.
    if sw < 0.6 {
        let mut inset = Blend(whole.inset.clone());
        let (iw, ih) = inset.0.dimensions();
        let (a, b) = ((l * iw as f64) as f32, (t * ih as f64) as f32);
        let (c, d) = (((l + sw) * iw as f64) as f32, ((t + sh) * ih as f64) as f32);
        stroke(
            &mut inset,
            &[(a, b), (c, b), (c, d), (a, d)],
            true,
            3.0,
            rgba(red, 255),
        );
        let here: Vec<(f32, f32)> = f.points().into_iter().map(xy).collect();
        let (ow, oh) = (PAGE.0, PAGE.1);
        let corners = [
            (ow - iw - 10, oh - ih - 10),
            (10, oh - ih - 10),
            (ow - iw - 10, 10),
            (10, 10),
        ];
        let hidden = |c: &(u32, u32)| {
            here.iter()
                .filter(|(x, y)| {
                    *x >= c.0 as f32 - 6.0
                        && *x <= (c.0 + iw) as f32 + 6.0
                        && *y >= c.1 as f32 - 6.0
                        && *y <= (c.1 + ih) as f32 + 6.0
                })
                .count()
        };
        let (cx0, cy0) = *corners.iter().min_by_key(|c| hidden(c)).unwrap();
        for yy in cy0 - 4..cy0 + ih + 4 {
            for xx in cx0 - 4..cx0 + iw + 4 {
                img.put_pixel(xx, yy, Rgba([255, 250, 240, 255]));
            }
        }
        imageops::overlay(&mut img, &inset.0, cx0 as i64, cy0 as i64);
    }
    let border = Rgba([60, 45, 30, 255]);
    let (ow, oh) = PAGE;
    for i in 0..3 {
        for x in 0..ow {
            img.put_pixel(x, i, border);
            img.put_pixel(x, oh - 1 - i, border);
        }
        for y in 0..oh {
            img.put_pixel(i, y, border);
            img.put_pixel(ow - 1 - i, y, border);
        }
    }
    img
}

/// A clean crop of the map for players: around the places in `names`, with only those named on
/// it (a dot for a point, the name for anything else) and nothing else marked. `size` is the
/// longer side of the picture in pixels. Names not on the map are skipped; with none on it, `None`.
pub fn excerpt(
    names: &[&str],
    feats: &BTreeMap<String, Feature>,
    base: &RgbaImage,
    size: u32,
) -> Option<RgbaImage> {
    let on: Vec<&str> = names.iter().copied().filter(|n| feats.contains_key(*n)).collect();
    if on.is_empty() {
        return None;
    }
    let font = FontRef::try_from_slice(FONT).expect("bundled font");
    let (w, h) = (base.width() as f64, base.height() as f64);
    let (mut x0, mut y0, mut x1, mut y1) = (1.0f64, 1.0f64, 0.0f64, 0.0f64);
    for n in &on {
        let (a, b, c, d) = feats[*n].bbox();
        (x0, y0, x1, y1) = (x0.min(a), y0.min(b), x1.max(c), y1.max(d));
    }
    // Room around the places, and never closer than a tenth of the world across.
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let side = ((x1 - x0) * w).max((y1 - y0) * h) * 1.5;
    let side = side.max(0.1 * w).min(w.min(h));
    let (sw, sh) = (side / w, side / h);
    let l = (cx - sw / 2.0).clamp(0.0, 1.0 - sw);
    let t = (cy - sh / 2.0).clamp(0.0, 1.0 - sh);
    let part = [
        (l * w).round() as u32,
        (t * h).round() as u32,
        (side.round() as u32).max(1),
        (side.round() as u32).max(1),
    ];
    let mut img = Blend(scale(base, part, size, size));
    let o = size as f64;
    let xy = |p: Pt| (((p[0] - l) / sw * o) as f32, ((p[1] - t) / sh * o) as f32);
    let ink = Rgba([40, 26, 12, 255]);
    let scale = size as f32 / 1000.0;
    for n in &on {
        let f = &feats[*n];
        let (x, y) = xy(f.label_at());
        let text_size_px = 32.0 * scale;
        let (tw, th) = text_size(PxScale::from(text_size_px), &font, n);
        let at = if let Feature::Point { at } = f {
            let (px_, py_) = xy(*at);
            let r = (7.0 * scale) as i32;
            draw_filled_circle_mut(
                &mut img,
                (px_ as i32, py_ as i32),
                r + 2,
                Rgba([250, 244, 228, 255]),
            );
            draw_filled_circle_mut(&mut img, (px_ as i32, py_ as i32), r, ink);
            (px_ + 12.0 * scale, py_ - th as f32 / 2.0)
        } else {
            (x - tw as f32 / 2.0, y - th as f32 / 2.0)
        };
        let at = (
            at.0.clamp(2.0, o as f32 - tw as f32 - 2.0),
            at.1.clamp(2.0, o as f32 - th as f32 - 2.0),
        );
        label(&mut img, (at.0 as i32, at.1 as i32), n, text_size_px, ink, &font);
    }
    Some(img.0)
}
