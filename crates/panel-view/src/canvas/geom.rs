//! Geometry in pixels: curves turned into short lines, dashes, and cutting to the part on screen.
//!
//! In `f64`, because a point far off screen at a deep zoom is millions of pixels away, where an `f32`
//! is only good to a few pixels.

/// A point in pixels, from the canvas's top left.
pub type P = [f64; 2];

pub fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn between(a: P, b: P, t: f64) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// A box with its sides along the axes. Empty when `x0 > x1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    pub const EMPTY: Rect = Rect {
        x0: f64::INFINITY,
        y0: f64::INFINITY,
        x1: f64::NEG_INFINITY,
        y1: f64::NEG_INFINITY,
    };

    pub fn around(points: impl IntoIterator<Item = P>) -> Self {
        points.into_iter().fold(Self::EMPTY, |r, [x, y]| Rect {
            x0: r.x0.min(x),
            y0: r.y0.min(y),
            x1: r.x1.max(x),
            y1: r.y1.max(y),
        })
    }

    /// `w` by `h`, about its middle.
    pub fn about([x, y]: P, w: f64, h: f64) -> Self {
        Rect {
            x0: x - w / 2.,
            y0: y - h / 2.,
            x1: x + w / 2.,
            y1: y + h / 2.,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.x0 > self.x1 || self.y0 > self.y1
    }

    pub fn w(&self) -> f64 {
        self.x1 - self.x0
    }

    pub fn h(&self) -> f64 {
        self.y1 - self.y0
    }

    pub fn middle(&self) -> P {
        [(self.x0 + self.x1) / 2., (self.y0 + self.y1) / 2.]
    }

    pub fn grow(&self, by: f64) -> Self {
        Rect {
            x0: self.x0 - by,
            y0: self.y0 - by,
            x1: self.x1 + by,
            y1: self.y1 + by,
        }
    }

    pub fn shift(&self, [dx, dy]: P) -> Self {
        Rect {
            x0: self.x0 + dx,
            y0: self.y0 + dy,
            x1: self.x1 + dx,
            y1: self.y1 + dy,
        }
    }

    pub fn join(&self, o: &Rect) -> Self {
        Rect {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    pub fn has(&self, [x, y]: P) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }

    pub fn holds(&self, o: &Rect) -> bool {
        o.x0 >= self.x0 && o.x1 <= self.x1 && o.y0 >= self.y0 && o.y1 <= self.y1
    }

    pub fn touches(&self, o: &Rect) -> bool {
        self.x0 <= o.x1 && o.x0 <= self.x1 && self.y0 <= o.y1 && o.y0 <= self.y1
    }

    /// The part of the line from `a` to `b` inside, as how far along each end of it is.
    fn cut(&self, a: P, b: P) -> Option<(f64, f64)> {
        let (mut t0, mut t1) = (0f64, 1f64);
        let d = [b[0] - a[0], b[1] - a[1]];
        for (p, q) in [
            (-d[0], a[0] - self.x0),
            (d[0], self.x1 - a[0]),
            (-d[1], a[1] - self.y0),
            (d[1], self.y1 - a[1]),
        ] {
            if p == 0. {
                if q < 0. {
                    return None;
                }
            } else if p < 0. {
                t0 = t0.max(q / p);
            } else {
                t1 = t1.min(q / p);
            }
        }
        (t0 <= t1).then_some((t0, t1))
    }

    /// Whether any part of a line through `points` is inside.
    pub fn crossed_by(&self, points: &[P], closed: bool) -> bool {
        sides(points, closed).any(|(a, b)| self.cut(a, b).is_some())
    }
}

/// Each side of a line through `points`, and the one back to its start when `closed`.
pub fn sides(points: &[P], closed: bool) -> impl Iterator<Item = (P, P)> + '_ {
    let last = (closed && points.len() > 2).then(|| (points[points.len() - 1], points[0]));
    points.windows(2).map(|w| (w[0], w[1])).chain(last)
}

/// How far `p` is from a line.
pub fn off_line(p: P, points: &[P], closed: bool) -> f64 {
    sides(points, closed)
        .map(|(a, b)| {
            let d = [b[0] - a[0], b[1] - a[1]];
            let long = d[0] * d[0] + d[1] * d[1];
            let t = if long > 0. {
                (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / long).clamp(0., 1.)
            } else {
                0.
            };
            dist(p, between(a, b, t))
        })
        .fold(f64::INFINITY, f64::min)
}

/// Whether `p` is inside a closed shape (between its lines, where they cross each other).
pub fn inside(p: P, points: &[P]) -> bool {
    sides(points, true)
        .filter(|(a, b)| {
            (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        })
        .count()
        % 2
        == 1
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Curve {
    #[default]
    Straight,
    Smooth,
    Elbow,
}

/// The short straight lines that a line through `points` is drawn as.
pub fn bend(points: Vec<P>, curve: Curve, closed: bool) -> Vec<P> {
    match curve {
        Curve::Straight => points,
        Curve::Elbow => {
            let mut out = Vec::with_capacity(points.len() * 3);
            out.extend(points.first());
            for w in points.windows(2) {
                let half = (w[0][1] + w[1][1]) / 2.;
                if w[0][0] != w[1][0] {
                    out.extend([[w[0][0], half], [w[1][0], half]]);
                }
                out.push(w[1]);
            }
            out
        }
        Curve::Smooth if points.len() < 3 => points,
        Curve::Smooth => smooth(&points, closed),
    }
}

/// A smooth line through every point. Each stretch is a cubic whose ends lean towards the
/// neighbouring points, less so the further off they are, so uneven spacing makes no loops.
fn smooth(points: &[P], closed: bool) -> Vec<P> {
    let n = points.len();
    let near = |i: usize, by: isize| -> Option<P> {
        let k = i as isize + by;
        if closed {
            Some(points[k.rem_euclid(n as isize) as usize])
        } else {
            points.get(usize::try_from(k).ok()?).copied()
        }
    };
    // Which way the line runs at each point.
    let lean: Vec<P> = (0..n)
        .map(|i| {
            let here = points[i];
            let step = |a: P, b: P| {
                let d = dist(a, b);
                (d > 0.).then(|| ([(b[0] - a[0]) / d, (b[1] - a[1]) / d], d))
            };
            let before = near(i, -1).and_then(|p| step(p, here));
            let after = near(i, 1).and_then(|p| step(here, p));
            match (before, after) {
                (Some((a, da)), Some((b, db))) => {
                    let t = da / (da + db);
                    [a[0] * (1. - t) + b[0] * t, a[1] * (1. - t) + b[1] * t]
                }
                (Some((v, _)), None) | (None, Some((v, _))) => v,
                (None, None) => [0., 0.],
            }
        })
        .collect();
    let mut out = vec![points[0]];
    for i in 0..if closed { n } else { n - 1 } {
        let j = (i + 1) % n;
        let (a, d) = (points[i], points[j]);
        let long = dist(a, d);
        let third = long / 3.;
        let b = [a[0] + lean[i][0] * third, a[1] + lean[i][1] * third];
        let c = [d[0] - lean[j][0] * third, d[1] - lean[j][1] * third];
        // Enough steps that none strays a quarter of a pixel from the curve.
        let steps = long.sqrt().ceil().clamp(1., 64.) as usize;
        for s in 1..=steps {
            let t = s as f64 / steps as f64;
            let u = 1. - t;
            let (wa, wb, wc, wd) = (u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t);
            out.push([
                a[0] * wa + b[0] * wb + c[0] * wc + d[0] * wd,
                a[1] * wa + b[1] * wb + c[1] * wc + d[1] * wd,
            ]);
        }
    }
    if closed {
        out.pop();
    }
    out
}

/// Leave out points too close to the last one to see: a coastline of thousands, zoomed out.
pub fn thin(points: &mut Vec<P>) {
    if points.len() < 16 {
        return;
    }
    let end = points[points.len() - 1];
    let mut last = points[0];
    let mut first = true;
    points.retain(|&p| {
        let keep = first || (p[0] - last[0]).abs() + (p[1] - last[1]).abs() > 0.7;
        first = false;
        if keep {
            last = p;
        }
        keep
    });
    if last != end {
        points.push(end);
    }
}

/// A stretch of a line, and how far along the whole line it starts.
pub type Piece = (f64, Vec<P>);

/// The stretches of a line inside `view`, so nothing is built that can't be seen.
pub fn cut_line(points: &[P], closed: bool, view: &Rect) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut along = 0.;
    // Whether the last piece runs up to where the next side starts.
    let mut open = false;
    for (a, b) in sides(points, closed) {
        let long = dist(a, b);
        match view.cut(a, b) {
            Some((t0, t1)) => {
                let end = if t1 >= 1. { b } else { between(a, b, t1) };
                match out.last_mut() {
                    Some((_, piece)) if open && t0 <= 0. => piece.push(end),
                    _ => out.push((along + long * t0, vec![between(a, b, t0), end])),
                }
                open = t1 >= 1.;
            }
            None => open = false,
        }
        along += long;
    }
    out
}

/// Cut a piece into dashes of `on` pixels, `on` apart. They keep their places along the line however
/// it is cut, so they don't crawl as it is dragged about.
pub fn dashes((start, points): &Piece, on: f64, out: &mut Vec<Vec<P>>) {
    let on = on.max(1.);
    let round = on * 2.;
    let mut along = *start;
    let mut dash: Vec<P> = Vec::new();
    if along.rem_euclid(round) < on {
        dash.push(points[0]);
    }
    for w in points.windows(2) {
        let long = dist(w[0], w[1]);
        let end = along + long;
        // Every change from on to off, or back, on this side.
        let mut k = (along / on).floor() + 1.;
        while k * on < end {
            let p = between(w[0], w[1], (k * on - along) / long);
            if k.rem_euclid(2.) == 1. {
                dash.push(p);
                out.push(std::mem::take(&mut dash));
            } else {
                dash = vec![p];
            }
            k += 1.;
        }
        if !dash.is_empty() {
            dash.push(w[1]);
        }
        along = end;
    }
    if dash.len() > 1 {
        out.push(dash);
    }
}

/// The part of a closed shape inside `view`. Where the shape goes in and out several times the parts
/// are joined along the view's edge, which is off screen.
pub fn cut_area(points: &[P], view: &Rect) -> Vec<P> {
    let mut shape = points.to_vec();
    for (axis, at, keep_less) in [
        (0, view.x0, false),
        (0, view.x1, true),
        (1, view.y0, false),
        (1, view.y1, true),
    ] {
        let within = |p: P| if keep_less { p[axis] <= at } else { p[axis] >= at };
        let mut out = Vec::with_capacity(shape.len() + 4);
        for i in 0..shape.len() {
            let (a, b) = (shape[(i + shape.len() - 1) % shape.len()], shape[i]);
            if within(a) != within(b) {
                let mut p = between(a, b, (at - a[axis]) / (b[axis] - a[axis]));
                p[axis] = at;
                out.push(p);
            }
            if within(b) {
                out.push(b);
            }
        }
        shape = out;
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Rect = Rect {
        x0: 0.,
        y0: 0.,
        x1: 100.,
        y1: 100.,
    };

    #[test]
    fn a_line_keeps_only_what_is_on_screen() {
        // In, out over the right edge, and back in lower down.
        let line = [[50., 10.], [150., 10.], [150., 50.], [50., 50.]];
        let cut = cut_line(&line, false, &VIEW);
        assert_eq!(cut.len(), 2);
        assert_eq!(cut[0], (0., vec![[50., 10.], [100., 10.]]));
        assert_eq!(cut[1], (190., vec![[100., 50.], [50., 50.]]));
        // Corners inside stay in one piece.
        let whole = [[1., 1.], [9., 1.], [9., 9.]];
        assert_eq!(cut_line(&whole, false, &VIEW), vec![(0., whole.to_vec())]);
        assert_eq!(cut_line(&whole, true, &VIEW)[0].1.len(), 4);
        // One that passes the corner by.
        assert!(cut_line(&[[-50., 40.], [40., -50.]], false, &VIEW).is_empty());
    }

    #[test]
    fn dashes_bend_round_corners_and_stay_put() {
        let mut out = Vec::new();
        dashes(&(0., vec![[0., 0.], [6., 0.], [6., 10.]]), 4., &mut out);
        assert_eq!(out, vec![vec![[0., 0.], [4., 0.]], vec![[6., 2.], [6., 6.]],]);
        // The same line cut 5 along: its dashes are where they were.
        let mut cut = Vec::new();
        dashes(&(5., vec![[5., 0.], [6., 0.], [6., 10.]]), 4., &mut cut);
        assert_eq!(cut, vec![vec![[6., 2.], [6., 6.]]]);
        // A dash goes round a corner in one piece.
        let mut round = Vec::new();
        dashes(&(0., vec![[0., 0.], [2., 0.], [2., 2.]]), 4., &mut round);
        assert_eq!(round, vec![vec![[0., 0.], [2., 0.], [2., 2.]]]);
    }

    #[test]
    fn an_area_is_cut_to_the_view() {
        let big = [[-1e7, -1e7], [1e7, -1e7], [1e7, 1e7], [-1e7, 1e7]];
        assert_eq!(Rect::around(cut_area(&big, &VIEW)), VIEW);
        let away = [[200., 200.], [300., 200.], [300., 300.]];
        assert!(cut_area(&away, &VIEW).is_empty());
    }

    #[test]
    fn a_smooth_line_goes_through_its_points_without_loops() {
        let points = vec![[0., 0.], [100., 0.], [101., 5.], [200., 80.]];
        let line = bend(points.clone(), Curve::Smooth, false);
        for p in &points {
            assert!(line.iter().any(|q| dist(*p, *q) < 1e-9), "{p:?}");
        }
        assert!(line.windows(2).all(|w| w[1][0] >= w[0][0]), "it never turns back");
        let ring = bend(points, Curve::Smooth, true);
        assert_ne!(ring[0], ring[ring.len() - 1]);
    }

    #[test]
    fn an_elbow_goes_down_across_and_down() {
        let line = bend(vec![[0., 0.], [10., 20.]], Curve::Elbow, false);
        assert_eq!(line, vec![[0., 0.], [0., 10.], [10., 10.], [10., 20.]]);
        let straight = bend(vec![[5., 0.], [5., 20.]], Curve::Elbow, false);
        assert_eq!(straight, vec![[5., 0.], [5., 20.]]);
    }

    #[test]
    fn thinning_keeps_the_ends() {
        let mut line: Vec<P> = (0..=1000).map(|i| [i as f64 / 100., 0.]).collect();
        thin(&mut line);
        assert!(line.len() < 20);
        assert_eq!((line[0], line[line.len() - 1]), ([0., 0.], [10., 0.]));
    }
}
