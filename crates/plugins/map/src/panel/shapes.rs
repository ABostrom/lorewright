//! What is drawn on the map: its picture, the pins and their names, and while editing the corners.

use lorewright_panel::{
    Cx, Node, Point, Shape, area, at, canvas, circle, handle, image, label, layer, line, pin,
};

use super::{MapPanel, NAMES_FROM, Shown, WIDE, WIDE_NAMES_FROM};
use crate::edit::{self, parts, sides};
use crate::kinds;
use crate::map::Feature;

/// A name's text, a name with no note yet, and the plate behind both, which must show up on any
/// painting.
const INK: &str = "#ffffff";
const FAINT: &str = "#b9b0a3";
const PLATE: &str = "#2b2520";
const EDGE: &str = "#1c1712";

/// The shape's key for a place, and the place of a key.
pub fn key_of(place: &str) -> String {
    format!("place:{place}")
}

pub fn place_of(key: &str) -> Option<&str> {
    key.strip_prefix("place:")
}

/// `#rrggbb` for a kind of place.
pub fn colour(kind: &str) -> String {
    let [r, g, b] = crate::render::colour(&[kind.to_string()]);
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn is_round(kind: &str) -> bool {
    matches!(kind, "settlement" | "landmark" | "other" | "unwritten")
}

impl MapPanel {
    pub(super) fn canvas(&self, cx: &Cx, s: &Shown) -> Node {
        let drawn = self.drawn();
        let names = |key: &str, from: f64| layer(key, self.rev).prop("hidden", !self.names || drawn < from);
        let marked = self.marked.is_some() || self.drawing.is_some();
        let layers = [
            layer("picture", 0),
            layer("outline", self.edit_rev).prop("hidden", !marked),
            // Where two names would overlap the first stays: towns before rivers.
            names("point-names", NAMES_FROM),
            names("shape-names", WIDE_NAMES_FROM),
            layer("places", self.rev),
            layer("marked", self.edit_rev),
            layer("corners", self.edit_rev).prop("hidden", !self.editing),
        ];
        let busy = self.drawing.is_some() || self.filling.is_some();
        // As near as four pixels to one of the picture's.
        let nearest = 4. * s.full() / self.first.unwrap_or(WIDE);
        canvas(&s.canvas, at(0., 0.), at(WIDE, WIDE * s.tall), layers)
            .prop("min-zoom", 0.4)
            .prop("max-zoom", nearest.max(1.))
            .prop("watch-camera", true)
            .when(busy, |c| c.prop("cursor", "crosshair"))
            .children(self.card(cx).map(|(p, card)| pin(p, [card])))
            .grow()
    }

    pub(super) fn shapes(&self, s: &Shown, layer: &str) -> Vec<Shape> {
        match layer {
            "picture" => vec![image(at(0., 0.), at(WIDE, WIDE * s.tall), s.picture.as_str())],
            "outline" => self.outline(s),
            "places" | "point-names" | "shape-names" => self.places(s, layer),
            "marked" => {
                let Some((name, f)) = self.marked_place() else {
                    return Vec::new();
                };
                let mut out = self.dot(s, name, f, true);
                out.push(self.name(s, name, f));
                out
            }
            _ => self.corners(s),
        }
    }

    /// Every place but the marked one: areas first, then lines, then points, so towns sit on top.
    fn places(&self, s: &Shown, layer: &str) -> Vec<Shape> {
        let mut all: Vec<(&String, &Feature)> = (self.sheet.places().iter())
            .filter(|(name, _)| self.marked.as_ref() != Some(name) && self.shows(name))
            .collect();
        all.sort_by_key(|(_, f)| f.rank());
        let is_point = |f: &Feature| matches!(f, Feature::Point { .. });
        match layer {
            "places" => (all.into_iter())
                .flat_map(|(name, f)| self.dot(s, name, f, false))
                .collect(),
            _ => (all.into_iter().rev())
                .filter(|(_, f)| is_point(f) == (layer == "point-names"))
                .map(|(name, f)| self.name(s, name, f).prop("cull", true))
                .collect(),
        }
    }

    /// Whether places can be picked up: not while something is being drawn, when a click on one is a
    /// click on the map.
    fn loose(&self) -> bool {
        self.editing && self.drawing.is_none() && self.filling.is_none()
    }

    /// What a dot and its name have in common.
    fn of_place(&self, shape: Shape, name: &str) -> Shape {
        if self.drawing.is_some() || self.filling.is_some() {
            return shape;
        }
        let shape = shape.key(key_of(name)).tip(name);
        if self.loose() {
            shape.prop("drag", "free")
        } else {
            shape
        }
    }

    /// A place's dot, over a ring when it has a map of its own.
    fn dot(&self, s: &Shown, name: &str, f: &Feature, marked: bool) -> Vec<Shape> {
        let here = s.point(f.label_at());
        let Some(pin) = self.pins.get(name) else {
            return Vec::new();
        };
        let round = matches!(f, Feature::Point { .. });
        let across = match (marked, round) {
            (true, _) => 12.,
            (_, true) => 9.,
            _ => 7.,
        };
        let (edge, thick) = if marked { ("accent", 2.) } else { (EDGE, 1.) };
        let body = if round {
            circle(here, across / 2.).prop("outline", thick)
        } else {
            Shape::new("rect", [here])
                .prop("width", across)
                .prop("height", across)
                .size(thick)
        };
        let mut out = Vec::new();
        if pin.inner.is_some() {
            let ring = circle(here, across / 2. + 3.).fill("accent");
            out.push(self.of_place(ring, name));
        }
        out.push(self.of_place(body.fill(colour(pin.kind)).colour(edge), name));
        out
    }

    /// A place's name, to the right of its dot.
    fn name(&self, s: &Shown, name: &str, f: &Feature) -> Shape {
        let written = self.pins.get(name).is_some_and(|p| p.note.is_some());
        let l = label(s.point(f.label_at()), name)
            .colour(if written { INK } else { FAINT })
            .size(11.)
            .prop("anchor", "left")
            .prop("dx", 12)
            .prop("halo", PLATE)
            .prop("italic", !matches!(f, Feature::Point { .. }));
        self.of_place(l, name)
    }

    /// The marked line or area, and what is being drawn.
    fn outline(&self, s: &Shown) -> Vec<Shape> {
        let points = |pts: &[crate::map::Pt]| pts.iter().map(|p| s.point(*p)).collect::<Vec<Point>>();
        let shape = |kind: edit::Shape, pts: Vec<Point>| match kind {
            edit::Shape::Area if pts.len() > 2 => area(pts),
            _ => line(pts, 1.),
        };
        let mut out = Vec::new();
        if let Some((_, f)) = self.marked_place() {
            for (k, piece) in parts(f).iter().enumerate().filter(|(_, p)| p.len() > 1) {
                let o = shape(edit::Shape::of(f), points(piece)).size(3.).colour("accent");
                // Named only for the handles to hold on to.
                out.push(if self.loose() {
                    o.key(format!("piece:{k}"))
                } else {
                    o
                });
            }
        }
        if let Some(d) = self.drawing.as_ref().filter(|d| d.pts.len() > 1) {
            out.push(shape(d.shape, points(&d.pts)).size(3.).colour("accent"));
        }
        out
    }

    /// The marked place's corners, to drag, with a dot half way along each side to add one; or the
    /// corners drawn so far.
    fn corners(&self, s: &Shown) -> Vec<Shape> {
        if let Some(d) = &self.drawing {
            return (d.pts.iter())
                .map(|p| circle(s.point(*p), 4.).fill("accent"))
                .collect();
        }
        if !self.loose() {
            return Vec::new();
        }
        let Some(name) = self.marked.as_deref() else {
            return Vec::new();
        };
        // While a new corner is dragged out of a side, the handles stay those of the shape before it.
        let (f, dragged) = match &self.moving {
            Some(m) if m.name == name => (m.shape_of_handles(), m.new_corner()),
            _ => match self.sheet.get(name) {
                Some(f) => (f, None),
                None => return Vec::new(),
            },
        };
        let mut out = Vec::new();
        for (k, piece) in parts(f).iter().enumerate() {
            for i in 0..sides(edit::Shape::of(f), piece.len()) {
                let (a, b) = (piece[i], piece[(i + 1) % piece.len()]);
                let middle = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
                let here = match dragged {
                    Some((at, p)) if at == (k, i) => p,
                    _ => middle,
                };
                out.push(
                    circle(s.point(here), 4.)
                        .key(format!("side:{k}:{i}"))
                        .fill(PLATE)
                        .colour("accent")
                        .prop("drag", "free")
                        .prop("cursor", "crosshair")
                        .tip("Drag or click to add a corner"),
                );
            }
        }
        for (k, piece) in parts(f).iter().enumerate() {
            for (i, p) in piece.iter().enumerate() {
                let on = self.picked == Some((k, i));
                out.push(
                    handle(s.point(*p))
                        .key(format!("corner:{k}:{i}"))
                        .size(10.)
                        .colour(if on { INK } else { "accent" })
                        .prop("of", format!("piece:{k}"))
                        .prop("vertex", i as f64)
                        .prop("drag", "free"),
                );
            }
        }
        out
    }
}

/// What the key says of a kind, for the ones on the map.
pub fn kinds_on(panel: &MapPanel) -> Vec<(&'static str, &'static str, usize)> {
    (kinds::KINDS.iter())
        .map(|(k, says)| (*k, *says, panel.pins.values().filter(|p| p.kind == *k).count()))
        .filter(|(.., n)| *n > 0)
        .collect()
}
