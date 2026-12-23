//! Drawings in notes. A renderer ([`lorewright_core::render`]) answers with Markdown, and a [`Drawing`]
//! is one more thing it can say in it: canvas shapes, the same as a panel's, in a code block of their
//! own language. Whoever shows the note draws them, in the theme's colours: the app on a canvas, and
//! anything that makes a page as SVG ([`Drawing::svg`]).
//!
//! ```
//! use lorewright_drawing::Drawing;
//! use lorewright_panel::{at, label, rect};
//!
//! let mill = [
//!     rect(at(0, 0), at(80, 30)).fill("surface").colour("border"),
//!     label(at(40, 15), "Mill"),
//! ];
//! let markdown = Drawing::new(80., 30., mill).about("A mill").markdown();
//! assert!(markdown.starts_with("```lorewright-drawing\n"));
//! ```
//!
//! - One unit is a pixel; a drawing too wide for the page is made smaller. So every size `scales`.
//! - Of the shapes, it has `line`, `area`, `circle`, `rect` and `label`, without what needs a panel to
//!   answer (`drag`, `accept`) and without `cull`, `wrap`, `hatch` and `fade`. A line is straight from
//!   point to point ([`curve`] makes the points of a smooth one).
//! - A shape's key is where it leads: `note:` and the name of a note, or a web address. A link to a note
//!   the reader may not see is left out, and its words stay, as with one in the text.

#[cfg(feature = "layout")]
pub mod layout;
#[cfg(feature = "layout")]
pub mod look;
mod svg;
pub mod text;

use std::fmt::Write as _;

use lorewright_panel::{Point, Props, Shape};
use serde::{Deserialize, Serialize};

/// The language of a drawing's code block.
pub const LANGUAGE: &str = "lorewright-drawing";
/// What the key of a shape that leads to a note starts with.
pub const NOTE: &str = "note:";

/// A drawing wider than the page is made smaller to fit, but no smaller than this: its words are still
/// to be read. From there on it scrolls sideways.
pub const LEAST: f64 = 0.6;

/// Shapes in a note.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    pub width: f64,
    pub height: f64,
    /// What it is, for those who can't see it.
    pub about: String,
    pub shapes: Vec<Shape>,
}

/// Where a shape leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leads<'a> {
    Note(&'a str),
    Web(&'a str),
}

/// Where a shape with this key leads. Only to a note or a web page: a drawing can't run anything.
pub fn leads(key: &str) -> Option<Leads<'_>> {
    if let Some(note) = key.strip_prefix(NOTE) {
        return Some(Leads::Note(note));
    }
    let web = ["https://", "http://"];
    web.iter().any(|w| key.starts_with(w)).then_some(Leads::Web(key))
}

/// A drawing as it is written down, with short names since there are many shapes.
#[derive(Serialize, Deserialize)]
struct Written {
    w: f64,
    h: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    about: String,
    shapes: Vec<One>,
}

#[derive(Serialize, Deserialize)]
struct One {
    k: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    key: String,
    /// Across and down, by turns.
    p: Vec<f64>,
    s: f32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    c: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    t: String,
    #[serde(default, skip_serializing_if = "Props::is_empty")]
    props: Props,
}

/// To a tenth: nobody sees less, and it is a third of the text.
fn tenth(n: f64) -> f64 {
    (n * 10.).round() / 10.
}

/// The JSON with nothing in its words that reads as a link, a comment, a highlight or HTML to a reader
/// that doesn't look whether it is in code: such marks are written as JSON may write any letter.
fn quiet(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let (mut word, mut escaped) = (false, false);
    for c in json.chars() {
        if word && !escaped && "[]{}()<>=$%`*~^|!&#@".contains(c) {
            let _ = write!(out, "\\u{:04x}", u32::from(c));
            continue;
        }
        // Two brackets together begin a link.
        if !word && matches!(c, '[' | ']') && out.ends_with(c) {
            out.push(' ');
        }
        word ^= c == '"' && !escaped;
        escaped = c == '\\' && !escaped;
        out.push(c);
    }
    out
}

impl Drawing {
    pub fn new(width: f64, height: f64, shapes: impl IntoIterator<Item = Shape>) -> Self {
        Drawing {
            width,
            height,
            about: String::new(),
            shapes: shapes.into_iter().collect(),
        }
    }

    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    /// It as Markdown, for a renderer to answer with.
    pub fn markdown(&self) -> String {
        let shapes = self.shapes.iter().map(|s| One {
            k: s.kind.clone(),
            key: s.key.clone(),
            p: s.points.iter().flat_map(|p| [tenth(p.x), tenth(p.y)]).collect(),
            s: s.size,
            c: s.colour.clone(),
            t: s.text.clone(),
            props: s.props.clone(),
        });
        let written = Written {
            w: self.width.ceil(),
            h: self.height.ceil(),
            about: self.about.clone(),
            shapes: shapes.collect(),
        };
        let json = serde_json::to_string(&written).unwrap_or_default();
        let json = quiet(&json);
        format!("```{LANGUAGE}\n{json}\n```")
    }

    /// The drawing in a code block, given what is between its fences.
    pub fn read(code: &str) -> Option<Drawing> {
        let w: Written = serde_json::from_str(code.trim()).ok()?;
        let sound = |n: f64| n.is_finite() && n > 0.;
        if !sound(w.w) || !sound(w.h) {
            return None;
        }
        let shapes = w.shapes.into_iter().map(|o| {
            let mut s = Shape::new(&o.k, o.p.as_chunks().0.iter().map(|&[x, y]| Point { x, y }));
            (s.key, s.size, s.colour, s.text, s.props) = (o.key, o.s, o.c, o.t, o.props);
            s
        });
        Some(Drawing::new(w.w, w.h, shapes).about(w.about))
    }
}

/// What a panel draws on its canvas as a picture that stands still, for the same block in a note where there
/// is no app: `from` and `to` are the canvas's corners. What shows only while something is pointed at is
/// left out, and words that have a width are cut to it. `leads` says where a shape's key leads
/// ([`NOTE`] and a name, or a web address), and with None it leads nowhere.
pub fn still(shapes: Vec<Shape>, [from, to]: [Point; 2], leads: impl Fn(&str) -> Option<String>) -> Drawing {
    const LOOKS: &[&str] = &[
        "anchor", "arrow", "dash", "fill", "italic", "opacity", "outline", "rounded", "scales", "strong",
    ];
    let shown = shapes.into_iter().filter(|s| !s.props.flag("only-near"));
    let shapes = shown.map(|mut s| {
        for p in &mut s.points {
            (p.x, p.y) = (p.x - from.x, p.y - from.y);
        }
        s.key = leads(&s.key).unwrap_or_default();
        if let Some(room) = s.props.number("width") {
            s.text = text::cut(&s.text, f64::from(s.size), room, s.props.flag("strong"));
        }
        let looks = |p: &String| LOOKS.contains(&p.as_str());
        s.props = s.props.into_iter().filter(|(p, _)| looks(p)).collect();
        s
    });
    Drawing::new(to.x - from.x, to.y - from.y, shapes)
}

/// `md` with what each drawing in it is about in its place, for a reader that has no pictures.
pub fn in_words(md: &str) -> String {
    let open = format!("```{LANGUAGE}\n");
    let mut out = String::with_capacity(md.len());
    let mut rest = md;
    while let Some((before, after)) = rest.split_once(&open) {
        let Some((code, tail)) = after.split_once("\n```") else {
            break;
        };
        out.push_str(before);
        out.push_str(&Drawing::read(code).map_or_else(String::new, |d| d.about));
        rest = tail;
    }
    out + rest
}

/// The points of a smooth line that starts and ends at the ends of `points` and is drawn towards the
/// others (a B-spline, as Mermaid's lines are).
pub fn curve(points: &[Point]) -> Vec<Point> {
    const STEPS: usize = 8;
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    if points.len() < 3 {
        return points.to_vec();
    }
    // With each end three times over, the curve goes all the way to it.
    let mut held = vec![*first; 2];
    held.extend(points);
    held.extend([*last; 2]);
    let mut out = vec![*first];
    for four in held.windows(4) {
        for i in 1..=STEPS {
            let t = i as f64 / STEPS as f64;
            let by = [
                (1. - t).powi(3) / 6.,
                (3. * t.powi(3) - 6. * t * t + 4.) / 6.,
                (-3. * t.powi(3) + 3. * t * t + 3. * t + 1.) / 6.,
                t.powi(3) / 6.,
            ];
            let sum = |of: fn(&Point) -> f64| four.iter().zip(by).map(|(p, by)| of(p) * by).sum();
            out.push(Point {
                x: sum(|p| p.x),
                y: sum(|p| p.y),
            });
        }
    }
    // Sums of thirds don't quite come out at it.
    out.pop();
    out.push(*last);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_panel::{at, label, line, rect};

    #[test]
    fn it_reads_as_it_was_written() {
        let d = Drawing::new(
            100.,
            40.,
            [
                rect(at(0, 0), at(80.25, 30))
                    .key("note:Mill")
                    .fill("surface")
                    .colour("border"),
                line([at(1, 2), at(3, 4)], 1.5)
                    .prop("arrow", "end")
                    .prop("scales", true),
                label(at(40, 15), "100%% of `[[it]]`\n$x$").tip("a tip"),
            ],
        )
        .about("Two %% things");
        let md = d.markdown();
        assert_eq!(md.lines().count(), 3);
        assert!(!md.contains("%%"), "{md}");
        let code = md.lines().nth(1).unwrap();
        let back = Drawing::read(code).unwrap();
        assert_eq!(back.shapes[0].points[1], at(80.3, 30));
        assert_eq!(back.shapes[2], d.shapes[2]);
        assert_eq!(back.about, d.about);
        assert_eq!(back.markdown(), md);
        assert!(!md.contains("[[") && !md.contains("]]"), "{md}");
        for bad in ["", "{}", "{\"w\":0,\"h\":1,\"shapes\":[]}"] {
            assert_eq!(Drawing::read(bad), None);
        }
    }

    #[test]
    fn a_canvas_stands_still_in_a_note() {
        let shapes = vec![
            rect(at(10, 10), at(50, 30))
                .key("part:1")
                .prop("hover-fill", "hover"),
            label(at(12, 20), "A name much too long for its box")
                .key("part:2")
                .prop("width", 60),
            line([at(0, 0), at(9, 9)], 1.).prop("only-near", true),
        ];
        let d = still(shapes, [at(10, 10), at(90, 50)], |k| {
            (k == "part:1").then(|| "note:Mill".into())
        });
        assert_eq!((d.width, d.height, d.shapes.len()), (80., 40., 2));
        assert_eq!(
            (d.shapes[0].points[0], d.shapes[0].key.as_str()),
            (at(0, 0), "note:Mill")
        );
        assert!(d.shapes[0].props.get("hover-fill").is_none());
        assert!(d.shapes[1].text.ends_with('…') && d.shapes[1].key.is_empty());
        assert!(text::width(&d.shapes[1].text, 12.) <= 60.);
        let md = format!("Before\n\n{}\n\nAfter", d.about("A map of the mill").markdown());
        assert_eq!(in_words(&md), "Before\n\nA map of the mill\n\nAfter");
    }

    #[test]
    fn keys_lead_to_notes_and_web_pages_only() {
        assert_eq!(leads("note:Mill"), Some(Leads::Note("Mill")));
        assert_eq!(leads("https://x.org"), Some(Leads::Web("https://x.org")));
        assert_eq!(leads("javascript:alert(1)"), None);
        assert_eq!(leads("file:///etc"), None);
    }

    #[test]
    fn a_curve_keeps_its_ends_and_stays_among_its_points() {
        let c = curve(&[at(0, 0), at(10, 0), at(10, 10)]);
        assert_eq!((c[0], c[c.len() - 1]), (at(0, 0), at(10, 10)));
        let near = -1e-9..=10. + 1e-9;
        assert!(c.iter().all(|p| near.contains(&p.x) && near.contains(&p.y)));
        assert_eq!(curve(&[at(0, 0), at(1, 1)]).len(), 2);
    }
}
