//! Which part of a canvas is on screen: fitting, zooming about a point, and keeping it in sight.

use lorewright_panel::{Camera, Node, Point};

use super::geom::{P, Rect};
use super::shape::Map;

/// Room left round shapes that were asked for with [`lorewright_panel::Cx::show`].
const MARGIN: f64 = 24.;

/// Which axes something applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axes {
    pub x: bool,
    pub y: bool,
}

impl Axes {
    fn of(node: &Node, prop: &str) -> Self {
        let word = node.props.text(prop).unwrap_or("both");
        Axes {
            x: matches!(word, "both" | "x"),
            y: matches!(word, "both" | "y"),
        }
    }
}

/// What a layer's points are measured in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    World,
    Screen,
    X,
    Y,
}

impl Space {
    pub fn of(name: Option<&str>) -> Self {
        match name {
            Some("screen") => Space::Screen,
            Some("x") => Space::X,
            Some("y") => Space::Y,
            _ => Space::World,
        }
    }
}

/// The props of a canvas that say how it moves.
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    /// What to show at first, and what `keep-inside` keeps to.
    pub first: Rect,
    pub zoom: Axes,
    pub pan: Axes,
    pub least: f64,
    pub most: f64,
    pub max_scale: f64,
    pub keep_inside: bool,
    /// Another size leaves everything where it is on screen, once the user has touched it.
    pub steady: bool,
    /// Pixels at the left, top, right and bottom that rulers cover.
    pub insets: [f64; 4],
}

impl Rules {
    pub fn of(node: &Node) -> Self {
        let n = |name: &str, or: f64| node.props.number(name).filter(|n| n.is_finite()).unwrap_or(or);
        let least = n("min-zoom", 0.2).max(1e-6);
        Rules {
            first: Rect::around([[n("x0", 0.), n("y0", 0.)], [n("x1", 1.), n("y1", 1.)]]),
            zoom: Axes::of(node, "zoom"),
            pan: Axes::of(node, "pan"),
            least,
            most: n("max-zoom", 40.).max(least),
            max_scale: n("max-scale", f64::INFINITY),
            keep_inside: node.props.flag("keep-inside"),
            steady: node.props.flag("steady"),
            insets: ["left", "top", "right", "bottom"].map(|side| n(&format!("inset-{side}"), 0.).max(0.)),
        }
    }

    /// Whether both axes share one scale: not when only one of them zooms.
    fn even(&self) -> bool {
        self.zoom.x == self.zoom.y
    }
}

/// What the view follows as the panel changes size, until the user moves it.
#[derive(Clone, Debug, PartialEq)]
enum Follow {
    First,
    These(Rect),
    Nothing,
}

/// The view: what is in the middle of the part no ruler covers, and the pixels to a unit along each axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub at: P,
    pub zoom: P,
}

#[derive(Debug)]
pub struct View {
    pub rules: Rules,
    /// The canvas's size in pixels; nothing is known until it has been laid out.
    pub size: P,
    pub look: Look,
    follow: Follow,
    /// The box round the shapes, which the view never leaves altogether.
    pub shapes: Rect,
    /// Asked for before the canvas had a size, in order: where it was left, and then a point to show.
    waiting: Vec<(Vec<Point>, Option<Camera>)>,
}

impl View {
    pub fn new(rules: Rules) -> Self {
        View {
            rules,
            size: [0., 0.],
            look: Look {
                at: [0., 0.],
                zoom: [1., 1.],
            },
            follow: Follow::First,
            shapes: Rect::EMPTY,
            waiting: Vec::new(),
        }
    }

    pub fn ready(&self) -> bool {
        self.size[0] > 0. && self.size[1] > 0.
    }

    /// The part of the canvas that no ruler covers, in pixels. Rulers never have more than most of a
    /// small canvas.
    pub fn open(&self) -> Rect {
        let [left, top, right, bottom] = self.rules.insets;
        let share = |k: usize, both: f64| (self.size[k] * 0.8 / both).min(1.);
        let (x, y) = (share(0, left + right), share(1, top + bottom));
        Rect {
            x0: left * x,
            y0: top * y,
            x1: self.size[0] - right * x,
            y1: self.size[1] - bottom * y,
        }
    }

    /// Take the rules of a new tree. A ruler that comes or goes leaves the rest where it is on screen.
    pub fn set_rules(&mut self, rules: Rules) {
        let was = self.open().middle();
        let moves = self.rules.insets != rules.insets;
        self.rules = rules;
        if !moves || !self.ready() {
            return;
        }
        let now = self.open().middle();
        for k in [0, 1] {
            self.look.at[k] += (now[k] - was[k]) / self.look.zoom[k];
        }
        self.settle();
    }

    /// Go on showing what the view follows.
    fn settle(&mut self) {
        match &self.follow {
            Follow::First => self.look = self.fit(self.rules.first),
            Follow::These(r) => self.look = self.fit_with_room(*r),
            Follow::Nothing => self.keep_in_sight(),
        }
    }

    /// The user has clicked on it, so a steady one follows nothing from now on.
    pub fn touch(&mut self) {
        if self.rules.steady && self.ready() {
            self.follow = Follow::Nothing;
        }
    }

    /// Whether the user or the panel has taken it away from the first view.
    pub fn moved(&self) -> bool {
        self.ready() && self.follow != Follow::First
    }

    /// The canvas is this big now. True when that moved the view.
    pub fn resize(&mut self, size: P) -> bool {
        if size == self.size || size[0] <= 0. || size[1] <= 0. {
            return false;
        }
        let was = self.open();
        self.size = size;
        let (before, now) = (self.look, self.open());
        // An axis in pixels keeps its start where it is; the rest keeps its middle, unless it is steady.
        if self.follow == Follow::Nothing {
            for k in [0, 1] {
                let scrolls = !self.rules.even() && [self.rules.zoom.y, self.rules.zoom.x][k];
                if self.rules.steady || scrolls {
                    let more = [now.w(), now.h()][k] - [was.w(), was.h()][k];
                    self.look.at[k] += more / 2. / self.look.zoom[k];
                }
            }
        }
        self.settle();
        for (points, camera) in std::mem::take(&mut self.waiting) {
            self.show(&points, camera);
        }
        self.look != before
    }

    /// The view that shows all of `r`.
    fn fit(&self, r: Rect) -> Look {
        let (w, h) = (self.open().w(), self.open().h());
        let scale = |room: f64, of: f64| {
            let z = room / of;
            // A box with no width or height says nothing about that axis.
            if of > 0. && z.is_finite() {
                z
            } else {
                f64::INFINITY
            }
        };
        let settle = |z: f64| {
            let z = z.min(self.rules.max_scale);
            if z.is_finite() { z } else { 1. }
        };
        let (zx, zy) = (scale(w, r.w()), scale(h, r.h()));
        let [x, y] = r.middle();
        if self.rules.even() {
            let z = settle(zx.min(zy));
            Look {
                at: [x, y],
                zoom: [z, z],
            }
        } else if self.rules.zoom.x {
            Look {
                at: [x, r.y0 + h / 2.],
                zoom: [settle(zx), 1.],
            }
        } else {
            Look {
                at: [r.x0 + w / 2., y],
                zoom: [1., settle(zy)],
            }
        }
    }

    /// [`View::fit`], with a margin, and no closer than the user may zoom.
    fn fit_with_room(&self, r: Rect) -> Look {
        let first = self.fit(self.rules.first);
        let mut look = self.fit(r);
        let open = [self.open().w(), self.open().h()];
        for k in [0, 1] {
            let axis = [self.rules.zoom.x, self.rules.zoom.y][k];
            if axis || self.rules.even() {
                let room = ((open[k] - MARGIN * 2.) / open[k]).max(0.5);
                look.zoom[k] = (look.zoom[k] * room)
                    .clamp(first.zoom[k] * self.rules.least, first.zoom[k] * self.rules.most);
            }
        }
        if self.rules.even() {
            let z = look.zoom[0].min(look.zoom[1]);
            look.zoom = [z, z];
        }
        look
    }

    /// How far in the view is, as times the first view.
    pub fn times(&self) -> f64 {
        let k = if self.rules.zoom.y && !self.rules.zoom.x {
            1
        } else {
            0
        };
        self.look.zoom[k] / self.fit(self.rules.first).zoom[k]
    }

    /// Bring points into view, or go to a camera, as the panel asks.
    pub fn show(&mut self, points: &[Point], camera: Option<Camera>) {
        if !self.ready() {
            self.waiting.push((points.to_vec(), camera));
            return;
        }
        if let Some(c) = camera {
            let sound = [c.x, c.y, c.zoom_x, c.zoom_y].iter().all(|n| n.is_finite());
            if !sound || c.zoom_x <= 0. || c.zoom_y <= 0. {
                return;
            }
            let zoom_y = if self.rules.even() { c.zoom_x } else { c.zoom_y };
            self.look = Look {
                at: [c.x, c.y],
                zoom: [c.zoom_x, zoom_y],
            };
            self.follow = Follow::Nothing;
            self.zoom_by(1., self.open().middle());
            return;
        }
        let r = Rect::around(
            points
                .iter()
                .map(|p| [p.x, p.y])
                .filter(|p| p[0].is_finite() && p[1].is_finite()),
        );
        if r.is_empty() {
            return;
        }
        let first = self.rules.first;
        if r == first {
            self.follow = Follow::First;
            self.look = self.fit(first);
        } else if r.w() == 0. && r.h() == 0. {
            // One place: go there without changing how close the view is, unless it's in sight.
            let map = self.map(Space::World);
            let open = self.open();
            let room = (open.w().min(open.h()) / 4.).min(MARGIN * 2.);
            if !open.grow(-room).has(map.px(r.middle())) {
                self.look.at = r.middle();
                self.follow = Follow::Nothing;
                self.keep_in_sight();
            }
        } else {
            self.follow = Follow::These(r);
            self.look = self.fit_with_room(r);
            self.keep_in_sight();
        }
    }

    pub fn camera(&self) -> Camera {
        Camera {
            x: self.look.at[0],
            y: self.look.at[1],
            zoom_x: self.look.zoom[0],
            zoom_y: self.look.zoom[1],
        }
    }

    pub fn map(&self, space: Space) -> Map {
        let Look { at, zoom } = self.look;
        let middle = self.open().middle();
        let off = [middle[0] - at[0] * zoom[0], middle[1] - at[1] * zoom[1]];
        let size = if self.rules.zoom.y && !self.rules.zoom.x {
            zoom[1]
        } else {
            zoom[0]
        };
        match space {
            Space::World => Map {
                scale: zoom,
                off,
                size,
            },
            Space::Screen => Map {
                scale: [1., 1.],
                off: [0., 0.],
                size: 1.,
            },
            Space::X => Map {
                scale: [zoom[0], 1.],
                off: [off[0], 0.],
                size,
            },
            Space::Y => Map {
                scale: [1., zoom[1]],
                off: [0., off[1]],
                size,
            },
        }
    }

    /// Zoom by `factor`, keeping what is under `about` (pixels) where it is.
    pub fn zoom_by(&mut self, factor: f64, about: P) {
        let under = self.map(Space::World).units(about);
        let first = self.fit(self.rules.first);
        let zooms = [self.rules.zoom.x, self.rules.zoom.y];
        let middle = self.open().middle();
        for k in [0, 1] {
            // Next to an axis that zooms, the other is in pixels, whatever camera was asked for.
            self.look.zoom[k] = if zooms[k] || self.rules.even() {
                (self.look.zoom[k] * factor)
                    .clamp(first.zoom[k] * self.rules.least, first.zoom[k] * self.rules.most)
            } else {
                first.zoom[k]
            };
            self.look.at[k] = under[k] - (about[k] - middle[k]) / self.look.zoom[k];
        }
        self.follow = Follow::Nothing;
        self.keep_in_sight();
    }

    /// Move what is on screen by pixels, along the axes that `pan` allows. True if it moved.
    pub fn pan_by(&mut self, by: P) -> bool {
        let before = self.look;
        for (k, may) in [(0, self.rules.pan.x), (1, self.rules.pan.y)] {
            if may {
                self.look.at[k] -= by[k] / self.look.zoom[k];
            }
        }
        self.keep_in_sight();
        let moved = self.look != before;
        if moved {
            self.follow = Follow::Nothing;
        }
        moved
    }

    /// Go back to the first view.
    pub fn reset(&mut self) {
        self.follow = Follow::First;
        self.look = self.fit(self.rules.first);
    }

    /// With `keep-inside`, stop at the edges. Without, keep something in the middle of the view, so
    /// a long drag never leaves the user looking at nothing with no way back.
    fn keep_in_sight(&mut self) {
        let all = if self.rules.keep_inside {
            self.rules.first
        } else {
            self.rules.first.join(&self.shapes)
        };
        let open = [self.open().w(), self.open().h()];
        for (k, from, to) in [(0, all.x0, all.x1), (1, all.y0, all.y1)] {
            let pixels = !self.rules.even() && ![self.rules.zoom.x, self.rules.zoom.y][k];
            let half = open[k] / 2. / self.look.zoom[k];
            let at = &mut self.look.at[k];
            *at = if !self.rules.keep_inside {
                at.clamp(from, to)
            } else if to - from > half * 2. {
                at.clamp(from + half, to - half)
            } else if pixels {
                from + half
            } else {
                (from + to) / 2.
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_panel::{at, canvas};

    fn view(node: Node, w: f64, h: f64) -> View {
        let mut v = View::new(Rules::of(&node));
        v.resize([w, h]);
        v
    }

    fn square() -> Node {
        canvas("c", at(0., 0.), at(10., 10.), [])
    }

    #[test]
    fn the_first_view_fits_and_follows_the_size_until_moved() {
        let mut v = view(square(), 200., 100.);
        assert_eq!(
            v.look,
            Look {
                at: [5., 5.],
                zoom: [10., 10.]
            }
        );
        v.resize([400., 400.]);
        assert_eq!(v.look.zoom, [40., 40.]);
        v.zoom_by(2., [0., 0.]);
        v.resize([200., 100.]);
        assert_eq!(v.look.zoom, [80., 80.], "the user's own zoom stays");
        v.reset();
        assert_eq!((v.look.zoom, v.times()), ([10., 10.], 1.));
        let small = view(square().prop("max-scale", 1), 200., 100.);
        assert_eq!(small.look.zoom, [1., 1.]);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let mut v = view(square(), 200., 100.);
        let before = v.map(Space::World).units([80., 40.]);
        v.zoom_by(3., [80., 40.]);
        let after = v.map(Space::World).units([80., 40.]);
        assert!((before[0] - after[0]).abs() < 1e-9 && (before[1] - after[1]).abs() < 1e-9);
        v.zoom_by(1e9, [80., 40.]);
        assert!((v.times() - 40.).abs() < 1e-9, "no closer than max-zoom");
    }

    #[test]
    fn one_axis_zooms_while_the_other_is_in_pixels() {
        let strip = canvas("t", at(0., 0.), at(1000., 600.), [])
            .prop("zoom", "x")
            .prop("keep-inside", true);
        let mut v = view(strip, 500., 200.);
        assert_eq!(v.look.zoom, [0.5, 1.]);
        assert_eq!(v.map(Space::World).px([0., 0.]), [0., 0.], "it starts at the top");
        v.zoom_by(4., [0., 0.]);
        assert_eq!(v.look.zoom, [2., 1.]);
        v.pan_by([0., -1000.]);
        assert_eq!(
            v.map(Space::World).px([0., 600.])[1],
            200.,
            "and stops at the bottom"
        );
        assert_eq!(
            v.map(Space::X).px([0., 7.]),
            [0., 7.],
            "a ruler doesn't scroll away"
        );
    }

    #[test]
    fn the_view_keeps_clear_of_rulers() {
        let strip = || {
            canvas("t", at(0., 0.), at(1000., 600.), [])
                .prop("zoom", "x")
                .prop("keep-inside", true)
        };
        let ruled = || strip().prop("inset-left", 100).prop("inset-top", 50);
        let mut v = view(ruled(), 600., 250.);
        let px = |v: &View, p| v.map(Space::World).px(p);
        assert_eq!(px(&v, [0., 0.]), [100., 50.], "it starts beside them");
        assert_eq!(px(&v, [1000., 0.])[0], 600.);
        assert_eq!(v.map(Space::X).px([0., 7.]), [100., 7.]);
        v.pan_by([1e6, -1e6]);
        assert_eq!(px(&v, [0., 600.]), [100., 250.], "and stops there");
        v.zoom_by(4., [100., 100.]);
        assert_eq!(px(&v, [0., 0.])[0], 100.);
        v.show(&[at(400., 0.), at(600., 600.)], None);
        assert_eq!(px(&v, [500., 0.])[0], 350., "in the middle of what is left");
        v.show(&[at(0., 0.)], None);
        assert_eq!(px(&v, [0., 0.]), [100., 50.], "behind a ruler isn't in sight");

        // One taken away leaves the rest where it was, unless that is past the edge.
        v.zoom_by(2., [300., 100.]);
        v.pan_by([-300., -100.]);
        let was = px(&v, [500., 300.]);
        v.set_rules(Rules::of(&strip()));
        assert_eq!(px(&v, [500., 300.]), was);

        let mut tiny = view(ruled(), 60., 30.);
        assert!(tiny.open().w() > 0. && tiny.look.zoom[0] > 0.);
        tiny.pan_by([5., 5.]);
        assert!(tiny.look.at.iter().all(|n| n.is_finite()));
    }

    #[test]
    fn a_steady_view_stays_when_something_opens_beside_it() {
        let mut v = view(square().prop("steady", true), 200., 100.);
        v.resize([400., 200.]);
        assert_eq!(v.look.zoom, [20., 20.], "untouched, it is still fitted");
        v.touch();
        let was = v.map(Space::World).px([3., 4.]);
        for size in [[300., 200.], [300., 120.], [400., 200.]] {
            v.resize(size);
            assert_eq!(v.map(Space::World).px([3., 4.]), was);
        }
    }

    #[test]
    fn a_long_drag_never_loses_the_shapes() {
        let mut v = view(square(), 200., 100.);
        v.pan_by([1e6, 0.]);
        assert_eq!(v.look.at[0], 0.);
        v.shapes = Rect::around([[-50., 0.], [10., 10.]]);
        v.pan_by([1e6, 0.]);
        assert_eq!(v.look.at[0], -50.);
    }

    #[test]
    fn showing_points() {
        let mut v = View::new(Rules::of(&square()));
        v.show(&[at(2., 2.), at(4., 4.)], None);
        v.resize([148., 148.]);
        assert_eq!(v.look.at, [3., 3.], "one asked for early waits for the size");
        assert!((v.look.zoom[0] - 50.).abs() < 1e-9, "with a margin round it");
        let left = v.camera();
        let mut again = View::new(Rules::of(&square()));
        again.show(&[], Some(left));
        again.show(&[at(3.1, 3.)], None);
        again.resize([148., 148.]);
        assert_eq!(
            again.camera(),
            left,
            "put back first, then asked for a place in sight"
        );
        let before = v.look;
        v.show(&[at(3.1, 3.)], None);
        assert_eq!(v.look, before, "a place in sight moves nothing");
        v.show(&[at(9., 9.)], None);
        assert_eq!((v.look.at, v.look.zoom), ([9., 9.], before.zoom));
        v.show(&[at(0., 0.), at(10., 10.)], None);
        assert_eq!(v.times(), 1., "its own corners are its first view");
        v.show(
            &[],
            Some(Camera {
                x: 5.,
                y: 5.,
                zoom_x: 1e9,
                zoom_y: 1e9,
            }),
        );
        assert!((v.times() - 40.).abs() < 1e-9);
    }
}
