//! The board as its file has it: JSON Canvas (<https://jsoncanvas.org>), the open format of Obsidian's
//! `.canvas` files. Whatever this doesn't know is kept, in its place, and a board is written the way
//! Obsidian writes one, a card to a line, so that a change shows as the lines it changed.

use std::fmt;

use lorewright_panel::{Point, at};
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::Value;

/// A JSON object with its keys in the order the file has them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Obj(Vec<(String, Value)>);

impl Obj {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// The text under a key; empty when there is none.
    pub fn text(&self, key: &str) -> &str {
        self.get(key).and_then(Value::as_str).unwrap_or_default()
    }

    fn number(&self, key: &str) -> f64 {
        self.get(key).and_then(Value::as_f64).unwrap_or(0.)
    }

    pub fn set(&mut self, key: &str, value: impl Into<Value>) {
        let value = value.into();
        match self.0.iter_mut().find(|(k, _)| k == key) {
            Some((_, v)) => *v = value,
            None => self.0.push((key.into(), value)),
        }
    }

    /// Set a text, or take the key away when it is empty.
    pub fn say(&mut self, key: &str, value: &str) {
        if value.is_empty() {
            self.0.retain(|(k, _)| k != key);
        } else {
            self.set(key, value);
        }
    }

    pub fn id(&self) -> &str {
        self.text("id")
    }
}

impl Serialize for Obj {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut map = s.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Obj {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Keys;
        impl<'de> Visitor<'de> for Keys {
            type Value = Obj;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Obj, A::Error> {
                let mut out = Vec::new();
                while let Some(one) = map.next_entry()? {
                    out.push(one);
                }
                Ok(Obj(out))
            }
        }
        d.deserialize_map(Keys)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    /// As a canvas takes them.
    pub fn corners(&self) -> [Point; 2] {
        [at(self.x, self.y), at(self.right(), self.bottom())]
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    pub fn middle(&self) -> (f64, f64) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }

    pub fn has(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }

    pub fn holds(&self, o: &Rect) -> bool {
        self.has(o.x, o.y) && self.has(o.right(), o.bottom())
    }

    /// The least it moves by to hold another; None when it does already, or is too small to.
    pub fn shift_to_hold(&self, o: &Rect) -> Option<(f64, f64)> {
        if self.holds(o) || o.w > self.w || o.h > self.h {
            return None;
        }
        let by = |start: f64, end: f64, from: f64, to: f64| (from - start).min(0.) + (to - end).max(0.);
        Some((
            by(self.x, self.right(), o.x, o.right()),
            by(self.y, self.bottom(), o.y, o.bottom()),
        ))
    }

    pub fn touches(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }

    pub fn grown(&self, by: f64) -> Rect {
        Rect::new(self.x - by, self.y - by, self.w + by * 2., self.h + by * 2.)
    }

    /// The smallest that holds them all.
    pub fn around(all: impl IntoIterator<Item = Rect>) -> Option<Rect> {
        all.into_iter().reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            Rect::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
        })
    }
}

/// What is on a card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind<'a> {
    Text(&'a str),
    /// A file of the vault, as the board names it, and the part of it meant (`#A heading`).
    File(&'a str, &'a str),
    Link(&'a str),
    Group(&'a str),
    /// A kind this version doesn't know: it is shown as an empty card, and kept.
    Other(&'a str),
}

impl Obj {
    pub fn kind(&self) -> Kind<'_> {
        match self.text("type") {
            "text" => Kind::Text(self.text("text")),
            "file" => Kind::File(self.text("file"), self.text("subpath")),
            "link" => Kind::Link(self.text("url")),
            "group" => Kind::Group(self.text("label")),
            other => Kind::Other(other),
        }
    }

    pub fn is_group(&self) -> bool {
        matches!(self.kind(), Kind::Group(_))
    }

    pub fn rect(&self) -> Rect {
        let of = |k| self.number(k);
        Rect::new(of("x"), of("y"), of("width").max(1.), of("height").max(1.))
    }

    /// Whole numbers, as the format wants.
    pub fn put(&mut self, r: Rect) {
        for (key, n) in [("x", r.x), ("y", r.y), ("width", r.w), ("height", r.h)] {
            self.set(key, n.round() as i64);
        }
    }

    /// Its colour as `#rrggbb`: one of the format's six by number, or one of its own.
    pub fn hue(&self) -> Option<&str> {
        hue(self.text("color"))
    }
}

/// The six colours a board names by number, as the example themes have them.
pub const COLOURS: [(&str, &str, &str); 6] = [
    ("1", "Red", "#e05a47"),
    ("2", "Orange", "#e2713a"),
    ("3", "Yellow", "#e0b341"),
    ("4", "Green", "#6fb36f"),
    ("5", "Cyan", "#5db8b2"),
    ("6", "Purple", "#c77dba"),
];

fn hue(colour: &str) -> Option<&str> {
    let own = colour
        .strip_prefix('#')
        .is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    match COLOURS.iter().find(|(n, ..)| *n == colour) {
        Some((_, _, hex)) => Some(hex),
        None => own.then_some(colour),
    }
}

/// A colour as the format writes it, from its number, name or `#rrggbb`. Empty and `none` are no colour.
pub fn colour(said: &str) -> Result<String, String> {
    let said = said.trim().to_lowercase();
    if said.is_empty() || said == "none" {
        return Ok(String::new());
    }
    let named = |(n, name, _): &&(&str, &str, &str)| *n == said || name.to_lowercase() == said;
    if let Some((n, ..)) = COLOURS.iter().find(named) {
        return Ok(n.to_string());
    }
    let names: Vec<String> = COLOURS.iter().map(|(_, n, _)| n.to_lowercase()).collect();
    match hue(&said) {
        Some(own) => Ok(own.into()),
        None => Err(format!(
            "'{said}' is no colour: say none, {} or one like #6fb36f",
            names.join(", ")
        )),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

    pub fn word(self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Right => "right",
            Side::Bottom => "bottom",
            Side::Left => "left",
        }
    }

    pub fn of(word: &str) -> Option<Side> {
        Side::ALL.into_iter().find(|s| s.word() == word)
    }

    /// Which way it looks.
    pub fn out(self) -> (f64, f64) {
        match self {
            Side::Top => (0., -1.),
            Side::Right => (1., 0.),
            Side::Bottom => (0., 1.),
            Side::Left => (-1., 0.),
        }
    }

    /// The middle of this side.
    pub fn on(self, r: &Rect) -> (f64, f64) {
        let ((x, y), (dx, dy)) = (r.middle(), self.out());
        (x + dx * r.w / 2., y + dy * r.h / 2.)
    }

    /// The side of `a` that looks at `b`, going by the wider of the gaps between them.
    pub fn facing(a: &Rect, b: &Rect) -> Side {
        let across = (b.x - a.right()).max(a.x - b.right());
        let down = (b.y - a.bottom()).max(a.y - b.bottom());
        let ((ax, ay), (bx, by)) = (a.middle(), b.middle());
        match (across >= down, bx >= ax, by >= ay) {
            (true, true, _) => Side::Right,
            (true, false, _) => Side::Left,
            (false, _, true) => Side::Bottom,
            (false, _, false) => Side::Top,
        }
    }
}

/// Which ends of an arrow have a head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heads {
    None,
    One,
    Both,
}

impl Obj {
    pub fn from(&self) -> &str {
        self.text("fromNode")
    }

    pub fn to(&self) -> &str {
        self.text("toNode")
    }

    /// The heads at its start and its end. The format has one at the end unless told otherwise.
    pub fn heads(&self) -> (bool, bool) {
        (self.text("fromEnd") == "arrow", self.text("toEnd") != "none")
    }

    pub fn set_heads(&mut self, heads: Heads) {
        self.say("fromEnd", if heads == Heads::Both { "arrow" } else { "" });
        self.say("toEnd", if heads == Heads::None { "none" } else { "" });
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub nodes: Vec<Obj>,
    pub edges: Vec<Obj>,
    /// What else the file has.
    rest: Vec<(String, Value)>,
}

impl Board {
    /// A file with nothing in it is an empty board, as Obsidian makes them.
    pub fn read(text: &str) -> Result<Board, String> {
        let text = text.trim_start_matches('\u{feff}');
        if text.trim().is_empty() {
            return Ok(Board::default());
        }
        let whole: Obj = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut board = Board::default();
        for (key, value) in whole.0 {
            match key.as_str() {
                // From the text again, since a `Value` may have lost the order of the keys.
                "nodes" | "edges" => {}
                _ => board.rest.push((key, value)),
            }
        }
        #[derive(serde::Deserialize)]
        struct Lists {
            #[serde(default)]
            nodes: Vec<Obj>,
            #[serde(default)]
            edges: Vec<Obj>,
        }
        let lists: Lists = serde_json::from_str(text).map_err(|e| e.to_string())?;
        (board.nodes, board.edges) = (lists.nodes, lists.edges);
        Ok(board)
    }

    pub fn write(&self) -> String {
        let one = |v: &Obj| serde_json::to_string(v).unwrap_or_default();
        let list = |of: &[Obj]| match of {
            [] => "[]".to_string(),
            of => {
                let lines: Vec<String> = of.iter().map(|o| format!("\t\t{}", one(o))).collect();
                format!("[\n{}\n\t]", lines.join(",\n"))
            }
        };
        let mut parts = vec![
            format!("\t\"nodes\":{}", list(&self.nodes)),
            format!("\t\"edges\":{}", list(&self.edges)),
        ];
        for (key, value) in &self.rest {
            parts.push(format!("\t{}:{value}", Value::from(key.as_str())));
        }
        format!("{{\n{}\n}}", parts.join(",\n"))
    }

    pub fn node(&self, id: &str) -> Option<&Obj> {
        self.nodes.iter().find(|n| n.id() == id)
    }

    pub fn node_mut(&mut self, id: &str) -> Option<&mut Obj> {
        self.nodes.iter_mut().find(|n| n.id() == id)
    }

    pub fn edge(&self, id: &str) -> Option<&Obj> {
        self.edges.iter().find(|e| e.id() == id)
    }

    pub fn edge_mut(&mut self, id: &str) -> Option<&mut Obj> {
        self.edges.iter_mut().find(|e| e.id() == id)
    }

    pub fn groups(&self) -> impl Iterator<Item = &Obj> {
        self.nodes.iter().filter(|n| n.is_group())
    }

    pub fn cards(&self) -> impl Iterator<Item = &Obj> {
        self.nodes.iter().filter(|n| !n.is_group())
    }

    /// All of it.
    pub fn bounds(&self) -> Option<Rect> {
        Rect::around(self.nodes.iter().map(Obj::rect))
    }

    /// What lies wholly in a group, other groups too.
    pub fn inside(&self, group: &str) -> Vec<&str> {
        let Some(r) = self.node(group).filter(|n| n.is_group()).map(Obj::rect) else {
            return Vec::new();
        };
        let within = self
            .nodes
            .iter()
            .filter(|n| n.id() != group && r.holds(&n.rect()));
        within.map(Obj::id).collect()
    }

    /// These and what is in the groups among them.
    pub fn with_contents(&self, ids: &[String]) -> Vec<String> {
        let mut out = ids.to_vec();
        for id in ids {
            for inner in self.inside(id) {
                if !out.iter().any(|o| o == inner) {
                    out.push(inner.into());
                }
            }
        }
        out
    }

    /// An id nothing on the board has: sixteen letters, as Obsidian's are.
    fn new_id(&self) -> String {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        self.write().hash(&mut h);
        loop {
            let id = format!("{:016x}", h.finish());
            if self.node(&id).is_none() && self.edge(&id).is_none() {
                return id;
            }
            id.hash(&mut h);
        }
    }

    /// Add something of this type (`text`) whose own key (`text`, `file`) holds `what`, over the rest.
    /// A group goes under it. Gives its id.
    pub fn add(&mut self, type_: &str, what: &str, at: Rect) -> String {
        let id = self.new_id();
        let mut o = Obj::default();
        o.set("id", id.as_str());
        o.set("type", type_);
        o.set(
            match type_ {
                "link" => "url",
                "group" => "label",
                other => other,
            },
            what,
        );
        o.put(at);
        match type_ {
            "group" => self.nodes.insert(0, o),
            _ => self.nodes.push(o),
        }
        id
    }

    /// Join two, from and to the sides that face each other. The arrow there is already, if there is one.
    pub fn join(&mut self, from: &str, to: &str, side: Option<Side>) -> Option<String> {
        if from == to {
            return None;
        }
        let (a, b) = (self.node(from)?.rect(), self.node(to)?.rect());
        let same = |e: &&Obj| e.from() == from && e.to() == to;
        if let Some(e) = self.edges.iter().find(same) {
            return Some(e.id().into());
        }
        let id = self.new_id();
        let mut e = Obj::default();
        e.set("id", id.as_str());
        e.set("fromNode", from);
        e.set("fromSide", side.unwrap_or(Side::facing(&a, &b)).word());
        e.set("toNode", to);
        e.set("toSide", Side::facing(&b, &a).word());
        self.edges.push(e);
        Some(id)
    }

    /// Take cards, groups and arrows off, with the arrows that then lead nowhere. What is in a group stays.
    pub fn remove(&mut self, ids: &[String]) {
        let gone = |id: &str| ids.iter().any(|g| g == id);
        self.nodes.retain(|n| !gone(n.id()));
        self.edges
            .retain(|e| !(gone(e.id()) || gone(e.from()) || gone(e.to())));
    }

    /// Room for something this big, at `at` or the nearest place below or beside it that is free.
    pub fn room(&self, at: Rect) -> Rect {
        const APART: f64 = 20.;
        let taken: Vec<Rect> = self.cards().map(|n| n.rect().grown(APART - 1.)).collect();
        let free = |r: &Rect| !taken.iter().any(|t| t.touches(r));
        (0..12)
            .flat_map(|ring: i32| (0..=ring).flat_map(move |i| [(i, ring), (ring, i)]))
            .map(|(across, down)| {
                Rect::new(
                    at.x + across as f64 * (at.w + APART),
                    at.y + down as f64 * (at.h + APART),
                    at.w,
                    at.h,
                )
            })
            .find(free)
            .unwrap_or(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_moves_no_more_than_it_must() {
        let view = Rect::new(0., 0., 100., 100.);
        let to = |x, y, w, h| view.shift_to_hold(&Rect::new(x, y, w, h));
        assert_eq!(to(10., 10., 20., 20.), None);
        assert_eq!(to(90., -5., 20., 20.), Some((10., -5.)));
        assert_eq!(to(90., 0., 200., 20.), None, "it can't hold that");
    }

    /// As Obsidian writes one, with things of its own that this knows nothing of.
    const FILE: &str = "{\n\t\"nodes\":[\n\t\t{\"id\":\"g\",\"type\":\"group\",\"x\":-20,\"y\":-40,\"width\":600,\"height\":300,\"label\":\"All\"},\n\t\t{\"id\":\"a\",\"type\":\"text\",\"text\":\"One [[Mill]]\",\"x\":0,\"y\":0,\"width\":250,\"height\":60,\"color\":\"4\",\"styleAttributes\":{\"shape\":\"pill\"}},\n\t\t{\"id\":\"b\",\"type\":\"file\",\"file\":\"People/Edda.md\",\"x\":400,\"y\":0,\"width\":100,\"height\":100}\n\t],\n\t\"edges\":[\n\t\t{\"id\":\"e\",\"fromNode\":\"a\",\"fromSide\":\"right\",\"toNode\":\"b\",\"toSide\":\"left\"}\n\t],\n\t\"metadata\":{\"version\":\"1.0-1.0\"}\n}";

    #[test]
    fn a_file_is_written_as_it_was_read() {
        let mut b = Board::read(FILE).unwrap();
        assert_eq!(b.write(), FILE);
        b.node_mut("a").unwrap().put(Rect::new(10.4, 0., 250., 60.));
        let (now, was) = (b.write(), FILE);
        let changed = now.lines().zip(was.lines()).filter(|(a, b)| a != b).count();
        assert_eq!((changed, now.lines().count()), (1, was.lines().count()));
        assert!(now.contains("\"x\":10,"));
    }

    #[test]
    fn an_empty_file_is_an_empty_board_and_a_broken_one_is_an_error() {
        for empty in ["", " \n", "{}"] {
            assert_eq!(Board::read(empty), Ok(Board::default()));
        }
        assert_eq!(Board::read(&Board::default().write()), Ok(Board::default()));
        assert!(Board::read("{\"nodes\":[").is_err());
        assert!(Board::read("[]").is_err());
    }

    #[test]
    fn cards_are_joined_once_and_go_with_their_arrows() {
        let mut b = Board::read(FILE).unwrap();
        assert_eq!(b.join("a", "b", None).as_deref(), Some("e"));
        assert_eq!(b.join("a", "a", None), None);
        let back = b.join("b", "a", None).unwrap();
        let e = b.edge(&back).unwrap();
        assert_eq!((e.text("fromSide"), e.text("toSide")), ("left", "right"));
        assert_eq!(b.inside("g"), ["a", "b"]);
        b.remove(&["a".into()]);
        assert_eq!((b.nodes.len(), b.edges.len()), (2, 0));
    }

    #[test]
    fn a_new_card_finds_room() {
        let mut b = Board::default();
        let at = Rect::new(0., 0., 100., 50.);
        let one = b.add("text", "a", at);
        let next = b.room(at);
        assert!(!next.touches(&at));
        let two = b.add("text", "a", next);
        assert_ne!(one, two);
        assert_eq!(one.len(), 16);
    }

    #[test]
    fn colours_go_by_number_name_or_their_own() {
        assert_eq!(colour("Green").as_deref(), Ok("4"));
        assert_eq!(colour("4").as_deref(), Ok("4"));
        assert_eq!(colour("#ABCDEF").as_deref(), Ok("#abcdef"));
        assert_eq!(colour("none").as_deref(), Ok(""));
        assert!(colour("mauve").is_err());
    }
}
