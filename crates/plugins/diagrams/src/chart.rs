//! Drawing a flowchart: how big its boxes are, where the [layout] puts them, and the shapes.

use lorewright_drawing::layout::{self, Chart, Rect, crossing};
use lorewright_drawing::{Drawing, curve, text};
use lorewright_panel::{Point, Shape};
use lorewright_panel::{at, circle, line, rect};

use crate::flow::{Flow, Node, Outline, Stroke, Style, Tie, Tip};
use crate::words::{self, SMALL, TEXT, WIDEST, ink_on, write};

/// The room round the whole drawing, for the outlines at its edge.
const EDGE: f64 = 4.;

/// A box ready to place: its size, and its words in lines.
struct Sized {
    lines: Vec<String>,
    width: f64,
    height: f64,
}

fn size(n: &Node) -> Sized {
    // A circle with no words is a joint where lines meet, as in a family's chart.
    if n.outline == Outline::Circle && n.text.trim().is_empty() {
        return Sized {
            lines: Vec::new(),
            width: 12.,
            height: 12.,
        };
    }
    let lines = text::wrap(&n.text, TEXT, WIDEST);
    let (w, h) = text::room(&lines, TEXT);
    let (w, h) = (w.max(16.), h);
    let (width, height) = match n.outline {
        Outline::Rect | Outline::Rounded => (w + 28., h + 18.),
        Outline::Stadium => (w + 36., h + 18.),
        Outline::Subroutine => (w + 44., h + 18.),
        Outline::Cylinder => (w + 28., h + 34.),
        Outline::Circle => {
            let d = w.hypot(h) + 14.;
            (d, d)
        }
        Outline::DoubleCircle => {
            let d = w.hypot(h) + 24.;
            (d, d)
        }
        Outline::Flag => (w + 42., h + 18.),
        // Words fit in a diamond when they and its corners add up.
        Outline::Diamond => (w + h * 1.6 + 26., (w + h * 1.6 + 26.) * 0.62),
        Outline::Hexagon => (w + h + 30., h + 20.),
        Outline::LeanRight | Outline::LeanLeft | Outline::Trapezoid | Outline::Funnel => {
            (w + h + 34., h + 18.)
        }
        Outline::Bare => (w + 8., h + 6.),
    };
    Sized { lines, width, height }
}

/// The corners of a box, for the outlines that have straight sides, and near enough for the rest.
fn corners(outline: Outline, m: Point, w: f64, h: f64) -> Vec<Point> {
    let r = Rect::about(m, w, h);
    let (x0, y0, x1, y1) = (r.x0, r.y0, r.x1, r.y1);
    let slant = h * 0.45;
    let round = |rx: f64, ry: f64| -> Vec<Point> {
        let step = std::f64::consts::TAU / 48.;
        (0..48)
            .map(|i| {
                at(
                    m.x + rx * (step * f64::from(i)).cos(),
                    m.y + ry * (step * f64::from(i)).sin(),
                )
            })
            .collect()
    };
    match outline {
        Outline::Circle | Outline::DoubleCircle => round(w / 2., h / 2.),
        Outline::Diamond => vec![at(m.x, y0), at(x1, m.y), at(m.x, y1), at(x0, m.y)],
        Outline::Hexagon => {
            let s = h * 0.4;
            vec![
                at(x0 + s, y0),
                at(x1 - s, y0),
                at(x1, m.y),
                at(x1 - s, y1),
                at(x0 + s, y1),
                at(x0, m.y),
            ]
        }
        Outline::LeanRight => vec![at(x0 + slant, y0), at(x1, y0), at(x1 - slant, y1), at(x0, y1)],
        Outline::LeanLeft => vec![at(x0, y0), at(x1 - slant, y0), at(x1, y1), at(x0 + slant, y1)],
        Outline::Trapezoid => vec![at(x0 + slant, y0), at(x1 - slant, y0), at(x1, y1), at(x0, y1)],
        Outline::Funnel => vec![at(x0, y0), at(x1, y0), at(x1 - slant, y1), at(x0 + slant, y1)],
        Outline::Flag => vec![
            at(x0, y0),
            at(x1, y0),
            at(x1, y1),
            at(x0, y1),
            at(x0 + h * 0.35, m.y),
        ],
        _ => r.corners().to_vec(),
    }
}

/// How a shape is coloured: as the chart's author asked, or as the theme has it.
fn dressed(s: Shape, style: &Style, fill: &str) -> Shape {
    let s = s.colour(style.stroke.as_deref().unwrap_or("border"));
    let s = s
        .size(style.width.unwrap_or(1.) as f32)
        .fill(style.fill.as_deref().unwrap_or(fill));
    let s = if style.dashed { s.prop("dash", 4.) } else { s };
    s.prop("scales", true)
}

/// The shapes of a box, its words among them.
fn draw_box(n: &Node, size: &Sized, m: Point, out: &mut Vec<Shape>) {
    let (w, h) = (size.width, size.height);
    let r = Rect::about(m, w, h);
    let (from, to) = (at(r.x0, r.y0), at(r.x1, r.y1));
    let mut own: Vec<Shape> = Vec::new();
    let rounded = |by: f64| rect(from, to).prop("rounded", by);
    let mut words_at = m;
    match n.outline {
        Outline::Bare => {}
        Outline::Rect => own.push(rounded(5.)),
        Outline::Rounded => own.push(rounded(12.)),
        Outline::Stadium => own.push(rounded(h / 2.)),
        Outline::Subroutine => {
            own.push(rounded(2.));
            for x in [r.x0 + 8., r.x1 - 8.] {
                own.push(line([at(x, r.y0), at(x, r.y1)], 1.));
            }
        }
        Outline::Cylinder => {
            let lid = 7.;
            let half = |y: f64, down: f64| {
                let step = std::f64::consts::PI / 24.;
                (0..=24).map(move |i| {
                    let a = step * f64::from(i);
                    at(m.x - w / 2. * a.cos(), y + down * lid * a.sin())
                })
            };
            let bottom: Vec<Point> = half(r.y1 - lid, 1.).collect();
            own.push(lorewright_panel::area(
                half(r.y0 + lid, -1.).chain(bottom.into_iter().rev()),
            ));
            own.push(line(half(r.y0 + lid, 1.), 1.));
            words_at.y += lid / 2. + 1.;
        }
        Outline::Circle => own.push(circle(m, (w / 2.) as f32)),
        Outline::DoubleCircle => {
            own.push(circle(m, (w / 2.) as f32));
            own.push(circle(m, (w / 2. - 4.) as f32));
        }
        _ => own.push(lorewright_panel::area(corners(n.outline, m, w, h))),
    }
    if n.outline == Outline::Flag {
        words_at.x += h * 0.17;
    }
    let link = !n.opens.is_empty();
    let web = !n.opens.starts_with(lorewright_drawing::NOTE);
    let tip = if web {
        n.opens.clone()
    } else {
        format!(
            "Double click to open {}",
            &n.opens[lorewright_drawing::NOTE.len()..]
        )
    };
    let lead = |s: Shape| {
        if link {
            s.key(n.opens.clone()).tip(tip.clone()).prop("cursor", "pointer")
        } else {
            s
        }
    };
    for s in own {
        let round = s.kind == "circle";
        let radius = s.size;
        let mut s = if s.kind == "line" {
            s.colour(n.style.stroke.as_deref().unwrap_or("border"))
                .prop("scales", true)
        } else {
            dressed(s, &n.style, "surface")
        };
        if round {
            // A circle's size is how big it is.
            s = s.size(radius).prop("outline", n.style.width.unwrap_or(1.));
        }
        out.push(lead(if link { s.prop("hover-colour", "accent") } else { s }));
    }
    // Words on a colour the author chose are in one that can be read on it.
    let ink = n.style.text.clone().unwrap_or_else(|| match &n.style.fill {
        Some(f) => ink_on(f).into(),
        None if link => "link".into(),
        None => "text".into(),
    });
    out.extend(write(&size.lines, words_at, TEXT, |s| {
        lead(s.colour(ink.clone()))
    }));
}

/// The parts of a line that aren't behind its words.
fn clear_of(points: &[Point], hole: &Rect) -> Vec<Vec<Point>> {
    let mut out = vec![Vec::new()];
    for (i, p) in points.iter().enumerate() {
        let inside = hole.has(*p);
        if let Some(before) = i.checked_sub(1).map(|i| points[i]) {
            let was = hole.has(before);
            let cut = |inner, outer| crossing(&hole.corners(), inner, outer);
            match (was, inside) {
                (false, true) => out.last_mut().into_iter().for_each(|l| l.extend(cut(*p, before))),
                (true, false) => out.push(cut(before, *p).into_iter().collect()),
                (false, false) => {
                    // Both ends clear, but it may still pass through.
                    let mid = at((before.x + p.x) / 2., (before.y + p.y) / 2.);
                    if hole.has(mid) {
                        out.last_mut()
                            .into_iter()
                            .for_each(|l| l.extend(cut(mid, before)));
                        out.push(cut(mid, *p).into_iter().collect());
                    }
                }
                (true, true) => {}
            }
        }
        if !inside {
            out.last_mut().into_iter().for_each(|l| l.push(*p));
        }
    }
    out.retain(|l| l.len() > 1);
    out
}

/// The point `by` back along a line from its end.
fn back(points: &[Point], by: f64) -> (Point, Point) {
    let tip = points[points.len() - 1];
    let far = |p: &&Point| (p.x - tip.x).hypot(p.y - tip.y) >= by;
    let from = points.iter().rev().find(far).unwrap_or(&points[0]);
    let d = (from.x - tip.x).hypot(from.y - tip.y).max(0.01);
    let along = at((tip.x - from.x) / d, (tip.y - from.y) / d);
    (at(tip.x - along.x * by, tip.y - along.y * by), along)
}

/// A mark at the end of a line, and the line cut to make room for it.
pub fn mark(tip: Tip, points: &mut [Point], colour: &str, out: &mut Vec<Shape>) {
    if points.len() < 2 {
        return;
    }
    let (middle, along) = back(points, 5.);
    match tip {
        Tip::Circle => {
            out.push(
                circle(middle, 4.)
                    .fill(colour)
                    .colour(colour)
                    .prop("scales", true),
            );
            if let Some(last) = points.last_mut() {
                *last = middle;
            }
        }
        Tip::Cross => {
            for turn in [1., -1.] {
                let d = at((along.x - along.y * turn) * 4., (along.y + along.x * turn) * 4.);
                let ends = [
                    at(middle.x - d.x, middle.y - d.y),
                    at(middle.x + d.x, middle.y + d.y),
                ];
                out.push(line(ends, 1.5).colour(colour).prop("scales", true));
            }
        }
        Tip::None | Tip::Arrow => {}
    }
}

/// A line between boxes, with a gap where its words go.
fn draw_tie(t: &Tie, points: &[Point], hole: Option<Rect>, out: &mut Vec<Shape>) {
    if t.stroke == Stroke::Unseen {
        return;
    }
    let colour = t.colour.as_deref().unwrap_or("muted");
    let mut points = curve(points);
    mark(t.end, &mut points, colour, out);
    points.reverse();
    mark(t.start, &mut points, colour, out);
    points.reverse();
    let parts = match hole {
        Some(h) => clear_of(&points, &h),
        None => vec![points],
    };
    let last = parts.len().saturating_sub(1);
    for (i, part) in parts.into_iter().enumerate() {
        let (start, end) = (i == 0 && t.start == Tip::Arrow, i == last && t.end == Tip::Arrow);
        let width = if t.stroke == Stroke::Thick { 3. } else { 1.5 };
        let mut s = line(part, width).colour(colour).prop("scales", true);
        if t.stroke == Stroke::Dotted {
            s = s.prop("dash", 3.);
        }
        if start || end {
            s = s.prop(
                "arrow",
                if start && end {
                    "both"
                } else if start {
                    "start"
                } else {
                    "end"
                },
            );
        }
        out.push(s);
    }
}

/// End a line at the outline of its box, where the layout ended it at the box's sides.
fn meet(points: &mut [Point], n: &Node, size: &Sized, m: Point) {
    if let [.., before, last] = points
        && let Some(p) = crossing(&corners(n.outline, m, size.width, size.height), m, *before)
    {
        *last = p;
    }
}

pub fn draw(f: &Flow, title: &str, about: &str) -> Option<Drawing> {
    let sizes: Vec<Sized> = f.nodes.iter().map(size).collect();
    let titles: Vec<Vec<String>> = f
        .groups
        .iter()
        .map(|g| text::wrap(&g.text, SMALL, WIDEST * 1.5))
        .collect();
    let said: Vec<Vec<String>> = f
        .ties
        .iter()
        .map(|t| text::wrap(&t.text, SMALL, WIDEST))
        .collect();
    let words_room = |lines: &[String]| {
        let (w, h) = text::room(lines, SMALL);
        if w > 0. { (w + 10., h + 4.) } else { (0., 0.) }
    };
    let chart = Chart {
        way: f.way,
        nodes: (f.nodes.iter().zip(&sizes))
            .map(|(n, s)| layout::Node {
                width: s.width,
                height: s.height,
                group: n.group,
            })
            .collect(),
        groups: (f.groups.iter().zip(&titles))
            .map(|(g, t)| layout::Group {
                parent: g.parent,
                title: words_room(t),
            })
            .collect(),
        ties: (f.ties.iter().zip(&said))
            .map(|(t, s)| layout::Tie {
                from: t.from,
                to: t.to,
                label: words_room(s),
                ranks: t.ranks,
            })
            .collect(),
    };
    let plan = chart.plan()?;
    let mut shapes = Vec::new();
    for ((g, r), t) in f.groups.iter().zip(&plan.groups).zip(&titles) {
        let ground = rect(at(r.x0, r.y0), at(r.x1, r.y1)).prop("rounded", 8.);
        // On the page's own ground, a group is only a little lighter than it.
        let ground = dressed(ground, &g.style, "hover");
        shapes.push(if g.style.fill.is_none() {
            ground.prop("opacity", 0.45)
        } else {
            ground
        });
        let (_, tall) = text::room(t, SMALL);
        let ink = g.style.text.clone().unwrap_or_else(|| match &g.style.fill {
            Some(f) => ink_on(f).into(),
            None => "muted".into(),
        });
        let middle = at((r.x0 + r.x1) / 2., r.y0 + 7. + tall / 2.);
        shapes.extend(write(t, middle, SMALL, |s| {
            s.colour(ink.clone()).prop("strong", true)
        }));
    }
    let mut written = Vec::new();
    for ((t, route), said) in f.ties.iter().zip(&plan.ties).zip(&said) {
        let mut points = route.points.clone();
        if let layout::End::Node(n) = t.to {
            meet(&mut points, &f.nodes[n], &sizes[n], plan.nodes[n]);
        }
        points.reverse();
        if let layout::End::Node(n) = t.from {
            meet(&mut points, &f.nodes[n], &sizes[n], plan.nodes[n]);
        }
        points.reverse();
        let (w, h) = words_room(said);
        let hole = route.label.map(|m| Rect::about(m, w, h));
        draw_tie(t, &points, hole, &mut shapes);
        if let Some(m) = route.label {
            written.extend(write(said, m, SMALL, |s| s.colour("text")));
        }
    }
    shapes.extend(written);
    for ((n, s), m) in f.nodes.iter().zip(&sizes).zip(&plan.nodes) {
        draw_box(n, s, *m, &mut shapes);
    }
    let about = if about.is_empty() { "Flowchart" } else { about };
    Some(framed(shapes, plan.width, plan.height, title, about))
}

/// A drawing with a little room round it, and its title over it.
pub fn framed(mut shapes: Vec<Shape>, width: f64, height: f64, title: &str, about: &str) -> Drawing {
    let lines = if title.is_empty() {
        Vec::new()
    } else {
        text::wrap(title, 16., width.max(300.))
    };
    let (w, h) = text::room(&lines, 16.);
    let top = if lines.is_empty() { 0. } else { h + 14. };
    let all = width.max(w) + EDGE * 2.;
    let (dx, dy) = ((all - width) / 2., EDGE + top);
    for p in shapes.iter_mut().flat_map(|s| &mut s.points) {
        p.x += dx;
        p.y += dy;
    }
    shapes.extend(words::write(&lines, at(all / 2., EDGE + h / 2.), 16., |s| {
        s.prop("strong", true)
    }));
    let about = if title.is_empty() {
        about.to_string()
    } else {
        format!("{about}: {title}")
    };
    Drawing::new(all, height + top + EDGE * 2., shapes).about(about)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_leaves_room_for_its_words() {
        let hole = Rect::about(at(50, 0), 20., 10.);
        let parts = clear_of(&[at(0, 0), at(100, 0)], &hole);
        assert_eq!(parts, [vec![at(0, 0), at(40, 0)], vec![at(60, 0), at(100, 0)]]);
        let parts = clear_of(&[at(0, 0), at(45, 0), at(55, 0), at(100, 0)], &hole);
        assert_eq!(parts, [vec![at(0, 0), at(40, 0)], vec![at(60, 0), at(100, 0)]]);
        assert_eq!(clear_of(&[at(0, 20), at(100, 20)], &hole).len(), 1);
    }
}
