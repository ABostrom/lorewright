//! Changing a map, with nothing of how it looks: what is on it ([`Sheet`]), with undo and redo, and
//! a shape being drawn corner by corner ([`Drawing`]).

use std::collections::{BTreeMap, BTreeSet};

use crate::map::{Feature, Pt};

/// How a place is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Point,
    Line,
    Area,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Point, Shape::Line, Shape::Area];

    /// What a note of these traits is usually drawn as.
    pub fn for_traits(traits: &[String]) -> Shape {
        match traits.first().map(String::as_str) {
            Some("waterway" | "range") => Shape::Line,
            Some("region" | "continent" | "feature" | "realm") => Shape::Area,
            _ => Shape::Point,
        }
    }

    pub fn of(f: &Feature) -> Shape {
        match f {
            Feature::Point { .. } => Shape::Point,
            Feature::Line { .. } => Shape::Line,
            Feature::Area { .. } => Shape::Area,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Shape::Point => "a point",
            Shape::Line => "a line",
            Shape::Area => "an area",
        }
    }

    /// The fewest corners one of its pieces can have.
    pub fn least(self) -> usize {
        match self {
            Shape::Point => 1,
            Shape::Line => 2,
            Shape::Area => 3,
        }
    }

    fn feature(self, pts: Vec<Pt>, label: Option<Pt>) -> Feature {
        match self {
            Shape::Point => Feature::Point { at: pts[0] },
            Shape::Line => Feature::Line {
                parts: vec![pts],
                label,
            },
            Shape::Area => Feature::Area {
                parts: vec![pts],
                label,
            },
        }
    }
}

/// The pieces of a line or an area; none of a point.
pub fn parts(f: &Feature) -> &[Vec<Pt>] {
    match f {
        Feature::Point { .. } => &[],
        Feature::Line { parts, .. } | Feature::Area { parts, .. } => parts,
    }
}

fn parts_mut(f: &mut Feature) -> Option<&mut Vec<Vec<Pt>>> {
    match f {
        Feature::Point { .. } => None,
        Feature::Line { parts, .. } | Feature::Area { parts, .. } => Some(parts),
    }
}

/// How many sides a piece has: an area's last corner is joined to its first.
pub fn sides(shape: Shape, corners: usize) -> usize {
    match shape {
        Shape::Area if corners > 2 => corners,
        _ => corners.saturating_sub(1),
    }
}

/// Move a place, one corner of it, or (with `label`) only its name, by `d` (map fractions).
pub fn shift(f: &mut Feature, d: Pt, vertex: Option<(usize, usize)>, label: bool) {
    let mv = |p: &mut Pt| {
        p[0] = (p[0] + d[0]).clamp(0., 1.);
        p[1] = (p[1] + d[1]).clamp(0., 1.);
    };
    let middle = f.label_at();
    match f {
        Feature::Point { at } => mv(at),
        Feature::Line { parts, label: l } | Feature::Area { parts, label: l } => match vertex {
            _ if label => mv(l.get_or_insert(middle)),
            Some((part, k)) => {
                // Move every corner sitting on this one too, so branches stay joined.
                if let Some(old) = parts.get(part).and_then(|pp| pp.get(k)).copied() {
                    parts.iter_mut().flatten().filter(|p| **p == old).for_each(mv)
                }
            }
            None => {
                parts.iter_mut().flatten().for_each(mv);
                if let Some(l) = l {
                    mv(l)
                }
            }
        },
    }
}

/// Put a line's or area's name back in its middle.
pub fn reset_label(f: &mut Feature) -> bool {
    match f {
        Feature::Line { label, .. } | Feature::Area { label, .. } => label.take().is_some(),
        Feature::Point { .. } => false,
    }
}

/// Round to four places, as the map file keeps them.
pub fn round(p: Pt) -> Pt {
    p.map(|v| (v * 10000.).round() / 10000.)
}

pub fn round_all(f: &mut Feature) {
    match f {
        Feature::Point { at } => *at = round(*at),
        Feature::Line { parts, label } | Feature::Area { parts, label } => {
            parts.iter_mut().flatten().for_each(|p| *p = round(*p));
            if let Some(l) = label {
                *l = round(*l)
            }
        }
    }
}

type Places = BTreeMap<String, Feature>;

/// Places changed on a map, by name; None for one taken off it.
pub type Changes = BTreeMap<String, Option<Feature>>;

/// What is on a map while it is edited.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    places: Places,
    undo: Vec<Places>,
    redo: Vec<Places>,
    /// The places changed since the last save.
    pub changed: BTreeSet<String>,
}

impl Sheet {
    pub fn new(places: Places) -> Self {
        Sheet {
            places,
            ..Default::default()
        }
    }

    /// The map file was read again: what it holds now, with undo as it was. Only for a sheet with
    /// nothing unsaved.
    pub fn read_again(&mut self, places: Places) {
        self.places = places;
    }

    pub fn places(&self) -> &Places {
        &self.places
    }

    /// What to save: the places changed since the last time, None for one taken off the map.
    pub fn changes(&self) -> Changes {
        let now = |name: &String| (name.clone(), self.get(name).cloned());
        self.changed.iter().map(now).collect()
    }

    pub fn get(&self, name: &str) -> Option<&Feature> {
        self.places.get(name)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Change the place `name`, as one step of undo. `f` gets it as it is (None: not on the map) and
    /// gives what it becomes (None: taken off).
    pub fn change(&mut self, name: &str, f: impl FnOnce(Option<Feature>) -> Option<Feature>) {
        let old = self.places.get(name).cloned();
        let mut new = f(old.clone());
        if let Some(n) = &mut new {
            round_all(n);
        }
        if new == old {
            return;
        }
        self.undo.push(self.places.clone());
        self.redo.clear();
        self.changed.insert(name.into());
        match new {
            Some(f) => self.places.insert(name.into(), f),
            None => self.places.remove(name),
        };
    }

    fn step(&mut self, back: bool) {
        let (from, to) = match back {
            true => (&mut self.undo, &mut self.redo),
            false => (&mut self.redo, &mut self.undo),
        };
        let Some(then) = from.pop() else { return };
        for name in self.places.keys().chain(then.keys()) {
            if self.places.get(name) != then.get(name) {
                self.changed.insert(name.clone());
            }
        }
        to.push(std::mem::replace(&mut self.places, then));
    }

    pub fn undo(&mut self) {
        self.step(true);
    }

    pub fn redo(&mut self) {
        self.step(false);
    }

    /// Take away a corner. A line keeps two and an area three: below that the whole piece goes, unless
    /// it is the only one.
    pub fn remove_corner(&mut self, name: &str, part: usize, corner: usize) {
        let Some(f) = self.get(name) else { return };
        let Some(piece) = parts(f).get(part) else { return };
        if piece.len() <= Shape::of(f).least() {
            return self.remove_part(name, part);
        }
        self.change(name, |f| {
            let mut f = f?;
            let piece = parts_mut(&mut f)?.get_mut(part)?;
            if corner < piece.len() {
                piece.remove(corner);
            }
            Some(f)
        });
    }

    /// Take away a branch of a line, or a piece of an area, unless it is the only one.
    pub fn remove_part(&mut self, name: &str, part: usize) {
        let many = self.get(name).is_some_and(|f| parts(f).len() > 1);
        if many {
            self.change(name, |f| {
                let mut f = f?;
                let all = parts_mut(&mut f)?;
                if part < all.len() {
                    all.remove(part);
                }
                Some(f)
            });
        }
    }

    /// Put a finished drawing on the map. Too few corners for its shape changes nothing.
    pub fn finish(&mut self, d: Drawing) {
        if d.pts.len() < d.shape.least() {
            return;
        }
        let name = d.name.clone();
        self.change(&name, |old| match old {
            Some(mut f) if d.branch => {
                d.join(&mut f);
                Some(f)
            }
            _ => Some(d.shape.feature(d.pts, None)),
        });
    }

    /// Make `name` an area with this outline, keeping where its name was put.
    pub fn fill(&mut self, name: &str, outline: Vec<Pt>) {
        self.change(name, |old| {
            let label = match old {
                Some(Feature::Line { label, .. } | Feature::Area { label, .. }) => label,
                _ => None,
            };
            Some(Shape::Area.feature(outline, label))
        });
    }
}

/// Lay these over what a map file holds now. Only they are written, so that whatever else came into the
/// file while they were being made (from a sync, a generator, a text editor) stays as it is.
pub fn lay(changes: Changes, places: &mut Places) {
    for (name, f) in changes {
        match f {
            Some(f) => places.insert(name, f),
            None => places.remove(&name),
        };
    }
}

/// A shape being drawn, corner by corner.
#[derive(Clone, Debug)]
pub struct Drawing {
    pub name: String,
    pub shape: Shape,
    pub pts: Vec<Pt>,
    /// Add these corners to the place's shape as another branch, instead of replacing it.
    pub branch: bool,
    /// Corners of the branch that land on a side of the shape it joins: (piece, after which corner,
    /// where). That side gets a corner there too, so the two stay joined.
    joins: Vec<(usize, usize, Pt)>,
    /// How many corners there were after each click, so that taking one back takes a traced stretch.
    stops: Vec<usize>,
}

impl Drawing {
    /// `from`: the corner of a line that it is drawn on from.
    pub fn new(name: &str, shape: Shape, branch: bool, from: Option<Pt>) -> Self {
        Drawing {
            name: name.into(),
            shape,
            branch,
            stops: from.iter().map(|_| 1).collect(),
            pts: from.into_iter().collect(),
            joins: Vec::new(),
        }
    }

    /// While adding a branch to `to`, pull a click onto it: onto a corner, or a side. `far` measures how
    /// many pixels are between two points; only ten will do.
    pub fn snap(&mut self, to: Option<&Feature>, at: Pt, far: impl Fn(Pt, Pt) -> f64) -> Pt {
        let Some(f) = to.filter(|_| self.branch) else {
            return at;
        };
        let mut best: (f64, Pt, Option<(usize, usize)>) = (10., at, None);
        let mut offer = |dist: f64, pt: Pt, side| {
            if dist <= best.0 {
                best = (dist, pt, side);
            }
        };
        for (pi, piece) in parts(f).iter().enumerate() {
            for k in 0..sides(self.shape, piece.len()) {
                let (a, b) = (piece[k], piece[(k + 1) % piece.len()]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = dx * dx + dy * dy;
                if len == 0. {
                    continue;
                }
                let t = (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / len).clamp(0., 1.);
                let q = round([a[0] + t * dx, a[1] + t * dy]);
                if q != a && q != b {
                    offer(far(q, at), q, Some((pi, k)));
                }
            }
            // A corner wins over the sides that meet in it.
            for q in piece {
                offer(far(*q, at) - 2., *q, None);
            }
        }
        let (_, pt, side) = best;
        if let Some((part, after)) = side {
            self.joins.push((part, after, pt));
        }
        pt
    }

    /// Add a click, with the corners traced on the way to it.
    pub fn add(&mut self, traced: impl IntoIterator<Item = Pt>, at: Pt) {
        self.pts.extend(traced.into_iter().map(round));
        self.pts.push(at);
        self.stops.push(self.pts.len());
    }

    /// Take back the last click.
    pub fn back(&mut self) {
        self.stops.pop();
        let keep = self.stops.last().copied().unwrap_or(0);
        for gone in self.pts.split_off(keep.min(self.pts.len())) {
            if let Some(j) = self.joins.iter().rposition(|j| j.2 == gone) {
                self.joins.remove(j);
            }
        }
    }

    /// Add it to the shape it is a branch of.
    fn join(self, f: &mut Feature) {
        let is_line = self.shape == Shape::Line;
        let Some(parts) = parts_mut(f) else { return };
        // A line drawn on from one of its ends simply grows longer.
        let start = self.pts[0];
        if is_line && let Some(p) = parts.iter_mut().find(|p| p.last() == Some(&start)) {
            p.extend_from_slice(&self.pts[1..]);
            return;
        }
        if is_line && let Some(p) = parts.iter_mut().find(|p| p.first() == Some(&start)) {
            p.splice(0..0, self.pts[1..].iter().rev().copied());
            return;
        }
        // Later sides first, so that the places of the earlier ones stay right.
        let mut joins = self.joins;
        joins.sort_by_key(|j| std::cmp::Reverse((j.0, j.1)));
        for (part, after, at) in joins {
            if let Some(p) = parts.get_mut(part) {
                p.insert(after + 1, at);
            }
        }
        parts.push(self.pts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn river() -> Sheet {
        let f = Shape::Line.feature(vec![[0.1, 0.1], [0.3, 0.1], [0.5, 0.1]], None);
        Sheet::new([("River".to_string(), f)].into())
    }

    fn pieces(s: &Sheet) -> &[Vec<Pt>] {
        parts(s.get("River").unwrap())
    }

    /// A thousand pixels to the map.
    fn far(a: Pt, b: Pt) -> f64 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() * 1000.
    }

    #[test]
    fn undo_and_redo_go_through_every_change() {
        let mut s = river();
        s.change("River", |f| {
            let mut f = f?;
            shift(&mut f, [0.1, 0.], None, false);
            Some(f)
        });
        s.change("River", |_| None);
        assert!(s.get("River").is_none());
        s.undo();
        assert_eq!(pieces(&s)[0][0], [0.2, 0.1]);
        s.undo();
        assert_eq!(pieces(&s)[0][0], [0.1, 0.1]);
        assert!(!s.can_undo());
        s.redo();
        assert_eq!(pieces(&s)[0][0], [0.2, 0.1]);
        assert_eq!(s.changed.iter().collect::<Vec<_>>(), ["River"]);
        // A change that changes nothing is no step.
        s.change("River", |f| f);
        assert!(s.can_redo());
    }

    #[test]
    fn a_branch_joins_the_side_it_starts_on() {
        let mut s = river();
        let mut d = Drawing::new("River", Shape::Line, true, None);
        let at = d.snap(s.get("River"), [0.2, 0.105], far);
        assert_eq!(at, [0.2, 0.1]);
        d.add([], at);
        d.add([], [0.2, 0.4]);
        s.finish(d);
        assert_eq!(pieces(&s)[0], [[0.1, 0.1], [0.2, 0.1], [0.3, 0.1], [0.5, 0.1]]);
        assert_eq!(pieces(&s)[1], [[0.2, 0.1], [0.2, 0.4]]);
        // Moving the corner they share moves both.
        s.change("River", |f| {
            let mut f = f?;
            shift(&mut f, [0., 0.1], Some((1, 0)), false);
            Some(f)
        });
        assert_eq!((pieces(&s)[0][1], pieces(&s)[1][0]), ([0.2, 0.2], [0.2, 0.2]));
    }

    #[test]
    fn a_corner_wins_over_the_side_beside_it() {
        let s = river();
        let mut d = Drawing::new("River", Shape::Line, true, None);
        assert_eq!(d.snap(s.get("River"), [0.301, 0.105], far), [0.3, 0.1]);
        assert_eq!(d.snap(s.get("River"), [0.3, 0.2], far), [0.3, 0.2], "too far off");
    }

    #[test]
    fn drawing_on_from_an_end_makes_the_line_longer() {
        for (end, at) in [([0.5, 0.1], 3), ([0.1, 0.1], 0)] {
            let mut s = river();
            let mut d = Drawing::new("River", Shape::Line, true, Some(end));
            d.add([[0.55, 0.2]], [0.6, 0.3]);
            s.finish(d);
            assert_eq!(pieces(&s).len(), 1);
            assert_eq!(pieces(&s)[0].len(), 5);
            assert_eq!(pieces(&s)[0][if at == 0 { 0 } else { 4 }], [0.6, 0.3]);
        }
    }

    #[test]
    fn taking_a_click_back_takes_the_stretch_traced_to_it() {
        let mut d = Drawing::new("Road", Shape::Line, false, None);
        d.add([], [0.1, 0.1]);
        d.add([[0.12, 0.1], [0.15, 0.1]], [0.2, 0.1]);
        assert_eq!(d.pts.len(), 4);
        d.back();
        assert_eq!(d.pts, [[0.1, 0.1]]);
        // One corner isn't a line.
        let mut s = river();
        s.finish(d);
        assert!(s.get("Road").is_none() && !s.can_undo());
    }

    #[test]
    fn the_last_corners_of_a_piece_go_with_it_but_never_the_last_piece() {
        let mut s = river();
        s.remove_corner("River", 0, 1);
        assert_eq!(pieces(&s)[0].len(), 2);
        s.remove_corner("River", 0, 1);
        assert_eq!(pieces(&s)[0].len(), 2, "the only piece stays");
        let mut d = Drawing::new("River", Shape::Line, true, None);
        d.add([], [0.7, 0.7]);
        d.add([], [0.8, 0.8]);
        s.finish(d);
        s.remove_corner("River", 1, 0);
        assert_eq!(pieces(&s).len(), 1);
    }

    #[test]
    fn saving_changes_nothing_but_what_was_edited() {
        let point = |x| Feature::Point { at: [x, 0.5] };
        let on =
            |all: &[(&str, f64)]| -> Places { all.iter().map(|(n, x)| (n.to_string(), point(*x))).collect() };
        let mut s = Sheet::new(on(&[("Town", 0.1), ("Inn", 0.2), ("Mill", 0.3)]));
        s.change("Town", |_| Some(point(0.5)));
        s.change("Inn", |_| None);
        // Meanwhile the mill was moved, the inn too, and a well was added.
        let mut disk = on(&[("Town", 0.1), ("Inn", 0.25), ("Mill", 0.9), ("Well", 0.4)]);
        lay(s.changes(), &mut disk);
        assert_eq!(disk, on(&[("Town", 0.5), ("Mill", 0.9), ("Well", 0.4)]));
    }
}
