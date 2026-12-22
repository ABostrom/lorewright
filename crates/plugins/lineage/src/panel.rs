//! The Family panel, as plain data (docs/Panels.md): the current character with their ancestors
//! above and descendants below, partners beside them and siblings to the left. Each card says what
//! that person is to the one in the middle ("grandmother", "first cousin"); the dead are faded;
//! click a card to walk there. Other tabs list their kin, the ties that pull against the sides
//! people stand on, their house by generation, and the titles they hold.

use std::collections::{BTreeMap, BTreeSet};

use lorewright_core::vault::Vault;
use lorewright_panel::{
    Click, Cx, Dock, Event, Node, Panel, PanelSpec, Point, Saved, Shape, Value, at, badge, button, canvas,
    choice, column, divider, input, label, layer, line, note, nothing, option, rect, row, scroll, space,
    text,
};

use crate::kin::Family;
use crate::ties::Tension;
use crate::tree::{
    AddKin, KIN_STEPS, MAX_STEPS, MERMAID_STEPS, born_or_wed, candidates, dead, either_way, generations,
    house_key, house_of, lay_out,
};

// The tree is laid out in pixels. Its cards are narrowed first when it doesn't fit.
const CARD_W: f64 = 132.;
const CARD_H: f64 = 44.;
const COL_GAP: f64 = 24.;
/// The least room for one card and its gap; a tree wider than that allows is shrunk whole.
const COL_LEAST: f64 = 80.;
/// The gap left when cards are narrowed.
const GAP_LEAST: f64 = 10.;
const ROW_GAP: f64 = 46.;
/// Bare room kept round the tree.
const MARGIN: f64 = 12.;

pub fn spec() -> PanelSpec {
    PanelSpec {
        role: "family",
        title: "Family",
        tip: "The current character's family tree",
        icon: "users",
        home: Dock::Centre,
        slots: Vec::new(),
        takes: None,
        keys: &[],
        was: &["FamilyTree"],
        make: &|_, saved| Box::new(FamilyPanel::new(saved)),
    }
}

/// What the panel shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    /// The tree around the current person.
    Tree,
    /// Everyone related to them, with what they are, then friends and rivals.
    Kin,
    /// Partners, kin and friends on rival sides.
    Tensions,
    /// The current person's house (or the house that is open), generation by generation.
    House,
    /// The titles open (a title note) or held (a person's `titles`), holder by holder, each with
    /// what they were to the one before.
    Succession,
}

impl Tab {
    const ALL: [(Tab, &str, &str); 5] = [
        (Tab::Tree, "tree", "Tree"),
        (Tab::Kin, "kin", "Kin"),
        (Tab::Tensions, "tensions", "Tensions"),
        (Tab::House, "house", "House"),
        (Tab::Succession, "succession", "Succession"),
    ];

    fn of(id: &str) -> Option<Tab> {
        Self::ALL.iter().find(|t| t.1 == id).map(|t| t.0)
    }
}

struct FamilyPanel {
    family: Family,
    /// Every tie in the vault that pulls against the sides people stand on.
    tensions: Vec<Tension>,
    /// The notes changed since those were worked out: redo them when next shown.
    stale: bool,
    tab: Tab,
    /// Generations shown above and below.
    up: usize,
    down: usize,
    /// Goes up when the tree changes, so its layers are asked for again.
    rev: u64,
    /// The canvas's width in pixels, once it is known.
    room: Option<f64>,
    /// Adding someone to the open person's family: what they'll be, and the name typed so far.
    adding: Option<AddKin>,
    typed: String,
    /// What the last add did, or why it didn't.
    added: String,
}

impl FamilyPanel {
    fn new(saved: Saved) -> Self {
        let own: serde_json::Value = serde_json::from_str(&saved.own).unwrap_or_default();
        let steps = |k: &str| own[k].as_u64().map_or(2, |n| (n as usize).min(MAX_STEPS));
        FamilyPanel {
            family: Family::default(),
            tensions: Vec::new(),
            stale: true,
            tab: saved.shared.text("mode").and_then(Tab::of).unwrap_or(Tab::Tree),
            up: steps("up"),
            down: steps("down"),
            rev: 0,
            room: None,
            adding: None,
            typed: String::new(),
            added: String::new(),
        }
    }

    fn refresh(&mut self, v: &Vault) {
        if self.stale {
            self.stale = false;
            self.family = crate::kin::family(&crate::full(v));
            self.tensions = crate::ties::tensions(&crate::full(v));
        }
    }

    /// Bring the whole tree back into view.
    fn fit(&mut self, cx: &mut Cx) {
        self.refresh(cx.vault);
        if let Some(c) = here(cx)
            && self.tab == Tab::Tree
            && self.family.has_kin(c)
        {
            let (from, to) = self.places(cx.vault, c).bounds();
            cx.show("tree", vec![from, to]);
        }
    }

    fn clicked(&mut self, click: &Click, cx: &mut Cx) -> bool {
        match click.key.as_str() {
            // Back to the whole tree, after zooming in or away.
            "tree" if click.count == 2 && click.shape.is_empty() => {
                self.fit(cx);
                return false;
            }
            "tree" => {
                // The second click of a double click would land on whoever the first one brought there.
                if let Some(i) = cx.vault.index_of(&click.shape)
                    && !click.right
                    && click.count < 2
                {
                    cx.open_as(&cx.vault.notes[i].rel, click.mods.ctrl, false);
                }
                return false;
            }
            "copy-mermaid" => {
                if let Some(c) = here(cx) {
                    self.refresh(cx.vault);
                    let chart = crate::kin::mermaid(&self.family, cx.vault, c, MERMAID_STEPS);
                    cx.copy(format!("```mermaid\n{chart}```\n"));
                }
                return false;
            }
            "up-less" => self.up = self.up.saturating_sub(1),
            "up-more" => self.up = (self.up + 1).min(MAX_STEPS),
            "down-less" => self.down = self.down.saturating_sub(1),
            "down-more" => self.down = (self.down + 1).min(MAX_STEPS),
            key => {
                let Some(kind) = AddKin::ALL
                    .into_iter()
                    .find(|k| key.strip_prefix("add:") == Some(k.word()))
                else {
                    return false;
                };
                self.adding = if self.adding == Some(kind) {
                    None
                } else {
                    Some(kind)
                };
                self.typed.clear();
                self.added.clear();
                return true;
            }
        }
        self.fit(cx);
        true
    }

    fn changed(&mut self, key: &str, value: Value, cx: &mut Cx) -> bool {
        let Value::Text(value) = value else { return false };
        match key {
            "tab" => {
                let Some(tab) = Tab::of(&value) else { return false };
                self.tab = tab;
                self.fit(cx);
            }
            "kin-name" => {
                // Only a name picked from the list is added: one typed in full may not be meant yet.
                let picked = cx.vault.index_of(&value);
                match (picked, self.adding, here(cx)) {
                    (Some(other), Some(kind), Some(c)) => self.add_kin(kind, c, other, cx),
                    _ => self.typed = value,
                }
            }
            _ => return false,
        }
        true
    }

    /// Write someone into the open person's family. Both notes are written in one change (the
    /// parent's `children` with the child's `parents`), so the link goes both ways and Undo takes it
    /// back.
    fn add_kin(&mut self, kind: AddKin, c: usize, other: usize, cx: &mut Cx) {
        self.refresh(cx.vault);
        let v = cx.vault;
        if let Some(why) = kind.refused(&self.family, v, c, other) {
            self.added = why;
            return;
        }
        let (me, them) = (v.notes[c].stem.as_str(), v.notes[other].stem.as_str());
        let what = format!("{them} as {me}'s {}", kind.word());
        self.added = match cx.change("kin-added", &format!("family: {what}"), |ops| {
            kind.write(ops, me, them)
        }) {
            Ok(()) => format!("Adding {what}…"),
            Err(e) => format!("Not added: {e}"),
        };
        self.adding = None;
        self.typed.clear();
    }
}

impl Panel for FamilyPanel {
    fn view(&mut self, cx: &Cx) -> Node {
        let Some(c) = here(cx) else {
            return nothing("Open a character to see their family.");
        };
        let v = cx.vault;
        self.refresh(v);
        let has_kin = self.family.has_kin(c);
        let body = match self.tab {
            Tab::Tree if has_kin => self.tree(v, c),
            // Keep the tabs: a house or a title has no family of its own, but its other tabs do.
            Tab::Tree => nothing(format!(
                "{} has no family in the vault yet: add parents, children or a spouse to their fields.",
                v.notes[c].stem
            )),
            tab => {
                let list = match tab {
                    Tab::Kin => self.kin_list(v, c),
                    Tab::House => self.house(v, c),
                    Tab::Succession => self.succession(v, c),
                    _ => self.tensions(v, c),
                };
                scroll(Tab::ALL[tab as usize].1, [column(list).gap(4.).pad(12.)])
            }
        };
        column([
            self.toolbar(self.tab == Tab::Tree && has_kin),
            divider(),
            body.grow(),
        ])
        .gap(0.)
    }

    fn layer(&mut self, _canvas: &str, layer: &str, cx: &Cx) -> Vec<Shape> {
        let Some(c) = here(cx) else {
            return Vec::new();
        };
        self.refresh(cx.vault);
        let places = self.places(cx.vault, c);
        match layer {
            "ties" => self.tie_shapes(&places),
            _ => self.cards(cx.vault, c, &places),
        }
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        let new = match event {
            Event::Changed { key, value, .. } => self.changed(&key, value, cx),
            Event::Clicked(click) => self.clicked(&click, cx),
            Event::NoteOpened => {
                self.fit(cx);
                true
            }
            Event::VaultChanged => {
                self.stale = true;
                true
            }
            Event::Camera { width, .. } => {
                self.refresh(cx.vault);
                let card = |p: &Self| here(cx).map(|c| p.places(cx.vault, c).card);
                let was = card(self);
                self.room = Some(width.into());
                let new = card(self) != was;
                if new {
                    self.fit(cx);
                }
                new
            }
            Event::Done { key, result } if key == "kin-added" => {
                self.added = match result {
                    Ok(_) => format!(
                        "{} (Undo takes it back).",
                        self.added.trim_end_matches('…').replacen("Adding", "Added", 1)
                    ),
                    Err(e) => format!("Not added: {e}"),
                };
                true
            }
            _ => false,
        };
        if new {
            self.rev += 1;
        } else {
            cx.same();
        }
    }

    fn save(&self) -> Saved {
        let mut saved = Saved {
            own: serde_json::json!({ "up": self.up, "down": self.down }).to_string(),
            ..Saved::default()
        };
        saved.shared.set("mode", Tab::ALL[self.tab as usize].1);
        saved
    }
}

fn small(t: impl Into<String>) -> Node {
    text(t).style("small").muted()
}

/// A heading, nearer to what it is about than to what comes before.
fn section(title: &str) -> Node {
    column([space().height(6.), small(title.to_uppercase())]).gap(0.)
}

/// Things side by side, running on when the line is full.
fn flow(children: impl IntoIterator<Item = Node>) -> Node {
    row(children).prop("wrap", true).align("center").gap(8.)
}

/// Someone's name, which opens their note; faded when they are dead.
fn person(v: &Vault, i: usize) -> Node {
    let n = &v.notes[i];
    note(&n.rel)
        .prop("text", n.stem.as_str())
        .when(dead(v, i), |p| p.prop("opacity", 0.6))
}

impl FamilyPanel {
    fn toolbar(&self, tree: bool) -> Node {
        let tabs = Tab::ALL.map(|(_, id, name)| option(id, name));
        let mut bar = vec![choice("tab", Tab::ALL[self.tab as usize].1, tabs).small()];
        if self.tab == Tab::Tree {
            bar.push(
                button("copy-mermaid", "Copy as Mermaid")
                    .style("ghost")
                    .small()
                    .tip("A chart for a ```mermaid block: Obsidian draws it, names link to notes"),
            );
        }
        if tree {
            let step =
                |key: &str, sign: &str, off: bool| button(key, sign).style("ghost").small().disabled(off);
            let stepper = |name: &str, id: &str, n: usize| {
                row([
                    small(name),
                    step(&format!("{id}-less"), "−", n == 0),
                    text(n.to_string()).style("small"),
                    step(&format!("{id}-more"), "+", n >= MAX_STEPS),
                ])
                .align("center")
                .gap(4.)
            };
            bar.push(stepper("Generations up", "up", self.up));
            bar.push(stepper("down", "down", self.down));
            bar.push(small("Edge: house or side · faded: dead · red: rival sides"));
        }
        flow(bar).gap(12.).prop("pad-x", 8).prop("pad-y", 4)
    }

    /// "Add a parent / child / spouse / friend": pick the kind, type a name, pick the person.
    fn adder(&self, v: &Vault, c: usize) -> Vec<Node> {
        let kinds = AddKin::ALL.map(|k| {
            button(format!("add:{}", k.word()), k.word())
                .style("ghost")
                .small()
                .selected(self.adding == Some(k))
        });
        let mut out = vec![flow(std::iter::once(small("ADD A")).chain(kinds)).gap(4.)];
        if !self.added.is_empty() {
            out.push(small(self.added.as_str()));
        }
        let Some(kind) = self.adding else { return out };
        let found = if self.typed.trim().is_empty() {
            Vec::new()
        } else {
            candidates(&self.family, v, c, &self.typed)
        };
        let nobody = found.is_empty() && !self.typed.trim().is_empty();
        let me = &v.notes[c].stem;
        out.push(
            input("kin-name", self.typed.as_str())
                .prop("placeholder", "Type a name")
                .prop("mode", "search")
                .prop("live", true)
                .prop("focus", true)
                .width(260.)
                .children(found.into_iter().map(|i| {
                    let n = &v.notes[i];
                    option(&n.rel, format!("{} as {me}'s {}", n.stem, kind.word()))
                })),
        );
        if nobody {
            out.push(small("No one by that name."));
        }
        out
    }

    /// Everyone related by blood or marriage, with what they are; then friends and rivals.
    fn kin_list(&self, v: &Vault, c: usize) -> Vec<Node> {
        let mut out = self.adder(v, c);
        let kin = self.family.kin_list(v, c, KIN_STEPS);
        if kin.is_empty() {
            out.push(section("Family"));
            out.push(
                text("No family in the vault: add parents, children or a spouse to their fields.").muted(),
            );
        }
        // Nearest first within each section, as `kin_list` gives them.
        for group in crate::kin::KIN_GROUPS {
            let mut here = kin
                .iter()
                .filter(|(_, w)| crate::kin::kin_group(w) == group)
                .peekable();
            if here.peek().is_some() {
                out.push(section(group));
            }
            out.extend(here.map(|(k, word)| flow([person(v, *k), text(word.as_str()).muted()])));
        }
        for (field, title) in [("friends", "Friends"), ("rivals", "Rivals")] {
            let people = either_way(v, c, field);
            if !people.is_empty() {
                out.push(section(title));
                out.extend(people.into_iter().map(|i| person(v, i)));
            }
        }
        out
    }

    /// Each title in turn: its holders in order, the current one marked, and what each was to the
    /// holder before them ("Tertia's son"), or that they were no kin of theirs.
    fn succession(&self, v: &Vault, c: usize) -> Vec<Node> {
        let titles = if v.notes[c].field("holders").is_some() {
            vec![c]
        } else {
            v.linked(c, "titles")
        };
        if titles.is_empty() {
            return vec![
                text("No titles here: open a title (a note with holders), or someone whose titles are filled in.")
                    .muted(),
            ];
        }
        let mut out = Vec::new();
        for t in titles {
            out.push(section(&v.notes[t].stem));
            let holders = v.linked(t, "holders");
            let current = v.linked(t, "current_holder");
            if holders.is_empty() {
                out.push(small("No holders listed yet."));
            }
            for (k, &h) in holders.iter().enumerate() {
                let tie = match k.checked_sub(1).map(|p| holders[p]) {
                    None => "the first".to_string(),
                    Some(p) => match self.family.relation(v, p, h) {
                        Some(word) => format!("{}'s {}", v.notes[p].stem, self.family.marked(p, h, word)),
                        None => format!("no known kin of {}", v.notes[p].stem),
                    },
                };
                let mut line = vec![
                    small(format!("{}.", k + 1)).width(22.),
                    person(v, h).when(h == c, |p| p.prop("strong", true)),
                    small(tie),
                ];
                if current.contains(&h) {
                    line.push(badge("holds it now").colour("accent"));
                }
                out.push(flow(line));
            }
        }
        out
    }

    /// A house's members, generation by generation.
    fn house(&self, v: &Vault, c: usize) -> Vec<Node> {
        let Some(h) = house_of(v, c) else {
            return vec![
                text("Not of a house: open a house, or someone with a house or a house among their affiliations.")
                    .muted(),
            ];
        };
        let inside = crate::ties::members(&crate::full(v), h);
        let mut out = vec![flow([person(v, h), small(format!("{} members", inside.len()))])];
        if inside.is_empty() {
            out.push(text("No one names this house in their house or affiliation fields yet.").muted());
        }
        for (g, list) in generations(&self.family, v, &inside) {
            out.push(section(&format!("Generation {}", g + 1)));
            out.extend(list.into_iter().map(|i| {
                flow([
                    person(v, i).when(i == c, |p| p.prop("strong", true)),
                    small(born_or_wed(&self.family, v, i, &inside)),
                ])
            }));
        }
        out
    }

    /// Ties that pull against the sides people stand on: this person's first, then those that pull
    /// on anyone in their family, then the rest of the vault's.
    fn tensions(&self, v: &Vault, c: usize) -> Vec<Node> {
        if self.tensions.is_empty() {
            return vec![
                text("No tensions: no partners, kin or friends stand on rival sides (rival_factions).")
                    .muted(),
            ];
        }
        let me = v.notes[c].stem.as_str();
        let kin = self.family.kin_list(v, c, KIN_STEPS);
        let kin: BTreeSet<usize> = kin.into_iter().map(|(k, _)| k).collect();
        let near = |t: &Tension| {
            if t.a == c || t.b == c {
                0
            } else if kin.contains(&t.a) || kin.contains(&t.b) {
                1
            } else {
                2
            }
        };
        let mut out = Vec::new();
        for (k, title) in [
            format!("{me}'s"),
            format!("In {me}'s family"),
            "Across the vault".into(),
        ]
        .iter()
        .enumerate()
        {
            let mut here = self.tensions.iter().filter(|t| near(t) == k).peekable();
            if here.peek().is_some() {
                out.push(section(title));
            }
            out.extend(here.map(|t| {
                column([
                    flow([person(v, t.a), small(format!("({})", t.tie)), person(v, t.b)]),
                    small(t.why.as_str()),
                ])
                .gap(0.)
                .prop("pad-y", 2)
            }));
        }
        out
    }
}

/// Where each card's top middle is.
struct Places {
    at: BTreeMap<usize, Point>,
    /// How wide the cards are.
    card: f64,
}

impl Places {
    /// The corners of the whole tree, with some room round it.
    fn bounds(&self) -> (Point, Point) {
        let all = || self.at.values();
        let x = all().map(|p| p.x.abs()).fold(0., f64::max) + self.card / 2. + MARGIN;
        let top = all().map(|p| p.y).fold(0., f64::min) - MARGIN;
        let bottom = all().map(|p| p.y).fold(0., f64::max) + CARD_H + MARGIN;
        (at(-x, top), at(x, bottom))
    }
}

// The tree: cards in rows, a generation each, and the lines between them.
impl FamilyPanel {
    fn places(&self, v: &Vault, c: usize) -> Places {
        let rows = lay_out(&self.family, v, c, self.up, self.down).rows;
        let widest = rows.values().map(Vec::len).max().unwrap_or(1).max(1) as f64;
        let full = CARD_W + COL_GAP;
        let step = self
            .room
            .map_or(full, |w| ((w - 2. * MARGIN) / widest).clamp(COL_LEAST, full));
        let mut out = BTreeMap::new();
        for (g, row) in rows {
            let first = -(row.len() as f64 - 1.) / 2.;
            for (k, i) in row.into_iter().enumerate() {
                let x = (first + k as f64) * step;
                out.insert(i, at(x, g as f64 * (CARD_H + ROW_GAP)));
            }
        }
        Places {
            at: out,
            card: (step - GAP_LEAST).min(CARD_W),
        }
    }

    fn tree(&self, v: &Vault, c: usize) -> Node {
        let (from, to) = self.places(v, c).bounds();
        let layers = [layer("ties", self.rev), layer("cards", self.rev)];
        canvas("tree", from, to, layers)
            .prop("max-scale", 1)
            .prop("watch-camera", true)
            .prop("min-zoom", 0.5)
            .prop("max-zoom", 6)
    }

    /// Lines from a parent's bottom to a child's top, with an elbow, and between partners side by
    /// side.
    fn tie_shapes(&self, places: &Places) -> Vec<Shape> {
        let mut out = Vec::new();
        for (&i, &p) in &places.at {
            let on_tree = |k: &usize| places.at.get(k).map(|&q| (*k, q));
            for (_, q) in self.family.children(i).iter().filter_map(on_tree) {
                out.push(
                    line([at(p.x, p.y + CARD_H), q], 1.2)
                        .colour("muted")
                        .prop("curve", "elbow")
                        .prop("opacity", 0.55),
                );
            }
            for (k, q) in self.family.partners(i).iter().filter_map(on_tree) {
                if i < k && q.y == p.y {
                    let y = p.y + CARD_H / 2.;
                    out.push(
                        line([at(p.x, y), at(q.x, y)], 2.)
                            .colour("muted")
                            .prop("opacity", 0.9),
                    );
                }
            }
        }
        out
    }

    fn cards(&self, v: &Vault, c: usize, places: &Places) -> Vec<Shape> {
        // People on the tree tied to someone else on it across rival sides (the Tensions tab says
        // why): their card says so.
        let torn: BTreeSet<usize> = self
            .tensions
            .iter()
            .filter(|t| places.at.contains_key(&t.a) && places.at.contains_key(&t.b))
            .flat_map(|t| [t.a, t.b])
            .collect();
        let mut out = Vec::new();
        for (&i, &p) in &places.at {
            let rival = torn.contains(&i);
            let word = if i == c {
                rival.then(|| "rival side".to_string())
            } else {
                self.family
                    .relation(v, c, i)
                    .map(|w| self.family.marked(c, i, w))
                    .map(|w| if rival { format!("{w} · rival side") } else { w })
            };
            self.card(&mut out, v, i, (p, places.card), i == c, word.map(|w| (w, rival)));
        }
        out
    }

    /// One person's card: their name, what they are to the open person, and an edge in the colour of
    /// their house or side.
    fn card(
        &self,
        out: &mut Vec<Shape>,
        v: &Vault,
        i: usize,
        (p, wide): (Point, f64),
        open: bool,
        word: Option<(String, bool)>,
    ) {
        let n = &v.notes[i];
        let gone = dead(v, i);
        let (left, top) = (p.x - wide / 2., p.y);
        let (corner, far) = (at(left, top), at(left + wide, top + CARD_H));
        let edge = format!("trait:{}", house_key(v, i));
        // Only the edge fades: a see-through card would show the lines behind it.
        let faded = if gone { 0.45 } else { 1. };
        let part = |s: Shape| s.key(&n.rel).prop("scales", true).prop("cursor", "pointer");
        let tip = match &word {
            Some((w, _)) => format!("{}, {w}", n.stem),
            None => n.stem.clone(),
        };
        // The thick side is a box behind the card, so that it follows the card's corners. A box the
        // colour of the panel behind that keeps the lines from showing through a faded one.
        let plate =
            |from: Point, to: Point, rounded: i32| part(rect(from, to)).size(0.).prop("rounded", rounded);
        out.push(plate(corner, far, 6).fill("background"));
        out.push(plate(corner, far, 6).fill(edge.as_str()).prop("opacity", faded));
        out.push(
            plate(at(left + 4., top), far, 5)
                .fill(if open { "border" } else { "hover" })
                .prop("hover-fill", "border")
                .tip(tip),
        );
        // The rest is in pixels, so that it doesn't vanish when a wide tree is drawn small.
        out.push(
            rect(corner, far)
                .key(&n.rel)
                .size(if open { 2. } else { 1. })
                .colour(edge)
                .prop("rounded", 6)
                .prop("opacity", faded)
                .prop("cursor", "pointer"),
        );
        let mut write = |t: String, y: f64, size: f32, colour: &str, strong: bool| {
            let s = part(label(at(left + 12., top + y), t))
                .size(size)
                .colour(colour)
                .prop("anchor", "left")
                .prop("width", wide - 20.);
            out.push(if strong { s.prop("strong", true) } else { s });
        };
        let name = if gone { "muted" } else { "text" };
        let middle = if word.is_some() { 13. } else { CARD_H / 2. };
        write(n.stem.clone(), middle, 12., name, open);
        if let Some((w, rival)) = word {
            write(w, 31., 10.5, if rival { "danger" } else { "muted" }, false);
        }
    }
}

/// Where the open note is in the vault.
fn here(cx: &Cx) -> Option<usize> {
    cx.vault.index_of(&cx.note?.rel)
}
