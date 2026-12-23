//! Sequence diagrams: who says what to whom, from the top down. Read into steps, then set out: nothing
//! here needs more layout than columns wide enough for what is said across them.

use std::collections::HashMap;

use lorewright_drawing::look::ROUNDED;
use lorewright_drawing::{Drawing, text};
use lorewright_panel::{Point, Shape};
use lorewright_panel::{at, circle, line, rect};

use crate::chart::{framed, mark};
use crate::flow::Tip;
use crate::words::{Block, Read, SMALL, TEXT, WIDEST, colour, plain, trouble, write};

#[derive(Clone, Debug, Default, PartialEq)]
struct Person {
    name: String,
    /// Drawn as a little figure (`actor`).
    figure: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Head {
    None,
    Filled,
    Open,
    Cross,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Over,
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    Say {
        from: usize,
        to: usize,
        text: String,
        dotted: bool,
        head: Head,
        /// An arrow at its start as well.
        both: bool,
    },
    Note {
        side: Side,
        first: usize,
        last: usize,
        text: String,
    },
    /// Someone starts being busy, or stops.
    Busy(usize, bool),
    Number(Option<(u32, u32)>),
    /// `loop`, `alt`...: what kind, and its condition. For `rect`, a colour.
    Open(String, String),
    Else(String),
    Close,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Crowd {
    name: String,
    colour: Option<String>,
    first: Option<usize>,
    last: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sequence {
    people: Vec<Person>,
    steps: Vec<Step>,
    crowds: Vec<Crowd>,
    title: String,
}

/// More than this is no diagram anyone reads.
const MOST: usize = 1000;

/// Every arrow, the longer before the shorter that begin or end them.
const ARROWS: &[(&str, bool, Head, bool)] = &[
    ("<<-->>", true, Head::Filled, true),
    ("<<->>", false, Head::Filled, true),
    ("-->>", true, Head::Filled, false),
    ("->>", false, Head::Filled, false),
    ("-->", true, Head::None, false),
    ("->", false, Head::None, false),
    ("--x", true, Head::Cross, false),
    ("-x", false, Head::Cross, false),
    ("--)", true, Head::Open, false),
    ("-)", false, Head::Open, false),
];

#[derive(Default)]
struct Reader {
    out: Sequence,
    ids: HashMap<String, usize>,
    /// The lines on which blocks were opened; `None` for a `box`.
    open: Vec<(usize, bool)>,
}

pub fn read(block: &Block) -> Read<Sequence> {
    let mut r = Reader::default();
    for (n, l) in block.lines.iter().skip(1) {
        r.line(*n, l)?;
        if r.out.steps.len() > MOST || r.out.people.len() > 100 {
            return trouble(*n, format!("more than {MOST} steps are too many to draw"));
        }
    }
    match r.open.last() {
        Some((n, _)) => trouble(*n, "this has no \"end\""),
        None => Ok(r.out),
    }
}

impl Reader {
    fn person(&mut self, id: &str) -> usize {
        let next = self.out.people.len();
        let i = *self.ids.entry(id.to_string()).or_insert(next);
        if i == next {
            self.out.people.push(Person {
                name: plain(id),
                figure: false,
            });
            if let Some((_, true)) = self.open.last()
                && let Some(c) = self.out.crowds.last_mut()
            {
                c.first.get_or_insert(i);
                c.last = i;
            }
        }
        i
    }

    fn line(&mut self, n: usize, l: &str) -> Read<()> {
        // A `;` ends a statement, but not at the end of a `#name;`.
        if let Some(i) = l.find(';').filter(|i| !l[..*i].contains(['#', '&'])) {
            self.line(n, l[..i].trim())?;
            return self.line(n, l[i + 1..].trim());
        }
        if l.is_empty() {
            return Ok(());
        }
        let (word, rest) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
        let rest = rest.trim();
        match word {
            "participant" | "actor" => return self.takes_part(word, rest),
            "create" | "destroy" => {
                // They are drawn from top to bottom like everyone else.
                let (word, rest) = rest.split_once(' ').unwrap_or(("participant", rest));
                if ["participant", "actor"].contains(&word) {
                    return self.takes_part(word, rest);
                }
                return Ok(());
            }
            "title" | "title:" => {
                self.out.title = plain(rest.trim_start_matches(':'));
                return Ok(());
            }
            "autonumber" => {
                let mut by = rest.split_whitespace().map(str::parse);
                let from = by.next().and_then(Result::ok).unwrap_or(1);
                let step = by.next().and_then(Result::ok).unwrap_or(1);
                self.out
                    .steps
                    .push(Step::Number((rest != "off").then_some((from, step))));
                return Ok(());
            }
            "activate" | "deactivate" if !rest.is_empty() => {
                let who = self.person(rest);
                self.out.steps.push(Step::Busy(who, word == "activate"));
                return Ok(());
            }
            "loop" | "alt" | "opt" | "par" | "critical" | "break" | "rect" => {
                self.open.push((n, false));
                self.out.steps.push(Step::Open(
                    word.into(),
                    if word == "rect" { rest.into() } else { plain(rest) },
                ));
                return Ok(());
            }
            "else" | "and" | "option" => {
                if !matches!(self.open.last(), Some((_, false))) {
                    return trouble(n, format!("this \"{word}\" is in no block"));
                }
                self.out.steps.push(Step::Else(plain(rest)));
                return Ok(());
            }
            "end" => {
                return match self.open.pop() {
                    Some((_, true)) => Ok(()),
                    Some((_, false)) => {
                        self.out.steps.push(Step::Close);
                        Ok(())
                    }
                    None => trouble(n, "this \"end\" has nothing to end"),
                };
            }
            "box" => {
                self.open.push((n, true));
                // `box Aqua The town`, `box rgb(1, 2, 3) The town`, `box The town`.
                let len = if rest.starts_with("rgb") {
                    rest.find(')').map_or(0, |i| i + 1)
                } else {
                    rest.find(' ').unwrap_or(rest.len())
                };
                let ground = colour(&rest[..len]);
                let clear = rest[..len].eq_ignore_ascii_case("transparent");
                let name = if ground.is_some() || clear {
                    &rest[len..]
                } else {
                    rest
                };
                self.out.crowds.push(Crowd {
                    name: plain(name),
                    colour: ground,
                    ..Default::default()
                });
                return Ok(());
            }
            // Menus on a person: there is nothing to draw.
            "link" | "links" | "properties" | "details" if rest.contains(':') && !rest.contains("->") => {
                return Ok(());
            }
            _ => {}
        }
        if let Some(said) = word.eq_ignore_ascii_case("note").then_some(rest) {
            return self.note(n, said);
        }
        self.say(n, l)
    }

    fn takes_part(&mut self, word: &str, rest: &str) -> Read<()> {
        let (id, name) = match rest.split_once(" as ") {
            Some((id, name)) => (id.trim(), Some(name)),
            None => (rest, None),
        };
        // `participant A@{ "type": "database" }`: everyone is a box, or a figure.
        let (id, kind) = id.split_once("@{").unwrap_or((id, ""));
        let i = self.person(id.trim());
        let who = &mut self.out.people[i];
        who.figure = word == "actor" || kind.contains("actor");
        if let Some(name) = name {
            who.name = plain(name);
        }
        Ok(())
    }

    fn note(&mut self, n: usize, said: &str) -> Read<()> {
        let Some((place, words)) = said.split_once(':') else {
            return trouble(n, "a note needs a \":\" and its words");
        };
        let lower = place.to_ascii_lowercase();
        let sides = [
            ("left of", Side::Left),
            ("right of", Side::Right),
            ("over", Side::Over),
        ];
        let Some((len, side)) = sides
            .iter()
            .find_map(|(w, s)| lower.starts_with(w).then_some((w.len(), *s)))
        else {
            return trouble(n, "a note is \"left of\", \"right of\" or \"over\" someone");
        };
        let who: Vec<usize> = place[len..].split(',').map(|p| self.person(p.trim())).collect();
        let (first, last) = (
            who.iter().min().copied().unwrap_or(0),
            who.iter().max().copied().unwrap_or(0),
        );
        let text = plain(words);
        self.out.steps.push(Step::Note {
            side,
            first,
            last,
            text,
        });
        Ok(())
    }

    fn say(&mut self, n: usize, l: &str) -> Read<()> {
        let (line, words) = l.split_once(':').unwrap_or((l, ""));
        // The arrow that begins first; of those that begin together, the longest.
        let found = ARROWS.iter().filter_map(|a| Some((line.find(a.0)?, a)));
        let found = found.min_by_key(|(at, a)| (*at, std::cmp::Reverse(a.0.len())));
        let Some((at, (arrow, dotted, head, both))) = found else {
            return trouble(
                n,
                format!("\"{}\" can't be read", l.chars().take(30).collect::<String>()),
            );
        };
        let (from, to) = (line[..at].trim(), line[at + arrow.len()..].trim());
        let busy = to.starts_with(['+', '-']).then(|| to.starts_with('+'));
        let to = to.trim_start_matches(['+', '-']).trim();
        if from.is_empty() || to.is_empty() {
            return trouble(n, "this arrow needs someone at both ends");
        }
        let (from, to) = (self.person(from), self.person(to));
        self.out.steps.push(Step::Say {
            from,
            to,
            text: plain(words),
            dotted: *dotted,
            head: *head,
            both: *both,
        });
        if let Some(starts) = busy {
            self.out
                .steps
                .push(Step::Busy(if starts { to } else { from }, starts));
        }
        Ok(())
    }
}

/// How wide the bar of someone busy is.
const BAR: f64 = 10.;
/// The room a message to oneself takes at the right of its line.
const LOOP: f64 = 34.;
/// How tall a figure is, with its name under it.
const FIGURE: f64 = 44.;

/// A block that is still open.
struct Frame {
    kind: String,
    words: String,
    top: f64,
    x0: f64,
    x1: f64,
    /// Where it is divided, and the words there.
    parts: Vec<(f64, String)>,
}

/// The layers of the drawing, from the back.
#[derive(Default)]
struct Layers {
    grounds: Vec<Shape>,
    lines: Vec<Shape>,
    bars: Vec<Shape>,
    frames: Vec<Shape>,
    said: Vec<Shape>,
}

fn scaled(s: Shape) -> Shape {
    s.prop("scales", true)
}

impl Sequence {
    /// Where each person's line runs: far enough apart for their names and what is said across.
    fn columns(&self) -> Vec<f64> {
        let half: Vec<f64> = self.people.iter().map(|p| self.name_box(p).0 / 2.).collect();
        let n = self.people.len();
        // The least room between each and the next.
        let mut gaps: Vec<f64> = (1..n).map(|i| half[i - 1] + half[i] + 24.).collect();
        let mut needs: Vec<(usize, usize, f64)> = Vec::new();
        for s in &self.steps {
            match s {
                Step::Say { from, to, text, .. } => {
                    let w = text::room(&text::wrap(text, SMALL, WIDEST), SMALL).0;
                    if from == to {
                        needs.push((*from, from + 1, w.max(LOOP) + 24.));
                    } else {
                        needs.push((*from.min(to), *from.max(to), w + 36.));
                    }
                }
                Step::Note {
                    side,
                    first,
                    last,
                    text,
                } => {
                    let w = text::room(&text::wrap(text, SMALL, WIDEST), SMALL).0 + 40.;
                    match side {
                        Side::Right => needs.push((*last, last + 1, w)),
                        Side::Left => needs.extend(first.checked_sub(1).map(|b| (b, *first, w))),
                        Side::Over if first < last => needs.push((*first, *last, w - 40.)),
                        // Half of it to either side.
                        Side::Over => {
                            needs.push((*first, first + 1, w / 2. + 8.));
                            needs.extend(first.checked_sub(1).map(|b| (b, *first, w / 2. + 8.)));
                        }
                    }
                }
                _ => {}
            }
        }
        // The near ones first, so that those further apart use what is there already.
        needs.sort_by_key(|(a, b, _)| b - a);
        for (a, b, w) in needs {
            if b >= n {
                continue;
            }
            let short = w - gaps[a..b].iter().sum::<f64>();
            if short > 0. {
                let each = short / (b - a) as f64;
                gaps[a..b].iter_mut().for_each(|g| *g += each);
            }
        }
        let mut x = half.first().copied().unwrap_or(0.);
        let mut out = vec![x; n.min(1)];
        for g in gaps {
            x += g;
            out.push(x);
        }
        out
    }

    fn name_box(&self, p: &Person) -> (f64, f64) {
        let (w, h) = text::room(&text::wrap(&p.name, TEXT, WIDEST), TEXT);
        if p.figure {
            (w.max(36.) + 12., FIGURE + h)
        } else {
            ((w + 28.).max(76.), h + 18.)
        }
    }

    /// Someone's name in its box, or their figure, with the bottom of it or its top at `y`.
    fn draw_person(&self, p: &Person, x: f64, y: f64, above: bool, out: &mut Vec<Shape>) {
        let (w, h) = self.name_box(p);
        let top = if above { y - h } else { y };
        let lines = text::wrap(&p.name, TEXT, WIDEST);
        if !p.figure {
            let r = rect(at(x - w / 2., top), at(x + w / 2., top + h));
            out.push(scaled(
                r.prop("rounded", ROUNDED).fill("surface").colour("border"),
            ));
            out.extend(write(&lines, at(x, top + h / 2.), TEXT, |s| s.colour("text")));
            return;
        }
        let limb = |a: Point, b: Point| scaled(line([a, b], 1.5).colour("text"));
        out.push(scaled(
            circle(at(x, top + 8.), 6.)
                .fill("surface")
                .colour("text")
                .prop("outline", 1.5),
        ));
        out.push(limb(at(x, top + 14.), at(x, top + 27.)));
        out.push(limb(at(x - 10., top + 19.), at(x + 10., top + 19.)));
        out.push(limb(at(x, top + 27.), at(x - 8., top + 38.)));
        out.push(limb(at(x, top + 27.), at(x + 8., top + 38.)));
        let words = h - FIGURE;
        out.extend(write(&lines, at(x, top + h - words / 2.), TEXT, |s| {
            s.colour("text")
        }));
    }

    pub fn draw(&self, title: &str, about: &str) -> Option<Drawing> {
        if self.people.is_empty() {
            return None;
        }
        let xs = self.columns();
        let head = self.people.iter().map(|p| self.name_box(p).1).fold(0., f64::max);
        let mut to = Layers::default();
        let mut d = Down {
            xs: &xs,
            y: head + 14.,
            busy: vec![Vec::new(); xs.len()],
            frames: Vec::new(),
            number: None,
            wakes: None,
            x0: 0.,
            x1: 0.,
        };
        for (p, x) in self.people.iter().zip(&xs) {
            let (w, _) = self.name_box(p);
            d.reach(x - w / 2., x + w / 2.);
        }
        for (i, s) in self.steps.iter().enumerate() {
            d.wakes = match self.steps.get(i + 1) {
                Some(Step::Busy(who, true)) => Some(*who),
                _ => None,
            };
            d.step(s, &mut to);
        }
        // Who is still busy at the end is busy to the end.
        d.y += 14.;
        for who in 0..xs.len() {
            while !d.busy[who].is_empty() {
                d.rest(who, &mut to);
            }
        }
        let end = d.y;
        let mut names = Vec::new();
        for (p, x) in self.people.iter().zip(&xs) {
            to.lines
                .push(scaled(line([at(*x, head), at(*x, end)], 1.).colour("border")));
            self.draw_person(p, *x, head, true, &mut names);
            self.draw_person(p, *x, end, false, &mut names);
        }
        let foot = end + head;
        let (mut x0, mut x1) = (d.x0, d.x1);
        let mut top: f64 = 0.;
        let mut crowds = Vec::new();
        for c in &self.crowds {
            let Some(first) = c.first else { continue };
            let half = |i: usize| self.name_box(&self.people[i]).0 / 2.;
            let lines = text::wrap(&c.name, SMALL, WIDEST);
            let (w, h) = text::room(&lines, SMALL);
            let (a, b) = (xs[first] - half(first) - 10., xs[c.last] + half(c.last) + 10.);
            let more = ((w + 16.) - (b - a)).max(0.) / 2.;
            let (a, b, up) = (a - more, b + more, -h - 14.);
            let ground = rect(at(a, up), at(b, foot + 10.))
                .prop("rounded", 8.)
                .colour("border");
            let ground = ground.fill(c.colour.as_deref().unwrap_or("hover"));
            crowds.push(scaled(ground).prop("opacity", if c.colour.is_some() { 0.25 } else { 0.45 }));
            crowds.extend(write(&lines, at((a + b) / 2., up + 6. + h / 2.), SMALL, |s| {
                s.colour("muted").prop("strong", true)
            }));
            (x0, x1, top) = (x0.min(a), x1.max(b), top.min(up));
        }
        let bottom = if crowds.is_empty() { foot } else { foot + 10. };
        let layers = [crowds, to.grounds, to.lines, to.bars, to.frames, to.said, names];
        let mut shapes: Vec<Shape> = layers.into_iter().flatten().collect();
        for p in shapes.iter_mut().flat_map(|s| &mut s.points) {
            p.x -= x0;
            p.y -= top;
        }
        let title = if self.title.is_empty() { title } else { &self.title };
        let about = if about.is_empty() {
            "Sequence diagram"
        } else {
            about
        };
        Some(framed(shapes, x1 - x0, bottom - top, title, about))
    }
}

/// On the way down the page.
struct Down<'a> {
    xs: &'a [f64],
    y: f64,
    /// Who the step after this one makes busy.
    wakes: Option<usize>,
    /// Where each of someone's bars began, the outer first.
    busy: Vec<Vec<f64>>,
    frames: Vec<Frame>,
    number: Option<(u32, u32)>,
    x0: f64,
    x1: f64,
}

impl Down<'_> {
    /// Something is drawn from `a` to `b`: the drawing, and the blocks it is in, are at least that wide.
    fn reach(&mut self, a: f64, b: f64) {
        (self.x0, self.x1) = (self.x0.min(a), self.x1.max(b));
        // Each block stands out from those in it.
        let deep = self.frames.len();
        for (i, f) in self.frames.iter_mut().enumerate() {
            let out = 10. + 6. * (deep - 1 - i) as f64;
            (f.x0, f.x1) = (f.x0.min(a - out), f.x1.max(b + out));
        }
        if let Some(f) = self.frames.first() {
            (self.x0, self.x1) = (self.x0.min(f.x0), self.x1.max(f.x1));
        }
    }

    /// The side of someone's line, or of their bars, that faces `toward`.
    fn side(&self, who: usize, toward: f64) -> f64 {
        let x = self.xs[who];
        match self.busy[who].len() {
            0 => x,
            n if toward > x => x + BAR / 2. + (n - 1) as f64 * BAR / 2.,
            _ => x - BAR / 2.,
        }
    }

    fn rest(&mut self, who: usize, to: &mut Layers) {
        let Some(from) = self.busy[who].pop() else { return };
        let x = self.xs[who] + self.busy[who].len() as f64 * BAR / 2.;
        let r = rect(at(x - BAR / 2., from), at(x + BAR / 2., self.y.max(from + 8.)));
        let bar = scaled(r.fill("surface").colour("muted"));
        // An inner bar ends first, and is over the outer one.
        to.bars.insert(0, bar);
    }

    fn step(&mut self, s: &Step, to: &mut Layers) {
        match s {
            Step::Number(n) => self.number = *n,
            Step::Busy(who, true) => self.busy[*who].push(self.y),
            Step::Busy(who, false) => self.rest(*who, to),
            Step::Say {
                from,
                to: other,
                text,
                dotted,
                head,
                both,
            } => {
                self.say((*from, *other), text, *dotted, *head, *both, to);
            }
            Step::Note {
                side,
                first,
                last,
                text,
            } => self.note(*side, *first, *last, text, to),
            Step::Open(kind, words) => {
                self.y += 14.;
                self.frames.push(Frame {
                    kind: kind.clone(),
                    words: words.clone(),
                    top: self.y,
                    x0: f64::INFINITY,
                    x1: f64::NEG_INFINITY,
                    parts: Vec::new(),
                });
                self.y += if kind == "rect" { 2. } else { 26. };
            }
            Step::Else(words) => {
                self.y += 12.;
                if let Some(f) = self.frames.last_mut() {
                    f.parts.push((self.y, words.clone()));
                }
                self.y += 20.;
            }
            Step::Close => self.close(to),
        }
    }

    fn close(&mut self, to: &mut Layers) {
        let Some(mut f) = self.frames.pop() else { return };
        self.y += 12.;
        if f.x0 > f.x1 {
            // Nothing is in it.
            let x = self.xs[0];
            (f.x0, f.x1) = (x - 40., self.xs[self.xs.len() - 1].max(x) + 40.);
        }
        let tag = text::width(&f.kind, SMALL) + 16.;
        // Its words are in the middle of what is beside its tag.
        let widest = f.parts.iter().map(|p| &p.1).chain([&f.words]);
        let widest = widest.map(|w| text::width(w, SMALL)).fold(0., f64::max);
        let short = (tag + widest + 24. - (f.x1 - f.x0)).max(0.);
        if f.kind != "rect" {
            f.x1 += short;
        }
        let whole = rect(at(f.x0, f.top), at(f.x1, self.y));
        self.reach(f.x0, f.x1);
        if f.kind == "rect" {
            let ground = colour(&f.words);
            let faint = f.words.starts_with("rgba");
            let fill = scaled(
                whole
                    .fill(ground.as_deref().unwrap_or("hover"))
                    .prop("rounded", 4.),
            );
            // Behind text in the theme's own colour, whichever that is.
            let ground = fill.prop("opacity", if faint { 0.15 } else { 0.25 });
            to.grounds.insert(0, ground);
            self.y += 4.;
            return;
        }
        to.frames.push(scaled(
            whole.prop("rounded", 4.).colour("muted").prop("opacity", 0.7),
        ));
        let corner = [
            at(f.x0, f.top),
            at(f.x0 + tag, f.top),
            at(f.x0 + tag, f.top + 12.),
            at(f.x0 + tag - 7., f.top + 19.),
            at(f.x0, f.top + 19.),
        ];
        let corner = lorewright_panel::area(corner).fill("surface").colour("muted");
        to.frames.push(scaled(corner));
        let kind = [f.kind.clone()];
        to.frames
            .extend(write(&kind, at(f.x0 + tag / 2. - 1.5, f.top + 9.5), SMALL, |s| {
                s.colour("text").prop("strong", true)
            }));
        let middle = (f.x0 + tag + f.x1) / 2.;
        let words = |w: &String, y: f64| {
            let said = if w.is_empty() {
                Vec::new()
            } else {
                vec![format!("[{w}]")]
            };
            write(&said, at(middle, y), SMALL, |s| s.colour("muted"))
        };
        to.frames.extend(words(&f.words, f.top + 11.));
        for (y, w) in &f.parts {
            let across = line([at(f.x0, *y), at(f.x1, *y)], 1.)
                .colour("muted")
                .prop("dash", 4.);
            to.frames.push(scaled(across));
            to.frames.extend(words(w, y + 11.));
        }
        self.y += 4.;
    }

    fn note(&mut self, side: Side, first: usize, last: usize, said: &str, to: &mut Layers) {
        let lines = text::wrap(said, SMALL, WIDEST);
        let (w, h) = text::room(&lines, SMALL);
        let (w, h) = (w + 20., h + 12.);
        let (a, b) = match side {
            Side::Left => (self.xs[first] - 12. - w, self.xs[first] - 12.),
            Side::Right => (self.xs[last] + 12., self.xs[last] + 12. + w),
            Side::Over => {
                let middle = (self.xs[first] + self.xs[last]) / 2.;
                let half = (w / 2.).max(if first < last {
                    middle - self.xs[first] + 20.
                } else {
                    0.
                });
                (middle - half, middle + half)
            }
        };
        self.y += 12.;
        let r = rect(at(a, self.y), at(b, self.y + h));
        to.said
            .push(scaled(r.prop("rounded", 3.).fill("surface").colour("accent")));
        to.said
            .extend(write(&lines, at((a + b) / 2., self.y + h / 2.), SMALL, |s| {
                s.colour("text")
            }));
        self.reach(a, b);
        self.y += h;
    }

    fn say(
        &mut self,
        (from, other): (usize, usize),
        said: &str,
        dotted: bool,
        head: Head,
        both: bool,
        to: &mut Layers,
    ) {
        let lines = if said.is_empty() {
            Vec::new()
        } else {
            text::wrap(said, SMALL, WIDEST)
        };
        let (w, h) = text::room(&lines, SMALL);
        self.y += 14. + h + if h > 0. { 4. } else { 6. };
        let y = self.y;
        let ink = "muted";
        let own = from == other;
        let (a, b) = (
            self.side(from, self.xs[other] + f64::from(u8::from(own))),
            // The bar that this very message begins is one it stops at.
            match self.wakes {
                Some(who) if who == other && !own => {
                    self.busy[other].push(self.y);
                    let x = self.side(other, self.xs[from]);
                    self.busy[other].pop();
                    x
                }
                _ => self.side(other, self.xs[from]),
            },
        );
        let mut points = if own {
            let out = a + LOOP;
            self.y += 16.;
            vec![
                at(a, y),
                at(out - 5., y),
                at(out, y + 5.),
                at(out, y + 11.),
                at(out - 5., y + 16.),
                at(a, y + 16.),
            ]
        } else {
            vec![at(a, y), at(b, y)]
        };
        let middle = if own { a + 6. + w / 2. } else { (a + b) / 2. };
        to.said
            .extend(write(&lines, at(middle, y - 4. - h / 2.), SMALL, |s| {
                s.colour("text")
            }));
        if head == Head::Cross {
            mark(Tip::Cross, &mut points, ink, &mut to.said);
        }
        if head == Head::Open {
            let tip = points[points.len() - 1];
            let back = if points[points.len() - 2].x < tip.x {
                -7.
            } else {
                7.
            };
            let wings = [at(tip.x + back, tip.y - 4.5), tip, at(tip.x + back, tip.y + 4.5)];
            to.said.push(scaled(line(wings, 1.5).colour(ink)));
        }
        let edges = points.iter().map(|p| p.x);
        let (left, right) = edges.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, r), x| {
            (l.min(x), r.max(x))
        });
        let mut s = line(points, 1.5).colour(ink);
        if dotted {
            s = s.prop("dash", 4.);
        }
        if head == Head::Filled {
            s = s.prop("arrow", if both { "both" } else { "end" });
        }
        to.said.push(scaled(s));
        if let Some((n, by)) = self.number {
            let x = self.xs[from];
            to.said
                .push(scaled(circle(at(x, y), 8.).fill("accent").colour("accent")));
            // The theme's accent is as light in one theme as it is dark in another.
            to.said.extend(write(&[n.to_string()], at(x, y), 10., |s| {
                s.colour("background").prop("strong", true)
            }));
            self.number = Some((n.saturating_add(by), by));
        }
        self.reach(left.min(middle - w / 2.), right.max(middle + w / 2.));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq(s: &str) -> Sequence {
        read(&Block::read(s)).unwrap_or_else(|e| panic!("{s}: {e:?}"))
    }

    #[test]
    fn arrows_are_read_with_who_and_what() {
        for (s, dotted, head, both) in [
            ("A->B: hi", false, Head::None, false),
            ("A-->B: hi", true, Head::None, false),
            ("A->>B: hi", false, Head::Filled, false),
            ("A-->>B: hi", true, Head::Filled, false),
            ("A-xB: hi", false, Head::Cross, false),
            ("A--xB: hi", true, Head::Cross, false),
            ("A-)B: hi", false, Head::Open, false),
            ("A--)B: hi", true, Head::Open, false),
            ("A<<->>B: hi", false, Head::Filled, true),
            ("A<<-->>B: hi", true, Head::Filled, true),
        ] {
            let q = seq(&format!("sequenceDiagram\n{s}"));
            let text = "hi".to_string();
            assert_eq!(
                q.steps,
                [Step::Say {
                    from: 0,
                    to: 1,
                    text,
                    dotted,
                    head,
                    both
                }],
                "{s}"
            );
            assert_eq!(
                q.people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
                ["A", "B"],
                "{s}"
            );
        }
    }

    #[test]
    fn names_may_have_spaces_and_dashes() {
        let q = seq(
            "sequenceDiagram\nactor R as The Reeve\nR->>+Old-Mill Keeper: a: b; Old-Mill Keeper-->>-R: 5 #gt; 4",
        );
        assert_eq!(
            q.people[0],
            Person {
                name: "The Reeve".into(),
                figure: true
            }
        );
        assert_eq!(q.people[1].name, "Old-Mill Keeper");
        let busy: Vec<_> = q.steps.iter().filter(|s| matches!(s, Step::Busy(..))).collect();
        assert_eq!(busy, [&Step::Busy(1, true), &Step::Busy(1, false)]);
        assert!(
            matches!(&q.steps[2], Step::Say { text, .. } if text == "5 > 4"),
            "{q:?}"
        );
    }

    #[test]
    fn what_cant_be_read_says_where() {
        for (s, line, what) in [
            ("sequenceDiagram\nA->>B: x\nhello", 3, "hello"),
            ("sequenceDiagram\nloop x\nA->>B: x", 2, "no \"end\""),
            ("sequenceDiagram\nend", 2, "nothing to end"),
            ("sequenceDiagram\nelse", 2, "no block"),
            ("sequenceDiagram\nA->>", 2, "both ends"),
            ("sequenceDiagram\nNote over A", 2, "\":\""),
            ("sequenceDiagram\nNote by A: x", 2, "left of"),
        ] {
            let e = read(&Block::read(s)).unwrap_err();
            assert!(e.line == line && e.what.contains(what), "{s}: {e:?}");
        }
    }

    #[test]
    fn words_fit_between_the_lines_they_cross() {
        let long = "a long thing to say across the whole table";
        let q = seq(&format!(
            "sequenceDiagram\nA->>B: x\nA->>C: {long}\nC->>C: to oneself"
        ));
        let xs = q.columns();
        assert!(
            xs[2] - xs[0] > text::width("a long thing to say across the", SMALL),
            "{xs:?}"
        );
        let d = q.draw("", "").unwrap();
        for s in d.shapes.iter().filter(|s| s.kind == "label") {
            let half = text::width(&s.text, f64::from(s.size)) / 2.;
            assert!(
                s.points[0].x - half >= 0. && s.points[0].x + half <= d.width,
                "{s:?}"
            );
        }
    }

    #[test]
    fn everything_is_inside_the_drawing() {
        let q = seq(
            "sequenceDiagram\nautonumber\nbox Aqua The town\nparticipant A\nactor B\nend\nbox Others\nparticipant C\nend\nNote left of A: far out to the left\nloop every night and every single day of the week\nalt one\nA->>+C: hi\nelse\nC--)-A: ho\nrect rgb(1,2,3)\nNote over A,B: mind\nend\nend\nend\nNote right of C: far out to the right\nactivate C",
        );
        let d = q.draw("Title", "").unwrap();
        for p in d.shapes.iter().flat_map(|s| &s.points) {
            assert!(
                p.x >= 0. && p.y >= 0. && p.x <= d.width && p.y <= d.height,
                "{p:?} {} {}",
                d.width,
                d.height
            );
        }
        assert_eq!(d.about, "Sequence diagram: Title");
        assert!(seq("sequenceDiagram").draw("", "").is_none());
    }
}
