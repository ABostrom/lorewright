//! The board: each part of a conversation as a card with its lines on it, and an arrow for every choice.
//! The layout is Lorewright's own for boxes and lines ([`lorewright_drawing`]); this says what a card
//! has on it, which is also how large it is, and leads the choices from its foot.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use lorewright_drawing::curve;
use lorewright_drawing::layout::{Chart, End, Node, Rect, Tie, Way as Along, through_the_gaps};
use lorewright_drawing::text::{self, LINE};
use lorewright_panel::{Point, Shape, at, label, line, rect};

use crate::hear::{Beat, Conversation, Here, Line, Part, Told, Way};

/// A card's width, and the room inside it, in the board's units: pixels, before any zoom.
const WIDE: f64 = 352.;
const PAD: f64 = 13.;
const INSIDE: f64 = WIDE - PAD * 2.;
/// Text heights.
const TITLE: f64 = 14.;
const NORMAL: f64 = 13.;
const SMALL: f64 = 11.5;
/// Between one thing said and the next.
const GAP: f64 = 9.;
/// What lights up inside a card keeps this clear of its outline.
const EDGE: f64 = 2.;
/// A thing told, as a pill.
const PILL: f64 = 19.;
/// The row of choices at the foot.
const FOOT: f64 = 31.;
/// How far apart arrows come in at the top of a card.
const APART: f64 = 64.;
/// The most of a board that is shown to begin with: more would be too small to read.
const MOST: (f64, f64) = (1750., 1200.);

/// A thing on the board that can be clicked, named by the line of the note it is written on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Part(usize),
    Line(usize),
    Way(usize),
}

impl Spot {
    pub fn key(self) -> String {
        match self {
            Spot::Part(n) => format!("part:{n}"),
            Spot::Line(n) => format!("line:{n}"),
            Spot::Way(n) => format!("way:{n}"),
        }
    }

    pub fn of(key: &str) -> Option<Spot> {
        let (what, n) = key.split_once(':')?;
        let n = n.parse().ok()?;
        match what {
            "part" => Some(Spot::Part(n)),
            "line" => Some(Spot::Line(n)),
            "way" => Some(Spot::Way(n)),
            _ => None,
        }
    }
}

/// What is said of a thing told: whether it is true, as far as anybody has written.
pub fn hue(t: &Told) -> &'static str {
    match t.case.as_str() {
        "lie" | "false belief" => "danger",
        "truth" => "success",
        _ => "muted",
    }
}

pub fn told(t: &Told) -> String {
    match t.case.is_empty() {
        true => t.says.clone(),
        false => format!("{} · {}", t.says, t.case),
    }
}

/// Everybody by their first name, where nobody else there shares it. `The travellers` stay as they are.
pub fn short_names(c: &Conversation) -> HashMap<String, String> {
    let first = |name: &str| {
        let word = name.split_whitespace().next().unwrap_or(name);
        let article = ["the", "a", "an"].iter().any(|a| word.eq_ignore_ascii_case(a));
        if article { name } else { word }.to_string()
    };
    let all: Vec<(String, String)> = (c.people.iter())
        .map(|p| (p.name.clone(), first(&p.name)))
        .collect();
    let shared = |s: &str| all.iter().filter(|(_, other)| other == s).count() > 1;
    (all.iter())
        .map(|(name, s)| (name.clone(), if shared(s) { name.clone() } else { s.clone() }))
        .collect()
}

/// What one of them doesn't see of a conversation.
#[derive(Default)]
pub struct Unseen {
    /// The parts they aren't there for, and the lines they can't hear, by the lines of the note.
    pub parts: BTreeSet<usize>,
    pub lines: BTreeSet<usize>,
}

/// A conversation as `who` gets it, for whoever writes it: every part and choice stays in its place, and
/// what they do hear still says whether it is true.
pub fn heard(c: &Conversation, who: &str) -> (Conversation, Unseen) {
    let theirs = crate::hear::heard_by(c, who);
    let mut out = c.clone();
    let mut unseen = Unseen::default();
    for part in &mut out.parts {
        let whole = std::mem::take(&mut part.steps);
        // Somebody who only goes as it opens isn't there for it either.
        let there = |p: &&Part| {
            let p = opened(p);
            !p.steps.is_empty() || p.here.iter().any(|h| h.name == who)
        };
        let Some(p) = (theirs.parts.iter().find(|p| p.line == part.line)).filter(there) else {
            part.here.clear();
            unseen.parts.insert(part.line);
            continue;
        };
        let full = |n: usize| {
            whole.iter().find_map(|b| match b {
                Beat::Line(l) if l.line == n => Some(l),
                _ => None,
            })
        };
        part.here = p.here.clone();
        part.steps = p.steps.clone();
        for beat in &mut part.steps {
            if let Beat::Line(l) = beat
                && let Some(all) = full(l.line)
            {
                if l.text.is_empty() && !all.text.is_empty() {
                    unseen.lines.insert(l.line);
                } else {
                    l.tells = all.tells.clone();
                }
            }
        }
    }
    (out, unseen)
}

/// Words in one colour, strong or not.
struct Words<'a> {
    text: &'a str,
    hue: &'a str,
    strong: bool,
}

fn words<'a>(text: &'a str, hue: &'a str) -> Words<'a> {
    Words {
        text,
        hue,
        strong: false,
    }
}

/// How wide it is. The table of widths isn't for bold.
fn wide(t: &str, size: f64, strong: bool) -> f64 {
    text::width(t, size) * if strong { 1.07 } else { 1. }
}

/// One card as it is drawn: from its own top left corner.
struct Card {
    shapes: Vec<Shape>,
    height: f64,
    /// Where along its foot each choice leaves.
    ports: Vec<f64>,
}

impl Card {
    fn line(&mut self, x: f64, middle: f64, w: &Words, size: f64, key: &str) {
        let s = label(at(x, middle), w.text)
            .key(key)
            .size(size as f32)
            .colour(w.hue)
            .prop("anchor", "left")
            .prop("strong", w.strong)
            .prop("scales", true);
        self.shapes.push(s);
    }

    /// Words of several colours, run on after one another and onto more lines where they don't fit.
    fn flow(&mut self, all: &[Words], size: f64, key: &str) {
        let tall = size * LINE;
        let mut x = 0.;
        for w in all {
            let mut run = String::new();
            let mut from = x;
            for word in w.text.split_whitespace() {
                let longer = match run.is_empty() {
                    true => word.to_string(),
                    false => format!("{run} {word}"),
                };
                if from + wide(&longer, size, w.strong) > INSIDE && (from > 0. || !run.is_empty()) {
                    if !run.is_empty() {
                        let part = Words { text: &run, ..*w };
                        self.line(PAD + from, self.height + tall / 2., &part, size, key);
                    }
                    self.height += tall;
                    from = 0.;
                    run = word.into();
                } else {
                    run = longer;
                }
            }
            // The table is a little generous, which shows where words follow on.
            x = from + wide(&run, size, w.strong) * 0.97 + size * 0.3;
            let part = Words { text: &run, ..*w };
            self.line(PAD + from, self.height + tall / 2., &part, size, key);
        }
        self.height += tall;
    }

    /// The same words, each given line a line of its own.
    fn paragraph(&mut self, said: &str, hue: &str, key: &str) {
        for given in said.lines() {
            self.flow(&[words(given, hue)], NORMAL, key);
        }
    }

    fn pill(&mut self, t: &Told, key: &str) {
        let (says, hue) = (told(t), hue(t));
        let room = INSIDE - 18.;
        let width = text::width(&says, SMALL).min(room) + 18.;
        self.height += 3.;
        let y = self.height;
        let face = |s: Shape| s.key(key).prop("rounded", PILL / 2.).prop("scales", true);
        let (a, b) = (at(PAD, y), at(PAD + width, y + PILL));
        let fill = if hue == "muted" { "hover" } else { hue };
        let opacity = if hue == "muted" { 1. } else { 0.12 };
        self.shapes
            .push(face(rect(a, b)).fill(fill).size(0.).prop("opacity", opacity));
        let edge = if hue == "muted" { "border" } else { hue };
        self.shapes.push(
            face(rect(a, b))
                .colour(edge)
                .size(1.)
                .prop("opacity", if hue == "muted" { 1. } else { 0.5 }),
        );
        self.line(PAD + 9., y + PILL / 2., &words(&says, hue), SMALL, key);
        if text::width(&says, SMALL) > room {
            let last = self.shapes.last_mut().expect("just drawn");
            last.props.set("width", room);
            last.props.set("tip", says);
        }
        self.height += PILL;
    }
}

/// Who is there, as the line under a part's name.
fn there<'a>(
    here: &'a [Here],
    left: &'a [String],
    names: &'a HashMap<String, String>,
) -> Vec<(String, &'a str)> {
    let short = |n: &'a String| names.get(n).unwrap_or(n).as_str();
    let of = |on: fn(&Here) -> bool| {
        let all: Vec<&str> = here.iter().filter(|h| on(h)).map(|h| short(&h.name)).collect();
        all.join(", ")
    };
    let (open, maybe) = (
        of(|h| !h.hidden && !h.sometimes),
        of(|h| !h.hidden && h.sometimes),
    );
    let hidden = of(|h| h.hidden);
    let mut out = Vec::new();
    if !open.is_empty() {
        out.push((open, "muted"));
    }
    if !maybe.is_empty() {
        out.push((format!("perhaps {maybe}"), "muted"));
    }
    if !left.is_empty() {
        let has = if left.len() == 1 { "has" } else { "have" };
        let who: Vec<&str> = left.iter().map(short).collect();
        out.push((format!("{} {has} left", who.join(", ")), "muted"));
    }
    if !hidden.is_empty() {
        out.push((format!("{hidden}, hidden"), "warning"));
    }
    // The dot between two goes with the one before it.
    let last = out.len().saturating_sub(1);
    for (words, _) in out.iter_mut().take(last) {
        words.push_str(" ·");
    }
    out
}

/// What the board is drawn from, besides the conversation.
pub struct Look<'a> {
    pub names: &'a HashMap<String, String>,
    pub unseen: &'a Unseen,
    /// Whose ears it is heard with.
    pub who: Option<&'a str>,
}

fn said(card: &mut Card, l: &Line, look: &Look) {
    let key = Spot::Line(l.line).key();
    let from = card.height;
    let back = card.shapes.len();
    let lost = look.unseen.lines.contains(&l.line);
    let name = Words {
        text: &l.speaker,
        hue: if lost { "muted" } else { "text" },
        strong: true,
    };
    let mut head = vec![name];
    if !l.how.is_empty() {
        head.push(words(&l.how, "muted"));
    }
    card.flow(&head, NORMAL, &key);
    if lost {
        let who = look.who.unwrap_or_default();
        let who = look.names.get(who).map_or(who, |s| s);
        let first = card.shapes.len();
        card.paragraph(&format!("{who} can't hear this"), "muted", &key);
        for s in &mut card.shapes[first..] {
            s.props.set("italic", true);
        }
        for s in &mut card.shapes[back..] {
            s.props.set("opacity", 0.85);
        }
    } else {
        card.paragraph(&l.text, "text", &key);
        l.tells.iter().for_each(|t| card.pill(t, &key));
    }
    // Behind it all: what is clicked, and lights up.
    let face = rect(at(EDGE, from - GAP / 2.), at(WIDE - EDGE, card.height + GAP / 2.))
        .key(&key)
        .fill("surface")
        .size(0.)
        .prop("hover-fill", "hover")
        .prop("scales", true);
    card.shapes.insert(back, face);
}

fn card(part: &Part, left: &[String], look: &Look) -> Card {
    let mut card = Card {
        shapes: Vec::new(),
        height: PAD - 2.,
        ports: Vec::new(),
    };
    let key = Spot::Part(part.line).key();
    let title = Words {
        text: &part.name,
        hue: "text",
        strong: true,
    };
    card.flow(&[title], TITLE, &key);
    card.height += 2.;
    let whose = look.who.map(|w| look.names.get(w).map_or(w, |s| s));
    let here = there(&part.here, left, look.names);
    let absent = whose
        .map(|w| format!("{w} isn't there for this"))
        .unwrap_or_default();
    let line: Vec<Words> = if !part.reached {
        vec![words("No choice leads here", "warning")]
    } else if look.unseen.parts.contains(&part.line) {
        vec![words(&absent, "muted")]
    } else if here.is_empty() {
        vec![words("Nobody is there", "muted")]
    } else {
        here.iter().map(|(w, hue)| words(w, hue)).collect()
    };
    card.flow(&line, SMALL, &key);
    for step in &part.steps {
        card.height += GAP;
        let moves = |who: &[String], does: &str, do_: &str| {
            format!("{} {}", who.join(", "), if who.len() == 1 { does } else { do_ })
        };
        let (happens, hue) = match step {
            Beat::Line(l) => {
                said(&mut card, l, look);
                continue;
            }
            Beat::Text { text } => (text.clone(), "muted"),
            Beat::Enters { who } => (moves(who, "comes in", "come in"), "accent"),
            Beat::Leaves { who } => (moves(who, "leaves", "leave"), "accent"),
            Beat::Listens { who } => (
                moves(who, "starts to listen in secret", "start to listen in secret"),
                "warning",
            ),
        };
        let first = card.shapes.len();
        card.paragraph(&happens, hue, &key);
        for s in &mut card.shapes[first..] {
            s.props.set("italic", true);
        }
    }
    card.height += PAD - 1.;
    foot(&mut card, &part.ways);
    let mut face = rect(at(0., 0.), at(WIDE, card.height))
        .key(&key)
        .fill("surface")
        .colour("border");
    face = face.prop("rounded", 6).prop("scales", true);
    card.shapes.insert(0, face);
    card
}

/// The choices along the foot: side by side when two will fit, and under one another otherwise.
fn foot(card: &mut Card, ways: &[Way]) {
    let rule = |a: Point, b: Point| line([a, b], 1.).colour("border").prop("scales", true);
    let top = card.height;
    card.shapes.push(rule(at(0., top), at(WIDE, top)));
    if ways.is_empty() {
        card.line(PAD, top + FOOT / 2., &words("Ends here", "muted"), NORMAL, "");
        card.height += FOOT;
        return;
    }
    let says = |w: &Way| match (&w.to, &w.note) {
        (None, Some(note)) if *note != w.label => format!("→ {}, in {note}", w.label),
        _ => format!("→ {}", w.label),
    };
    let half = WIDE / 2.;
    let fits = |room: f64| {
        ways.iter()
            .all(|w| text::width(&says(w), NORMAL) <= room - PAD * 1.6)
    };
    let beside = ways.len() == 2 && fits(half);
    for (i, w) in ways.iter().enumerate() {
        let (x, y, width) = match beside {
            true => (i as f64 * half, top, half),
            false => (0., top + i as f64 * FOOT, WIDE),
        };
        let key = Spot::Way(w.line).key();
        let nowhere = w.to.is_none() && w.note.is_none();
        let back = rect(at(x + EDGE, y + EDGE), at(x + width - EDGE, y + FOOT - EDGE))
            .key(&key)
            .fill("surface")
            .size(0.)
            .prop("rounded", 5)
            .prop("hover-fill", "hover")
            .prop("scales", true);
        card.shapes.push(back);
        let hue = if nowhere { "warning" } else { "accent" };
        card.line(x + PAD, y + FOOT / 2., &words(&says(w), hue), NORMAL, &key);
        let words = card.shapes.last_mut().expect("just drawn");
        words.props.set("width", width - PAD * 1.6);
        if nowhere {
            words.props.set("tip", "There is no such part");
        }
        if i > 0 {
            card.shapes.push(match beside {
                true => rule(at(x, y), at(x, y + FOOT)),
                false => rule(at(0., y), at(WIDE, y)),
            });
        }
        card.ports.push(if beside { x + width / 2. } else { half });
    }
    card.height += FOOT * if beside { 1. } else { ways.len() as f64 };
}

/// An arrow from a choice to the part it leads to, both by their places among the parts.
struct Arrow {
    from: usize,
    to: usize,
    way: usize,
    points: Vec<Point>,
}

pub struct Board {
    cards: Vec<(usize, Rect, Vec<Shape>)>,
    arrows: Vec<Arrow>,
    /// The line of the note each choice is on, and each part's heading.
    parts: Vec<usize>,
    width: f64,
    height: f64,
}

/// The choices that go back to a part already passed on the way there.
fn back(next: &[Vec<usize>]) -> BTreeSet<(usize, usize)> {
    let mut out = BTreeSet::new();
    let (mut on_the_way, mut seen) = (vec![false; next.len()], vec![false; next.len()]);
    for start in 0..next.len() {
        if seen[start] {
            continue;
        }
        let mut stack = vec![(start, 0)];
        (seen[start], on_the_way[start]) = (true, true);
        while let Some((p, i)) = stack.pop() {
            let Some(&to) = next[p].get(i) else {
                on_the_way[p] = false;
                continue;
            };
            stack.push((p, i + 1));
            if on_the_way[to] {
                out.insert((p, to));
            } else if !seen[to] {
                (seen[to], on_the_way[to]) = (true, true);
                stack.push((to, 0));
            }
        }
    }
    out
}

/// A line with level and upright stretches, its corners rounded.
fn rounded(points: &[Point]) -> Vec<Point> {
    const RADIUS: f64 = 9.;
    let mut out = Vec::new();
    for (i, p) in points.iter().enumerate() {
        let (Some(before), Some(after)) = (i.checked_sub(1).map(|b| points[b]), points.get(i + 1)) else {
            out.push(*p);
            continue;
        };
        // From a little before the corner to a little after it.
        let towards = |o: Point| {
            let far = (o.x - p.x).hypot(o.y - p.y).max(1e-6);
            let by = RADIUS.min(far / 2.) / far;
            at(p.x + (o.x - p.x) * by, p.y + (o.y - p.y) * by)
        };
        let (a, b) = (towards(before), towards(*after));
        for step in 0..=6 {
            let t = step as f64 / 6.;
            let mix = |a: f64, p: f64, b: f64| (1. - t).powi(2) * a + 2. * t * (1. - t) * p + t * t * b;
            out.push(at(mix(a.x, p.x, b.x), mix(a.y, p.y, b.y)));
        }
    }
    out
}

/// Cards that stand side by side start level: the layout has their middles level.
fn level(rects: &mut [Rect]) {
    let middle = |r: &Rect| (r.y0 + r.y1) / 2.;
    let was = rects.to_vec();
    for r in rects {
        let beside = was.iter().filter(|o| (middle(o) - middle(r)).abs() < 0.5);
        let top = beside.map(|o| o.y0).fold(r.y0, f64::min);
        (r.y0, r.y1) = (top, r.y1 - (r.y0 - top));
    }
}

/// A part with whoever comes and goes before anything is said counted as there, or not, from its start.
fn opened(part: &Part) -> Part {
    let mut out = part.clone();
    let moves = |b: &Beat| {
        matches!(
            b,
            Beat::Enters { .. } | Beat::Listens { .. } | Beat::Leaves { .. }
        )
    };
    let n = out.steps.iter().take_while(|b| moves(b)).count();
    for beat in out.steps.drain(..n) {
        let (Beat::Enters { who } | Beat::Listens { who } | Beat::Leaves { who }) = &beat else {
            continue;
        };
        out.here.retain(|h| !who.contains(&h.name));
        if !matches!(beat, Beat::Leaves { .. }) {
            let hidden = matches!(beat, Beat::Listens { .. });
            out.here.extend(who.iter().map(|name| Here {
                name: name.clone(),
                hidden,
                sometimes: false,
            }));
        }
    }
    out
}

impl Board {
    pub fn new(c: &Conversation, look: &Look) -> Board {
        let place = |name: &str| c.parts.iter().position(|p| p.name == name);
        // Each choice that leads to a part here: where from, which one it is there, and where to.
        let ways: Vec<(usize, usize, usize)> = (c.parts.iter().enumerate())
            .flat_map(|(p, part)| {
                let to = part.ways.iter().enumerate();
                to.filter_map(move |(w, way)| Some((p, w, place(way.to.as_ref()?)?)))
            })
            .collect();
        let mut next = vec![Vec::new(); c.parts.len()];
        for &(p, _, to) in &ways {
            next[p].push(to);
        }
        let before = |to: usize| {
            let from = ways.iter().filter(move |w| w.2 == to).map(|w| w.0);
            from.collect::<BTreeSet<_>>()
        };
        let cards = c.parts.iter().enumerate().map(|(p, part)| {
            let part = &opened(part);
            // Whoever was there a moment ago and isn't now.
            let gone = |name: &String| !part.here.iter().any(|h| h.name == *name);
            let mut left: Vec<String> = Vec::new();
            let hidden = look.unseen.parts.contains(&part.line);
            for from in before(p).into_iter().filter(|&f| f != p && !hidden) {
                let was = c.parts[from].here.iter().filter(|h| !h.hidden);
                left.extend(was.map(|h| h.name.clone()).filter(|n| gone(n)));
            }
            // And whoever goes as it opens.
            left.extend(c.parts[p].here.iter().map(|h| h.name.clone()).filter(|n| gone(n)));
            let mut once = BTreeSet::new();
            left.retain(|n| once.insert(n.clone()));
            card(part, &left, look)
        });
        let cards: Vec<Card> = cards.collect();

        let back = back(&next);
        let node = |c: &Card| Node {
            width: WIDE,
            height: c.height,
            group: None,
        };
        let on: Vec<&(usize, usize, usize)> = ways.iter().filter(|w| !back.contains(&(w.0, w.2))).collect();
        let tie = |w: &&(usize, usize, usize)| Tie {
            from: End::Node(w.0),
            to: End::Node(w.2),
            label: (0., 0.),
            ranks: 1,
        };
        let chart = Chart {
            nodes: cards.iter().map(node).collect(),
            ties: on.iter().map(tie).collect(),
            ..Default::default()
        };
        let (mut rects, bends, mut width, mut height): (Vec<Rect>, Vec<Vec<Point>>, f64, f64) =
            match chart.plan() {
                Some(p) => {
                    let rects = p.nodes.iter().zip(&cards);
                    let rects = rects.map(|(m, c)| Rect::about(*m, WIDE, c.height)).collect();
                    let bends = p.ties.into_iter().map(|t| t.points).collect();
                    (rects, bends, p.width, p.height)
                }
                // One under another, for a conversation the layout gives up on.
                None => {
                    let mut y = 0.;
                    let mut rects = Vec::new();
                    for c in &cards {
                        rects.push(Rect::about(at(WIDE / 2., y + c.height / 2.), WIDE, c.height));
                        y += c.height + 40.;
                    }
                    (rects, Vec::new(), WIDE, y)
                }
            };

        level(&mut rects);

        let port = |p: usize, w: usize| rects[p].x0 + cards[p].ports[w];
        // Arrows into a card come side by side, in the order they come from.
        let mut arrive: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for (to, r) in rects.iter().enumerate() {
            let mut from: Vec<(usize, usize)> =
                ways.iter().filter(|w| w.2 == to).map(|w| (w.0, w.1)).collect();
            // One that goes back comes round the right of everything.
            let x = |&(p, w): &(usize, usize)| match back.contains(&(p, to)) {
                true => f64::MAX,
                false => port(p, w),
            };
            from.sort_by(|a, b| x(a).total_cmp(&x(b)));
            let apart = APART.min((WIDE - 40.) / from.len().max(1) as f64);
            let first = (r.x0 + r.x1) / 2. - apart * (from.len() as f64 - 1.) / 2.;
            for (i, way) in from.into_iter().enumerate() {
                arrive.insert(way, first + i as f64 * apart);
            }
        }
        let narrow = |x: f64, r: &Rect| Rect {
            x0: x - 0.5,
            x1: x + 0.5,
            ..*r
        };
        let side = width;
        let mut round = 0;
        let mut arrows = Vec::new();
        for &(p, w, to) in &ways {
            let (from, into) = (narrow(port(p, w), &rects[p]), narrow(arrive[&(p, w)], &rects[to]));
            let (x0, x1) = (port(p, w), arrive[&(p, w)]);
            let bent = on
                .iter()
                .position(|o| **o == (p, w, to))
                .and_then(|i| bends.get(i));
            let points = match bent {
                Some(bent) => {
                    let others: Vec<Rect> = (rects.iter().enumerate())
                        .filter(|(i, _)| *i != p && *i != to)
                        .map(|(_, r)| *r)
                        .collect();
                    curve(&through_the_gaps(
                        bent,
                        Some(from),
                        Some(into),
                        Along::Down,
                        &others,
                    ))
                }
                // Back to a part passed: round the right of everything, or of its own card alone.
                None => {
                    let out = if p == to {
                        rects[p].x1 + 13.
                    } else {
                        round += 1;
                        side + 8. + 9. * round as f64
                    };
                    width = width.max(out);
                    let (y0, y1) = (rects[p].y1, rects[to].y0);
                    let (below, above) = (y0 + 11., y1 - 15.);
                    height = height.max(below);
                    rounded(&[
                        at(x0, y0),
                        at(x0, below),
                        at(out, below),
                        at(out, above),
                        at(x1, above),
                        at(x1, y1),
                    ])
                }
            };
            arrows.push(Arrow {
                from: p,
                to,
                way: c.parts[p].ways[w].line,
                points,
            });
        }
        let parts: Vec<usize> = c.parts.iter().map(|p| p.line).collect();
        Board {
            cards: (parts.iter().zip(rects).zip(cards))
                .map(|((&line, r), c)| (line, r, c.shapes))
                .collect(),
            arrows,
            parts,
            width,
            height,
        }
    }

    /// Where a part is.
    pub fn part(&self, line: usize) -> Option<Rect> {
        self.cards.iter().find(|c| c.0 == line).map(|c| c.1)
    }

    /// What is shown to begin with, and how far out one may go from there: all of it, or where a large one
    /// starts.
    pub fn view(&self) -> ([Point; 2], f64) {
        const ROOM: f64 = 24.;
        let (w, h) = (self.width + ROOM * 2., self.height + ROOM * 2.);
        let (sw, sh) = (w.min(MOST.0), h.min(MOST.1));
        let middle = self.cards.first().map_or(0., |c| (c.1.x0 + c.1.x1) / 2.);
        let x = (middle - sw / 2.).clamp(-ROOM, w - ROOM - sw);
        let y = match self.cards.first() {
            Some(c) => (c.1.y0 - ROOM).clamp(-ROOM, h - ROOM - sh),
            None => -ROOM,
        };
        let out = (sw / w).min(sh / h) * 0.8;
        ([at(x, y), at(x + sw, y + sh)], out)
    }

    /// Everything on it, with `part` and `line` standing out: the one chosen, and the part that is in.
    pub fn shapes(&self, part: Option<usize>, line_: Option<usize>) -> Vec<Shape> {
        let part_key = |p: usize| Spot::Part(self.parts[p]).key();
        let lit = |a: &Arrow| part.is_some_and(|l| l == self.parts[a.from] || l == self.parts[a.to]);
        let mut arrows: Vec<&Arrow> = self.arrows.iter().collect();
        arrows.sort_by_key(|a| lit(a));
        let arrow = |a: &&Arrow| {
            let (hue, width, opacity) = match lit(a) {
                true => ("accent", 1.8, 1.),
                false => ("muted", 1.3, 0.65),
            };
            line(a.points.iter().copied(), width)
                .colour(hue)
                .prop("arrow", "end")
                .prop("opacity", opacity)
                .prop("scales", true)
                .prop("hover-colour", "accent")
                .prop(
                    "near",
                    vec![part_key(a.from), part_key(a.to), Spot::Way(a.way).key()],
                )
        };
        let mut out: Vec<Shape> = arrows.iter().map(arrow).collect();
        for (heading, r, shapes) in &self.cards {
            let chosen = part == Some(*heading);
            let key = line_.map(|l| Spot::Line(l).key());
            for (i, s) in shapes.iter().enumerate() {
                let mut s = s.clone();
                for p in &mut s.points {
                    p.x += r.x0;
                    p.y += r.y0;
                }
                let face = s.kind == "rect" && s.props.get("hover-fill").is_some();
                if face && key.as_ref() == Some(&s.key) {
                    out.push(s.clone());
                    s.props.set("fill", "accent");
                    s.props.set("opacity", 0.18);
                    s.props.set("hover-fill", "accent");
                }
                if chosen && i == 0 {
                    s = s.colour("accent").size(2.);
                }
                out.push(s);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_back_to_a_part_passed_goes_round() {
        // 0 → 1 → 2 → 0, 1 → 1, 0 → 2, and 3 → 1 from nowhere.
        let next = vec![vec![1, 2], vec![2, 1], vec![0], vec![1]];
        assert_eq!(back(&next), BTreeSet::from([(1, 1), (2, 0)]));
    }

    #[test]
    fn spots_are_found_by_their_keys() {
        for s in [Spot::Part(3), Spot::Line(12), Spot::Way(40)] {
            assert_eq!(Spot::of(&s.key()), Some(s));
        }
        assert_eq!(Spot::of("canvas"), None);
    }
}
