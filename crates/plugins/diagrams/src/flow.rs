//! Reading a flowchart.

use std::collections::HashMap;

use lorewright_drawing::layout::{End, Way};

use crate::words::{Block, Read, plain, trouble};

/// The outline of a box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outline {
    #[default]
    Rect,
    Rounded,
    Stadium,
    /// A box with a second line at each side.
    Subroutine,
    Cylinder,
    Circle,
    DoubleCircle,
    /// A box with a notch in its left side.
    Flag,
    Diamond,
    Hexagon,
    LeanRight,
    LeanLeft,
    /// Narrow at the top.
    Trapezoid,
    /// Narrow at the bottom.
    Funnel,
    /// Words with nothing round them.
    Bare,
}

/// Colours of its own (`style`, `classDef`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub text: Option<String>,
    pub width: Option<f64>,
    pub dashed: bool,
}

impl Style {
    fn read(&mut self, css: &str) {
        for part in css.split([',', ';']) {
            let Some((name, value)) = part.split_once(':') else {
                continue;
            };
            let value = value.trim();
            match name.trim() {
                "fill" => self.fill = crate::words::colour(value).or(self.fill.take()),
                "stroke" => self.stroke = crate::words::colour(value).or(self.stroke.take()),
                "color" => self.text = crate::words::colour(value).or(self.text.take()),
                "stroke-width" => self.width = value.trim_end_matches("px").parse().ok(),
                "stroke-dasharray" => self.dashed = value != "0",
                _ => {}
            }
        }
        self.width = self.width.filter(|w| (0. ..=20.).contains(w));
    }

    fn over(&mut self, o: &Style) {
        let take = |mine: &mut Option<String>, theirs: &Option<String>| {
            if theirs.is_some() {
                mine.clone_from(theirs);
            }
        };
        take(&mut self.fill, &o.fill);
        take(&mut self.stroke, &o.stroke);
        take(&mut self.text, &o.text);
        self.width = o.width.or(self.width);
        self.dashed |= o.dashed;
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub text: String,
    pub outline: Outline,
    pub group: Option<usize>,
    pub style: Style,
    /// The note or web page it opens, as a [drawing's](lorewright_drawing) shapes say it.
    pub opens: String,
    classes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub text: String,
    pub parent: Option<usize>,
    pub style: Style,
    classes: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tip {
    #[default]
    None,
    Arrow,
    Circle,
    Cross,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stroke {
    #[default]
    Plain,
    Dotted,
    Thick,
    Unseen,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tie {
    pub from: End,
    pub to: End,
    pub text: String,
    pub stroke: Stroke,
    pub start: Tip,
    pub end: Tip,
    pub ranks: usize,
    pub colour: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flow {
    pub way: Way,
    pub nodes: Vec<Node>,
    pub groups: Vec<Group>,
    pub ties: Vec<Tie>,
}

/// The class Obsidian gives a box that opens the note it names.
const INTERNAL: &str = "internal-link";

/// More than this is no diagram anyone reads, and would take too long to set out.
const MOST: usize = 500;

pub fn way(word: &str) -> Option<Way> {
    Some(match word {
        "TB" | "TD" | "v" => Way::Down,
        "BT" | "^" => Way::Up,
        "LR" | ">" => Way::Right,
        "RL" | "<" => Way::Left,
        _ => return None,
    })
}

/// A flowchart, from its first line (`flowchart LR`) on.
pub fn read(block: &Block) -> Read<Flow> {
    let mut r = Reader::default();
    let mut first = true;
    for (n, line) in &block.lines {
        for part in statements(line) {
            if first {
                first = false;
                let mut words = part.split_whitespace().skip(1);
                if let Some(w) = words.next() {
                    r.flow.way = match way(w) {
                        Some(way) => way,
                        None => return trouble(*n, format!("\"{w}\" isn't a way to go: LR, RL, TB or BT")),
                    };
                }
                let after: Vec<&str> = words.collect();
                if !after.is_empty() {
                    r.statement(*n, &after.join(" "))?;
                }
                continue;
            }
            r.statement(*n, part)?;
        }
        if r.flow.nodes.len() > MOST || r.flow.ties.len() > MOST * 2 {
            return trouble(*n, format!("more than {MOST} boxes are too many to draw"));
        }
    }
    r.finish()
}

/// A line's statements: `;` ends one, but not in quotes or a box, or at the end of a `#name;`.
fn statements(line: &str) -> Vec<&str> {
    let (mut out, mut from, mut depth, mut quoted, mut named) = (Vec::new(), 0, 0i32, false, false);
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth -= 1,
            '#' | '&' => named = true,
            ';' if named => named = false,
            ';' if depth <= 0 => {
                out.push(line[from..i].trim());
                from = i + 1;
            }
            c if !c.is_alphanumeric() => named = false,
            _ => {}
        }
    }
    out.push(line[from..].trim());
    out.retain(|s| !s.is_empty());
    out
}

#[derive(Default)]
struct Reader {
    flow: Flow,
    nodes: HashMap<String, usize>,
    groups: HashMap<String, usize>,
    /// The groups whose `end` hasn't come, with the line each began on.
    open: Vec<(usize, usize)>,
    classes: HashMap<String, Style>,
    /// `style`, `class`, `click` and `linkStyle` may come before what they are about.
    later: Vec<(usize, String)>,
    /// The ends as they were named: a name may turn out to be a group's.
    ends: Vec<(String, String)>,
}

impl Reader {
    fn statement(&mut self, n: usize, s: &str) -> Read<()> {
        let (word, rest) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
        let rest = rest.trim();
        match word {
            "subgraph" => return self.subgraph(n, rest),
            "end" if rest.is_empty() => {
                return match self.open.pop() {
                    Some(_) => Ok(()),
                    None => trouble(n, "this \"end\" has no subgraph to end"),
                };
            }
            // Dagre lays the whole chart out one way.
            "direction" if way(rest).is_some() => return Ok(()),
            "classDef" => {
                let (names, css) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                for name in names.split(',') {
                    self.classes.entry(name.trim().into()).or_default().read(css);
                }
                return Ok(());
            }
            "style" | "class" | "click" | "linkStyle" if !rest.starts_with(['-', '=', '<']) => {
                self.later.push((n, s.to_string()));
                return Ok(());
            }
            _ => {}
        }
        self.chain(n, s)
    }

    fn subgraph(&mut self, n: usize, rest: &str) -> Read<()> {
        // `subgraph id [Title]`, `subgraph id`, `subgraph Some title`, `subgraph "Title"`.
        let (id, text) = match rest.split_once('[') {
            Some((id, text)) => (id.trim(), unquoted(text.trim().trim_end_matches(']'))),
            None => (rest, unquoted(rest)),
        };
        let g = self.flow.groups.len();
        let id = if id.is_empty() {
            format!("{g}")
        } else {
            unquoted(id).to_string()
        };
        self.flow.groups.push(Group {
            text: plain(text),
            parent: self.open.last().map(|o| o.0),
            ..Default::default()
        });
        self.groups.insert(id, g);
        self.open.push((g, n));
        Ok(())
    }

    /// `A[One] & B -->|words| C --> D`.
    fn chain(&mut self, n: usize, s: &str) -> Read<()> {
        let mut rest = s;
        let mut from: Vec<String> = Vec::new();
        let mut link: Option<Link> = None;
        loop {
            let mut these = Vec::new();
            loop {
                let (id, after) = self.node(n, rest)?;
                these.push(id);
                rest = after.trim_start();
                match rest.strip_prefix('&') {
                    Some(more) => rest = more.trim_start(),
                    None => break,
                }
            }
            if let Some(l) = link.take() {
                for a in &from {
                    for b in &these {
                        self.ends.push((a.clone(), b.clone()));
                        self.flow.ties.push(Tie {
                            from: End::Node(0),
                            to: End::Node(0),
                            text: l.text.clone(),
                            stroke: l.stroke,
                            start: l.start,
                            end: l.end,
                            ranks: l.ranks,
                            colour: None,
                        });
                    }
                }
            }
            if rest.is_empty() {
                return Ok(());
            }
            let Some((l, after)) = Link::read(rest) else {
                return trouble(
                    n,
                    format!("\"{}\" can't be read as a line to another box", short(rest)),
                );
            };
            if after.trim().is_empty() {
                return trouble(n, "the line at the end leads nowhere yet");
            }
            (link, from, rest) = (Some(l), these, after.trim_start());
        }
    }

    /// The box at the start of `s`, and what comes after it.
    fn node<'a>(&mut self, n: usize, s: &'a str) -> Read<(String, &'a str)> {
        let id = &s[..name_len(s)];
        if id.is_empty() {
            return trouble(n, format!("\"{}\" can't be read as a box", short(s)));
        }
        let mut rest = &s[id.len()..];
        let mut said: Option<(Outline, String)> = None;
        if let Some(props) = rest.strip_prefix("@{") {
            let Some(end) = close(props, "}") else {
                return trouble(n, "a \"{\" here is never closed");
            };
            said = Some(described(&props[..end], id));
            rest = &props[end + 1..];
        } else if let Some((outline, text, after)) = shape(rest) {
            said = Some((outline, plain(unquoted(text))));
            rest = after;
        } else if rest.starts_with(['[', '(', '{']) {
            return trouble(n, format!("the box \"{}\" is never closed", short(id)));
        }
        let mut classes = Vec::new();
        while let Some(more) = rest.strip_prefix(":::") {
            let len = more
                .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
                .unwrap_or(more.len());
            // `:::name-->B`: the line's dashes aren't the name's.
            let len = more[..len].find("--").unwrap_or(len);
            classes.push(more[..len].to_string());
            rest = &more[len..];
        }
        let inside = self.open.last().map(|o| o.0);
        // The name of a group is that group, unless it is given a shape.
        if said.is_none() && self.groups.contains_key(id) && !self.nodes.contains_key(id) {
            return Ok((id.into(), rest));
        }
        let i = *self.nodes.entry(id.into()).or_insert_with(|| {
            self.flow.nodes.push(Node {
                text: plain(id),
                group: inside,
                ..Default::default()
            });
            self.flow.nodes.len() - 1
        });
        let node = &mut self.flow.nodes[i];
        if let Some((outline, text)) = said {
            (node.outline, node.text) = (outline, text);
        }
        // Named first outside, a box is in the group that names it.
        node.group = node.group.or(inside);
        node.classes.extend(classes);
        Ok((id.into(), rest))
    }

    fn finish(mut self) -> Read<Flow> {
        if let Some((_, n)) = self.open.last() {
            return trouble(*n, "this subgraph has no \"end\"");
        }
        self.groups_named_as_boxes();
        for ((a, b), tie) in self.ends.iter().zip(&mut self.flow.ties) {
            let end = |id: &String| match (self.nodes.get(id), self.groups.get(id)) {
                (Some(n), _) => End::Node(*n),
                (None, Some(g)) => End::Group(*g),
                (None, None) => End::Node(0),
            };
            (tie.from, tie.to) = (end(a), end(b));
        }
        for (n, s) in std::mem::take(&mut self.later) {
            self.dress(n, &s)?;
        }
        let base = self.classes.get("default").cloned().unwrap_or_default();
        for node in &mut self.flow.nodes {
            let mut style = base.clone();
            for c in &node.classes {
                if let Some(s) = self.classes.get(c) {
                    style.over(s);
                }
            }
            style.over(&node.style);
            node.style = style;
            if node.classes.iter().any(|c| c == INTERNAL) && node.opens.is_empty() {
                // Any line after the first says something about it. A long name wraps by itself.
                let name = node.text.lines().next().unwrap_or_default();
                node.opens = format!("{}{name}", lorewright_drawing::NOTE);
            }
        }
        for g in &mut self.flow.groups {
            let mut style = Style::default();
            for c in &g.classes {
                if let Some(s) = self.classes.get(c) {
                    style.over(s);
                }
            }
            style.over(&g.style);
            g.style = style;
        }
        self.empty_groups();
        Ok(self.flow)
    }

    /// `A --> Town` may come before `subgraph Town`: then it is the group, and never was a box.
    fn groups_named_as_boxes(&mut self) {
        let mut gone: Vec<usize> = Vec::new();
        for id in self.groups.keys() {
            if let Some(i) = self.nodes.remove(id) {
                gone.push(i);
            }
        }
        gone.sort_unstable();
        for i in gone.iter().rev() {
            self.flow.nodes.remove(*i);
        }
        for i in self.nodes.values_mut() {
            *i -= gone.iter().filter(|g| *g < i).count();
        }
    }

    /// A group with nothing in it is drawn round a little room.
    fn empty_groups(&mut self) {
        for g in 0..self.flow.groups.len() {
            let filled = self.flow.nodes.iter().any(|n| n.group == Some(g))
                || self.flow.groups.iter().any(|o| o.parent == Some(g));
            if !filled {
                self.flow.nodes.push(Node {
                    outline: Outline::Bare,
                    group: Some(g),
                    ..Default::default()
                });
            }
        }
    }

    fn dress(&mut self, n: usize, s: &str) -> Read<()> {
        let mut words = s.splitn(3, char::is_whitespace);
        let (what, ids, rest) = (
            words.next().unwrap_or_default(),
            words.next().unwrap_or_default(),
            words.next().unwrap_or_default().trim(),
        );
        if what == "linkStyle" {
            let mut style = Style::default();
            style.read(rest);
            for (i, t) in self.flow.ties.iter_mut().enumerate() {
                if ids == "default" || ids.split(',').any(|x| x.trim().parse() == Ok(i)) {
                    t.colour = style.stroke.clone().or(t.colour.take());
                }
            }
            return Ok(());
        }
        for id in ids.split(',').map(str::trim) {
            let (node, group) = (self.nodes.get(id).copied(), self.groups.get(id).copied());
            match (what, node, group) {
                ("style", Some(i), _) => self.flow.nodes[i].style.read(rest),
                ("style", None, Some(g)) => self.flow.groups[g].style.read(rest),
                ("class", Some(i), _) => self.flow.nodes[i].classes.push(rest.into()),
                ("class", None, Some(g)) => self.flow.groups[g].classes.push(rest.into()),
                ("click", Some(i), _) => {
                    // `click A "https://..." "tip"` or `click A href "..."`; a script's name does nothing.
                    let address = rest.strip_prefix("href").unwrap_or(rest).trim();
                    let address = address.strip_prefix('"').and_then(|a| a.split('"').next());
                    if let Some(a) = address.filter(|a| a.starts_with("https://") || a.starts_with("http://"))
                    {
                        self.flow.nodes[i].opens = a.to_string();
                    }
                }
                ("click", None, _) => {
                    return trouble(n, format!("there is no box \"{}\" to click", short(id)));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// Enough of some text to know it by.
fn short(s: &str) -> String {
    let mut out: String = s.chars().take(24).collect();
    if out.len() < s.len() {
        out.push('…');
    }
    out
}

fn unquoted(s: &str) -> &str {
    let s = s.trim();
    s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s)
}

/// How long the name at the start of `s` is. A name may have `-`, `.` or `=` in it, but a line begins at
/// two of them, or at one that another part of a line follows.
fn name_len(s: &str) -> usize {
    let b = s.as_bytes();
    for (i, c) in s.char_indices() {
        let next = b.get(i + 1).copied().unwrap_or(b' ');
        let part = c.is_alphanumeric()
            || matches!(
                c,
                '_' | '/' | '\\' | '\'' | '!' | '$' | '%' | '*' | '+' | '?' | '#' | ','
            )
            || (c == ':' && next != b':' && !s[..i].ends_with(':') && next != b' ')
            || (matches!(c, '-' | '.' | '=')
                && i > 0
                && (next.is_ascii_alphanumeric() || next >= 128 || next == b'_'));
        if !part {
            return i;
        }
    }
    s.len()
}

/// Where the text up to `end` stops, with quotes stepped over.
fn close(s: &str, end: &str) -> Option<usize> {
    let mut quoted = false;
    s.char_indices().find_map(|(i, c)| {
        if c == '"' {
            quoted = !quoted;
        }
        (!quoted && s[i..].starts_with(end)).then_some(i)
    })
}

/// Every pair of marks a box is written with; the longer ones first, as the shorter begin them.
const SHAPES: &[(&str, &str, Outline)] = &[
    ("(((", ")))", Outline::DoubleCircle),
    ("((", "))", Outline::Circle),
    ("([", "])", Outline::Stadium),
    ("[[", "]]", Outline::Subroutine),
    ("[(", ")]", Outline::Cylinder),
    ("{{", "}}", Outline::Hexagon),
    ("[/", "/]", Outline::LeanRight),
    ("[/", "\\]", Outline::Trapezoid),
    ("[\\", "\\]", Outline::LeanLeft),
    ("[\\", "/]", Outline::Funnel),
    ("[", "]", Outline::Rect),
    ("(", ")", Outline::Rounded),
    ("{", "}", Outline::Diamond),
    (">", "]", Outline::Flag),
];

/// The box drawn by the marks at the start of `s`: its outline, its words and what comes after.
fn shape(s: &str) -> Option<(Outline, &str, &str)> {
    let fits = SHAPES.iter().filter_map(|(open, end, outline)| {
        let inside = s.strip_prefix(open)?;
        let at = close(inside, end)?;
        Some((*outline, &inside[..at], &inside[at + end.len()..], open.len()))
    });
    // Two that open alike differ in how they close: the one that closes first.
    let mut best: Option<(Outline, &str, &str, usize)> = None;
    for f in fits {
        if best.is_none_or(|b| f.3 == b.3 && f.1.len() < b.1.len()) {
            best = Some(f);
        }
    }
    best.map(|(outline, text, after, _)| (outline, text, after))
}

/// `shape: diamond, label: "Paid?"`.
fn described(props: &str, id: &str) -> (Outline, String) {
    let (mut outline, mut text) = (Outline::Rect, plain(id));
    let mut rest = props;
    while !rest.trim().is_empty() {
        let end = close(rest, ",").unwrap_or(rest.len());
        if let Some((name, value)) = rest[..end].split_once(':') {
            let value = unquoted(value);
            match name.trim() {
                "label" => text = plain(value),
                "shape" => outline = named(value),
                _ => {}
            }
        }
        rest = rest.get(end + 1..).unwrap_or("");
    }
    (outline, text)
}

/// A shape by one of its names. The many that are a box with a flourish are a box.
fn named(name: &str) -> Outline {
    match name {
        "rounded" | "event" => Outline::Rounded,
        "stadium" | "pill" | "terminal" => Outline::Stadium,
        "fr-rect" | "framed-rectangle" | "subprocess" | "subproc" | "subroutine" => Outline::Subroutine,
        "cyl" | "cylinder" | "database" | "db" => Outline::Cylinder,
        "circle" | "circ" | "sm-circ" | "small-circle" | "start" => Outline::Circle,
        "dbl-circ" | "double-circle" | "fr-circ" | "framed-circle" | "stop" => Outline::DoubleCircle,
        "odd" | "flag" => Outline::Flag,
        "diam" | "diamond" | "decision" | "question" => Outline::Diamond,
        "hex" | "hexagon" | "prepare" => Outline::Hexagon,
        "lean-r" | "lean-right" | "in-out" => Outline::LeanRight,
        "lean-l" | "lean-left" | "out-in" => Outline::LeanLeft,
        "trap-b" | "trapezoid" | "trapezoid-bottom" | "priority" => Outline::Trapezoid,
        "trap-t" | "inv-trapezoid" | "trapezoid-top" | "manual" => Outline::Funnel,
        "text" => Outline::Bare,
        _ => Outline::Rect,
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Link {
    text: String,
    stroke: Stroke,
    start: Tip,
    end: Tip,
    ranks: usize,
}

impl Link {
    /// The line at the start of `s`, and what comes after it: `-->`, `-- words -->`, `-.->|words|`...
    fn read(s: &str) -> Option<(Link, &str)> {
        // `e1@-->` names the line.
        let s = match s.split_once('@') {
            Some((name, rest)) if !name.is_empty() && name.chars().all(char::is_alphanumeric) => rest,
            _ => s,
        };
        let (start, body) = match s.as_bytes() {
            [b'<', b'-' | b'=', ..] => (Tip::Arrow, &s[1..]),
            [b'o', b'-' | b'=', ..] => (Tip::Circle, &s[1..]),
            [b'x', b'-' | b'=', ..] => (Tip::Cross, &s[1..]),
            _ => (Tip::None, s),
        };
        if let Some(rest) = body.strip_prefix("~~~") {
            let link = Link {
                text: String::new(),
                stroke: Stroke::Unseen,
                start,
                end: Tip::None,
                ranks: 1,
            };
            return Some((link, rest.trim_start_matches('~')));
        }
        let (mut link, rest) = match Self::shaft(body) {
            Some((stroke, end, ranks, rest)) => {
                let link = Link {
                    text: String::new(),
                    stroke,
                    start,
                    end,
                    ranks,
                };
                (link, rest)
            }
            None => Self::spoken(body, start)?,
        };
        let after = rest.trim_start();
        if let Some(words) = after.strip_prefix('|') {
            let end = close(words, "|")?;
            link.text = plain(unquoted(&words[..end]));
            return Some((link, &words[end + 1..]));
        }
        Some((link, rest))
    }

    /// A whole shaft with its tip: what it is drawn with, its end, how many ranks it spans, the rest.
    fn shaft(s: &str) -> Option<(Stroke, Tip, usize, &str)> {
        let run = |c: char| s.len() - s.trim_start_matches(c).len();
        let (stroke, len, least) = if s.starts_with("-.") {
            let dots = s[1..].len() - s[1..].trim_start_matches('.').len();
            s[1 + dots..].starts_with('-').then_some(())?;
            (Stroke::Dotted, dots + 2, dots)
        } else if s.starts_with("--") {
            (Stroke::Plain, run('-'), run('-') - 1)
        } else if s.starts_with("==") {
            (Stroke::Thick, run('='), run('=') - 1)
        } else {
            return None;
        };
        let rest = &s[len..];
        let (tip, used) = if rest.starts_with('>') {
            (Tip::Arrow, 1)
        } else if rest.starts_with('o') {
            // `A---oak` too: Mermaid reads it as a circle and a box "ak".
            (Tip::Circle, 1)
        } else if rest.starts_with('x') {
            (Tip::Cross, 1)
        } else {
            (Tip::None, 0)
        };
        // Without a tip a line has one more dash, and with two it is only the start of `-- words -->`.
        let ranks = if tip == Tip::None && stroke != Stroke::Dotted {
            least - 1
        } else {
            least
        };
        (ranks > 0).then(|| (stroke, tip, ranks, &rest[used..]))
    }

    /// `-- words -->`, `-. words .->` and `== words ==>`.
    fn spoken(s: &str, start: Tip) -> Option<(Link, &str)> {
        let inside = ["--", "-.", "=="].iter().find_map(|m| s.strip_prefix(m))?;
        let dotted = s.starts_with("-.");
        let mut quoted = false;
        for (i, c) in inside.char_indices() {
            if c == '"' {
                quoted = !quoted;
            }
            if quoted || !inside.is_char_boundary(i) {
                continue;
            }
            let tail = &inside[i..];
            let shaft = if dotted {
                // Its end is written `.->` or `.-`.
                let dots = tail.len() - tail.trim_start_matches('.').len();
                let after = (dots > 0).then(|| tail[dots..].strip_prefix('-')).flatten();
                after.map(|a| match a.strip_prefix('>') {
                    Some(a) => (Stroke::Dotted, Tip::Arrow, dots, a),
                    None => (Stroke::Dotted, Tip::None, dots, a),
                })
            } else if tail.starts_with(&s[..2]) {
                Self::shaft(tail)
            } else {
                None
            };
            if let Some((stroke, end, ranks, rest)) = shaft {
                let text = plain(unquoted(&inside[..i]));
                let link = Link {
                    text,
                    stroke,
                    start,
                    end,
                    ranks,
                };
                return Some((link, rest));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow(s: &str) -> Flow {
        read(&Block::read(s)).unwrap_or_else(|e| panic!("{s}: {e:?}"))
    }

    fn texts(f: &Flow) -> Vec<&str> {
        f.nodes.iter().map(|n| n.text.as_str()).collect()
    }

    #[test]
    fn boxes_have_their_shapes_and_words() {
        for (s, outline, text) in [
            ("a", Outline::Rect, "a"),
            ("a[One two]", Outline::Rect, "One two"),
            ("a(\"Round (ish)\")", Outline::Rounded, "Round (ish)"),
            ("a([x])", Outline::Stadium, "x"),
            ("a[[x]]", Outline::Subroutine, "x"),
            ("a[(x)]", Outline::Cylinder, "x"),
            ("a((x))", Outline::Circle, "x"),
            ("a(((x)))", Outline::DoubleCircle, "x"),
            ("a>x]", Outline::Flag, "x"),
            ("a{x}", Outline::Diamond, "x"),
            ("a{{x}}", Outline::Hexagon, "x"),
            ("a[/x/]", Outline::LeanRight, "x"),
            ("a[/x\\]", Outline::Trapezoid, "x"),
            ("a[\\x\\]", Outline::LeanLeft, "x"),
            ("a[\\x/]", Outline::Funnel, "x"),
            (
                "a@{ shape: diam, label: \"Yes, or no\" }",
                Outline::Diamond,
                "Yes, or no",
            ),
        ] {
            let f = flow(&format!("graph TD\n{s}"));
            assert_eq!(
                (f.nodes[0].outline, f.nodes[0].text.as_str()),
                (outline, text),
                "{s}"
            );
        }
    }

    #[test]
    fn lines_have_their_kinds_and_words() {
        use Stroke::*;
        use Tip::{Arrow, Circle, Cross, None as No};
        for (s, stroke, start, end, ranks, text) in [
            ("-->", Plain, No, Arrow, 1, ""),
            ("---->", Plain, No, Arrow, 3, ""),
            ("---", Plain, No, No, 1, ""),
            ("-.->", Dotted, No, Arrow, 1, ""),
            ("-..-", Dotted, No, No, 2, ""),
            ("==>", Thick, No, Arrow, 1, ""),
            ("===", Thick, No, No, 1, ""),
            ("~~~", Unseen, No, No, 1, ""),
            ("<-->", Plain, Arrow, Arrow, 1, ""),
            ("o--o", Plain, Circle, Circle, 1, ""),
            ("x--x", Plain, Cross, Cross, 1, ""),
            ("-->|to the, mill|", Plain, No, Arrow, 1, "to the, mill"),
            ("-- by road -->", Plain, No, Arrow, 1, "by road"),
            ("-- well-worn ---", Plain, No, No, 1, "well-worn"),
            ("-. by night .->", Dotted, No, Arrow, 1, "by night"),
            ("== \"a --> b\" ==>", Thick, No, Arrow, 1, "a --> b"),
            ("e1@-->", Plain, No, Arrow, 1, ""),
        ] {
            let f = flow(&format!("graph TD\nA {s} B"));
            let t = &f.ties[0];
            let got = (t.stroke, t.start, t.end, t.ranks, t.text.as_str());
            assert_eq!(got, (stroke, start, end, ranks, text), "{s}");
            assert_eq!(texts(&f), ["A", "B"], "{s}");
        }
    }

    #[test]
    fn chains_and_crowds() {
        let f = flow("flowchart LR; a-b-->c.d & E-->only; only---oak;x-->y");
        assert_eq!(texts(&f), ["a-b", "c.d", "E", "only", "ak", "x", "y"]);
        assert_eq!(f.ties.len(), 6);
        assert_eq!(f.way, Way::Right);
        // Named twice, a box is one box, with the words it was given.
        let f = flow("graph\nA --> B\nB[Later] --> A");
        assert_eq!(texts(&f), ["A", "Later"]);
    }

    #[test]
    fn groups_nest_and_can_be_led_to() {
        let f = flow(
            "graph TB\nX --> town\nsubgraph town [The \"old\" town]\ndirection LR\nA --> B\nsubgraph Docks by the river\nC\nend\nend\nsubgraph bare\nend\nA --> C",
        );
        assert_eq!(texts(&f), ["X", "A", "B", "C", ""]);
        assert_eq!(f.groups[1].text, "Docks by the river");
        assert_eq!((f.groups[1].parent, f.groups[2].parent), (Some(0), None));
        assert_eq!(
            f.nodes.iter().map(|n| n.group).collect::<Vec<_>>(),
            [None, Some(0), Some(0), Some(1), Some(2)]
        );
        assert_eq!((f.ties[0].from, f.ties[0].to), (End::Node(0), End::Group(0)));
        assert_eq!((f.ties[2].from, f.ties[2].to), (End::Node(1), End::Node(3)));
    }

    #[test]
    fn styles_and_what_a_click_opens() {
        let f = flow(
            "graph LR\nclass A,B internal-link\nA[Old Millford] --> B:::hot --> C\nD\nclassDef hot fill:#f00,stroke:navy,stroke-width:3px\nstyle C fill:#abc,color:white,stroke-dasharray: 5 5\nclick C \"https://example.org/a\" \"tip\"\nclick D call run()\nlinkStyle 1 stroke:red",
        );
        assert_eq!(f.nodes[0].opens, "note:Old Millford");
        assert_eq!(f.nodes[1].opens, "note:B");
        assert_eq!(f.nodes[1].style.stroke.as_deref(), Some("#000080"));
        assert_eq!(f.nodes[1].style.width, Some(3.));
        assert_eq!(f.nodes[2].opens, "https://example.org/a");
        assert_eq!(f.nodes[2].style.text.as_deref(), Some("#ffffff"));
        assert!(f.nodes[2].style.dashed && f.nodes[3].opens.is_empty());
        assert_eq!(f.ties[1].colour.as_deref(), Some("#ff0000"));
    }

    #[test]
    fn a_linked_box_may_say_more_under_its_name() {
        let f = flow(
            "graph LR\nA[\"Old Millford<br>grinds flour\"]:::internal-link --> B[\"Toll house\\nasks who may pass\"]:::internal-link",
        );
        assert_eq!(f.nodes[0].text, "Old Millford\ngrinds flour");
        assert_eq!(f.nodes[0].opens, "note:Old Millford");
        assert_eq!(f.nodes[1].opens, "note:Toll house");
    }

    #[test]
    fn what_cant_be_read_says_where() {
        for (s, line, what) in [
            ("graph XY", 1, "way to go"),
            ("graph\nA -->", 2, "leads nowhere"),
            ("graph\n\nA[open --> B", 3, "never closed"),
            ("graph\nA B", 2, "\"B\""),
            ("graph\nsubgraph x\nA", 2, "no \"end\""),
            ("graph\nend", 2, "no subgraph"),
            ("graph\n--> A", 2, "as a box"),
            ("graph\nclick Z \"https://x.org\"", 2, "\"Z\""),
        ] {
            let e = read(&Block::read(s)).unwrap_err();
            assert!(e.line == line && e.what.contains(what), "{s}: {e:?}");
        }
    }
}
