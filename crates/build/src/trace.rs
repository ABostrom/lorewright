//! Following the painted map: the cheapest path between two points through pixels that look like
//! the ones clicked (a river's channel, a road's dots), so a line can be drawn by its two ends.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use image::RgbImage;

use crate::map::Pt;

/// Read the map picture for tracing.
pub fn open(path: &std::path::Path) -> Result<RgbImage, String> {
    Ok(image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgb8())
}

/// Most cells searched; a bigger stretch is searched on a coarser grid.
const MAX_CELLS: f64 = 1_600_000.;

#[derive(PartialEq)]
struct Open(f64, usize);
impl Eq for Open {}
impl Ord for Open {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.partial_cmp(&self.0).unwrap_or(Ordering::Equal)
    }
}
impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// The average colour around a pixel.
fn sample(img: &RgbImage, x: i64, y: i64) -> [f64; 3] {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let mut s = [0.; 3];
    let mut n = 0.;
    for dy in -2..=2 {
        for dx in -2..=2 {
            let (px, py) = ((x + dx).clamp(0, w - 1), (y + dy).clamp(0, h - 1));
            let p = img.get_pixel(px as u32, py as u32).0;
            for c in 0..3 {
                s[c] += p[c] as f64;
            }
            n += 1.;
        }
    }
    s.map(|v| v / n)
}

/// Points from `from` to `to` (map fractions) along pixels like those at the two ends, simplified
/// to corners. The two ends are kept exactly.
pub fn trace(img: &RgbImage, from: Pt, to: Pt) -> Vec<Pt> {
    let (iw, ih) = (img.width() as f64, img.height() as f64);
    let a = (from[0] * iw, from[1] * ih);
    let b = (to[0] * iw, to[1] * ih);
    let len = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    if len < 4. {
        return vec![from, to];
    }
    let margin = (len * 0.35).max(60.);
    let x0 = (a.0.min(b.0) - margin).max(0.);
    let y0 = (a.1.min(b.1) - margin).max(0.);
    let x1 = (a.0.max(b.0) + margin).min(iw - 1.);
    let y1 = (a.1.max(b.1) + margin).min(ih - 1.);
    let step = (((x1 - x0) * (y1 - y0)) / MAX_CELLS).sqrt().max(1.);
    let gw = ((x1 - x0) / step) as usize + 1;
    let gh = ((y1 - y0) / step) as usize + 1;
    let cell = |p: (f64, f64)| {
        let cx = (((p.0 - x0) / step).round() as usize).min(gw - 1);
        let cy = (((p.1 - y0) / step).round() as usize).min(gh - 1);
        cy * gw + cx
    };
    let at = |i: usize| (x0 + (i % gw) as f64 * step, y0 + (i / gw) as f64 * step);

    // Rivers are painted as dark banks with a pale (or dark) channel between: fill each channel
    // in, and when both ends sit on one, keep to the middle of it.
    let dark: Vec<bool> = (0..gw * gh)
        .map(|i| {
            let (x, y) = at(i);
            let p = img.get_pixel(x as u32, y as u32).0;
            (p[0] as u32 + p[1] as u32 + p[2] as u32) < 220 && p[0] as i32 > p[2] as i32 + 15
        })
        .collect();
    let cells = |px: f64| (px / step).round() as usize;
    let thin = dilate(&erode(&dark, gw, gh, cells(2.)), gw, gh, cells(2.));
    let body = erode(&dilate(&thin, gw, gh, cells(7.)), gw, gh, cells(7.));
    let near_body = |c: usize| {
        let r = cells(25.).max(1) as i64;
        let (cx, cy) = ((c % gw) as i64, (c / gw) as i64);
        let mut best: Option<(i64, usize)> = None;
        for y in (cy - r).max(0)..=(cy + r).min(gh as i64 - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(gw as i64 - 1) {
                let j = y as usize * gw + x as usize;
                let d = (x - cx).pow(2) + (y - cy).pow(2);
                if body[j] && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, j));
                }
            }
        }
        best.map(|b| b.1)
    };
    let channel = match (near_body(cell(a)), near_body(cell(b))) {
        (Some(s), Some(g)) => Some((s, g)),
        _ => None,
    };
    if let Some((s, g)) = channel {
        let depth = depth(&body, gw, gh);
        let deep = (6. / step).max(1.) as f32;
        let cost: Vec<f32> = (0..gw * gh)
            .map(|i| {
                if body[i] {
                    1. + 5. * (1. - depth[i].min(deep) / deep)
                } else {
                    60.
                }
            })
            .collect();
        if let Some(path) = cheapest(&cost, gw, gh, s, g) {
            return finish(path.into_iter().map(at).collect(), a, b, step, iw, ih);
        }
    }

    let want = [
        sample(img, a.0 as i64, a.1 as i64),
        sample(img, b.0 as i64, b.1 as i64),
    ];
    // What a step onto each cell costs: 1 on the clicked colour, far more off it.
    let cost: Vec<f32> = (0..gw * gh)
        .map(|i| {
            let (x, y) = at(i);
            let p = img.get_pixel(x as u32, y as u32).0;
            let d = want
                .iter()
                .map(|w| {
                    ((p[0] as f64 - w[0]).powi(2)
                        + (p[1] as f64 - w[1]).powi(2)
                        + (p[2] as f64 - w[2]).powi(2))
                    .sqrt()
                })
                .fold(f64::MAX, f64::min);
            let t = (d / 90.).min(1.5);
            (1. + 40. * t * t) as f32
        })
        .collect();

    let (start, goal) = (cell(a), cell(b));
    match cheapest(&cost, gw, gh, start, goal) {
        Some(path) => finish(path.into_iter().map(at).collect(), a, b, step, iw, ih),
        None => vec![from, to],
    }
}

/// The cheapest 8-way path over the grid from `start` to `goal` (A*), as cell indices.
fn cheapest(cost: &[f32], gw: usize, gh: usize, start: usize, goal: usize) -> Option<Vec<usize>> {
    let (gx, gy) = ((goal % gw) as f64, (goal / gw) as f64);
    let h = |i: usize| (((i % gw) as f64 - gx).powi(2) + ((i / gw) as f64 - gy).powi(2)).sqrt();
    let mut dist = vec![f64::INFINITY; gw * gh];
    let mut prev = vec![usize::MAX; gw * gh];
    let mut open = BinaryHeap::new();
    dist[start] = 0.;
    open.push(Open(h(start), start));
    while let Some(Open(_, i)) = open.pop() {
        if i == goal {
            break;
        }
        let (cx, cy) = ((i % gw) as i64, (i / gw) as i64);
        for (dx, dy) in [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ] {
            let (nx, ny) = (cx + dx, cy + dy);
            if nx < 0 || ny < 0 || nx >= gw as i64 || ny >= gh as i64 {
                continue;
            }
            let j = ny as usize * gw + nx as usize;
            let diag = if dx != 0 && dy != 0 {
                std::f64::consts::SQRT_2
            } else {
                1.
            };
            let d = dist[i] + diag * (cost[i] + cost[j]) as f64 / 2.;
            if d < dist[j] {
                dist[j] = d;
                prev[j] = i;
                open.push(Open(d + h(j), j));
            }
        }
    }
    if prev[goal] == usize::MAX && goal != start {
        return None;
    }
    let mut path = vec![goal];
    while let Some(&p) = path.last().map(|&i| &prev[i]) {
        if p == usize::MAX {
            break;
        }
        path.push(p);
    }
    path.reverse();
    Some(path)
}

/// Smooth a found path, pick its corners, and pin its ends to the clicked points.
fn finish(raw: Vec<(f64, f64)>, a: (f64, f64), b: (f64, f64), step: f64, iw: f64, ih: f64) -> Vec<Pt> {
    // Even out the hops from one bank of a channel to the other before picking corners.
    let r = ((10. / step).round() as usize).max(1);
    let pts: Vec<(f64, f64)> = (0..raw.len())
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(r), (i + r).min(raw.len() - 1));
            let n = (hi - lo + 1) as f64;
            let s = raw[lo..=hi].iter().fold((0., 0.), |s, p| (s.0 + p.0, s.1 + p.1));
            (s.0 / n, s.1 / n)
        })
        .collect();
    let mut keep = simplify(&pts, 8.0);
    keep[0] = a;
    if let Some(l) = keep.last_mut() {
        *l = b;
    }
    keep.into_iter().map(|(x, y)| [x / iw, y / ih]).collect()
}

/// Grow a mask by `r` cells (a square), rows then columns.
fn dilate(m: &[bool], w: usize, h: usize, r: usize) -> Vec<bool> {
    if r == 0 {
        return m.to_vec();
    }
    let mut rows = vec![false; m.len()];
    for y in 0..h {
        let mut last: Option<usize> = None;
        for x in 0..w {
            // Any set cell within r to the left (so far), found by remembering the last one.
            if m[y * w + x] {
                last = Some(x);
            }
            let left = last.is_some_and(|l| x - l <= r);
            rows[y * w + x] = left;
        }
        let mut next: Option<usize> = None;
        for x in (0..w).rev() {
            if m[y * w + x] {
                next = Some(x);
            }
            if next.is_some_and(|n| n - x <= r) {
                rows[y * w + x] = true;
            }
        }
    }
    let mut out = vec![false; m.len()];
    for x in 0..w {
        let mut last: Option<usize> = None;
        for y in 0..h {
            if rows[y * w + x] {
                last = Some(y);
            }
            out[y * w + x] = last.is_some_and(|l| y - l <= r);
        }
        let mut next: Option<usize> = None;
        for y in (0..h).rev() {
            if rows[y * w + x] {
                next = Some(y);
            }
            if next.is_some_and(|n| n - y <= r) {
                out[y * w + x] = true;
            }
        }
    }
    out
}

fn erode(m: &[bool], w: usize, h: usize, r: usize) -> Vec<bool> {
    let inv: Vec<bool> = m.iter().map(|v| !v).collect();
    dilate(&inv, w, h, r).into_iter().map(|v| !v).collect()
}

/// How far each cell of a mask is from its edge (chamfer distance, in cells).
fn depth(m: &[bool], w: usize, h: usize) -> Vec<f32> {
    let big = (w + h) as f32;
    let mut d: Vec<f32> = m.iter().map(|&v| if v { big } else { 0. }).collect();
    let s2 = std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if d[i] == 0. {
                continue;
            }
            let mut v = d[i];
            if x > 0 {
                v = v.min(d[i - 1] + 1.);
            }
            if y > 0 {
                v = v.min(d[i - w] + 1.);
                if x > 0 {
                    v = v.min(d[i - w - 1] + s2);
                }
                if x + 1 < w {
                    v = v.min(d[i - w + 1] + s2);
                }
            }
            d[i] = v;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            if d[i] == 0. {
                continue;
            }
            let mut v = d[i];
            if x + 1 < w {
                v = v.min(d[i + 1] + 1.);
            }
            if y + 1 < h {
                v = v.min(d[i + w] + 1.);
                if x + 1 < w {
                    v = v.min(d[i + w + 1] + s2);
                }
                if x > 0 {
                    v = v.min(d[i + w - 1] + s2);
                }
            }
            d[i] = v;
        }
    }
    d
}

/// Ramer–Douglas–Peucker: drop points closer than `eps` pixels to the line through their neighbours.
fn simplify(p: &[(f64, f64)], eps: f64) -> Vec<(f64, f64)> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let (a, b) = (p[0], p[p.len() - 1]);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    let off = |q: (f64, f64)| {
        if len == 0. {
            ((q.0 - a.0).powi(2) + (q.1 - a.1).powi(2)).sqrt()
        } else {
            ((q.0 - a.0) * dy - (q.1 - a.1) * dx).abs() / len
        }
    };
    let (k, far) = p[1..p.len() - 1]
        .iter()
        .enumerate()
        .map(|(k, q)| (k + 1, off(*q)))
        .fold((0, 0.), |m, x| if x.1 > m.1 { x } else { m });
    if far <= eps {
        return vec![a, b];
    }
    let mut left = simplify(&p[..=k], eps);
    left.pop();
    left.extend(simplify(&p[k..], eps));
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_a_painted_channel() {
        // Tan land with a pale channel that bends: down from the top, across, then down again.
        let mut img = RgbImage::from_pixel(400, 400, image::Rgb([190, 160, 100]));
        let pale = image::Rgb([225, 228, 232]);
        for y in 20..=200 {
            for x in 46..=54 {
                img.put_pixel(x, y, pale);
            }
        }
        for x in 46..=354 {
            for y in 196..=204 {
                img.put_pixel(x, y, pale);
            }
        }
        for y in 200..=380 {
            for x in 346..=354 {
                img.put_pixel(x, y, pale);
            }
        }
        let pts = trace(&img, [50. / 400., 20. / 400.], [350. / 400., 380. / 400.]);
        assert!(pts.len() >= 3 && pts.len() <= 8, "{pts:?}");
        // Corners may round the bends a little, but stay by the channel.
        let near = |x: f64, y: f64| {
            (x - 50.).abs() < 12. && y < 212. || (y - 200.).abs() < 12. || (x - 350.).abs() < 12. && y > 188.
        };
        for p in &pts {
            assert!(near(p[0] * 400., p[1] * 400.), "corner off the channel: {p:?}");
        }
    }
}
