//! Smart region fill: click inside a painted region and get its outline, like a paint bucket.
//!
//! The fill spreads from the click through pixels that look like the ones clicked, stops at the
//! sea, borders, rivers and anything painted differently, fills the small holes texture leaves,
//! and comes back as an area's corners (map fractions), simplified to a sensible number.

use std::collections::VecDeque;

use image::RgbImage;

use crate::atlas::Water;
use crate::map::Pt;

/// Largest side the fill works on: a big map is shrunk first, so a fill takes a moment, not minutes.
const WORK: u32 = 1600;

/// What a fill found.
#[derive(Debug, Clone)]
pub struct Filled {
    /// The outline's corners, in order round the area.
    pub corners: Vec<Pt>,
    /// How much of the picture it covers, 0 to 1.
    pub share: f64,
}

fn dist(a: [f64; 3], b: [u8; 3]) -> f64 {
    ((a[0] - b[0] as f64).powi(2) + (a[1] - b[1] as f64).powi(2) + (a[2] - b[2] as f64).powi(2)).sqrt()
}

/// Fill from `at` (map fractions) through pixels within `tolerance` of the clicked colour
/// (about 30 suits painted maps; higher spreads further). `max_share` stops a fill that leaks
/// across most of the map.
pub fn fill(img: &RgbImage, at: Pt, tolerance: f64, max_share: f64) -> Result<Filled, String> {
    let scale = (WORK as f64 / img.width().max(img.height()) as f64).min(1.0);
    let small;
    let work: &RgbImage = if scale < 1.0 {
        small = image::imageops::resize(
            img,
            ((img.width() as f64 * scale).round() as u32).max(1),
            ((img.height() as f64 * scale).round() as u32).max(1),
            image::imageops::FilterType::Triangle,
        );
        &small
    } else {
        img
    };
    let (w, h) = (work.width() as i64, work.height() as i64);
    let sx = ((at[0] * w as f64) as i64).clamp(0, w - 1);
    let sy = ((at[1] * h as f64) as i64).clamp(0, h - 1);
    let water = Water::of(work);
    // The clicked colour: the average round the click, so one dark speck doesn't decide it.
    let mut seed = [0f64; 3];
    let mut n = 0.;
    for dy in -2..=2 {
        for dx in -2..=2 {
            let (x, y) = ((sx + dx).clamp(0, w - 1), (sy + dy).clamp(0, h - 1));
            let p = work.get_pixel(x as u32, y as u32).0;
            for c in 0..3 {
                seed[c] += p[c] as f64;
            }
            n += 1.;
        }
    }
    let seed = seed.map(|v| v / n);
    if water.is_water(seed.map(|v| v as u8)) {
        return Err("that's water: click inside the land you want to fill".into());
    }
    let idx = |x: i64, y: i64| (y * w + x) as usize;
    let mut inside = vec![false; (w * h) as usize];
    let mut queue = VecDeque::from([(sx, sy)]);
    inside[idx(sx, sy)] = true;
    let mut count = 1usize;
    let cap = (max_share * (w * h) as f64) as usize;
    while let Some((x, y)) = queue.pop_front() {
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= w || ny >= h || inside[idx(nx, ny)] {
                continue;
            }
            let p = work.get_pixel(nx as u32, ny as u32).0;
            if dist(seed, p) > tolerance || water.is_water(p) {
                continue;
            }
            inside[idx(nx, ny)] = true;
            count += 1;
            if count > cap {
                return Err(
                    "the fill spread across most of the map: click again with a lower spread, or draw it"
                        .into(),
                );
            }
            queue.push_back((nx, ny));
        }
    }
    // Close the gaps texture and thin lines leave (a dilate then an erode with a square, done
    // as a row pass and a column pass): a river running into the region gets bridged, a border
    // with nothing filled beyond it does not.
    let r = 5i64;
    let grow = |src: &[bool], keep: bool| -> Vec<bool> {
        // keep = true: any `true` within r makes true (dilate); false: any `false` makes false (erode).
        let pass = |src: &[bool], horizontal: bool| -> Vec<bool> {
            let mut out = vec![!keep; src.len()];
            let (outer, inner) = if horizontal { (h, w) } else { (w, h) };
            for o in 0..outer {
                let at = |i: i64| if horizontal { idx(i, o) } else { idx(o, i) };
                // How many `keep` values sit in the window round each position.
                let mut run = 0i64;
                for i in 0..r.min(inner) {
                    run += (src[at(i)] == keep) as i64;
                }
                for i in 0..inner {
                    if i + r < inner {
                        run += (src[at(i + r)] == keep) as i64;
                    }
                    if i - r > 0 {
                        run -= (src[at(i - r - 1)] == keep) as i64;
                    }
                    // Past the picture's edge counts as outside the shape.
                    let edge = !keep && (i - r < 0 || i + r >= inner);
                    out[at(i)] = if run > 0 || edge { keep } else { !keep };
                }
            }
            out
        };
        pass(&pass(src, true), false)
    };
    let closed = grow(&grow(&inside, true), false);
    // Anything not reachable from the picture's edge without crossing the shape is a hole.
    let mut outside = vec![false; closed.len()];
    let mut q: VecDeque<(i64, i64)> = VecDeque::new();
    for x in 0..w {
        q.push_back((x, 0));
        q.push_back((x, h - 1));
    }
    for y in 0..h {
        q.push_back((0, y));
        q.push_back((w - 1, y));
    }
    while let Some((x, y)) = q.pop_front() {
        if x < 0 || y < 0 || x >= w || y >= h {
            continue;
        }
        let i = idx(x, y);
        if outside[i] || closed[i] {
            continue;
        }
        outside[i] = true;
        q.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
    }
    let solid: Vec<bool> = outside.iter().map(|o| !o).collect();
    let at_ = |x: i64, y: i64| x >= 0 && y >= 0 && x < w && y < h && solid[idx(x, y)];
    if !at_(sx, sy) {
        return Err("nothing to fill there".into());
    }
    // Walk the outline (Moore neighbourhood), starting from the shape's first pixel on the click's row.
    let mut x0 = sx;
    while at_(x0 - 1, sy) {
        x0 -= 1;
    }
    let dirs: [(i64, i64); 8] = [
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
    ];
    let start = (x0, sy);
    let mut cur = start;
    let mut back = 0usize; // came from the west
    let mut path = vec![cur];
    for _ in 0..(w * h * 2) {
        let mut moved = false;
        for k in 0..8 {
            let d = (back + 1 + k) % 8;
            let (nx, ny) = (cur.0 + dirs[d].0, cur.1 + dirs[d].1);
            if at_(nx, ny) {
                // Next search starts from the neighbour just before this one.
                back = (d + 4) % 8;
                cur = (nx, ny);
                moved = true;
                break;
            }
        }
        if !moved || cur == start {
            break;
        }
        path.push(cur);
    }
    let pts: Vec<Pt> = path
        .iter()
        .map(|&(x, y)| [(x as f64 + 0.5) / w as f64, (y as f64 + 0.5) / h as f64])
        .collect();
    // Simplify: tighter for small shapes, and never more than about 120 corners.
    let mut eps = 1.2 / w.max(h) as f64;
    let mut corners = simplify_closed(&pts, eps);
    while corners.len() > 120 {
        eps *= 1.5;
        corners = simplify_closed(&pts, eps);
    }
    let corners = corners
        .into_iter()
        .map(|p| [(p[0] * 10000.).round() / 10000., (p[1] * 10000.).round() / 10000.])
        .collect();
    let share = solid.iter().filter(|s| **s).count() as f64 / solid.len() as f64;
    Ok(Filled { corners, share })
}

fn seg_dist(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx * dx + dy * dy;
    let t = if len == 0. {
        0.
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len).clamp(0., 1.)
    };
    ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)).sqrt()
}

/// Douglas-Peucker on an open run of points.
pub fn simplify(pts: &[Pt], eps: f64) -> Vec<Pt> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let (mut far, mut at) = (0., 0);
    for (i, p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
        let d = seg_dist(*p, a, b);
        if d > far {
            far = d;
            at = i;
        }
    }
    if far <= eps {
        return vec![a, b];
    }
    let mut left = simplify(&pts[..=at], eps);
    left.pop();
    left.extend(simplify(&pts[at..], eps));
    left
}

/// Douglas-Peucker on a closed ring: split at the point farthest from the first, simplify both halves.
fn simplify_closed(pts: &[Pt], eps: f64) -> Vec<Pt> {
    if pts.len() < 4 {
        return pts.to_vec();
    }
    let a = pts[0];
    let far = (1..pts.len())
        .max_by(|&i, &j| {
            let d = |k: usize| (pts[k][0] - a[0]).powi(2) + (pts[k][1] - a[1]).powi(2);
            d(i).partial_cmp(&d(j)).unwrap()
        })
        .unwrap();
    let mut first = simplify(&pts[..=far], eps);
    let mut ring: Vec<Pt> = pts[far..].to_vec();
    ring.push(a);
    let second = simplify(&ring, eps);
    first.pop();
    first.extend(second);
    first.pop();
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_a_painted_square_and_stops_at_its_border() {
        // Sea round the edge, a yellow province with a dark border, green land beyond.
        let mut img = RgbImage::from_pixel(300, 200, image::Rgb([211, 221, 196]));
        for y in 20..180 {
            for x in 20..280 {
                img.put_pixel(x, y, image::Rgb([90, 140, 70]));
            }
        }
        for y in 50..150 {
            for x in 60..160 {
                // A little texture, as paint has.
                let t = ((x * 7 + y * 13) % 9) as u8;
                img.put_pixel(x, y, image::Rgb([200 + t, 170 + t, 60]));
            }
        }
        for y in 48..152 {
            for x in [58, 59, 160, 161] {
                img.put_pixel(x, y, image::Rgb([40, 30, 20]));
            }
        }
        let f = fill(&img, [0.35, 0.5], 30., 0.5).unwrap();
        let (mut x0, mut x1) = (1f64, 0f64);
        for p in &f.corners {
            x0 = x0.min(p[0]);
            x1 = x1.max(p[0]);
        }
        assert!(
            (x0 - 60. / 300.).abs() < 0.02 && (x1 - 160. / 300.).abs() < 0.02,
            "{x0} {x1}"
        );
        assert!(
            f.corners.len() >= 4 && f.corners.len() <= 12,
            "{} corners",
            f.corners.len()
        );
        assert!(
            fill(&img, [0.02, 0.02], 30., 0.5).is_err(),
            "the sea can't be filled"
        );
    }
}
