//! How boxes, arrows and words look on a canvas, so that every board and map looks alike. All of it
//! `scales`, so that a canvas zooms as one picture.

use lorewright_panel::{Point, Shape, at, label, line, rect};

use crate::layout::Rect;

/// How round the corners of a box are.
pub const ROUNDED: f64 = 6.;

/// The outline of a box: its colour and width.
pub type Edge = (&'static str, f32);
pub const PLAIN: Edge = ("border", 1.);
/// Of the one that is chosen.
pub const CHOSEN: Edge = ("accent", 2.);

/// A box.
pub fn face(r: &Rect, fill: &str, (colour, width): Edge) -> Shape {
    rect(at(r.x0, r.y0), at(r.x1, r.y1))
        .size(width)
        .fill(fill)
        .colour(colour)
        .prop("rounded", ROUNDED)
        .prop("scales", true)
}

/// An arrow, which stands out when it is `lit`: when what is at one of its ends is chosen. Pointing at
/// either end does the same, by the keys in `near`.
pub fn arrow(points: impl IntoIterator<Item = Point>, lit: bool) -> Shape {
    let (colour, width, opacity) = match lit {
        true => ("accent", 1.8, 1.),
        false => ("muted", 1.3, 0.6),
    };
    line(points, width)
        .colour(colour)
        .prop("arrow", "end")
        .prop("opacity", opacity)
        .prop("scales", true)
        .prop("hover-colour", "accent")
}

/// Words that begin at `from`, which is halfway up them.
pub fn words(from: Point, said: &str, size: f64) -> Shape {
    label(from, said)
        .size(size as f32)
        .colour("text")
        .prop("anchor", "left")
        .prop("scales", true)
}
