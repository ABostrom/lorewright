//! The Who knows what panel. As a grid, claims go down and people go across, and a cell says what one holds
//! of the other. As one person, it is the world they know: what they are wrong about, what they know and
//! what never reached them, and any note as they would read it.

use lorewright_panel::*;
use lorewright_parts::{
    Narrow, UNDO, bar, beside, checkbox, count, foot, head, in_new_tab, open_note, open_options, page,
    section, side, undo, undone,
};
use serde::{Deserialize, Serialize};

use crate::grid::{self, Cell, Grid, Kind, Part, Person};
use crate::model::{Case, Holder, Knowledge, Truth};
use crate::panel::{case_colour, holder_key, truth_colour};
use crate::render::{ACCOUNT_KEYS, telling};
use crate::stance::{self, Hold};
use lorewright_core::Vault;

const ROLE: &str = "beliefs.board";
const TABLE: &str = "grid";
/// The first columns, before the people's.
const CLAIM: &str = "claim";
const TRUTH: &str = "truth";

pub fn spec() -> PanelSpec {
    PanelSpec::new(ROLE, "Who knows what", Dock::Centre, &make)
        .tip("Who believes, doubts or lies about each claim, and the world as one of them knows it")
        .icon("eye")
        .keys(&UNDO)
        .takes(Takes::new(
            "in the grid of beliefs",
            "The claims in these notes, and who holds them",
        ))
        .slots(vec![Slot::new("Everything", Dock::Centre).order(7)])
}

pub fn make(_: &Cx, saved: Saved) -> Box<dyn Panel> {
    // What another version wrote is no reason not to open.
    let kept: Kept = serde_json::from_str(&saved.own).unwrap_or_default();
    Box::new(Board {
        narrow: Narrow::new(&kept.narrow),
        kind: Kind::from_word(&kept.kind).unwrap_or_default(),
        kept,
        ..Default::default()
    })
}

/// What the panel keeps while it is shut.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// Showing the world of `who` rather than the grid.
    one: bool,
    /// Whose world, by [`holder_key`].
    who: Option<String>,
    narrow: String,
    kind: String,
    /// Also those who only hold what their group teaches.
    members: bool,
    /// Only the open note's claims.
    here: bool,
    /// People given a column though they may hold nothing.
    added: Vec<String>,
}

enum Line {
    /// The note the claims under it are in, by path.
    Note(String),
    Claim(usize),
}

#[derive(Default)]
struct Board {
    kept: Kept,
    narrow: Narrow,
    kind: Kind,
    grid: Option<Grid>,
    lines: Vec<Line>,
    people: Vec<Person>,
    /// The cell chosen: the claim's key, and a person's or one of the first columns.
    chosen: Option<(String, String)>,
    /// The note one person is shown reading, by path.
    reading: Option<String>,
    /// Goes up when the rows change.
    rev: usize,
}

fn small(t: impl Into<String>) -> Node {
    text(t).small()
}

/// A claim's marks: secret, and its truth.
fn marks(g: &Grid, ci: usize) -> Vec<Node> {
    let c = &g.k.claims[ci];
    let truth = badge(match c.truth {
        Truth::Partly => "partly true",
        t => t.word(),
    });
    let secret = c.secret().then(|| badge("secret"));
    let truth = truth.when(c.truth != Truth::Open, |b| b.colour(truth_colour(c.truth)));
    secret.into_iter().chain([truth]).collect()
}

/// Red for a lie, amber for a false belief, green for the truth, as in the Claims panel.
fn hue(cell: &Cell) -> &'static str {
    match cell.case {
        _ if cell.mixed => "danger",
        // The accent is too near the red of a lie when the two stand in one row.
        Case::Doubted => "text",
        case => case_colour(case),
    }
}

/// Beside the grid while nothing is chosen, so that choosing a cell doesn't push it out of sight.
fn legend() -> Node {
    let line = |word: Node, means: &str| row([word.width(76.), small(means).muted().grow()]);
    let says = |word: &str, colour: &str| small(word).colour(colour);
    side(
        "",
        [
            section("What the words say"),
            line(says("lies", "danger"), "Tells it, and knows it isn't so"),
            line(says("believes", "warning"), "Is wrong, and doesn't know it"),
            line(says("knows", "success"), "Is right"),
            line(says("doubts", "text"), "Isn't sure"),
            line(
                says("believes", "muted"),
                "It's open: nobody can say who is right",
            ),
            line(
                as_taught(says("believes", "warning")),
                "Has it from a faction, race or culture",
            ),
            line(says("(empty)", "muted"), "Hasn't heard it"),
        ],
    )
}

/// What somebody only holds because their group does: fainter than what is their own.
fn as_taught(said: Node) -> Node {
    said.prop("italic", true).prop("opacity", 0.75)
}

/// What a stance comes to, given the truth.
fn comes_to(cell: &Cell, truth: Truth) -> &'static str {
    if cell.mixed {
        return "Written both as believing it and as knowing it's false. Choose one.";
    }
    match (cell.case, truth) {
        (Case::Lie, _) => "A lie: it isn't so, and they know it.",
        (Case::FalseBelief, _) => "A false belief: it isn't so.",
        (Case::Truth, _) => "They're right: it is so.",
        (Case::AccidentalTruth, _) => "Meant as a lie, but it is so after all.",
        (Case::DeceptiveTruth, _) => "It is so, and told to mislead.",
        (Case::SeesThrough, _) => "They're right: it isn't so.",
        (Case::Doubted, Truth::True) => "It is so, and they don't hold it.",
        (Case::Doubted, _) => "It isn't so, and they have their doubts.",
        (Case::Partly, _) => "It is only partly so.",
        (Case::Account, _) => "Nobody has settled whether it is so.",
        (Case::Unaware, _) => "It has never reached them.",
    }
}

impl Board {
    fn grid(&mut self, v: &Vault) -> &Grid {
        self.grid.get_or_insert_with(|| Grid::of(v))
    }

    /// The person a key names, whether they hold anything or not.
    fn find(&self, v: &Vault, key: &str) -> Option<Person> {
        let g = self.grid.as_ref()?;
        let holder = match key.split_once(':')? {
            ("note", rel) => Holder::Note(v.index_of(rel)?),
            (_, name) => Holder::Name(name.to_string()),
        };
        Some(g.person(v, holder))
    }

    /// Work out the rows and columns again.
    fn renew(&mut self, cx: &Cx) {
        let v = cx.vault;
        self.rev += 1;
        self.grid(v);
        let Some(g) = &self.grid else { return };
        let here = cx.note.filter(|_| self.kept.here).map(|n| n.rel.as_str());
        let fits = self.narrow.fits(cx.schema);
        let shown = |ci: &usize| {
            let c = &g.k.claims[*ci];
            let note = &v.notes[c.note];
            let words = || {
                let held = g.holders(v, *ci).into_iter().map(|(p, _)| p.name);
                [note.stem.clone(), c.title.clone(), c.text.clone()]
                    .into_iter()
                    .chain(held)
                    // So that a kind of note narrows it too, typed or handed over.
                    .chain(note.traits.iter().cloned())
                    .collect()
            };
            here.is_none_or(|h| h == note.rel) && g.is(*ci, self.kind) && fits(note, &words)
        };
        let claims: Vec<usize> = g.in_order(v).into_iter().filter(shown).collect();
        let mut people = g.people(v, &claims, self.kept.members);
        for key in &self.kept.added {
            if let Some(p) = self.find(v, key)
                && !people.iter().any(|q| q.holder == p.holder)
            {
                people.push(p);
            }
        }
        people.sort_by_cached_key(|p| (p.name.to_lowercase(), p.holder.clone()));
        let mut lines = Vec::new();
        let mut last = None;
        for ci in claims {
            let note = g.k.claims[ci].note;
            if last.replace(note) != Some(note) {
                lines.push(Line::Note(v.notes[note].rel.clone()));
            }
            lines.push(Line::Claim(ci));
        }
        (self.lines, self.people) = (lines, people);
    }

    fn claims(&self) -> usize {
        self.lines.iter().filter(|l| matches!(l, Line::Claim(_))).count()
    }

    // ---- The grid ----

    fn bar(&self, cx: &Cx) -> Node {
        let mode = choice(
            "mode",
            if self.kept.one { "one" } else { "grid" },
            [option("grid", "Everyone"), option("one", "As one person")],
        )
        .small();
        if self.kept.one {
            return bar([
                mode,
                small("See the world as").muted(),
                self.whose(cx.vault),
                pick_note("whose", "Somebody else", "See the world as").small(),
                space().grow(),
            ]);
        }
        let kinds = Kind::ALL.iter().map(|(_, word, label)| option(*word, *label));
        bar([
            mode,
            select("kind", self.kind.word(), kinds).small().width(150.),
            self.narrow.view("narrow", "event && date > 200"),
            checkbox("here", "This note", self.kept.here).tip("Only claims in the note that is open"),
            checkbox("members", "Members too", self.kept.members)
                .tip("Also people who only hold what their group teaches"),
            pick_note("add", "Add somebody", "Give a column to")
                .icon("plus")
                .small(),
        ])
    }

    fn table(&self, v: &Vault) -> Node {
        let col = |value: &str, title: &str| {
            Node::new("column-head")
                .prop("value", value)
                .prop("text", title)
                .prop("resizable", true)
        };
        let people = self.people.iter().map(|p| {
            let key = holder_key(v, &p.holder);
            // Room for the name, and for the longest thing a cell says.
            let wide = (p.name.chars().count() as f32 * 7. + 24.).clamp(104., 200.);
            col(&key, &p.name)
                .key(format!("as\t{key}"))
                .prop("sortable", true)
                .prop("min-width", wide)
                .tip(format!("See the world as {}", p.name))
                .grow()
        });
        let chosen: Vec<String> = (self.chosen.iter())
            .flat_map(|(row, col)| vec![format!("{row}\t{col}"); 2])
            .collect();
        let [open, tab] = open_options();
        let holds = Hold::all().map(|h| option(h.word(), h.label()));
        let person = self.chosen.as_ref().is_some_and(|(_, c)| !is_first(c));
        let menu = Node::new("context-menu").key("menu").children([open, tab]);
        let menu = menu.when(person, |m| m.child(divider()).children(holds));
        Node::new("table")
            .key(TABLE)
            .prop("count", self.lines.len())
            .prop("row-height", 32)
            .prop("select", "cells")
            .prop("fills", false)
            .prop("selected", chosen)
            .prop("rev", self.rev)
            .child(col(CLAIM, "Claim").prop("grow", 2.2).prop("min-width", 220))
            .child(col(TRUTH, "Truth").width(84.))
            .children(people)
            .child(menu)
    }

    fn row(&self, line: &Line, v: &Vault) -> Option<Node> {
        let g = self.grid.as_ref()?;
        Some(match line {
            Line::Note(rel) => item(
                format!("in:{rel}"),
                [text(v.index_of(rel).map_or("", |i| &v.notes[i].stem)).style("strong")],
            )
            .prop("whole", true)
            .background("surface"),
            Line::Claim(ci) => {
                let c = &g.k.claims[*ci];
                let said = grid::title(c, v);
                let mut name = vec![text(&said).prop("lines", 1).tip(said).grow()];
                if c.secret() {
                    name.push(
                        icon("eye-off")
                            .prop("size", 13)
                            .muted()
                            .tip("Secret: only you know"),
                    );
                }
                let truth = marks(g, *ci).pop();
                let cells = self.people.iter().map(|p| {
                    let cell = g.cell(*ci, p);
                    if cell.is_unaware() && !g.has_own(*ci, &p.holder) {
                        return text("");
                    }
                    let said = small(cell.word(c.truth)).colour(hue(&cell));
                    match cell.via {
                        // Not their own: fainter, and it says whose.
                        Some(via) => as_taught(said).tip(format!("As {} teaches", v.notes[via].stem)),
                        None => said.tip(comes_to(&cell, c.truth)),
                    }
                });
                item(g.key(*ci), [row(name)].into_iter().chain(truth).chain(cells))
            }
        })
    }

    /// The claim and the person of the cell that is chosen, if both are still there.
    fn chosen(&self, v: &Vault) -> Option<(usize, Option<Person>)> {
        let (row, col) = self.chosen.as_ref()?;
        let ci = self.grid.as_ref()?.by_key(row)?;
        match is_first(col) {
            true => Some((ci, None)),
            false => Some((ci, Some(self.find(v, col)?))),
        }
    }

    /// Beside the grid: the claim that is chosen, and one person's part in it or everybody's.
    fn about(&self, v: &Vault) -> Option<Node> {
        let g = self.grid.as_ref()?;
        let (ci, person) = self.chosen(v)?;
        let c = &g.k.claims[ci];
        let from = &v.notes[c.note];
        let said = grid::title(c, v);
        let mut out = Vec::new();
        let claim = |out: &mut Vec<Node>| {
            out.push(row(marks(g, ci)).gap(6.));
            if !c.text.is_empty() && c.text != said {
                out.push(text(&c.text).prop("select", true));
            }
            out.push(
                row([
                    small("In").muted(),
                    note(&from.rel).prop("text", &*from.stem).small(),
                ])
                .gap(4.),
            );
        };
        let Some(p) = person else {
            out.push(head(&said, Some(open_note(&from.rel))));
            claim(&mut out);
            out.push(section("Who holds it"));
            let own = g.holders(v, ci);
            if own.is_empty() {
                out.push(
                    small("Nobody yet. Choose somebody's cell in this row to say what they hold.").muted(),
                );
            }
            for (p, cell) in &own {
                out.push(self.who(v, p, small(cell.word(c.truth)).colour(hue(cell))));
            }
            out.extend(self.taught(v, ci));
            return Some(side(g.key(ci), out));
        };
        let key = holder_key(v, &p.holder);
        let cell = g.cell(ci, &p);
        let open = match &p.holder {
            Holder::Note(i) => Some(open_note(&v.notes[*i].rel)),
            Holder::Name(_) => None,
        };
        out.push(head(&p.name, open));
        out.push(text(&said).style("strong"));
        claim(&mut out);
        out.push(section("What they hold"));
        out.push(small(comes_to(&cell, c.truth)).colour(hue(&cell)));
        if let Some(g) = cell.via {
            out.push(small(format!("They have it from {}.", v.notes[g].stem)).muted());
        }
        let own = g.has_own(ci, &p.holder);
        let now = match own {
            _ if cell.mixed => None,
            true => Hold::of(cell.stance),
            false => Some(Hold::Nothing),
        };
        let holds = Hold::all().map(|h| {
            button(format!("hold\t{}\t{}\t{key}", h.word(), g.key(ci)), h.label())
                .small()
                .style("ghost")
                .selected(now == Some(h))
                .when(now == Some(h), |b| b.icon("check"))
        });
        out.push(column(holds).gap(2.).align("start"));
        out.push(divider());
        out.push(
            button(format!("see\t{key}"), format!("See the world as {}", p.name))
                .small()
                .icon("eye"),
        );
        Some(side(&format!("{key} {}", g.key(ci)), out))
    }

    fn who(&self, v: &Vault, p: &Person, holds: Node) -> Node {
        let name = match &p.holder {
            Holder::Note(i) => note(&v.notes[*i].rel).prop("text", &*p.name),
            Holder::Name(_) => text(&p.name),
        };
        row([name.grow(), holds])
    }

    /// How far each group that holds a claim spreads it.
    fn taught(&self, v: &Vault, ci: usize) -> Vec<Node> {
        let Some(g) = &self.grid else { return Vec::new() };
        let mut by: std::collections::BTreeMap<usize, Vec<String>> = Default::default();
        for p in g.people(v, &[ci], true) {
            if let Some(via) = g.cell(ci, &p).via {
                by.entry(via).or_default().push(p.name);
            }
        }
        by.into_iter()
            .map(|(via, names)| {
                let some = names.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
                let more = match names.len() {
                    0..=4 => String::new(),
                    n => format!(" and {} more", n - 4),
                };
                small(format!("Through {}: {some}{more}", v.notes[via].stem)).muted()
            })
            .collect()
    }

    fn everyone(&self, cx: &Cx) -> Node {
        let v = cx.vault;
        let Some(g) = &self.grid else { return nothing("") };
        if g.k.claims.is_empty() {
            return page(
                self.bar(cx),
                nothing(
                    "No claims in this vault yet. Plain text is true, and everybody may know it. Write what is \
                     false, secret or in doubt as a [!claim] or [!truth] callout, and it shows here.",
                ),
                None,
            );
        }
        let main = match self.lines.is_empty() {
            true => nothing("No claim fits."),
            false => self.table(v),
        };
        let sum = format!(
            "{} · {}",
            count(self.claims(), "claim"),
            match self.people.len() {
                1 => "1 person or group".into(),
                n => format!("{n} people and groups"),
            }
        );
        let hints = [
            small(sum).muted(),
            small("Click a cell to see it or change it. Click a name to see the world as they do").muted(),
        ];
        page(
            self.bar(cx),
            beside(main, Some(self.about(v).unwrap_or_else(legend))),
            Some(foot(hints)),
        )
    }

    // ---- As one of them ----

    /// The drop-down of everybody who holds something.
    fn whose(&self, v: &Vault) -> Node {
        let all: Vec<usize> = (self.grid.iter()).flat_map(|g| 0..g.k.claims.len()).collect();
        let mut people = self.grid.as_ref().map_or(Vec::new(), |g| g.people(v, &all, true));
        let now = self.kept.who.as_deref().and_then(|w| self.find(v, w));
        if let Some(p) = now
            && !people.iter().any(|q| q.holder == p.holder)
        {
            people.insert(0, p);
        }
        let options = people.iter().map(|p| option(holder_key(v, &p.holder), &p.name));
        select("who", self.kept.who.clone().unwrap_or_default(), options)
            .prop("placeholder", "Choose somebody")
            .prop("search", true)
            .small()
            .width(200.)
    }

    /// What they hold of every claim, under its heading.
    fn parts(&self, v: &Vault, p: &Person) -> Vec<(Part, Vec<(usize, Cell)>)> {
        let Some(g) = &self.grid else { return Vec::new() };
        let all: Vec<(usize, Cell)> = g.in_order(v).into_iter().map(|c| (c, g.cell(c, p))).collect();
        let of = |part: Part| all.iter().copied().filter(|(_, c)| Part::of(c) == part).collect();
        Part::ALL.iter().map(|&part| (part, of(part))).collect()
    }

    fn one(&self, cx: &Cx) -> Node {
        let v = cx.vault;
        let who = self.kept.who.as_deref().and_then(|w| self.find(v, w));
        let (Some(g), Some(p)) = (&self.grid, who) else {
            return page(
                self.bar(cx),
                nothing("Choose whose eyes to see the world with."),
                None,
            );
        };
        let parts = self.parts(v, &p);
        let first = parts
            .iter()
            .filter(|(part, _)| *part != Part::Unaware)
            .flat_map(|(_, c)| c)
            .next();
        let reading = (self.reading.as_ref())
            .and_then(|r| v.index_of(r))
            .or(first.map(|(c, _)| g.k.claims[*c].note));
        let mut list = Vec::new();
        for (part, claims) in &parts {
            if claims.is_empty() {
                continue;
            }
            let rows = claims.iter().map(|(ci, cell)| {
                let c = &g.k.claims[*ci];
                let from = &v.notes[c.note].stem;
                let via = cell
                    .via
                    .map(|g| format!(", from {}", v.notes[g].stem))
                    .unwrap_or_default();
                let about = format!("{} · {from}{via}", cell.word(c.truth));
                card([text(grid::title(c, v)), small(about).colour(hue(cell))])
                    .key(format!("read\t{}\t{}", v.notes[c.note].rel, g.key(*ci)))
                    .prop("clicks", true)
                    .when(reading == Some(c.note), |d| d.prop("border", "accent"))
                    .gap(2.)
                    .pad(8.)
            });
            let title = format!("{} ({})", part.title(), claims.len());
            list.push(match part {
                Part::Unaware => group("unaware", title, rows).prop("folded", true),
                _ => column([section(&title)].into_iter().chain(rows)).gap(6.),
            });
        }
        if list.is_empty() {
            list.push(text("There are no claims in this vault, so they know it as it is written.").muted());
        }
        let groups: Vec<&str> = p.groups.iter().map(|g| v.notes[*g].stem.as_str()).collect();
        let mut told = vec![heading(3, &*p.name)];
        if !groups.is_empty() {
            told.push(small(format!("Also holds what is taught by {}", and(&groups))).muted());
        }
        told.extend(list);
        let list = scroll(&format!("holds:{}", p.name), told)
            .pad(12.)
            .gap(10.)
            .width(320.);
        let reader = match reading {
            Some(n) => self.reader(v, &p, n),
            None => nothing("Open any note to read it as they would."),
        };
        // The list is what one chooses from, so it comes first.
        let main = row([list, divider().prop("axis", "y"), reader])
            .prop("stack-under", 640)
            .align("stretch")
            .grow();
        let hint = "Everything that isn't a claim is taken as known. Open another note to read it here as they would";
        page(self.bar(cx), main, Some(foot([small(hint).muted()])))
    }

    /// A note as they would read it, and how that differs from what is so.
    fn reader(&self, v: &Vault, p: &Person, n: usize) -> Node {
        let Some(g) = &self.grid else { return nothing("") };
        let real = &v.notes[n];
        let told = telling(v, &g.k, &p.holder, n);
        let mut out = vec![row([
            small(format!("{} as {} would read it", real.stem, p.name))
                .muted()
                .grow(),
            open_note(&real.rel),
        ])];
        // What to look out for: each claim here, and what they make of it.
        let differs: Vec<Node> = (g.k.on(n).into_iter())
            .map(|ci| {
                let c = &g.k.claims[ci];
                let cell = g.cell(ci, p);
                row([
                    text(grid::title(c, v)).grow(),
                    small(cell.word(c.truth)).colour(hue(&cell)),
                ])
                .key(format!("cell\t{}\t{}", g.key(ci), holder_key(v, &p.holder)))
                .prop("clicks", true)
                .tip("Show it in the grid")
            })
            .collect();
        let fields: Vec<Node> = (told.fields.iter())
            .filter(|(f, val)| real.field(f) != Some(val.as_str()) && !ACCOUNT_KEYS.contains(&f.as_str()))
            .map(|(f, val)| {
                let said = lorewright_core::fm::list_items(val).join(", ");
                let really = real.values(f).join(", ");
                let really = if really.is_empty() {
                    "not written".into()
                } else {
                    really
                };
                small(format!("{}: {said} (really: {really})", f.replace('_', " "))).colour("warning")
            })
            .collect();
        out.push(match differs.is_empty() && fields.is_empty() {
            true => small("They read this as it is written.").muted(),
            false => card(differs.into_iter().chain(fields)).gap(6.).pad(10.),
        });
        out.push(markdown(told.body));
        scroll(&format!("reads:{} {}", p.name, real.rel), out)
            .pad(16.)
            .gap(12.)
            .grow()
    }

    // ---- What the user does ----

    fn look_as(&mut self, key: &str, cx: &Cx) {
        self.kept.who = Some(key.to_string());
        self.kept.one = true;
        // A note that says nothing in dispute is a dull place to begin: start at one they hold something of.
        let says = |rel: &String| {
            let i = cx.vault.index_of(rel);
            i.zip(self.grid.as_ref())
                .is_some_and(|(i, g)| !g.k.on(i).is_empty())
        };
        if !self.reading.as_ref().is_some_and(says) {
            self.reading = None;
        }
    }

    fn hold(&mut self, word: &str, row: &str, who: &str, cx: &mut Cx) {
        let v = cx.vault;
        let (Some(hold), Some(p)) = (Hold::from_word(word), self.find(v, who)) else {
            return;
        };
        let Some(g) = &self.grid else { return };
        let Some(ci) = g.by_key(row) else { return };
        let label = stance::undo_label(&p.name, hold, &grid::title(&g.k.claims[ci], v));
        // Their column stays, even when this was the last thing they held.
        if !self.kept.added.iter().any(|a| a == who) {
            self.kept.added.push(who.to_string());
        }
        let k: &Knowledge = &g.k;
        if let Err(why) = cx.change("hold", &label, |ops| stance::set(ops, k, ci, &p.holder, hold)) {
            cx.say_error(why);
        }
    }

    fn open_row(&self, row: &str, tab: bool, cx: &mut Cx) {
        let Some(g) = &self.grid else { return };
        if let Some(ci) = g.by_key(row) {
            cx.open_as(&cx.vault.notes[g.k.claims[ci].note].rel, tab, !tab);
        }
    }

    fn clicked(&mut self, click: &Click, cx: &mut Cx) {
        let parts: Vec<&str> = click.key.split('\t').collect();
        match parts.as_slice() {
            ["shut"] => self.chosen = None,
            ["as" | "see", who] => self.look_as(who, cx),
            ["read", rel, _] if click.count > 1 || in_new_tab(click) => {
                cx.open_as(rel, in_new_tab(click), !in_new_tab(click));
            }
            ["read", rel, _] => self.reading = Some(rel.to_string()),
            ["cell", row, who] => {
                self.kept.one = false;
                self.chosen = Some((row.to_string(), who.to_string()));
                // Whatever narrowed the grid might hide it.
                (self.kind, self.narrow, self.kept.here) = (Kind::All, Narrow::default(), false);
                if !self.kept.added.iter().any(|a| a == who) {
                    self.kept.added.push(who.to_string());
                }
                self.renew(cx);
                let is = |l: &Line| matches!(l, Line::Claim(c) if self.grid.as_ref().is_some_and(|g| g.key(*c) == *row));
                if let Some(at) = self.lines.iter().position(is) {
                    cx.reveal(TABLE, at);
                }
            }
            ["hold", word, row, who] => self.hold(word, row, who, cx),
            // Ctrl click on a cell.
            [row, _] => self.open_row(row, true, cx),
            _ => match click.key.strip_prefix("open:") {
                Some(rel) => cx.open_as(rel, in_new_tab(click), !in_new_tab(click)),
                None => cx.same(),
            },
        }
    }

    fn changed(&mut self, key: &str, value: Value, done: bool, cx: &mut Cx) {
        match (key, value) {
            ("mode", Value::Text(mode)) => {
                self.kept.one = mode == "one";
                // Whoever was chosen in the grid, or else whoever's note is open.
                let chosen = self
                    .chosen
                    .as_ref()
                    .map(|(_, c)| c.clone())
                    .filter(|c| !is_first(c));
                let open = || {
                    let i = cx.vault.index_of(&cx.note?.rel)?;
                    let g = self.grid.as_ref()?;
                    let p = g.person(cx.vault, Holder::Note(i));
                    let holds = (0..g.k.claims.len()).any(|c| !g.cell(c, &p).is_unaware());
                    holds.then(|| holder_key(cx.vault, &p.holder))
                };
                let who = self.kept.who.clone().or(chosen).or_else(open);
                if let Some(who) = who.filter(|_| self.kept.one) {
                    self.look_as(&who, cx);
                }
            }
            ("kind", Value::Text(kind)) => {
                self.kind = Kind::from_word(&kind).unwrap_or_default();
                self.renew(cx);
            }
            ("narrow", Value::Text(text)) => {
                if self.narrow.typed(text, done) {
                    self.renew(cx);
                }
            }
            ("here", Value::Flag(on)) => {
                self.kept.here = on;
                self.renew(cx);
            }
            ("members", Value::Flag(on)) => {
                self.kept.members = on;
                self.renew(cx);
            }
            ("who", Value::Text(who)) => self.look_as(&who, cx),
            ("whose", Value::Text(rel)) => self.look_as(&format!("note:{rel}"), cx),
            ("add", Value::Text(rel)) => {
                let key = format!("note:{rel}");
                if !self.kept.added.contains(&key) {
                    self.kept.added.push(key);
                }
                self.renew(cx);
            }
            ("menu", Value::Text(what)) => {
                let Some((row, who)) = self.chosen.clone() else {
                    return;
                };
                match what.as_str() {
                    "open" | "tab" => self.open_row(&row, what == "tab", cx),
                    word => self.hold(word, &row, &who, cx),
                }
            }
            _ => cx.same(),
        }
    }
}

/// Whether a column is one of the first ones, not somebody's.
fn is_first(col: &str) -> bool {
    col == CLAIM || col == TRUTH
}

/// `A`, `A and B`, `A, B and C`.
fn and(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

impl Panel for Board {
    fn view(&mut self, cx: &Cx) -> Node {
        if self.grid.is_none() {
            self.renew(cx);
        }
        match self.kept.one {
            true => self.one(cx),
            false => self.everyone(cx),
        }
    }

    fn rows(&mut self, _: &str, range: std::ops::Range<usize>, cx: &Cx) -> Vec<Node> {
        let end = range.end.min(self.lines.len());
        let lines = &self.lines[range.start.min(end)..end];
        lines.iter().filter_map(|l| self.row(l, cx.vault)).collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::VaultChanged => {
                self.grid = None;
                self.renew(cx);
            }
            Event::NoteOpened => {
                self.reading = cx.note.map(|n| n.rel.clone());
                if self.kept.here {
                    self.renew(cx);
                }
            }
            Event::Query(query) => {
                self.kept.one = false;
                (self.kind, self.kept.here) = (Kind::All, false);
                self.narrow = Narrow::new(query);
                self.renew(cx);
            }
            Event::Clicked(click) => self.clicked(&click, cx),
            Event::Selected { keys, .. } => {
                self.chosen = (keys.last())
                    .and_then(|k| k.split_once('\t'))
                    .map(|(row, col)| (row.to_string(), col.to_string()));
            }
            Event::Opened { row, .. } => match row.split_once('\t') {
                Some((row, _)) => self.open_row(row, false, cx),
                None => cx.same(),
            },
            Event::Changed { key, value, done, .. } => self.changed(&key, value, done, cx),
            Event::Command { name, .. } if name == "undo" => undo(cx),
            Event::Done {
                key, result: Ok(a), ..
            } if key == "undo" => undone(cx, &a),
            Event::Done { result: Err(why), .. } => cx.say_error(why),
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        let mut kept = self.kept.clone();
        kept.narrow = self.narrow.text().into();
        kept.kind = self.kind.word().into();
        Saved::own(serde_json::to_string(&kept).unwrap_or_default())
    }
}
