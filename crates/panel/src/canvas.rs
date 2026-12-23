//! The canvas: shapes in layers, which Lorewright draws, pans, zooms, hit-tests and drags.
//!
//! A canvas is a widget whose children are layers (and pins, widgets held at a point). The panel
//! gives each layer's shapes when asked ([`crate::Panel::layer`]), again only when the layer's `rev`
//! changes, so moving about costs the panel nothing. Points are in the canvas's own units: map
//! fractions, years, whatever suits; `x0 y0 x1 y1` say what part of them to show at first.

use crate::node::{Node, is_colour};
use crate::value::{Props, Value};

/// A point in a canvas's own units.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

pub fn at(x: impl Into<f64>, y: impl Into<f64>) -> Point {
    Point {
        x: x.into(),
        y: y.into(),
    }
}

/// One thing on a canvas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// See [`SHAPES`].
    pub kind: String,
    /// Names it in events. Shapes with a key can be clicked; ones without are only drawn. Shapes
    /// with the same key are one thing (a dot and its name): the pointer going from one to the
    /// other hasn't left it.
    pub key: String,
    pub points: Vec<Point>,
    /// A circle's radius, a line's width, a label's text height, a handle's size: in pixels on
    /// screen at any zoom, unless `scales` is set, when it is in the canvas's units.
    pub size: f32,
    /// A theme role or `#rrggbb`, as for widgets.
    pub colour: String,
    pub text: String,
    pub props: Props,
}

/// Every kind of shape, with the props it takes beside [`SHAPE_COMMON`].
pub const SHAPES: &[(&str, &[&str])] = &[
    // Through its points. `curve`: straight, `smooth` through every point, or `elbow` (down, across
    // half way, down again). `arrow`: end, start or both. `dash`: true for 4 pixels on and 4 off,
    // or a number for that many of each.
    ("line", &["dash", "curve", "arrow"]),
    // Closed, filled with `fill`; `size` and `colour` are the outline's. Without a `fill` only the
    // outline can be clicked. `hatch`: `fill` as slanting lines rather than a flat colour.
    ("area", &["fill", "dash", "curve", "hatch"]),
    // `fill` fills it and `colour` outlines it, `outline` pixels wide (1 without it). Either will do;
    // with only a `colour` it is a hollow ring.
    ("circle", &["fill", "outline"]),
    // Two opposite corners, or one point with `width` and `height` in pixels; `fill`, `colour` and
    // `size` as for an area. `fade`: the fill fades out towards its start, end or both.
    (
        "rect",
        &["fill", "width", "height", "rounded", "dash", "fade", "hatch"],
    ),
    // `anchor`: the part of the label that sits on its point, named as `at` is for a stack; `left`
    // runs on from the point, `center` (without one) lies over it. `dx` and `dy` move it by pixels.
    // `halo`: true for the panel's background behind the text, or a colour for that one. `cull`: left
    // out where it would lie on a label before it, or, with `dots`, on another shape's circle too (one
    // with its own key is its own). `width`: cut short with an ellipsis to fit it, or with `wrap` run
    // onto more lines; measured as `size` is. With two points it lies along the part of that
    // span on screen (a long bar's name), `width` or not, and `anchor` says where in it: `left` at its
    // start, `center` in its middle, `right` at its end.
    (
        "label",
        &[
            "anchor", "dx", "dy", "strong", "italic", "halo", "cull", "width", "wrap",
        ],
    ),
    // Two corners; `path` or `blob` as for the image widget. `fit`: `fill` (stretched to the corners, the
    // default) or `contain` (whole and in proportion, in the middle of them).
    ("image", &["path", "blob", "fit"]),
    // A square grip for editing. With `of` and `vertex` it holds that point of another shape,
    // which follows while it is dragged.
    ("handle", &["of", "vertex"]),
];

/// Props every shape takes. `drag`: free, x or y, sends [`crate::Event::Dragged`] while it moves;
/// `with`: the keys of shapes that move along. `tip`: shown on hover. `accept`: kinds of thing that
/// may be dropped on it. `min-zoom` and `max-zoom`: drawn only between them, as times the first view.
/// `scales`, `opacity`.
///
/// Pointing at a shape, or reaching it with Tab, can change the drawing without asking the panel. That
/// shape is lit, and so is one that names it in `near` or that it names in its own (a dot's
/// neighbours; a line's two ends). A lit shape is drawn with its `hover-colour`, `hover-fill` and
/// `hover-size` where it has them, and one with `only-near` is drawn only while lit. With
/// `focus-hover` on the canvas, the ones not lit fade.
///
/// A shape sent again while it is dragged goes where the panel puts it, so a panel can snap it.
pub const SHAPE_COMMON: &[&str] = &[
    "drag",
    "with",
    "tip",
    "accept",
    "min-zoom",
    "max-zoom",
    "scales",
    "opacity",
    "cursor",
    "near",
    "only-near",
    "hover-colour",
    "hover-fill",
    "hover-size",
];

impl Shape {
    pub fn new(kind: &str, points: impl IntoIterator<Item = Point>) -> Self {
        Shape {
            kind: kind.into(),
            points: points.into_iter().collect(),
            size: 1.,
            ..Default::default()
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
    pub fn colour(mut self, colour: impl Into<String>) -> Self {
        self.colour = colour.into();
        self
    }
    pub fn prop(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.props.set(name, value);
        self
    }
    pub fn fill(self, colour: impl Into<String>) -> Self {
        self.prop("fill", colour.into())
    }
    pub fn tip(self, text: impl Into<String>) -> Self {
        self.prop("tip", text.into())
    }

    /// What the interface doesn't know in it; empty for a good shape.
    pub fn problems(&self) -> Vec<String> {
        let Some((_, own)) = SHAPES.iter().find(|(k, _)| *k == self.kind) else {
            return vec![format!("there is no shape '{}'", self.kind)];
        };
        let mut out: Vec<String> = self
            .props
            .iter()
            .filter(|(p, _)| !own.contains(p) && !SHAPE_COMMON.contains(p))
            .map(|(p, _)| format!("{} '{}' has no prop '{p}'", self.kind, self.key))
            .collect();
        for c in [self.colour.as_str(), self.props.text("fill").unwrap_or_default()] {
            if !is_colour(c) {
                out.push(format!("{} '{}': there is no colour '{c}'", self.kind, self.key));
            }
        }
        let need = match self.kind.as_str() {
            "line" | "image" => 2,
            "area" => 3,
            _ => 1,
        };
        if self.points.len() < need {
            out.push(format!("{} '{}' needs {need} point(s)", self.kind, self.key));
        }
        if self.points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
            out.push(format!(
                "{} '{}' has a point that isn't a number",
                self.kind, self.key
            ));
        }
        out
    }
}

pub fn line(points: impl IntoIterator<Item = Point>, width: f32) -> Shape {
    Shape::new("line", points).size(width)
}
pub fn area(points: impl IntoIterator<Item = Point>) -> Shape {
    Shape::new("area", points)
}
pub fn circle(centre: Point, radius: f32) -> Shape {
    Shape::new("circle", [centre]).size(radius)
}
pub fn rect(a: Point, b: Point) -> Shape {
    Shape::new("rect", [a, b])
}
pub fn label(at: Point, text: impl Into<String>) -> Shape {
    let mut s = Shape::new("label", [at]).size(12.);
    s.text = text.into();
    s
}
pub fn image(a: Point, b: Point, path: impl Into<String>) -> Shape {
    Shape::new("image", [a, b]).prop("path", path.into())
}
pub fn handle(at: Point) -> Shape {
    Shape::new("handle", [at]).size(8.)
}

/// A canvas showing `from..to` of its own units to start with: all of it, in proportion, and again
/// whenever the panel changes size until the user pans or zooms. `max-scale`: that first view
/// shows no unit larger than this many pixels, so a few cards aren't blown up to fill the panel.
/// `fit`: as tall as `from..to` comes out at the width there is, rather than all the height it can get, for a
/// picture in a note; where that would make it too small to read, it scrolls sideways.
/// Another `from..to` in a later tree moves nothing; ask with [`crate::Cx::show`].
///
/// Its props: `zoom` says which axes the wheel zooms (`both`, `x`, `y`, `none`); with one, the other
/// is in pixels and scrolls, and otherwise one scale serves both. `min-zoom` and `max-zoom` are times the first view. `pan`: `both`, `x`, `y`, `none`.
/// `keep-inside`: never scroll past the edges. `steady`: once the user has clicked on it or moved it,
/// another size of the canvas leaves what it shows where it is on screen, so that something opening
/// beside it at a click doesn't move what the second click is for. `inset-left`, `inset-top`, `inset-right` and
/// `inset-bottom`: pixels at that side which rulers cover, so the first view, `keep-inside`,
/// [`crate::Cx::show`], Tab and the names of long bars keep clear of them. `pick`: what dragging bare canvas does, `pan` (as
/// without it), `box` (choose shapes) or `draw` (sends [`crate::Event::Dragged`] with no key).
/// `focus-hover`: while the user points at a shape, those not lit fade ([`SHAPE_COMMON`]).
/// `hover`: send [`crate::Event::Hovered`], for `shapes` as the pointer comes to one, or for `points`
/// as it moves at all (tracing a line to the pointer). `watch-camera`: send [`crate::Event::Camera`] when it
/// comes to rest and when the canvas has another size.
pub fn canvas(key: &str, from: Point, to: Point, layers: impl IntoIterator<Item = Node>) -> Node {
    Node::new("canvas")
        .key(key)
        .prop("x0", from.x)
        .prop("y0", from.y)
        .prop("x1", to.x)
        .prop("y1", to.y)
        .children(layers)
}

/// One layer, drawn over those before it. Give it another `rev` when its shapes change.
///
/// `space` says what its points are measured in: `world` (the canvas's units, the default),
/// `screen` (pixels from the top left), `x` or `y` (that axis in the canvas's units, the other in
/// pixels: a ruler that stays at the top).
pub fn layer(key: &str, rev: u64) -> Node {
    // As text: a number prop is a float, and a hash of the contents wouldn't survive it.
    Node::new("layer").key(key).prop("rev", rev.to_string())
}

/// Widgets held at a point of the canvas. `at` says which part of them sits on it, as a label's
/// `anchor` does; without it they go beside the point, on the side with room, inside the canvas.
pub fn pin(at: Point, children: impl IntoIterator<Item = Node>) -> Node {
    Node::new("pin")
        .prop("x", at.x)
        .prop("y", at.y)
        .children(children)
}
