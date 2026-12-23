//! Where everything goes. The layout is Lorewright's own for boxes and lines ([`lorewright_drawing`]);
//! this says how big each box is, and packs the parts that no line joins side by side, which one layout
//! of the lot would put in a single long row.
//!
//! A small map is laid out whole, with every line drawn. On a larger one those lines would be a tangle, so
//! each frame is laid out by itself and then the frames as if they were boxes, with one line between any
//! two whose systems use each other. The lines between the systems themselves are drawn while one of them
//! is pointed at or chosen.

use std::collections::{BTreeMap, BTreeSet};

use lorewright_core::note::shorten;
use lorewright_drawing::layout::{Chart, End, Group, Node, Rect, Tie, Way};
use lorewright_drawing::text;
use lorewright_panel::Point;

use crate::facts::Fact;
use crate::model::Systems;

/// Text heights, in the map's units: pixels, before any zoom.
pub const NAME: f64 = 13.5;
pub const SMALL: f64 = 11.5;
/// The room inside a box at each side.
pub const PAD: f64 = 11.;
/// The room a count of tasks takes.
pub const COUNT: f64 = 26.;
const TALL: f64 = 52.;
/// A box with only a name.
const LOW: f64 = 34.;
const NARROWEST: f64 = 120.;
const WIDEST: f64 = 230.;
/// The room between parts that nothing joins.
const GAP: f64 = 36.;
/// How much larger a map must come out for it to give up showing the order things use each other in.
const CLOSER: f64 = 1.3;
/// A panel is about this much wider than it is tall.
const ASPECT: f64 = 1.3;

/// The most systems that are laid out as one.
const FEW: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One system uses the other.
    Uses,
    /// It is only linked to it.
    Mentions,
    /// Something in one frame uses something in the other; `true` when it goes both ways.
    Frames(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub kind: Kind,
    /// The systems at its ends, as places in [`Systems::all`]. None for a line between frames.
    pub ends: Option<(usize, usize)>,
    /// Drawn only while an end is pointed at or chosen.
    pub quiet: bool,
    pub points: Vec<Point>,
    /// The middle of its words, where the layout has kept room for them.
    pub words: Option<Point>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub width: f64,
    pub height: f64,
    /// The systems drawn as boxes, and the groups drawn as frames, the outer ones first.
    pub boxes: BTreeMap<usize, Rect>,
    pub frames: BTreeMap<usize, Rect>,
    pub lines: Vec<Line>,
}

impl Plan {
    /// Where a system is, box or frame.
    pub fn of(&self, systems: &Systems, s: usize) -> Option<Rect> {
        let frame = || self.frames.get(&systems.all[s].holds?);
        self.boxes.get(&s).or_else(frame).copied()
    }

    /// Put another plan in this one, with its corner here.
    fn take(&mut self, p: Plan, x: f64, y: f64) {
        let moved = |r: Rect| Rect {
            x0: r.x0 + x,
            y0: r.y0 + y,
            x1: r.x1 + x,
            y1: r.y1 + y,
        };
        self.boxes.extend(p.boxes.into_iter().map(|(s, r)| (s, moved(r))));
        self.frames
            .extend(p.frames.into_iter().map(|(g, r)| (g, moved(r))));
        self.lines.extend(p.lines.into_iter().map(|mut l| {
            for at in l.points.iter_mut().chain(&mut l.words) {
                at.x += x;
                at.y += y;
            }
            l
        }));
    }

    /// A line that goes over whatever is between its ends, from the sides that face each other.
    fn straight(&self, systems: &Systems, from: usize, to: usize, kind: Kind, quiet: bool) -> Option<Line> {
        let (a, b) = (self.of(systems, from)?, self.of(systems, to)?);
        Some(Line {
            kind,
            ends: Some((from, to)),
            quiet,
            points: facing(&a, &b),
            words: None,
        })
    }

    /// All of it, with a little room round it.
    pub fn corners(&self) -> [Point; 2] {
        const ROOM: f64 = 14.;
        let (x, y) = (self.width + ROOM, self.height + ROOM);
        [Point { x: -ROOM, y: -ROOM }, Point { x, y }]
    }
}

/// A curve from one box to another, between the sides that face each other.
fn facing(a: &Rect, b: &Rect) -> Vec<Point> {
    let across = (b.x0 - a.x1).max(a.x0 - b.x1);
    let down = (b.y0 - a.y1).max(a.y0 - b.y1);
    let (ax, ay) = ((a.x0 + a.x1) / 2., (a.y0 + a.y1) / 2.);
    let (bx, by) = ((b.x0 + b.x1) / 2., (b.y0 + b.y1) / 2.);
    let points = if across > down {
        let (x0, x1) = if ax < bx { (a.x1, b.x0) } else { (a.x0, b.x1) };
        let half = (x0 + x1) / 2.;
        [(x0, ay), (half, ay), (half, by), (x1, by)]
    } else {
        let (y0, y1) = if ay < by { (a.y1, b.y0) } else { (a.y0, b.y1) };
        let half = (y0 + y1) / 2.;
        [(ax, y0), (ax, half), (bx, half), (bx, y1)]
    };
    lorewright_drawing::curve(&points.map(|(x, y)| Point { x, y }))
}

/// How wide a name is in bold, which the table of widths isn't for.
pub fn bold(name: &str) -> f64 {
    text::width(name, NAME) * 1.07
}

fn size(name: &str, fact: &Fact) -> (f64, f64) {
    let count = if fact.tasks.is_empty() { 0. } else { COUNT };
    let word = fact.word.as_ref().map(|w| text::width(&w.text, SMALL) + 14.);
    let wide = (bold(name) + count).max(word.unwrap_or(0.)) + PAD * 2.;
    let tall = if word.is_some() { TALL } else { LOW };
    (wide.clamp(NARROWEST, WIDEST), tall)
}

/// What a frame's title takes: its name, and what is known of the system it stands for.
fn heading(name: &str, fact: Option<&Fact>) -> (f64, f64) {
    let known = fact.map_or(0., |f| {
        let word = f.word.as_ref().map_or(0., |w| text::width(&w.text, SMALL) + 26.);
        word + if f.tasks.is_empty() { 0. } else { COUNT }
    });
    (bold(name) + known, 24.)
}

/// Boxes that lines join, and the frames round them, to be laid out together.
struct Part {
    chart: Chart,
    /// What each of the chart's boxes, groups and lines is. A line that is nothing only holds its boxes
    /// in place.
    boxes: Vec<usize>,
    frames: Vec<usize>,
    lines: Vec<Option<(usize, usize, Kind)>>,
}

impl Part {
    /// Each of its boxes as a part of its own, with no lines.
    fn apart(self) -> impl Iterator<Item = Part> {
        let boxes = self.boxes.into_iter().zip(self.chart.nodes);
        boxes.map(|(b, node)| Part {
            chart: Chart {
                nodes: vec![node],
                ..Default::default()
            },
            boxes: vec![b],
            frames: Vec::new(),
            lines: Vec::new(),
        })
    }
}

/// The systems on the map and how they lie in one another.
struct Shown<'a> {
    systems: &'a Systems,
    facts: &'a [Fact],
    all: &'a BTreeSet<usize>,
    /// The groups with something in them, which are drawn as frames.
    frames: BTreeSet<usize>,
}

/// Set out the systems in `shown`.
pub fn plan(systems: &Systems, facts: &[Fact], shown: &BTreeSet<usize>, mentions: bool) -> Plan {
    let frames = shown.iter().flat_map(|&s| systems.around(systems.all[s].inside));
    let shown = Shown {
        systems,
        facts,
        all: shown,
        frames: frames.collect(),
    };
    let few = shown.few();
    let whole = |way: Way| match few {
        true => packed(&shown.parts(shown.all, None), way),
        false => shown.by_frames(way),
    };
    let (down, right) = (whole(Way::Down), whole(Way::Right));
    // Down, as most such maps are drawn, unless sideways shows it larger.
    let mut out = match apparent(&right) * 1.1 < apparent(&down) {
        true => right,
        false => down,
    };
    // Mentions move nothing: they are many, and say little of how a project is put together.
    let mentioned = |&s: &usize| systems.all[s].mentions.iter().map(move |&t| (s, t));
    let mentioned = shown.all.iter().filter(|_| mentions).flat_map(mentioned);
    let mentioned: Vec<_> = mentioned.filter(|&(s, t)| shown.joins(s, t)).collect();
    for (s, t) in mentioned {
        out.lines
            .extend(out.straight(systems, s, t, Kind::Mentions, !few));
    }
    out
}

/// How much smaller than life a plan has to be shown.
fn apparent(p: &Plan) -> f64 {
    (p.width / ASPECT).max(p.height)
}

/// Whatever pairs join, together.
fn joined<T: Ord + Copy>(all: impl Iterator<Item = T>, pairs: impl Iterator<Item = (T, T)>) -> Vec<Vec<T>> {
    let mut head: BTreeMap<T, T> = all.map(|t| (t, t)).collect();
    let first = |head: &BTreeMap<T, T>, mut t: T| {
        while head[&t] != t {
            t = head[&t];
        }
        t
    };
    for (a, b) in pairs {
        let (a, b) = (first(&head, a), first(&head, b));
        head.insert(a.max(b), a.min(b));
    }
    let mut out: BTreeMap<T, Vec<T>> = BTreeMap::new();
    for &t in head.keys() {
        out.entry(first(&head, t)).or_default().push(t);
    }
    out.into_values().collect()
}

impl Shown<'_> {
    /// The frame a system is drawn as. One whose parts are all left out is a box again.
    fn framed(&self, s: usize) -> Option<usize> {
        self.systems.all[s].holds.filter(|g| self.frames.contains(g))
    }

    /// The groups a system is in, from the nearest out, as far as `root`.
    fn up(&self, s: usize, root: Option<usize>) -> impl Iterator<Item = usize> {
        let around = self.systems.around(self.systems.all[s].inside);
        around.take_while(move |g| Some(*g) != root)
    }

    fn top(&self, s: usize, root: Option<usize>) -> Top {
        match self.up(s, root).last().or(self.framed(s)) {
            Some(g) => Top::Frame(g),
            None => Top::Box(s),
        }
    }

    /// Whether a line can go from one to the other: both are there, and neither is inside the other.
    fn joins(&self, s: usize, t: usize) -> bool {
        let within = |s: usize, g: Option<usize>| g.is_some_and(|g| self.up(s, None).any(|a| a == g));
        self.all.contains(&t) && !within(s, self.framed(t)) && !within(t, self.framed(s))
    }

    /// Few enough to be laid out as one, with room for the words on every arrow.
    fn few(&self) -> bool {
        self.all.len() <= FEW
    }

    /// Who uses whom among `here`.
    fn ties(&self, here: &BTreeSet<usize>) -> Vec<(usize, usize)> {
        let uses = |&s: &usize| self.systems.all[s].uses.iter().map(move |&t| (s, t));
        let ties = here.iter().flat_map(uses);
        ties.filter(|&(s, t)| here.contains(&t) && self.joins(s, t))
            .collect()
    }

    /// The systems in `here`, all of them inside group `root`, as parts that nothing joins.
    fn parts(&self, here: &BTreeSet<usize>, root: Option<usize>) -> Vec<Part> {
        let ties = self.ties(here);
        let tops = here.iter().map(|&s| self.top(s, root));
        let pairs = ties.iter().map(|&(a, b)| (self.top(a, root), self.top(b, root)));
        let parts = joined(tops, pairs).into_iter().map(|tops| {
            let mine = here
                .iter()
                .copied()
                .filter(|&s| tops.contains(&self.top(s, root)));
            self.part(mine.collect(), &ties, root)
        });
        parts.collect()
    }

    fn part(&self, here: Vec<usize>, ties: &[(usize, usize)], root: Option<usize>) -> Part {
        let systems = self.systems;
        // Groups are numbered with a parent before its children, and stay so.
        let frames: BTreeSet<usize> = here.iter().flat_map(|&s| self.up(s, root)).collect();
        let frames: Vec<usize> = frames.into_iter().collect();
        let group = |g: Option<usize>| g.and_then(|g| frames.iter().position(|f| *f == g));
        let boxes: Vec<usize> = here
            .iter()
            .copied()
            .filter(|&s| self.framed(s).is_none())
            .collect();
        let nodes = boxes.iter().map(|&s| {
            let (width, height) = size(&systems.all[s].name, &self.facts[s]);
            Node {
                width,
                height,
                group: group(systems.all[s].inside),
            }
        });
        let nodes: Vec<Node> = nodes.collect();
        let groups = frames.iter().map(|&g| Group {
            parent: group(systems.groups[g].parent),
            title: self.heading(g),
        });
        let groups = groups.collect();
        let end = |s: usize| match self.framed(s) {
            Some(g) => group(Some(g)).map(End::Group),
            None => boxes.iter().position(|b| *b == s).map(End::Node),
        };
        let (mut lines, mut drawn) = (Vec::new(), Vec::new());
        let mut joined = BTreeSet::new();
        for &(from, to) in ties {
            if let (Some(a), Some(b)) = (end(from), end(to)) {
                lines.push(Some((from, to, Kind::Uses)));
                let why = systems.all[from].why.get(&to).filter(|_| self.few());
                drawn.push(Tie {
                    label: why.map_or((0., 0.), |w| room(&on_an_arrow(w))),
                    ..tie(a, b)
                });
                joined.extend([from, to]);
            }
        }
        // Boxes of one frame that no line touches would stand in one long row: hold them in a few.
        for g in 0..frames.len() {
            let loose: Vec<usize> = (0..boxes.len())
                .filter(|&n| nodes[n].group == Some(g) && !joined.contains(&boxes[n]))
                .collect();
            let across = ((loose.len() as f64 * 0.6).sqrt().ceil() as usize).max(2);
            for n in across..loose.len() {
                lines.push(None);
                drawn.push(tie(End::Node(loose[n - across]), End::Node(loose[n])));
            }
        }
        Part {
            chart: Chart {
                nodes,
                groups,
                ties: drawn,
                ..Default::default()
            },
            boxes,
            frames,
            lines,
        }
    }

    fn heading(&self, g: usize) -> (f64, f64) {
        let of = &self.systems.groups[g];
        heading(&of.name, of.system.map(|s| &self.facts[s]))
    }

    /// Each outer frame laid out by itself, and then those as boxes.
    fn by_frames(&self, way: Way) -> Plan {
        let tops: BTreeSet<Top> = self.all.iter().map(|&s| self.top(s, None)).collect();
        let tops: Vec<Top> = tops.into_iter().collect();
        let place = |s: usize| {
            let top = self.top(s, None);
            tops.iter().position(|t| *t == top)
        };
        let inner: Vec<Plan> = tops.iter().map(|t| self.alone(*t, way)).collect();

        // One line for each two, whichever way it goes and however many it stands for.
        let mut between: BTreeMap<(usize, usize), Kind> = BTreeMap::new();
        let ties = self.ties(self.all);
        for &(s, t) in &ties {
            let (Some(a), Some(b)) = (place(s), place(t)) else {
                continue;
            };
            if a == b {
                continue;
            }
            if let Some(back) = between.get_mut(&(b, a)) {
                *back = Kind::Frames(true);
            } else {
                between.entry((a, b)).or_insert(Kind::Frames(false));
            }
        }
        let parts = joined(0..tops.len(), between.keys().copied())
            .into_iter()
            .map(|here| {
                let nodes = here.iter().map(|&i| Node {
                    width: inner[i].width,
                    height: inner[i].height,
                    group: None,
                });
                let at = |i: usize| here.iter().position(|h| *h == i).map(End::Node);
                let mut part = Part {
                    chart: Chart {
                        nodes: nodes.collect(),
                        ..Default::default()
                    },
                    boxes: here.clone(),
                    frames: Vec::new(),
                    lines: Vec::new(),
                };
                for (&(a, b), &kind) in &between {
                    if let (Some(from), Some(to)) = (at(a), at(b)) {
                        part.chart.ties.push(tie(from, to));
                        part.lines.push(Some((a, b, kind)));
                    }
                }
                part
            });
        let parts: Vec<Part> = parts.collect();
        let mut outer = packed(&parts, way);
        // Frames that all use one another come out in one long line, too small to read. Then they stand
        // close together, whichever uses which, and the lines go behind them.
        let close = packed(&parts.into_iter().flat_map(Part::apart).collect::<Vec<_>>(), way);
        if apparent(&outer) > apparent(&close) * CLOSER {
            outer = close;
            for (&(a, b), &kind) in &between {
                if let (Some(from), Some(to)) = (outer.boxes.get(&a), outer.boxes.get(&b)) {
                    outer.lines.push(Line {
                        kind,
                        ends: Some((a, b)),
                        quiet: false,
                        points: facing(from, to),
                        words: None,
                    });
                }
            }
        }

        let mut out = Plan {
            width: outer.width,
            height: outer.height,
            ..Default::default()
        };
        for (i, p) in inner.into_iter().enumerate() {
            if let Some(at) = outer.boxes.get(&i) {
                out.take(p, at.x0, at.y0);
            }
        }
        for mut l in outer.lines {
            let ends = l.ends.take().map(|(a, b)| (tops[a], tops[b]));
            // Between two that are drawn, it is the line itself.
            if let (Some((a, b)), Kind::Frames(false)) = (ends, l.kind)
                && let (Some(a), Some(b)) = (self.system(a), self.system(b))
                && ties.contains(&(a, b))
            {
                (l.kind, l.ends) = (Kind::Uses, Some((a, b)));
            }
            out.lines.push(l);
        }
        for (s, t) in ties {
            let drawn = out.lines.iter().any(|l| l.ends == Some((s, t)));
            if !drawn {
                out.lines
                    .extend(out.straight(self.systems, s, t, Kind::Uses, true));
            }
        }
        out
    }

    /// The system something at the top stands for.
    fn system(&self, top: Top) -> Option<usize> {
        match top {
            Top::Box(s) => Some(s),
            Top::Frame(g) => self.systems.groups[g].system.filter(|s| self.all.contains(s)),
        }
    }

    /// One box, or one frame with all that is in it.
    fn alone(&self, top: Top, way: Way) -> Plan {
        let g = match top {
            Top::Box(s) => {
                let (width, height) = size(&self.systems.all[s].name, &self.facts[s]);
                let mut out = Plan {
                    width,
                    height,
                    ..Default::default()
                };
                out.boxes.insert(s, whole(width, height));
                return out;
            }
            Top::Frame(g) => g,
        };
        let inside = |&s: &usize| self.up(s, None).any(|a| a == g);
        let here: BTreeSet<usize> = self.all.iter().copied().filter(inside).collect();
        let inner = packed(&self.parts(&here, Some(g)), way);
        let (title, tall) = self.heading(g);
        let mut out = Plan {
            width: inner.width.max(title) + EDGE * 2.,
            height: inner.height + tall + EDGE * 2.,
            ..Default::default()
        };
        out.frames.insert(g, whole(out.width, out.height));
        out.take(inner, EDGE, EDGE + tall);
        out
    }
}

/// The room between a frame and what is in it, as the layout has it.
const EDGE: f64 = 12.;

pub fn whole(width: f64, height: f64) -> Rect {
    Rect {
        x0: 0.,
        y0: 0.,
        x1: width,
        y1: height,
    }
}

fn tie(from: End, to: End) -> Tie {
    Tie {
        from,
        to,
        label: (0., 0.),
        ranks: 1,
    }
}

/// What a system lies in at the top of the map: the outermost frame round it, or its own box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Top {
    Frame(usize),
    Box(usize),
}

/// Lay each part out and stand them in rows, the tallest first.
fn packed(parts: &[Part], way: Way) -> Plan {
    let mut done: Vec<Plan> = parts.iter().map(|p| p.laid_out(way)).collect();
    done.sort_by(|a, b| b.height.total_cmp(&a.height));
    let widest = done.iter().map(|p| p.width).fold(0., f64::max);
    let area: f64 = done.iter().map(|p| (p.width + GAP) * (p.height + GAP)).sum();
    // The width that shows the whole the largest, of a few about what the area comes to.
    let tries = [0.8, 1., 1.2, 1.5, 1.9].map(|by| widest.max((area * ASPECT).sqrt() * by));
    let small = |(w, h): (f64, f64)| (w / ASPECT).max(h);
    let rooms = tries.map(|w| rows(&done, w));
    let best = rooms.into_iter().min_by(|a, b| small(a.1).total_cmp(&small(b.1)));
    let Some((places, (width, height))) = best else {
        return Plan::default();
    };
    let mut out = Plan {
        width,
        height,
        ..Default::default()
    };
    for (p, (x, y)) in done.into_iter().zip(places) {
        out.take(p, x, y);
    }
    out
}

/// The corner of each part when they stand in rows no wider than `most`, and the size of it all.
fn rows(parts: &[Plan], most: f64) -> (Vec<(f64, f64)>, (f64, f64)) {
    let (mut x, mut y, mut tall, mut wide) = (0., 0., 0_f64, 0_f64);
    let mut places = Vec::with_capacity(parts.len());
    for p in parts {
        if x > 0. && x + p.width > most + 0.5 {
            (x, y, tall) = (0., y + tall + GAP, 0.);
        }
        places.push((x, y));
        x += p.width;
        wide = wide.max(x);
        x += GAP;
        tall = tall.max(p.height);
    }
    (places, (wide, y + tall))
}

impl Part {
    fn laid_out(&self, way: Way) -> Plan {
        let chart = Chart {
            way,
            ..self.chart.clone()
        };
        let Some(p) = chart.plan() else {
            return self.in_a_grid();
        };
        let of = |end: End| match end {
            End::Node(n) => {
                let size = self.chart.nodes[n];
                Some(Rect::about(p.nodes[n], size.width, size.height))
            }
            // The layout has already stopped the line at the frame's edge.
            End::Group(_) => None,
        };
        let rects: Vec<Rect> = (0..self.boxes.len()).filter_map(|n| of(End::Node(n))).collect();
        let ties = self.chart.ties.iter().zip(&p.ties);
        let lines = self.lines.iter().zip(ties).filter_map(|(l, (tie, route))| {
            let (from, to, kind) = (*l)?;
            let bends = match route.label {
                Some(at) => past_the_words(&route.points, at, of(tie.from), of(tie.to), way),
                None => through_the_gaps(&route.points, of(tie.from), of(tie.to), way, &rects),
            };
            Some(Line {
                kind,
                ends: Some((from, to)),
                quiet: false,
                points: lorewright_drawing::curve(&bends),
                words: route.label,
            })
        });
        let lines: Vec<Line> = lines.collect();
        let boxes = self.boxes.iter().zip(&self.chart.nodes).zip(&p.nodes);
        Plan {
            width: p.width,
            height: p.height,
            boxes: boxes
                .map(|((&s, n), at)| (s, Rect::about(*at, n.width, n.height)))
                .collect(),
            frames: self.frames.iter().copied().zip(p.groups).collect(),
            lines,
        }
    }

    /// For the one the layout gives up on: every system is still there to click, without its lines.
    fn in_a_grid(&self) -> Plan {
        let across = (self.boxes.len() as f64).sqrt().ceil().max(1.) as usize;
        let mut out = Plan::default();
        for (i, (&s, n)) in self.boxes.iter().zip(&self.chart.nodes).enumerate() {
            let x = (i % across) as f64 * (WIDEST + GAP);
            let y = (i / across) as f64 * (TALL + GAP);
            let r = Rect {
                x0: x,
                y0: y,
                x1: x + n.width,
                y1: y + n.height,
            };
            (out.width, out.height) = (out.width.max(r.x1), out.height.max(r.y1));
            out.boxes.insert(s, r);
        }
        out
    }
}

/// A line's bends, leaving a box in the middle of the side that faces the way lines go and coming in at the
/// middle of the other. The layout aims straight at a box's middle, and where the next box along is far
/// up or down, that line would run behind the ones between; this one does its climbing between the ranks.
fn through_the_gaps(
    points: &[Point],
    from: Option<Rect>,
    to: Option<Rect>,
    way: Way,
    boxes: &[Rect],
) -> Vec<Point> {
    let sideways = matches!(way, Way::Right | Way::Left);
    let along = |r: Rect| if sideways { (r.x0, r.x1) } else { (r.y0, r.y1) };
    let forward = match (from, to) {
        (Some(a), Some(b)) => along(a).1 < along(b).0,
        _ => true,
    };
    let [_, bends @ .., _] = points else {
        return points.to_vec();
    };
    // One that goes back, round a circle of systems, is left as it is.
    let (Some(first), Some(last), true) = (bends.first(), bends.last(), forward) else {
        return points.to_vec();
    };
    let point = |along: f64, across: f64| match sideways {
        true => Point { x: along, y: across },
        false => Point { x: across, y: along },
    };
    let middle = |r: Rect| match sideways {
        true => (r.y0 + r.y1) / 2.,
        false => (r.x0 + r.x1) / 2.,
    };
    let deep = |p: &Point| if sideways { p.x } else { p.y };
    if let (Some(a), Some(b)) = (from, to) {
        // One climb will do where nothing is in the way.
        for at in [deep(last), deep(first)] {
            let one = vec![
                point(along(a).1, middle(a)),
                point(at, middle(a)),
                point(at, middle(b)),
                point(along(b).0, middle(b)),
            ];
            let others = boxes.iter().filter(|r| **r != a && **r != b);
            if !others.clone().any(|r| crosses(&one, r)) {
                return one;
            }
        }
    }
    // The first and last bends are half way to the next rank: where to climb.
    let mut out = match from {
        Some(a) => vec![point(along(a).1, middle(a)), point(deep(first), middle(a))],
        None => vec![points[0], *first],
    };
    if bends.len() > 2 {
        out.extend(&bends[1..bends.len() - 1]);
    }
    out.extend(match to {
        Some(b) => [point(deep(last), middle(b)), point(along(b).0, middle(b))],
        None => [*last, points[points.len() - 1]],
    });
    out
}

/// The same for a line with words on it: level where they are, so that they lie on it.
fn past_the_words(
    points: &[Point],
    words: Point,
    from: Option<Rect>,
    to: Option<Rect>,
    way: Way,
) -> Vec<Point> {
    let sideways = matches!(way, Way::Right | Way::Left);
    let along = |r: Rect| if sideways { (r.x0, r.x1) } else { (r.y0, r.y1) };
    let across = |r: Rect| match sideways {
        true => (r.y0 + r.y1) / 2.,
        false => (r.x0 + r.x1) / 2.,
    };
    let split = |p: Point| if sideways { (p.x, p.y) } else { (p.y, p.x) };
    let point = |along: f64, across: f64| match sideways {
        true => Point { x: along, y: across },
        false => Point { x: across, y: along },
    };
    let [start, first, .., last, end] = points else {
        return points.to_vec();
    };
    let out = from.map_or(split(*start), |r| (along(r).1, across(r)));
    let into = to.map_or(split(*end), |r| (along(r).0, across(r)));
    if out.0 >= into.0 {
        return points.to_vec();
    }
    let (first, last, level) = (split(*first).0, split(*last).0, split(words).1);
    vec![
        point(out.0, out.1),
        point(first, out.1),
        point(first, level),
        point(last, level),
        point(last, into.1),
        point(into.0, into.1),
    ]
}

/// The words that fit on an arrow, in lines.
pub fn on_an_arrow(why: &str) -> Vec<String> {
    /// The most letters. The rest is in the arrow's tip and beside the map.
    const MOST: usize = 40;
    /// Longer ones go on in a second line.
    const WIDE: f64 = 130.;
    text::wrap(&shorten(why, MOST), SMALL, WIDE)
}

/// The room the words on an arrow take, with their edge.
pub fn room(lines: &[String]) -> (f64, f64) {
    let (wide, tall) = text::room(lines, SMALL);
    (wide + 14., tall + 5.)
}

/// Whether a line with only level and upright stretches comes to a box, or too near it.
fn crosses(line: &[Point], r: &Rect) -> bool {
    const NEAR: f64 = 6.;
    line.windows(2).any(|w| {
        let (x0, x1) = (w[0].x.min(w[1].x), w[0].x.max(w[1].x));
        let (y0, y1) = (w[0].y.min(w[1].y), w[0].y.max(w[1].y));
        x0 < r.x1 + NEAR && x1 > r.x0 - NEAR && y0 < r.y1 + NEAR && y1 > r.y0 - NEAR
    })
}
