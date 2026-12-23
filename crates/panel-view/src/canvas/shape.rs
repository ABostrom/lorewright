//! A layer's shapes, read once when they arrive, and where each lies on screen.
//!
//! A panel sends shapes as names and values. Looking props up by name for 30,000 shapes in every
//! frame would cost more than drawing them, so [`Item`] holds them worked out.

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;

use gpui_kit::{CursorStyle, SharedString};
use lorewright_panel::{Props, Shape, Value};

use super::camera::Space;
use super::geom::{self, Curve, P, Rect};

/// How far from a shape a click still counts, in pixels.
pub const SLOP: f64 = 4.;
/// The most shapes a layer may have. A panel that sends more has lost count, and each costs memory.
pub const MOST: usize = 50_000;
/// How long a dash is when `dash` is only a flag.
const DASH: f64 = 4.;
/// Text smaller than this can't be read, so it isn't drawn.
pub const SMALLEST_TEXT: f64 = 4.;
/// Letters are drawn into a picture of their own at each size, so there has to be a largest.
const LARGEST_TEXT: f64 = 300.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Free,
    X,
    Y,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ends {
    pub start: bool,
    pub end: bool,
}

/// Whether a drawing scale is one a layer or shape is drawn at, as times the first view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zooms(f64, f64);

impl Zooms {
    pub fn of(props: &Props) -> Self {
        Zooms(
            props.number("min-zoom").unwrap_or(0.),
            props.number("max-zoom").unwrap_or(f64::INFINITY),
        )
    }

    pub fn has(self, zoom: f64) -> bool {
        // A hair of room, so that `max-zoom: 1` includes the first view itself.
        zoom >= self.0 * 0.9999 && zoom <= self.1 * 1.0001
    }
}

#[derive(Clone, Debug)]
pub enum Kind {
    Line {
        curve: Curve,
        arrow: Ends,
    },
    Area {
        curve: Curve,
    },
    Circle {
        outline: f32,
    },
    Rect {
        sized: Option<(f64, f64)>,
        rounded: f32,
        fade: Ends,
    },
    Label(Label),
    Image(Picture),
    Handle {
        of: Option<(String, Option<usize>)>,
    },
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub name: SharedString,
    /// The panel makes it itself.
    pub blob: bool,
    /// Whole and in proportion, and not stretched to its corners.
    pub contain: bool,
}

#[derive(Clone, Debug)]
pub struct Label {
    /// Which part of the text sits on the point: 0 its left or top, 1 its right or bottom.
    pub anchor: (f64, f64),
    pub by: P,
    pub strong: bool,
    pub italic: bool,
    pub halo: Option<Ink>,
    pub cull: bool,
    /// One that culls keeps off circles too, but for its own.
    pub off_dots: bool,
    pub width: Option<f64>,
    pub wrap: bool,
    /// How big the text came out, and at what height it was measured, so that it is measured once.
    pub measured: Cell<Option<(f32, f64, f64)>>,
}

/// One of the colours a layer uses, as its place in [`Layer::inks`].
pub type Ink = u16;
/// The panel's background, for a `halo` that names no colour.
pub const PAPER: Ink = 0;

#[derive(Clone, Debug)]
pub struct Item {
    pub kind: Kind,
    pub key: SharedString,
    pub points: Vec<P>,
    /// The box round the points, in the layer's units.
    pub bounds: Rect,
    pub size: f32,
    pub colour: Option<Ink>,
    pub fill: Option<Ink>,
    /// `fill` is slanting lines.
    pub hatch: bool,
    pub dash: Option<f64>,
    pub text: SharedString,
    pub tip: SharedString,
    pub drag: Option<Axis>,
    pub with: Vec<String>,
    /// The keys of the shapes that are lit while this one is pointed at, and light it.
    pub near: Vec<String>,
    /// Drawn only while lit.
    pub only_near: bool,
    /// How it looks while lit, where that is different.
    pub glow: Option<Glow>,
    pub accept: Vec<String>,
    pub zooms: Zooms,
    pub scales: bool,
    pub opacity: f32,
    pub cursor: Option<CursorStyle>,
}

/// What changes about a shape while it is lit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glow {
    colour: Option<Ink>,
    fill: Option<Ink>,
    size: Option<f32>,
}

/// The colours a layer's shapes use, each held once.
struct Inks {
    names: Vec<SharedString>,
    known: HashMap<String, Ink>,
}

impl Inks {
    fn of(&mut self, name: &str) -> Option<Ink> {
        if name.is_empty() {
            return None;
        }
        if let Some(ink) = self.known.get(name) {
            return Some(*ink);
        }
        let ink = Ink::try_from(self.names.len()).ok()?;
        self.names.push(name.to_string().into());
        self.known.insert(name.into(), ink);
        Some(ink)
    }
}

pub struct Layer {
    pub key: String,
    /// The `rev` the last tree gave it, and whether its shapes are still those of an older one.
    pub rev: String,
    pub stale: bool,
    pub space: Space,
    pub zooms: Zooms,
    pub hidden: bool,
    pub items: Vec<Item>,
    pub inks: Vec<SharedString>,
    /// Some of it looks different while lit.
    pub glows: bool,
    /// The box round everything in it, in its own units.
    pub bounds: Rect,
}

impl Layer {
    pub fn new(key: &str) -> Self {
        Layer {
            key: key.into(),
            rev: String::new(),
            stale: true,
            space: Space::World,
            zooms: Zooms(0., f64::INFINITY),
            hidden: false,
            items: Vec::new(),
            inks: Vec::new(),
            glows: false,
            bounds: Rect::EMPTY,
        }
    }

    /// Take new shapes, and say how many were too many. What can't be drawn is left out, and a prop
    /// this version doesn't know is no reason to leave a shape out.
    pub fn fill(&mut self, shapes: Vec<Shape>) -> usize {
        let over = shapes.len().saturating_sub(MOST);
        let mut inks = Inks {
            names: vec!["background".into()],
            known: HashMap::from([("background".to_string(), PAPER)]),
        };
        self.items = shapes
            .into_iter()
            .take(MOST)
            .filter_map(|s| Item::read(s, &mut inks))
            .collect();
        self.inks = inks.names;
        self.glows = self.items.iter().any(|i| {
            // A label left out for want of room is one of those.
            i.only_near || i.glow.is_some() || matches!(&i.kind, Kind::Label(l) if l.cull)
        });
        self.bounds = self.items.iter().fold(Rect::EMPTY, |all, i| all.join(&i.bounds));
        over
    }

    /// Where the items called `key` are, to tell whether a panel has moved them.
    pub fn places<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a [P]> {
        self.items
            .iter()
            .filter(move |i| i.key.as_ref() == key)
            .map(|i| i.points.as_slice())
    }
}

/// Where in a box a word such as `top-left` is, as shares of its width and height.
pub fn anchor(name: &str) -> (f64, f64) {
    let x = if name.ends_with("left") {
        0.
    } else if name.ends_with("right") {
        1.
    } else {
        0.5
    };
    let y = if name.starts_with("top") {
        0.
    } else if name.starts_with("bottom") {
        1.
    } else {
        0.5
    };
    (x, y)
}

pub fn cursor(name: &str) -> Option<CursorStyle> {
    Some(match name {
        "default" => CursorStyle::Arrow,
        "pointer" => CursorStyle::PointingHand,
        "grab" | "move" => CursorStyle::OpenHand,
        "grabbing" => CursorStyle::ClosedHand,
        "crosshair" => CursorStyle::Crosshair,
        "text" => CursorStyle::IBeam,
        "x" | "ew-resize" => CursorStyle::ResizeLeftRight,
        "y" | "ns-resize" => CursorStyle::ResizeUpDown,
        "not-allowed" => CursorStyle::OperationNotAllowed,
        _ => return None,
    })
}

fn ends(props: &Props, name: &str) -> Ends {
    let word = props.text(name).unwrap_or_default();
    Ends {
        start: matches!(word, "start" | "both"),
        end: matches!(word, "end" | "both"),
    }
}

impl Item {
    fn read(s: Shape, inks: &mut Inks) -> Option<Self> {
        let p = &s.props;
        let curve = match p.text("curve") {
            Some("smooth") => Curve::Smooth,
            Some("elbow") => Curve::Elbow,
            _ => Curve::Straight,
        };
        let points: Vec<P> = s.points.iter().map(|p| [p.x, p.y]).collect();
        let need = match s.kind.as_str() {
            "line" | "image" => 2,
            "area" => 3,
            _ => 1,
        };
        if points.len() < need || !points.iter().flatten().all(|n| n.is_finite()) || !s.size.is_finite() {
            return None;
        }
        let kind = match s.kind.as_str() {
            "line" => Kind::Line {
                curve,
                arrow: ends(p, "arrow"),
            },
            "area" => Kind::Area { curve },
            "circle" => Kind::Circle {
                outline: p.number("outline").unwrap_or(1.) as f32,
            },
            "rect" => Kind::Rect {
                sized: (points.len() == 1).then(|| {
                    let width = p.number("width").unwrap_or(0.);
                    (width, p.number("height").unwrap_or(width))
                }),
                rounded: p.number("rounded").unwrap_or(0.) as f32,
                fade: ends(p, "fade"),
            },
            "label" => Kind::Label(Label {
                anchor: anchor(p.text("anchor").unwrap_or("center")),
                by: [p.number("dx").unwrap_or(0.), p.number("dy").unwrap_or(0.)],
                strong: p.flag("strong"),
                italic: p.flag("italic"),
                halo: match p.get("halo") {
                    Some(Value::Flag(true)) => Some(PAPER),
                    Some(Value::Text(c)) => inks.of(c),
                    _ => None,
                },
                cull: p.flag("cull") || p.text("cull").is_some(),
                off_dots: p.text("cull") == Some("dots"),
                width: p.number("width").filter(|w| *w > 0.),
                wrap: p.flag("wrap"),
                measured: Cell::new(None),
            }),
            "image" => {
                let blob = p.text("blob");
                Kind::Image(Picture {
                    name: blob.or_else(|| p.text("path"))?.to_string().into(),
                    blob: blob.is_some(),
                    contain: p.text("fit") == Some("contain"),
                })
            }
            "handle" => Kind::Handle {
                of: p
                    .text("of")
                    .map(|of| (of.to_string(), p.number("vertex").map(|v| v as usize))),
            },
            _ => return None,
        };
        let mut bounds = Rect::around(points.iter().copied());
        if curve == Curve::Smooth {
            // A smooth line may swing outside its points, by less than a third of its longest side.
            bounds = bounds.grow(bounds.w().max(bounds.h()) / 3.);
        }
        Some(Item {
            kind,
            bounds,
            points,
            size: s.size.max(0.),
            colour: inks.of(&s.colour),
            fill: p.text("fill").and_then(|c| inks.of(c)),
            dash: match p.get("dash") {
                Some(Value::Flag(true)) => Some(DASH),
                _ => p.number("dash").filter(|n| *n > 0.),
            },
            hatch: p.flag("hatch"),
            tip: p.text("tip").unwrap_or_default().to_string().into(),
            drag: p.get("drag").and_then(|d| match d {
                Value::Text(t) if t == "x" => Some(Axis::X),
                Value::Text(t) if t == "y" => Some(Axis::Y),
                Value::Flag(false) => None,
                _ => Some(Axis::Free),
            }),
            with: p.texts("with").to_vec(),
            near: p.texts("near").to_vec(),
            only_near: p.flag("only-near"),
            glow: Some(Glow {
                colour: p.text("hover-colour").and_then(|c| inks.of(c)),
                fill: p.text("hover-fill").and_then(|c| inks.of(c)),
                size: p
                    .number("hover-size")
                    .filter(|s| s.is_finite())
                    .map(|s| s.max(0.) as f32),
            })
            .filter(|g| *g != Glow::default()),
            accept: p.texts("accept").to_vec(),
            zooms: Zooms::of(p),
            scales: p.flag("scales"),
            opacity: p.number("opacity").unwrap_or(1.) as f32,
            cursor: p.text("cursor").and_then(cursor),
            key: s.key.into(),
            text: s.text.into(),
        })
    }

    /// It as it looks while lit.
    pub fn glowing(&self) -> Cow<'_, Item> {
        let Some(glow) = self.glow else {
            return Cow::Borrowed(self);
        };
        let mut lit = self.clone();
        lit.colour = glow.colour.or(self.colour);
        lit.fill = glow.fill.or(self.fill);
        lit.size = glow.size.unwrap_or(self.size);
        Cow::Owned(lit)
    }

    /// Whether the pointer has any business with it.
    pub fn answers(&self) -> bool {
        !self.key.is_empty() || !self.tip.is_empty() || !self.accept.is_empty()
    }
}

/// How a layer's units become pixels: `p * scale + off`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Map {
    pub scale: P,
    pub off: P,
    /// Pixels to one unit of a size that `scales`.
    pub size: f64,
}

impl Map {
    pub fn px(&self, p: P) -> P {
        [
            p[0] * self.scale[0] + self.off[0],
            p[1] * self.scale[1] + self.off[1],
        ]
    }

    pub fn units(&self, p: P) -> P {
        [
            (p[0] - self.off[0]) / self.scale[0],
            (p[1] - self.off[1]) / self.scale[1],
        ]
    }

    pub fn rect(&self, r: &Rect) -> Rect {
        if r.is_empty() {
            return *r;
        }
        Rect::around([self.px([r.x0, r.y0]), self.px([r.x1, r.y1])])
    }
}

/// How far a shape on the move is from where its panel put it, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Shift {
    #[default]
    None,
    /// All of it.
    Whole(P),
    /// One of its points.
    Vertex(usize, P),
}

/// A shape on screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Placed {
    /// Its points, and whether it closes.
    Path(Vec<P>, bool),
    Disc(P, f64),
    Box(Rect),
}

impl Item {
    /// Its size in pixels.
    pub fn px(&self, map: &Map) -> f64 {
        self.size as f64 * if self.scales { map.size } else { 1. }
    }

    /// The text height of a label.
    pub fn text_px(&self, map: &Map) -> f64 {
        self.px(map).min(LARGEST_TEXT)
    }

    /// Where its points are on screen, before any curve.
    pub fn points_px(&self, map: &Map, shift: Shift) -> Vec<P> {
        let by = match shift {
            Shift::Whole(by) => by,
            _ => [0., 0.],
        };
        let mut out: Vec<P> = self
            .points
            .iter()
            .map(|p| {
                let [x, y] = map.px(*p);
                [x + by[0], y + by[1]]
            })
            .collect();
        if let Shift::Vertex(i, by) = shift
            && let Some(p) = out.get_mut(i)
        {
            *p = [p[0] + by[0], p[1] + by[1]];
        }
        out
    }

    /// The box it is drawn in, or a little more: enough to leave out what is off screen. A label's
    /// is only its points, since its text has to be measured.
    pub fn reach(&self, map: &Map, shift: Shift) -> Rect {
        let at = map.rect(&self.bounds);
        let by = match shift {
            Shift::None => [0., 0.],
            Shift::Whole(by) => by,
            Shift::Vertex(_, by) => {
                return at.join(&at.shift(by)).grow(self.px(map) + 12.);
            }
        };
        let extra = match &self.kind {
            Kind::Line { .. } | Kind::Area { .. } => self.px(map) * 4. + 12.,
            Kind::Circle { outline } => self.px(map) + *outline as f64,
            Kind::Rect {
                sized: Some((w, h)), ..
            } => w.max(*h) * if self.scales { map.size } else { 1. },
            _ => self.px(map),
        };
        at.shift(by).grow(extra + 1.)
    }

    /// Where it is on screen. None for a label, whose place depends on its text
    /// ([`Label::place`]).
    pub fn place(&self, map: &Map, shift: Shift) -> Option<Placed> {
        let points = || self.points_px(map, shift);
        Some(match &self.kind {
            Kind::Line { curve, .. } => Placed::Path(geom::bend(points(), *curve, false), false),
            Kind::Area { curve } => Placed::Path(geom::bend(points(), *curve, true), true),
            Kind::Circle { .. } => Placed::Disc(points()[0], self.px(map)),
            Kind::Rect {
                sized: Some((w, h)), ..
            } => {
                let one = if self.scales { map.size } else { 1. };
                Placed::Box(Rect::about(points()[0], w * one, h * one))
            }
            Kind::Handle { .. } => {
                let size = self.px(map);
                Placed::Box(Rect::about(points()[0], size, size))
            }
            Kind::Rect { .. } | Kind::Image(..) => Placed::Box(Rect::around(points())),
            Kind::Label(_) => return None,
        })
    }
}

impl Label {
    /// The part of a two-point label's span in `view`, on screen; None when none of it is, and for a
    /// label with one point.
    pub fn span(points: &[P], view: &Rect) -> Option<Rect> {
        let span = Rect::around(points.iter().copied());
        (points.len() > 1 && span.touches(view)).then(|| Rect {
            x0: span.x0.max(view.x0),
            y0: span.y0.max(view.y0),
            x1: span.x1.min(view.x1),
            y1: span.y1.min(view.y1),
        })
    }

    /// Where text `w` by `h` pixels goes. With two points it lies along the part of the span in `view`,
    /// with the anchor saying where in that, and nowhere when none of it is in view.
    pub fn place(&self, points: &[P], (w, h): (f64, f64), view: &Rect) -> Option<Rect> {
        let at = match points {
            [] => return None,
            [p] => *p,
            _ => {
                let span = Self::span(points, view)?;
                [
                    span.x0 + span.w() * self.anchor.0,
                    span.y0 + span.h() * self.anchor.1,
                ]
            }
        };
        let x0 = at[0] - w * self.anchor.0 + self.by[0];
        let y0 = at[1] - h * self.anchor.1 + self.by[1];
        Some(Rect {
            x0,
            y0,
            x1: x0 + w,
            y1: y0 + h,
        })
    }
}

/// How far the pointer is from a shape: 0 on it, and None when nowhere near.
pub fn off(item: &Item, placed: &Placed, map: &Map, p: P) -> Option<f64> {
    let gap = match placed {
        Placed::Path(points, closed) => {
            if *closed && item.fill.is_some() && geom::inside(p, points) {
                0.
            } else {
                (geom::off_line(p, points, *closed) - item.px(map) / 2.).max(0.)
            }
        }
        Placed::Disc(c, r) => (geom::dist(p, *c) - r).max(0.),
        Placed::Box(r) => {
            let hollow = matches!(item.kind, Kind::Rect { .. }) && item.fill.is_none();
            if hollow {
                let corners = [[r.x0, r.y0], [r.x1, r.y0], [r.x1, r.y1], [r.x0, r.y1]];
                (geom::off_line(p, &corners, true) - item.px(map) / 2.).max(0.)
            } else {
                (r.x0 - p[0])
                    .max(p[0] - r.x1)
                    .max(0.)
                    .hypot((r.y0 - p[1]).max(p[1] - r.y1).max(0.))
            }
        }
    };
    (gap <= SLOP).then_some(gap)
}

/// Whether any of a shape is in a box drawn on the canvas.
pub fn in_box(placed: &Placed, chosen: &Rect) -> bool {
    match placed {
        Placed::Path(points, closed) => chosen.crossed_by(points, *closed),
        Placed::Disc(c, r) => {
            let near = [c[0].clamp(chosen.x0, chosen.x1), c[1].clamp(chosen.y0, chosen.y1)];
            geom::dist(*c, near) <= *r
        }
        Placed::Box(r) => r.touches(chosen),
    }
}
