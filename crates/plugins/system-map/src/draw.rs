//! The map as canvas shapes. Everything `scales`, so it zooms as one picture.

use lorewright_drawing::layout::Rect;
use lorewright_drawing::text;
use lorewright_panel::{Shape, at, circle, label, line, rect};

use crate::facts::Fact;
use crate::model::Systems;
use crate::plan::{COUNT, Kind, Line, NAME, PAD, Plan, SMALL, bold};

/// A system's shapes have its note's path for a key, after this.
const KEY: &str = "system:";

pub fn key(note: &str) -> String {
    format!("{KEY}{note}")
}

/// The note of the system a shape belongs to.
pub fn note(key: &str) -> Option<&str> {
    key.strip_prefix(KEY)
}

pub fn shapes(systems: &Systems, facts: &[Fact], plan: &Plan, chosen: Option<usize>) -> Vec<Shape> {
    // Lines between frames go behind them, and what the chosen one is joined to goes over the rest.
    let lit = |l: &Line| chosen.is_some_and(|c| l.ends.is_some_and(|(a, b)| a == c || b == c));
    let (between, mut lines): (Vec<&Line>, Vec<&Line>) =
        (plan.lines.iter()).partition(|l| matches!(l.kind, Kind::Frames(_)));
    lines.sort_by_key(|l| (lit(l), l.kind != Kind::Mentions));
    let mut out: Vec<Shape> = between.into_iter().map(|l| arrow(l, systems, false)).collect();
    for (&g, r) in &plan.frames {
        let of = &systems.groups[g];
        let on = of.system.is_some() && of.system == chosen;
        let fact = of.system.map(|s| &facts[s]);
        let edge = edge(on, fact);
        let mut own = vec![face(r, 6., "surface", edge)];
        let (x, y) = (r.x0 + PAD + 1., r.y0 + 17.);
        let name = words(at(x, y), &of.name, NAME).prop("strong", of.system.is_some());
        own.push(name.colour(if of.system.is_some() { "text" } else { "muted" }));
        if let Some(fact) = fact {
            if let Some(w) = &fact.word {
                own.extend(state(x + bold(&of.name) + 12., y, w));
            }
            own.extend(tasks(r.x1 - PAD, y, fact.tasks.len()));
        }
        if let Some(s) = of.system {
            answer(&mut own, systems, plan, s);
        }
        out.extend(own);
    }
    out.extend(lines.into_iter().map(|l| arrow(l, systems, lit(l))));
    for (&s, r) in &plan.boxes {
        let (of, fact) = (&systems.all[s], &facts[s]);
        let on = chosen == Some(s);
        let mut own = vec![face(
            r,
            5.,
            if on { "border" } else { "hover" },
            edge(on, Some(fact)),
        )];
        let y = match fact.word {
            Some(_) => r.y0 + 17.5,
            None => (r.y0 + r.y1) / 2.,
        };
        let count = if fact.tasks.is_empty() { 0. } else { COUNT };
        let room = r.x1 - r.x0 - PAD * 2. - count;
        let mut name = words(at(r.x0 + PAD, y), &of.name, NAME).prop("strong", true);
        if bold(&of.name) > room {
            name = name.prop("width", room).tip(&of.name);
        }
        own.push(name);
        if let Some(w) = &fact.word {
            own.extend(state(r.x0 + PAD, r.y0 + 36.5, w));
        }
        own.extend(tasks(r.x1 - PAD + 2., y, fact.tasks.len()));
        answer(&mut own, systems, plan, s);
        out.extend(own);
    }
    out
}

fn arrow(l: &Line, systems: &Systems, lit: bool) -> Shape {
    let (hue, width, opacity) = match (lit, l.kind) {
        (true, _) => ("accent", 1.8, 1.),
        (_, Kind::Uses) => ("muted", 1.2, 0.55),
        (_, Kind::Mentions) => ("muted", 1., 0.4),
        (_, Kind::Frames(_)) => ("muted", 2., 0.5),
    };
    let heads = if l.kind == Kind::Frames(true) {
        "both"
    } else {
        "end"
    };
    let quiet = l.quiet && !lit;
    let mut s = line(l.points.iter().copied(), width)
        .colour(hue)
        .prop("arrow", heads)
        .prop("opacity", if quiet { 1. } else { opacity })
        .prop("scales", true)
        .prop("hover-colour", "accent");
    if let Some((a, b)) = l.ends {
        s = s.prop("near", [a, b].map(|s| key(&systems.all[s].note)).to_vec());
    }
    if quiet {
        s = s.prop("only-near", true);
    }
    if l.kind == Kind::Mentions {
        s = s.prop("dash", 4.);
    }
    s
}

/// Make shapes one thing that can be pointed at and clicked, and that lights what it is joined to.
fn answer(shapes: &mut [Shape], systems: &Systems, plan: &Plan, s: usize) {
    let other = |l: &Line| match l.ends? {
        (a, b) if a == s => Some(b),
        (a, b) if b == s => Some(a),
        _ => None,
    };
    let near: Vec<String> = (plan.lines.iter().filter_map(other))
        .map(|o| key(&systems.all[o].note))
        .collect();
    for shape in shapes {
        shape.key = key(&systems.all[s].note);
        shape.props.set("near", near.clone());
    }
}

/// The outline's colour and width.
fn edge(chosen: bool, fact: Option<&Fact>) -> (&'static str, f32) {
    match fact {
        _ if chosen => ("accent", 2.),
        Some(f) if f.is_behind() => ("warning", 1.3),
        _ => ("border", 1.),
    }
}

fn face(r: &Rect, rounded: f64, fill: &str, (hue, width): (&str, f32)) -> Shape {
    rect(at(r.x0, r.y0), at(r.x1, r.y1))
        .size(width)
        .fill(fill)
        .colour(hue)
        .prop("rounded", rounded)
        .prop("scales", true)
}

fn words(from: lorewright_panel::Point, what: &str, size: f64) -> Shape {
    label(from, what)
        .size(size as f32)
        .colour("text")
        .prop("anchor", "left")
        .prop("scales", true)
}

/// How it stands against its code, with a dot before it when that asks for work.
fn state(x: f64, y: f64, w: &crate::facts::Word) -> Vec<Shape> {
    if !w.loud {
        return vec![words(at(x, y), &w.text, SMALL).colour("muted")];
    }
    vec![
        circle(at(x + 3.5, y), 3.5).fill("warning").prop("scales", true),
        words(at(x + 12., y), &w.text, SMALL).colour("warning"),
    ]
}

/// How many open tasks, in a pill that ends at `x`.
fn tasks(x: f64, y: f64, n: usize) -> Vec<Shape> {
    if n == 0 {
        return Vec::new();
    }
    let n = n.to_string();
    let half = (text::width(&n, SMALL) / 2. + 6.).max(9.);
    let tip = format!("{n} open {}", if n == "1" { "task" } else { "tasks" });
    vec![
        rect(at(x - half * 2., y - 9.), at(x, y + 9.))
            .fill("background")
            .colour("border")
            .prop("rounded", 9)
            .prop("scales", true)
            .tip(&tip),
        label(at(x - half, y), n)
            .size(SMALL as f32)
            .colour("text")
            .prop("scales", true)
            .tip(tip),
    ]
}
