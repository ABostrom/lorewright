//! The map as canvas shapes. Everything `scales`, so it zooms as one picture.

use lorewright_drawing::layout::Rect;
use lorewright_drawing::text;
use lorewright_panel::{Point, Shape, at, circle, label, line, rect};

use crate::facts::Fact;
use crate::model::Systems;
use crate::plan::{COUNT, Kind, Line, NAME, PAD, Plan, SMALL, bold, on_an_arrow, room, whole};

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
    out.extend(reasons(systems, plan, lit));
    out
}

/// The words on the arrows. Where the plan has no room for them, they show while one of the two is pointed
/// at or chosen.
fn reasons(systems: &Systems, plan: &Plan, lit: impl Fn(&Line) -> bool) -> Vec<Shape> {
    const TALL: f64 = SMALL * text::LINE;
    let titles = plan.frames.iter().map(|(&g, r)| Rect {
        x1: r.x0 + PAD * 2. + bold(&systems.groups[g].name),
        y1: r.y0 + 28.,
        ..*r
    });
    let names: Vec<Rect> = plan.boxes.values().copied().chain(titles).collect();
    let mut out = Vec::new();
    let mut placed: Vec<((usize, usize), Rect)> = Vec::new();
    for l in plan.lines.iter().filter(|l| l.kind == Kind::Uses) {
        let Some((a, b)) = l.ends else { continue };
        let Some(why) = systems.all[a].why.get(&b) else {
            continue;
        };
        let lines = on_an_arrow(why);
        let size = room(&lines);
        let r = match l.words {
            Some(middle) => Rect::about(middle, size.0, size.1),
            None => {
                // Only words that show together with these can be in their way.
                let near = placed
                    .iter()
                    .filter(|((c, d), _)| [a, b].iter().any(|e| e == c || e == d));
                let near: Vec<Rect> = near.map(|(_, r)| *r).collect();
                clear(&l.points, size, &names, &near)
            }
        };
        placed.push(((a, b), r));

        let ends = [a, b].map(|s| key(&systems.all[s].note)).to_vec();
        let mut shapes = vec![face(&r, 5., "background", ("border", 1.))];
        shapes.extend(lines.iter().enumerate().map(|(i, words)| {
            let y = r.y0 + 2.5 + TALL * (i as f64 + 0.5);
            label(at((r.x0 + r.x1) / 2., y), words.as_str())
                .size(SMALL as f32)
                .colour("text")
                .prop("scales", true)
        }));
        let quiet = l.words.is_none() && !lit(l);
        out.extend(
            (shapes.into_iter()).map(|s| s.prop("near", ends.clone()).prop("only-near", quiet).tip(why)),
        );
    }
    out
}

/// Where something of this size on a line hides least: as near the line's middle as it can be without
/// lying on a name or on `others`, and a little beside the line where that is what it takes.
fn clear(points: &[Point], (wide, tall): (f64, f64), names: &[Rect], others: &[Rect]) -> Rect {
    /// What a step away from the middle, along the line or off it, weighs against what is hidden.
    const AWAY: f64 = 12.;
    let mut best: Option<(f64, Rect)> = None;
    for part in [0.5, 0.4, 0.6, 0.3, 0.7, 0.2, 0.8] {
        let on = along(points, part);
        for (dx, dy) in (-3..=3).flat_map(|x| (-4..=4).map(move |y| (x as f64 * 18., y as f64 * 14.))) {
            let (x, y) = (on.x + dx, on.y + dy);
            let r = Rect {
                x0: x - wide / 2.,
                y0: y - tall / 2.,
                x1: x + wide / 2.,
                y1: y + tall / 2.,
            };
            let hidden: f64 = names.iter().map(|n| over(&r, n) * 3.).sum();
            let hidden: f64 = hidden + others.iter().map(|o| over(&r, o) * 6.).sum::<f64>();
            let cost = hidden + AWAY * (dx.abs() + dy.abs() + (part - 0.5).abs() * 100.);
            if best.as_ref().is_none_or(|(least, _)| cost < *least) {
                best = Some((cost, r));
            }
        }
    }
    best.map_or(whole(wide, tall), |(_, r)| r)
}

/// The point this part of the way along a line.
fn along(points: &[Point], part: f64) -> Point {
    let step = |w: &[Point]| (w[1].x - w[0].x).hypot(w[1].y - w[0].y);
    let mut left = points.windows(2).map(step).sum::<f64>() * part;
    for w in points.windows(2) {
        let long = step(w);
        if long >= left && long > 0. {
            let t = left / long;
            return at(w[0].x + (w[1].x - w[0].x) * t, w[0].y + (w[1].y - w[0].y) * t);
        }
        left -= long;
    }
    points.last().copied().unwrap_or(at(0., 0.))
}

/// How much of one rectangle lies on another.
fn over(a: &Rect, b: &Rect) -> f64 {
    let wide = (a.x1.min(b.x1) - a.x0.max(b.x0)).max(0.);
    wide * (a.y1.min(b.y1) - a.y0.max(b.y0)).max(0.)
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
        if let Some(why) = systems.all[a].why.get(&b).filter(|_| l.kind == Kind::Uses) {
            let [a, b] = [a, b].map(|s| &systems.all[s].name);
            s = s.tip(format!("{a} uses {b}: {why}"));
        }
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

fn words(from: Point, what: &str, size: f64) -> Shape {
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
