//! The Graph panel, as plain data (docs/Panels.md): three ways of following links to find things.
//!
//! - **Around**: the notes round the current one, gathered by trait so the picture reads as "its
//!   people, its places, its events". Click a note to walk to it; the graph re-centres. Traits can
//!   be hidden, and a second ring shows the notes one step further out. Links made through a
//!   frontmatter field are solid and say which field on hover; a note only mentioned in the text
//!   is dashed. A head on a line shows which way it points when only one side links.
//! - **References**: every note that links here (or that this note links to), by field, with the
//!   sentence that mentions it; one to three steps back, to follow chains of references.
//! - **Chains**: the ways the current note and another are linked, shortest first, round the
//!   notes that link to everything. Walking along a chain keeps the other end, so the chains
//!   shorten as you go.
//!
//! The Narrow box (a query, or a saved view from its menu) hides what doesn't match: in Around
//! and References the notes, in Chains the notes a chain may pass through. The content browser's
//! "Show in graph" fills it.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_PI_2, TAU};

use lorewright_core::note::shorten;
use lorewright_core::{Schema, Vault, query};
use lorewright_panel::{
    Click, Cx, Dock, Event, Node, Panel, PanelSpec, Point, Saved, Shape, Slot, Takes, Value, at, button,
    canvas, choice, circle, column, divider, input, label, layer, line, menu, note, nothing, option, row,
    scroll, space, text,
};

use crate::walk::{self, Hop, Walk};
use crate::{BODY, Links, first_trait};

/// The most notes drawn in the outer ring, so a hub note stays readable.
const OUTER_MAX: usize = 80;
/// In less room than this the legend goes above the graph instead of beside it.
const NARROW: f32 = 520.;
/// Show which field links the inner ring without hovering, when there are this few of them.
const FIELD_LABELS_UPTO: usize = 12;
/// The most chains listed.
const CHAINS: usize = 8;
/// The longest chain looked for.
const CHAIN_LEN: usize = 6;
/// How many names the Chains box suggests.
const SUGGESTIONS: usize = 8;

/// The outer ring's radius, in the canvas's units.
const RADIUS: f64 = 100.;
/// The inner ring's, as a part of that, when there are two.
const INNER: f64 = 0.55;
/// Half of what the canvas shows at first: the ring, and room at the sides for names.
const REACH: Point = Point { x: 165., y: 112. };
/// Two steps out, the least pixels between inner notes for their names to show without pointing.
const NAME_ROOM: f64 = 15.;

pub fn spec() -> PanelSpec {
    PanelSpec {
        role: "graph",
        title: "Graph",
        tip: "What the current note links to, and what links to it",
        icon: "waypoints",
        home: Dock::Centre,
        slots: vec![Slot {
            workspace: "Everything".into(),
            dock: Dock::Left,
            stack: 1,
            order: 0,
            height: Some(320.),
        }],
        takes: Some(Takes {
            place: "in graph".into(),
            about: "Narrow the Graph to these notes: its rings, references and the notes chains pass through"
                .into(),
            picked: false,
        }),
        keys: &[],
        was: &["GraphView"],
        make: &|_, saved| Box::new(GraphPanel::new(saved)),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Around,
    Refs,
    Chains,
}

impl Tab {
    const ALL: [(Tab, &str, &str, &str); 3] = [
        (Tab::Around, "around", "Around", "The notes round this one"),
        (
            Tab::Refs,
            "references",
            "References",
            "Who links here, with the sentence that does",
        ),
        (
            Tab::Chains,
            "chains",
            "Chains",
            "The ways this note and another are linked",
        ),
    ];

    fn id(self) -> &'static str {
        Self::ALL[self as usize].1
    }

    fn of(id: &str) -> Option<Tab> {
        Self::ALL.iter().find(|t| t.1 == id).map(|t| t.0)
    }
}

/// What the Narrow box lets through.
enum Keep {
    /// It is empty.
    All,
    /// Whether each note matches, by index.
    Some(Vec<bool>),
    /// It isn't a query (yet): nothing is hidden, and the box says why.
    Bad(String),
}

struct GraphPanel {
    links: Links,
    tab: Tab,
    depth: usize,
    /// The traits switched off in the legend.
    hidden: BTreeSet<String>,
    /// Goes up when the picture changes, so its layers are asked for again.
    rev: u64,
    narrow: String,
    keep: Keep,
    /// The notes changed since `links` and `keep` were worked out: redo them when next shown.
    stale: bool,
    /// References: the notes this one links to, instead of the notes linking here.
    refs_out: bool,
    /// References: how many steps back to follow.
    steps: usize,
    /// Chains: the other end, by name (so it survives the vault being read again).
    target: Option<String>,
    /// What is typed in the Chains box.
    typed: String,
    fields_only: bool,
    through_hubs: bool,
    /// The pixels to one of the canvas's units when the whole picture is in view.
    scale: f64,
}

/// A note in the picture.
struct Dot {
    i: usize,
    at: Point,
    /// 0 in the middle, 1 linked to it, 2 one step further.
    ring: usize,
    /// The note nearer the middle that leads to it.
    parent: Option<usize>,
}

impl GraphPanel {
    fn new(saved: Saved) -> Self {
        let own: serde_json::Value = serde_json::from_str(&saved.own).unwrap_or_default();
        let flag = |k: &str| own[k].as_bool().unwrap_or_default();
        let count = |k: &str, most: u64| own[k].as_u64().unwrap_or(1).clamp(1, most) as usize;
        GraphPanel {
            links: Links::default(),
            tab: saved.shared.text("mode").and_then(Tab::of).unwrap_or(Tab::Around),
            depth: count("depth", 2),
            hidden: own["hidden"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect(),
            rev: 0,
            narrow: saved.shared.text("query").unwrap_or_default().into(),
            keep: Keep::All,
            stale: true,
            refs_out: flag("refs_out"),
            steps: count("steps", 3),
            target: None,
            typed: String::new(),
            fields_only: flag("fields_only"),
            through_hubs: flag("through_hubs"),
            scale: 2.,
        }
    }

    fn set_narrow(&mut self, text: String, cx: &Cx) {
        self.keep = narrowing(&text, cx.vault, cx.schema);
        self.narrow = text;
    }

    fn keeps(&self, i: usize) -> bool {
        match &self.keep {
            Keep::Some(k) => k[i],
            _ => true,
        }
    }

    fn set_tab(&mut self, tab: Tab, cx: &mut Cx) {
        self.tab = tab;
        self.fit(cx);
    }

    /// Bring the whole picture back into view.
    fn fit(&self, cx: &mut Cx) {
        if self.tab == Tab::Around {
            cx.show("graph", vec![at(-REACH.x, -REACH.y), REACH]);
        }
    }

    /// A control has a new value. False when it wasn't one of ours.
    fn changed(&mut self, key: &str, value: Value, done: bool, cx: &mut Cx) -> bool {
        let Value::Text(value) = value else { return false };
        match key {
            "tab" => match Tab::of(&value) {
                Some(tab) => self.set_tab(tab, cx),
                None => return false,
            },
            // Leaving the box sends again what typing already did.
            "narrow" if value == self.narrow => return false,
            "narrow" | "views" => self.set_narrow(value, cx),
            "direction" => self.refs_out = value == "out",
            "steps" => self.steps = value.parse().unwrap_or(1).clamp(1, 3),
            "target" => {
                let v = cx.vault;
                // A name picked from the suggestions, or typed in full.
                let whole = |i: &usize| v.notes[*i].stem.to_lowercase() == value.trim().to_lowercase();
                let hit = v
                    .index_of(&value)
                    .or_else(|| (0..v.notes.len()).find(whole))
                    .filter(|_| done);
                self.typed = match hit {
                    Some(i) => v.notes[i].stem.clone(),
                    None => value,
                };
                if hit.is_some() {
                    self.target = Some(self.typed.clone());
                }
            }
            _ => return false,
        }
        true
    }

    fn clicked(&mut self, click: &Click, cx: &mut Cx) -> bool {
        match click.key.as_str() {
            // Back to the whole picture, after zooming in or away.
            "graph" if click.count == 2 && click.shape.is_empty() => {
                self.fit(cx);
                return false;
            }
            // The second click of a double click would land on whatever the first one brought there.
            "graph" if click.right || click.count > 1 => return false,
            "graph" => {
                if let Some(i) = cx.vault.index_of(&click.shape) {
                    cx.open_as(&cx.vault.notes[i].rel, click.mods.ctrl, false);
                }
                return false;
            }
            "depth" => {
                self.depth = 3 - self.depth;
                self.fit(cx);
            }
            "fields-only" => self.fields_only = !self.fields_only,
            "through-hubs" => self.through_hubs = !self.through_hubs,
            "clear-target" => {
                self.target = None;
                self.typed.clear();
            }
            key => {
                let Some(t) = key.strip_prefix("legend:") else {
                    return false;
                };
                if !self.hidden.remove(t) {
                    self.hidden.insert(t.into());
                }
            }
        }
        true
    }
}

/// Work out what the Narrow box's text lets through.
fn narrowing(text: &str, v: &Vault, schema: Option<&Schema>) -> Keep {
    if text.trim().is_empty() {
        return Keep::All;
    }
    match query::parse(text.trim()) {
        Ok(q) => Keep::Some(v.notes.iter().map(|n| query::matches(&q, n, schema)).collect()),
        Err(e) => Keep::Bad(e),
    }
}

impl Panel for GraphPanel {
    fn view(&mut self, cx: &Cx) -> Node {
        let Some(c) = here(cx) else {
            return nothing("Open a note to see what it connects to.");
        };
        if self.stale {
            self.stale = false;
            self.links = Links::of(cx.vault);
            self.keep = narrowing(&self.narrow, cx.vault, cx.schema);
        }
        let body = match self.tab {
            Tab::Around => self.around(cx.vault, c),
            Tab::Refs => self.references(cx.vault, c),
            Tab::Chains => self.chains(cx.vault, c),
        };
        column([self.toolbar(cx), divider(), body.grow()]).gap(0.)
    }

    fn layer(&mut self, _canvas: &str, layer: &str, cx: &Cx) -> Vec<Shape> {
        let Some(c) = here(cx) else {
            return Vec::new();
        };
        let dots = self.dots(cx.vault, c);
        match layer {
            "links" => self.link_shapes(cx.vault, c, &dots),
            _ => self.note_shapes(cx.vault, c, &dots),
        }
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        let new = match event {
            Event::Changed { key, value, done } => self.changed(&key, value, done, cx),
            Event::Clicked(click) => self.clicked(&click, cx),
            Event::NoteOpened => {
                self.fit(cx);
                true
            }
            Event::VaultChanged => {
                self.stale = true;
                true
            }
            Event::Camera { width, height, .. } => {
                let (across, down) = (f64::from(width) / REACH.x, f64::from(height) / REACH.y);
                let was = std::mem::replace(&mut self.scale, across.min(down) / 2.);
                self.depth > 1 && was != self.scale
            }
            Event::Query(q) => {
                self.set_narrow(q, cx);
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
            own: serde_json::json!({
                "depth": self.depth,
                "hidden": self.hidden,
                "refs_out": self.refs_out,
                "steps": self.steps,
                "fields_only": self.fields_only,
                "through_hubs": self.through_hubs,
            })
            .to_string(),
            ..Saved::default()
        };
        saved.shared.set("mode", self.tab.id());
        saved.shared.set("query", self.narrow.as_str());
        saved
    }
}

/// A trait's colour, as a dot.
fn dot(of: &str, size: f32) -> Node {
    space()
        .width(size)
        .height(size)
        .prop("rounded", size / 2.)
        .background(format!("trait:{of}"))
}

/// A note as a link, with its trait's dot.
fn chip(v: &Vault, i: usize) -> Node {
    let n = &v.notes[i];
    row([
        dot(&first_trait(v, i), 8.),
        note(&n.rel).prop("text", n.stem.as_str()).colour("text"),
    ])
    .align("center")
    .gap(4.)
}

/// A line of things that runs on when it is full.
fn flow(children: impl IntoIterator<Item = Node>) -> Node {
    row(children).prop("wrap", true).align("center").gap(4.)
}

fn small(t: impl Into<String>) -> Node {
    text(t).style("small").muted()
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

impl GraphPanel {
    fn toolbar(&self, cx: &Cx) -> Node {
        let tabs = Tab::ALL.map(|(_, id, name, about)| option(id, name).prop("about", about));
        let error = match &self.keep {
            Keep::Bad(e) => Some(shorten(e, 60)),
            _ => None,
        };
        let views = &cx.saved_views().list;
        let mut choices: Vec<Node> = views
            .iter()
            .map(|w| option(w.query.clone(), w.name.clone()))
            .collect();
        if choices.is_empty() {
            choices.push(option("", "No saved views yet").disabled(true));
        } else {
            choices.extend([divider(), option("", "Everything")]);
        }
        flow([
            choice("tab", self.tab.id(), tabs).small(),
            input("narrow", self.narrow.as_str())
                .prop("placeholder", "Narrow: a query, e.g. character || faction")
                .prop("live", true)
                .maybe("error", error)
                .small()
                .grow()
                .prop("min-width", 160)
                .prop("max-width", 420),
            menu("views", "Views", choices)
                .style("ghost")
                .small()
                .tip("Narrow by a saved view"),
        ])
        .prop("pad-x", 8)
        .prop("pad-y", 4)
    }

    /// Who links here (or what this links to), by field, with the sentence for text links; then
    /// the notes further back along the references.
    fn references(&self, v: &Vault, c: usize) -> Node {
        let l = &self.links;
        let all = if self.refs_out {
            walk::links_out(v, l, c)
        } else {
            walk::refs(v, l, c)
        };
        let shown: Vec<&walk::Ref> = all.iter().filter(|r| self.keeps(r.from)).collect();

        let mut controls = vec![
            choice(
                "direction",
                if self.refs_out { "out" } else { "in" },
                [option("in", "Linked from"), option("out", "Links to")],
            )
            .small(),
        ];
        if !self.refs_out {
            let steps = [
                ("1", "The notes that link here"),
                ("2", "And the notes that link to those"),
                ("3", "Three links back"),
            ];
            controls.push(small("Steps back"));
            controls.push(
                choice(
                    "steps",
                    self.steps.to_string(),
                    steps.map(|(n, about)| option(n, n).prop("about", about)),
                )
                .small(),
            );
        }
        let name = &v.notes[c].stem;
        let what = if self.refs_out {
            "links to"
        } else {
            "is linked from"
        };
        let count = match self.keep {
            Keep::Some(_) => format!(
                "{name} {what} {} of {} notes matching the narrowing.",
                shown.len(),
                all.len()
            ),
            _ => format!("{name} {what} {}.", plural(all.len(), "note")),
        };
        let mut col = vec![flow(controls), text(count)];

        // Field links: one line a field.
        let mut by_field: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for r in &shown {
            for f in &r.fields {
                by_field.entry(f).or_default().push(r.from);
            }
        }
        for (f, notes) in by_field {
            let field = small(f).prop("italic", true).width(106.);
            let line = flow(std::iter::once(field).chain(notes.into_iter().map(|i| chip(v, i))));
            col.push(line.gap(8.));
        }
        // Text links: the sentence under each.
        let mut mentions = shown
            .iter()
            .filter(|r| r.quote.is_some() || r.fields.is_empty())
            .peekable();
        if mentions.peek().is_some() {
            col.push(section(if self.refs_out {
                "What it says about them"
            } else {
                "What they say about it"
            }));
        }
        for r in mentions {
            let quote = r.quote.as_deref().map(|q| small(q).prop("pad-x", 18));
            col.push(column(std::iter::once(chip(v, r.from)).chain(quote)).gap(0.));
        }
        if !self.refs_out && self.steps > 1 {
            let further = walk::ref_chains(v, l, c, self.steps, &Walk::all());
            for d in 2..=self.steps {
                let here: Vec<&walk::Reach> = further
                    .iter()
                    .filter(|r| r.dist == d && self.keeps(r.i))
                    .collect();
                if !here.is_empty() {
                    col.push(section(format!("{d} links back ({})", here.len())));
                }
                for r in here {
                    let hop = Hop::of(l, r.i, r.via);
                    col.push(flow([chip(v, r.i), small(hop.arrow()), chip(v, r.via)]));
                }
            }
        }
        scroll("references", [column(col).gap(4.).pad(12.)])
    }

    /// The notes whose names have what is typed in the Chains box, best first.
    fn suggestions(&self, v: &Vault, c: usize) -> Vec<usize> {
        let q = self.typed.trim().to_lowercase();
        if q.is_empty() || self.target.as_ref() == Some(&self.typed) {
            return Vec::new();
        }
        let mut hits: Vec<(bool, usize, usize)> = (0..v.notes.len())
            .filter(|&i| i != c)
            .filter_map(|i| {
                let s = v.notes[i].stem.to_lowercase();
                s.contains(&q).then_some((!s.starts_with(&q), s.len(), i))
            })
            .collect();
        hits.sort();
        hits.into_iter().map(|(.., i)| i).take(SUGGESTIONS).collect()
    }

    /// The ways the current note and the chosen one are linked.
    fn chains(&self, v: &Vault, c: usize) -> Node {
        let suggestions = self
            .suggestions(v, c)
            .into_iter()
            .map(|i| option(&v.notes[i].rel, &v.notes[i].stem).prop("about", first_trait(v, i)));
        let flip = |key: &str, name: &str, on: bool, tip: &str| {
            button(key, name).style("ghost").small().selected(on).tip(tip)
        };
        let mut col = vec![flow([
            text("From"),
            strong(chip(v, c)),
            text("to"),
            input("target", self.typed.as_str())
                .prop("placeholder", "Chain to… type a name")
                .prop("mode", "search")
                .prop("live", true)
                .small()
                .width(220.)
                .children(suggestions),
            flip(
                "fields-only",
                "Fields only",
                self.fields_only,
                "Leave out links that are only in the text",
            ),
            flip(
                "through-hubs",
                "Through hubs",
                self.through_hubs,
                "Walk through notes that link to almost everything (the realm, a continent)",
            ),
        ])];
        match self.target.as_deref().and_then(|t| walk::find(v, t)) {
            None => col.push(small(
                "Choose another note to see how the two are linked: the shortest chains first, then other ways round.",
            )),
            Some(b) if b == c => col.push(small(format!(
                "You're at {}, the end of the chain.",
                v.notes[b].stem
            ))),
            Some(b) => self.found(v, c, b, &mut col),
        }
        scroll("chains", [column(col).gap(6.).pad(12.)])
    }

    /// The chains from `c` to `b`, one a line, with the sentences behind their text links.
    fn found(&self, v: &Vault, c: usize, b: usize, col: &mut Vec<Node>) {
        let l = &self.links;
        let mut w = Walk {
            text: !self.fields_only,
            through_hubs: self.through_hubs,
            ..Walk::default()
        };
        if let Keep::Some(k) = &self.keep {
            w.avoid = (0..v.notes.len()).filter(|&i| !k[i]).collect();
        }
        let found = walk::chains(v, l, c, b, &w, CHAINS, CHAIN_LEN);
        let head = match found.first() {
            Some(p) => format!(
                "{} to, shortest {}:",
                plural(found.len(), "way"),
                plural(p.len() - 1, "step")
            ),
            None => "No chain to".into(),
        };
        col.push(flow([
            text(head),
            strong(chip(v, b)),
            button("clear-target", "✕").style("ghost").small().tip("Clear"),
        ]));
        if found.is_empty() {
            col.push(small(format!(
                "Nothing within {CHAIN_LEN} links{}.",
                if self.through_hubs {
                    ""
                } else {
                    ": try Through hubs, or clear Fields only and the narrowing"
                }
            )));
        }
        // A sentence is quoted under the first chain that uses it.
        let mut quoted = BTreeSet::new();
        for (k, p) in found.iter().enumerate() {
            let mut steps = vec![small(format!("{}.", k + 1)), chip(v, p[0])];
            let mut quotes = Vec::new();
            for pair in p.windows(2) {
                let h = Hop::of(l, pair[0], pair[1]);
                let arrow = text(h.arrow()).style("small").prop("italic", true);
                steps.push(arrow.when(h.text_only(), Node::muted));
                steps.push(chip(v, pair[1]));
                if h.text_only() {
                    let (from, to) = if h.fwd.iter().any(|f| f == BODY) {
                        (h.from, h.to)
                    } else {
                        (h.to, h.from)
                    };
                    if quoted.insert((from, to))
                        && let Some(q) = walk::quote(v, from, to)
                    {
                        let (from, to) = (&v.notes[from].stem, &v.notes[to].stem);
                        quotes.push(small(format!("{from} on {to}: {q}")).prop("pad-x", 18));
                    }
                }
            }
            col.push(column(std::iter::once(flow(steps)).chain(quotes)).gap(0.));
        }
    }
}

/// A heading, nearer to what it is about than to what comes before.
fn section(title: impl Into<String>) -> Node {
    column([space().height(6.), text(title).style("strong").muted()]).gap(0.)
}

/// A chip with its name in bold.
fn strong(mut chip: Node) -> Node {
    if let Some(name) = chip.children.last_mut() {
        name.props.set("strong", true);
    }
    chip
}

// Around: the picture and its legend.
impl GraphPanel {
    fn around(&self, v: &Vault, c: usize) -> Node {
        let rev = self.rev;
        let picture = canvas(
            "graph",
            at(-REACH.x, -REACH.y),
            REACH,
            [layer("links", rev), layer("notes", rev)],
        )
        .prop("focus-hover", true)
        .prop("watch-camera", true)
        .prop("min-zoom", 0.5)
        .prop("max-zoom", 6)
        .grow();
        row([self.legend(v, c), picture])
            .prop("stack-under", NARROW)
            .align("stretch")
    }

    /// Every trait round the note with its count, hidden or not; click one to hide or show it.
    fn legend(&self, v: &Vault, c: usize) -> Node {
        let linked = &self.links.adj[c];
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for &j in linked.iter().filter(|&&j| self.keeps(j)) {
            *counts.entry(first_trait(v, j)).or_default() += 1;
        }
        let total = match &self.keep {
            Keep::Some(k) => format!(
                "{} of {} linked match",
                linked.iter().filter(|&&j| k[j]).count(),
                linked.len()
            ),
            _ => format!("{} linked", linked.len()),
        };
        let entries = counts.into_iter().map(|(t, count)| {
            let off = self.hidden.contains(&t);
            row([dot(&t, 9.), text(t.as_str()).grow(), small(count.to_string())])
                .key(format!("legend:{t}"))
                .prop("clicks", true)
                .tip(if off { "Show these" } else { "Hide these" })
                .grow()
                .when(off, |n| n.prop("opacity", 0.4))
                .align("center")
                .gap(8.)
                .prop("pad-x", 4)
        });
        let means = [
            ("──", "linked by a field"),
            ("╌╌", "mentioned in the text"),
            ("─▸", "points this way"),
        ]
        .map(|(mark, what)| row([small(mark).width(18.), small(what)]).gap(8.));
        let further = if self.depth > 1 {
            "One step out"
        } else {
            "Two steps out"
        };
        flow(
            std::iter::once(small(total))
                .chain(entries)
                .chain([space().height(4.)])
                .chain(means)
                .map(|n| n.prop("min-width", 130))
                .chain([button("depth", further).style("ghost").small()]),
        )
        .width(158.)
        .pad(8.)
        .gap(2.)
        .align("start")
    }

    /// Where every note goes: the open one, the notes linked to it round a circle, and the notes
    /// one step further round a wider one.
    fn dots(&self, v: &Vault, c: usize) -> Vec<Dot> {
        let adj = &self.links.adj;
        let shown = |j: usize| self.keeps(j) && !self.hidden.contains(&first_trait(v, j));
        let on = |r: f64, a: f64| at(r * a.cos(), r * a.sin());

        let mut inner: Vec<(String, usize)> = adj[c]
            .iter()
            .filter(|&&j| shown(j))
            .map(|&j| (first_trait(v, j), j))
            .collect();
        inner.sort_by_cached_key(|(t, j)| (t.clone(), v.notes[*j].stem.to_lowercase()));

        let mut dots = vec![Dot {
            i: c,
            at: at(0., 0.),
            ring: 0,
            parent: None,
        }];
        // Each trait gets a slice of the circle in proportion to its count, with a gap between. The
        // gaps never take more than a quarter of the circle in all: a note linked to twenty kinds of
        // thing would otherwise have no room left for the notes themselves.
        let groups = inner.chunk_by(|a, b| a.0 == b.0).count() as f64;
        let gap = if groups > 1. {
            0.35f64.min(TAU * 0.25 / groups)
        } else {
            0.
        };
        let step = (TAU - gap * groups) / inner.len().max(1) as f64;
        let r = if self.depth > 1 { RADIUS * INNER } else { RADIUS };
        let mut angle = -FRAC_PI_2;
        for group in inner.chunk_by(|a, b| a.0 == b.0) {
            for &(_, i) in group {
                dots.push(Dot {
                    i,
                    at: on(r, angle + step / 2.),
                    ring: 1,
                    parent: Some(c),
                });
                angle += step;
            }
            angle += gap;
        }
        if self.depth > 1 {
            let mut seen: BTreeSet<usize> = inner.iter().map(|&(_, j)| j).chain([c]).collect();
            // In the order of the notes that lead to them, so each sits near its own.
            let mut outer: Vec<(usize, usize)> = Vec::new();
            for &(_, j) in &inner {
                outer.extend(
                    adj[j]
                        .iter()
                        .filter(|&&k| shown(k) && seen.insert(k))
                        .map(|&k| (j, k)),
                );
            }
            outer.truncate(OUTER_MAX);
            let step = TAU / outer.len().max(1) as f64;
            dots.extend(outer.into_iter().enumerate().map(|(k, (parent, i))| Dot {
                i,
                at: on(RADIUS, -FRAC_PI_2 + (k as f64 + 0.5) * step),
                ring: 2,
                parent: Some(parent),
            }));
        }
        dots
    }

    /// The lines between notes, and the names of the fields they are linked by. Pointing at a note
    /// lights its own links, and brings out those the rings don't draw: to other notes in the
    /// picture that didn't lead to it.
    fn link_shapes(&self, v: &Vault, c: usize, dots: &[Dot]) -> Vec<Shape> {
        let adj = &self.links.adj;
        let pos: BTreeMap<usize, Point> = dots.iter().map(|d| (d.i, d.at)).collect();
        let few = dots.iter().filter(|d| d.ring == 1).count() <= FIELD_LABELS_UPTO;
        // A hub's every link would bury the picture in words: then only its line to the middle.
        let busy: BTreeSet<usize> = pos
            .keys()
            .filter(|&&i| adj[i].iter().filter(|k| pos.contains_key(k)).count() > FIELD_LABELS_UPTO)
            .copied()
            .collect();

        let mut out = Vec::new();
        let mut names = Vec::new();
        let mut add = |a: usize, b: usize, ring: usize| {
            let (width, colour, opacity) = if ring == 1 {
                (1.5, "muted", 0.6)
            } else {
                (1., "border", 0.85)
            };
            let ends = [&v.notes[a].rel, &v.notes[b].rel];
            for l in self.link((a, pos[&a]), (b, pos[&b])) {
                let l = l
                    .size(width)
                    .colour(colour)
                    .prop("opacity", opacity)
                    .prop("near", keys(ends))
                    .prop("hover-colour", "text")
                    .prop("hover-size", 2.);
                out.push(if ring == 0 { l.prop("only-near", true) } else { l });
            }
            let says = |i: usize, other: usize| !busy.contains(&i) || other == c;
            let near = [(a, b), (b, a)].into_iter().filter(|&(i, other)| says(i, other));
            let near = keys(near.map(|(i, _)| &v.notes[i].rel));
            if let Some(name) = self.field_name(c, (a, pos[&a]), (b, pos[&b])) {
                let always = ring == 1 && few;
                if always || !near.is_empty() {
                    let name = name.prop("near", near);
                    names.push(if always {
                        name
                    } else {
                        name.prop("only-near", true)
                    });
                }
            }
        };
        let mut drawn = BTreeSet::new();
        for d in dots {
            if let Some(p) = d.parent {
                drawn.insert((p.min(d.i), p.max(d.i)));
                add(p, d.i, d.ring);
            }
        }
        for &a in pos.keys() {
            for &b in adj[a].iter().filter(|b| a < **b && pos.contains_key(b)) {
                if drawn.insert((a, b)) {
                    add(a, b, 0);
                }
            }
        }
        out.extend(names);
        out
    }

    /// One link's line, in one piece or two: dashed when it is only a mention in the text, with a
    /// head when only one of the two links to the other.
    fn link(&self, (a, pa): (usize, Point), (b, pb): (usize, Point)) -> Vec<Shape> {
        let stroke = |from: Point, to: Point| {
            let s = line([from, to], 1.);
            if self.links.typed(a, b) {
                s
            } else {
                s.prop("dash", true)
            }
        };
        let (from, to) = match (self.links.points(a, b), self.links.points(b, a)) {
            (true, false) => (pa, pb),
            (false, true) => (pb, pa),
            _ => return vec![stroke(pa, pb)],
        };
        // The head goes part way along, not at the dot, so the heads of many links into one note
        // don't pile up on it.
        let mid = between(from, to, 0.6);
        vec![stroke(from, mid).prop("arrow", "end"), stroke(mid, to)]
    }

    /// The fields two notes are linked by, written on the line between them: towards the far end
    /// from the note in the middle, clear of it.
    fn field_name(&self, c: usize, (a, pa): (usize, Point), (b, pb): (usize, Point)) -> Option<Shape> {
        let fields: Vec<&str> = self.links.fields(a, b).collect();
        if fields.is_empty() {
            return None;
        }
        let along = between(pa, pb, if a == c { 0.62 } else { 0.5 });
        Some(
            label(along, fields.join(", "))
                .size(9.)
                .colour("muted")
                .prop("italic", true)
                .prop("halo", true),
        )
    }

    /// The notes: a dot in the colour of its trait and a name, facing away from the middle. Names
    /// that would lie on one another show only when lit; the middle's comes first, then the inner
    /// ring's. The dots lie over the names, so that none is half covered.
    fn note_shapes(&self, v: &Vault, c: usize, dots: &[Dot]) -> Vec<Shape> {
        let shown: BTreeSet<usize> = dots.iter().map(|d| d.i).collect();
        // Two steps out, the names of a full inner ring would lie across the outer one.
        // This many times closer they have room.
        let inner = dots.iter().filter(|d| d.ring == 1).count() as f64;
        let closer = NAME_ROOM * inner / (RADIUS * INNER * TAU * self.scale);
        let mut out = Vec::new();
        let mut spots = Vec::new();
        for d in dots {
            let n = &v.notes[d.i];
            let (radius, size) = [(8., 15.), (5., 12.), (3.5, 10.)][d.ring];
            let left = d.ring > 0 && d.at.x < 0.;
            let name = label(d.at, &n.stem)
                .key(&n.rel)
                .size(size)
                .colour(if d.ring == 2 { "muted" } else { "text" })
                .prop("hover-colour", "text")
                .prop("anchor", if left { "right" } else { "left" })
                .prop("dx", if left { -radius - 4. } else { radius + 4. })
                .prop("halo", true)
                .prop("cursor", "pointer")
                .prop(if d.i == c { "strong" } else { "cull" }, true);
            if self.depth > 1 && d.ring == 1 && closer > 1. {
                let lit = name.clone().prop("only-near", true).prop("max-zoom", closer);
                out.extend([lit, name.prop("min-zoom", closer)]);
            } else {
                out.push(name);
            }

            let linked = self.links.adj[d.i].iter().filter(|k| shown.contains(k));
            let spot = circle(d.at, radius)
                .key(&n.rel)
                .fill(format!("trait:{}", first_trait(v, d.i)))
                .prop("near", keys(linked.map(|&k| &v.notes[k].rel)))
                .prop("cursor", "pointer");
            // The open note has a ring round it, and the one pointed at gets one.
            if d.i == c {
                spots.push(spot.colour("text").prop("outline", 2));
            } else {
                let ring = circle(d.at, radius).colour("text").prop("outline", 2);
                spots.extend([spot, ring.prop("near", keys([&n.rel])).prop("only-near", true)]);
            }
        }
        out.extend(spots);
        out
    }
}

/// Shapes' keys, for `near`.
fn keys<'a>(of: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    of.into_iter().cloned().collect()
}

/// The point `part` of the way from `a` to `b`.
fn between(a: Point, b: Point, part: f64) -> Point {
    at(a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part)
}

/// Where the open note is in the vault.
fn here(cx: &Cx) -> Option<usize> {
    cx.vault.index_of(&cx.note?.rel)
}
