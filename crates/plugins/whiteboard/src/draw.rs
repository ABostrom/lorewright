//! The board as canvas shapes. One unit of the board is one of the canvas, and everything `scales`, so it
//! zooms as one picture. A card's shapes share its key, so that it is one thing to point at and to drag.

use std::collections::HashMap;

use lorewright_core::Vault;
use lorewright_core::note::{opening, plain_links};
use lorewright_drawing::text;
use lorewright_panel::{Point, Shape, at, circle, handle, image, label, line, rect};

use crate::canvas::{Board, Kind, Obj, Rect, Side};
use crate::files::{Leads, leads};

const CARD: &str = "card:";
const EDGE: &str = "arrow:";
const PORT: &str = "from:";
/// The grip that makes a card bigger.
pub const SIZE: &str = "size";

const TEXT: f64 = 13.5;
const SMALL: f64 = 11.5;
const PAD: f64 = 12.;
const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];

pub fn card(id: &str) -> String {
    format!("{CARD}{id}")
}

pub fn edge(id: &str) -> String {
    format!("{EDGE}{id}")
}

/// What a shape's key stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit<'a> {
    Card(&'a str),
    Edge(&'a str),
    /// The dot on this side of the chosen card, to draw an arrow from.
    Port(Side),
    Size,
    Nothing,
}

pub fn hit(key: &str) -> Hit<'_> {
    if key == SIZE {
        return Hit::Size;
    }
    let rest = |start| key.strip_prefix(start);
    let port = rest(PORT).and_then(Side::of).map(Hit::Port);
    port.or_else(|| rest(CARD).map(Hit::Card))
        .or_else(|| rest(EDGE).map(Hit::Edge))
        .unwrap_or(Hit::Nothing)
}

/// The board while something on it is dragged: which cards, and how far they are from where the board has
/// them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moving {
    pub ids: Vec<String>,
    pub by: (f64, f64),
}

/// An arrow being drawn from a side of a card to the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub from: String,
    pub side: Side,
    pub to: Point,
}

pub struct Scene<'a> {
    pub vault: &'a Vault,
    pub board: &'a Board,
    /// The ids of what is chosen.
    pub chosen: &'a [String],
    pub moving: &'a Moving,
    pub drawn: Option<&'a Drawn>,
    /// It is for a page, which can't show the pictures on it: their names stand for them.
    pub still: bool,
}

fn face(r: &Rect, fill: &str, colour: &str, size: f32) -> Shape {
    let [a, b] = r.corners();
    rect(a, b)
        .size(size)
        .fill(fill)
        .colour(colour)
        .prop("rounded", 6)
        .prop("scales", true)
}

/// A wash of a card's own colour over its face, thin enough to read on in every theme.
fn wash(r: &Rect, hue: &str) -> Shape {
    face(r, hue, "", 0.).prop("opacity", 0.12)
}

/// The words of one line.
#[derive(Clone, Debug, PartialEq)]
struct Words {
    text: String,
    size: f64,
    strong: bool,
    quiet: bool,
}

impl Words {
    fn new(text: impl Into<String>, size: f64) -> Words {
        Words {
            text: text.into(),
            size,
            strong: false,
            quiet: false,
        }
    }

    fn strong(self) -> Words {
        Words { strong: true, ..self }
    }

    fn quiet(self) -> Words {
        Words { quiet: true, ..self }
    }

    fn wide(&self, text: &str) -> f64 {
        // Bold is a little wider.
        text::width(text, self.size) * if self.strong { 1.06 } else { 1. }
    }
}

/// Markdown as plain lines, a paragraph to each: headings and lines all in bold are strong, and list
/// marks are drawn.
fn lines_of(md: &str) -> Vec<Words> {
    let mut out = Vec::new();
    for l in plain_links(md).lines() {
        let l = l.trim_end();
        let bare = l.trim_start();
        let head = bare.trim_start_matches('#');
        let level = bare.len() - head.len();
        let (said, strong, size) = match level {
            1..=6 if head.starts_with(' ') => (head.trim().to_string(), true, TEXT + 2.),
            _ => {
                let bold = bare.len() > 4
                    && bare.starts_with("**")
                    && bare.ends_with("**")
                    && !bare[2..bare.len() - 2].contains("**");
                (item(bare), bold, TEXT)
            }
        };
        let said = unmarked(&said);
        out.push(Words {
            strong,
            ..Words::new(said, size)
        });
    }
    out
}

/// Words without the marks of bold, italics and code. A star or a line that isn't one of a pair round
/// something stays: 2 * 3, a_name.
fn unmarked(said: &str) -> String {
    let mut out = said.replace("**", "").replace('`', "");
    for mark in ['*', '_'] {
        let mut from = 0;
        while let Some(a) = out[from..].find(mark).map(|i| i + from) {
            let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            let opens = edge(out[..a].chars().next_back())
                && out[a + 1..]
                    .chars()
                    .next()
                    .is_some_and(|c| !c.is_whitespace() && c != mark);
            let end = out[a + 1..]
                .match_indices(mark)
                .map(|(i, _)| a + 1 + i)
                .find(|b| !out[..*b].ends_with(char::is_whitespace) && edge(out[b + 1..].chars().next()));
            match end.filter(|_| opens) {
                Some(b) => {
                    out.remove(b);
                    out.remove(a);
                    from = b - 1;
                }
                None => from = a + 1,
            }
        }
    }
    out
}

/// A list's marks as they look.
fn item(line: &str) -> String {
    for (mark, shown) in [
        ("- [ ] ", "☐ "),
        ("- [x] ", "☑ "),
        ("- [X] ", "☑ "),
        ("- ", "• "),
        ("* ", "• "),
    ] {
        if let Some(rest) = line.strip_prefix(mark) {
            return format!("{shown}{rest}");
        }
    }
    line.to_string()
}

/// Lines from the top of a card, wrapped to its width and cut where it ends.
fn write(r: &Rect, words: &[Words]) -> Vec<Shape> {
    let (wide, end) = (r.w - PAD * 2., r.bottom() - PAD / 2.);
    let mut y = r.y + PAD - 2.;
    let mut all: Vec<(&Words, String)> = Vec::new();
    for w in words {
        let most = if w.strong { wide / 1.06 } else { wide };
        all.extend(text::wrap(&w.text, w.size, most).into_iter().map(|l| (w, l)));
    }
    while all.last().is_some_and(|(_, l)| l.is_empty()) {
        all.pop();
    }
    let mut out = Vec::new();
    for (i, (w, said)) in all.iter().enumerate() {
        let tall = w.size * text::LINE;
        // A little air between a name and what is under it.
        if i > 0 && all[i - 1].0.strong && !w.strong {
            y += 4.;
        }
        if y + tall > end {
            break;
        }
        let more = all
            .get(i + 1)
            .is_some_and(|(n, _)| y + tall + n.size * text::LINE > end);
        let said = if more { format!("{said} …") } else { said.clone() };
        if !said.is_empty() {
            let mut s = label(at(r.x + PAD, y + tall / 2.), said.as_str())
                .size(w.size as f32)
                .colour(if w.quiet { "muted" } else { "text" })
                .prop("anchor", "left")
                .prop("strong", w.strong)
                .prop("scales", true);
            // A single word wider than the card.
            if more || w.wide(&said) > wide {
                s = s.prop("width", wide.max(1.));
            }
            out.push(s);
        }
        y += tall;
    }
    out
}

/// The host of a web address.
pub fn site(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split('/').next().unwrap_or(rest)
}

/// What a card is called in a few words, for lists and commands.
pub fn title(vault: &Vault, n: &Obj) -> String {
    let short = |t: &str| lorewright_core::note::shorten(t, 40);
    let named = match n.kind() {
        Kind::File(f, _) => match leads(vault, f) {
            Leads::Note(i) => vault.notes[i].stem.clone(),
            _ => f.rsplit('/').next().unwrap_or(f).into(),
        },
        Kind::Text(t) => {
            let first = lines_of(t).into_iter().find(|w| !w.text.trim().is_empty());
            first.map(|w| short(w.text.trim())).unwrap_or_default()
        }
        Kind::Link(u) => site(u).into(),
        Kind::Group(l) => short(l),
        Kind::Other(_) => String::new(),
    };
    match named.is_empty() {
        true if n.is_group() => "a group".into(),
        true => "an empty card".into(),
        false => named,
    }
}

/// Whether a card's file is a picture the canvas can show.
fn is_picture(path: &str) -> bool {
    let kind = path.rsplit('.').next().unwrap_or_default().to_lowercase();
    PICTURES.contains(&kind.as_str())
}

impl Scene<'_> {
    fn is_chosen(&self, id: &str) -> bool {
        self.chosen.iter().any(|c| c == id)
    }

    /// Where a card is now, one being dragged included.
    fn rect(&self, n: &Obj) -> Rect {
        let mut r = n.rect();
        if self.moving.ids.iter().any(|m| m == n.id()) {
            r.x += self.moving.by.0;
            r.y += self.moving.by.1;
        }
        r
    }

    /// Make shapes one card that can be clicked and dragged, and that takes what goes with it along.
    fn answer(&self, shapes: &mut [Shape], n: &Obj) {
        let one = [n.id().to_string()];
        let on = self.is_chosen(n.id());
        let with = self.board.with_contents(if on { self.chosen } else { &one });
        let mut with: Vec<String> = with.iter().map(|id| card(id)).collect();
        if on {
            with.extend(Side::ALL.iter().map(|s| format!("{PORT}{}", s.word())));
            with.push(SIZE.into());
        }
        for s in shapes.iter_mut() {
            s.key = card(n.id());
        }
        // What is dragged goes by its first shape's corner, so that must be the card's own.
        if let Some(s) = shapes.first_mut() {
            s.props.set("drag", "free");
            s.props.set("with", with);
        }
    }

    /// Groups: only the outline and the name are to be taken hold of, so that the board can still be moved
    /// by what is between the cards.
    pub fn groups(&self) -> Vec<Shape> {
        let mut out = Vec::new();
        // The bigger ones first, so that one inside another is seen.
        let mut groups: Vec<&Obj> = self.board.groups().collect();
        groups.sort_by(|a, b| {
            let size = |n: &Obj| n.rect().w * n.rect().h;
            size(b).total_cmp(&size(a))
        });
        for n in groups {
            let r = n.rect();
            let hue = n.hue();
            let on = self.is_chosen(n.id());
            let edge = if on { "accent" } else { hue.unwrap_or("border") };
            let [a, b] = r.corners();
            let mut own = vec![
                rect(a, b)
                    .size(if on { 2. } else { 1.2 })
                    .colour(edge)
                    .prop("rounded", 8)
                    .prop("scales", true),
            ];
            let mut fill = face(&r, hue.unwrap_or("surface"), "", 0.).prop("rounded", 8);
            fill = fill.prop("opacity", if hue.is_some() { 0.07 } else { 0.6 });
            let Kind::Group(name) = n.kind() else { continue };
            if !name.is_empty() {
                own.push(
                    label(at(r.x + PAD, r.y + 17.), name)
                        .size(TEXT as f32)
                        .colour(hue.unwrap_or("muted"))
                        .prop("anchor", "left")
                        .prop("strong", true)
                        .prop("width", (r.w - PAD * 2.).max(1.))
                        .prop("scales", true),
                );
            }
            self.answer(&mut own, n);
            // The fill has the key too, without which a dragged group would leave it behind; and it is not
            // what is clicked, since what has no fill of its own is only its outline.
            fill.key = format!("fill:{}", n.id());
            fill.props.set("cursor", "default");
            let with = own[0].props.texts("with").to_vec();
            let with: Vec<String> = with.into_iter().chain([fill.key.clone()]).collect();
            own[0].props.set("with", with);
            out.push(fill);
            out.extend(own);
        }
        out
    }

    pub fn cards(&self) -> Vec<Shape> {
        // What is chosen goes over the rest, so that it is never lost under another.
        let (over, under): (Vec<_>, Vec<_>) = self.board.cards().partition(|n| self.is_chosen(n.id()));
        under.into_iter().chain(over).flat_map(|n| self.one(n)).collect()
    }

    fn one(&self, n: &Obj) -> Vec<Shape> {
        let r = n.rect();
        let on = self.is_chosen(n.id());
        let (edge, wide) = match (on, n.hue()) {
            (true, _) => ("accent", 2.),
            (_, Some(hue)) => (hue, 1.2),
            _ => ("border", 1.),
        };
        let mut own = vec![face(&r, "surface", edge, wide)];
        own.extend(n.hue().map(|hue| wash(&r, hue)));
        match n.kind() {
            Kind::Text(t) => own.extend(write(&r, &lines_of(t))),
            Kind::File(f, part) => match leads(self.vault, f) {
                Leads::Note(i) => own.extend(self.note(&r, i, part)),
                Leads::File(path) if !self.still && is_picture(&path) => {
                    let [a, b] = r.corners();
                    own.push(image(a, b, path).prop("fit", "contain"));
                    // Its outline again, over the picture.
                    let [a, b] = r.corners();
                    own.push(rect(a, b).size(wide).colour(edge).prop("scales", true));
                }
                Leads::File(path) => {
                    let name = path.rsplit('/').next().unwrap_or(&path);
                    let words = [
                        Words::new(name, TEXT).strong(),
                        Words::new(if is_picture(&path) { "A picture" } else { "A file" }, SMALL).quiet(),
                    ];
                    own.extend(write(&r, &words));
                }
                Leads::Nowhere => {
                    let name = f.rsplit('/').next().unwrap_or(f);
                    let words = [
                        Words::new(name.trim_end_matches(".md"), TEXT).strong().quiet(),
                        Words::new("Not in the vault", SMALL).quiet(),
                    ];
                    own.extend(write(&r, &words));
                }
            },
            Kind::Link(url) => {
                let words = [
                    Words::new(site(url), TEXT).strong(),
                    Words::new(url, SMALL).quiet(),
                ];
                own.extend(write(&r, &words));
            }
            Kind::Group(_) | Kind::Other(_) => {}
        }
        self.answer(&mut own, n);
        own
    }

    /// A note: its name, what it is, and how it opens.
    fn note(&self, r: &Rect, i: usize, part: &str) -> Vec<Shape> {
        let of = &self.vault.notes[i];
        let heading = part.trim_start_matches('#').rsplit('#').next();
        let heading = heading.filter(|h| !h.is_empty() && !h.starts_with('^'));
        let name = match heading {
            Some(h) => format!("{}, {h}", of.stem),
            None => of.stem.clone(),
        };
        let kind = of.traits.first().map(String::as_str).unwrap_or_default();
        let room = r.w - PAD * 2.;
        let strong = Words::new("", TEXT).strong();
        let kind_wide = text::width(kind, SMALL);
        // What it is goes at the end of the name's line, where there is room for both.
        let beside = !kind.is_empty() && strong.wide(&name) + kind_wide + 14. <= room;
        let mut words = vec![Words::new(name, TEXT).strong()];
        let opens = plain_links(&opening(&of.body, heading));
        words.push(Words::new(unmarked(&opens), SMALL + 0.5).quiet());
        let mut out = write(r, &words);
        if beside {
            let y = r.y + PAD - 2. + TEXT * text::LINE / 2.;
            out.push(
                label(at(r.right() - PAD, y), kind)
                    .size(SMALL as f32)
                    .colour("muted")
                    .prop("anchor", "right")
                    .prop("scales", true),
            );
        }
        out
    }

    /// The arrows, which go behind the cards; and what goes over them: the arrows' words, which would be lost
    /// where one passes a card, and the arrow being drawn.
    pub fn arrows(&self) -> (Vec<Shape>, Vec<Shape>) {
        let places: HashMap<&str, Rect> = (self.board.nodes.iter())
            .map(|n| (n.id(), self.rect(n)))
            .collect();
        let mut lines = Vec::new();
        let mut words = Vec::new();
        for e in &self.board.edges {
            let (Some(a), Some(b)) = (places.get(e.from()), places.get(e.to())) else {
                continue;
            };
            let side = |key: &str, a, b| Side::of(e.text(key)).unwrap_or(Side::facing(a, b));
            let (from, to) = (side("fromSide", a, b), side("toSide", b, a));
            let path = bend(from.on(a), from.out(), to.on(b), Some(to.out()));
            let on = self.is_chosen(e.id());
            let near_chosen = self.is_chosen(e.from()) || self.is_chosen(e.to());
            let hue = match (on || near_chosen, e.hue()) {
                (true, _) => "accent",
                (_, Some(hue)) => hue,
                _ => "muted",
            };
            let middle = path[path.len() / 2];
            let mut l = line(
                path,
                if on {
                    2.4
                } else if near_chosen {
                    1.8
                } else {
                    1.3
                },
            )
            .key(edge(e.id()))
            .colour(hue)
            .prop("opacity", if hue == "muted" { 0.6 } else { 1. })
            .prop("scales", true)
            .prop("hover-colour", "accent")
            .prop("near", vec![card(e.from()), card(e.to())]);
            match e.heads() {
                (false, true) => l = l.prop("arrow", "end"),
                (true, false) => l = l.prop("arrow", "start"),
                (true, true) => l = l.prop("arrow", "both"),
                _ => {}
            }
            lines.push(l);
            let said = e.text("label");
            if !said.is_empty() {
                let said = text::wrap(said, SMALL, 180.);
                let (w, h) = text::room(&said, SMALL);
                let r = Rect::new(middle.x - w / 2. - 7., middle.y - h / 2. - 3., w + 14., h + 6.);
                let edge_ = if on { "accent" } else { "border" };
                words.push(
                    face(&r, "background", edge_, 1.)
                        .prop("rounded", 5)
                        .key(edge(e.id())),
                );
                words.extend(said.into_iter().enumerate().map(|(i, one)| {
                    let y = r.y + 3. + SMALL * text::LINE * (i as f64 + 0.5);
                    label(at(middle.x, y), one)
                        .size(SMALL as f32)
                        .colour("text")
                        .key(edge(e.id()))
                        .prop("scales", true)
                }));
            }
        }
        if let Some(d) = self.drawn
            && let Some(a) = places.get(d.from.as_str())
        {
            let path = bend(d.side.on(a), d.side.out(), (d.to.x, d.to.y), None);
            words.push(
                line(path, 2.)
                    .colour("accent")
                    .prop("arrow", "end")
                    .prop("scales", true),
            );
        }
        (lines, words)
    }

    /// What the one chosen card is changed by: a dot on each side to draw an arrow from, and a corner to
    /// drag.
    pub fn grips(&self) -> Vec<Shape> {
        let [id] = self.chosen else { return Vec::new() };
        let Some(n) = self.board.node(id) else {
            return Vec::new();
        };
        let r = n.rect();
        let mut out: Vec<Shape> = (Side::ALL.into_iter())
            .map(|side| {
                let (x, y) = side.on(&r);
                circle(at(x, y), 5.)
                    .key(format!("{PORT}{}", side.word()))
                    .fill("background")
                    .colour("accent")
                    .prop("outline", 2)
                    .prop("hover-fill", "accent")
                    .prop("drag", "free")
                    .prop("cursor", "crosshair")
                    .tip("Drag to another card to draw an arrow")
            })
            .collect();
        out.push(
            handle(at(r.right(), r.bottom()))
                .size(9.)
                .key(SIZE)
                .colour("accent")
                .prop("drag", "free")
                .tip("Drag to change its size"),
        );
        out
    }
}

/// A line that leaves one side of a card straight and comes straight in at another's. Without a side to
/// come in at, it ends where the pointer is.
fn bend(a: (f64, f64), out: (f64, f64), b: (f64, f64), into: Option<(f64, f64)>) -> Vec<Point> {
    const STEPS: usize = 20;
    let far = (b.0 - a.0).hypot(b.1 - a.1);
    let pull = (far * 0.4).clamp(0., 140.);
    let c = (a.0 + out.0 * pull, a.1 + out.1 * pull);
    let into = into.unwrap_or((0., 0.));
    let d = (b.0 + into.0 * pull, b.1 + into.1 * pull);
    (0..=STEPS)
        .map(|i| {
            let t = i as f64 / STEPS as f64;
            let u = 1. - t;
            let by = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
            let sum = |p: [f64; 4]| p.iter().zip(by).map(|(p, by)| p * by).sum::<f64>();
            at(sum([a.0, c.0, d.0, b.0]), sum([a.1, c.1, d.1, b.1]))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_reads_as_a_card_has_it() {
        let said =
            lines_of("# The supper\n**Bold line**\nTo [[Edda Vey|Edda]] **now**\n- [ ] Ask\n- One\n#tag");
        let said: Vec<(&str, bool)> = said.iter().map(|w| (w.text.as_str(), w.strong)).collect();
        assert_eq!(
            said,
            [
                ("The supper", true),
                ("Bold line", true),
                ("To Edda now", false),
                ("☐ Ask", false),
                ("• One", false),
                ("#tag", false)
            ]
        );
    }

    #[test]
    fn marks_go_and_other_stars_stay() {
        for (md, plain) in [
            (
                "*One* and **two**, `three` and _four_",
                "One and two, three and four",
            ),
            ("2 * 3 * 4, a_long_name", "2 * 3 * 4, a_long_name"),
            ("*Not shut", "*Not shut"),
            ("(*É*) *", "(É) *"),
            ("", ""),
        ] {
            assert_eq!(unmarked(md), plain);
        }
    }

    #[test]
    fn words_stay_on_their_card() {
        let r = Rect::new(10., 10., 120., 60.);
        let out = write(&r, &[Words::new("word ".repeat(60), TEXT)]);
        assert!(!out.is_empty() && out.last().unwrap().text.ends_with('…'));
        assert!(out.iter().all(|s| s.points[0].y + TEXT / 2. < r.bottom()));
        assert!(write(&Rect::new(0., 0., 20., 5.), &[Words::new("a", TEXT)]).is_empty());
    }

    #[test]
    fn a_line_starts_and_ends_at_the_cards() {
        let p = bend((0., 0.), (1., 0.), (100., 50.), Some((-1., 0.)));
        assert_eq!((p[0], p[p.len() - 1]), (at(0., 0.), at(100., 50.)));
        assert!(p[1].y < 1.);
    }
}
