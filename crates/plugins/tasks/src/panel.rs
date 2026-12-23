//! The board: a column of cards for each status, to drag from one to the next, and the same tasks as a
//! list. A click opens a card over the board ([`crate::card`]).

use std::ops::Range;

use lorewright_core::query;
use lorewright_fields::colour_of;
use lorewright_note_block::Spec;
use lorewright_panel::{
    Cx, Dock, Event, Node, Panel, PanelSpec, Props, Saved, Slot, Takes, Value, badge, button, card, choice,
    column, divider, icon, icon_button, input, item, note, nothing, option, row, scroll, select, space, text,
};
use serde::{Deserialize, Serialize};

use crate::block::{self, InNote, LANG};
use crate::board::{Board, Card, PRIORITIES, day, due_first};
use crate::card::Draft;
use crate::write::{self, New, Spot};
use crate::{card as opened, named, names, title_case};

/// How many cards of what is done a board shows; the list has them all.
const DONE_SHOWN: usize = 15;

/// The same in a note, where a board should stay small.
const DONE_IN_NOTE: usize = 5;

/// Whose tasks to show, in the menu: nobody's yet. (A person can't be called this.)
const NOBODY: &str = "-";

pub fn spec() -> PanelSpec {
    PanelSpec::new("tasks.board", "Tasks", Dock::Centre, &|_, saved| {
        Box::new(BoardPanel {
            // What another version wrote is no reason not to open.
            kept: serde_json::from_str(&saved.own).unwrap_or_default(),
            query: saved.shared.text("query").unwrap_or_default().into(),
            block: (saved.shared.text("block"))
                .map(|text| InNote::new(text, saved.shared.text("note").map(String::from))),
            ..Default::default()
        })
    })
    .tip("What there is to do, on a board of cards")
    .icon("square-kanban")
    .slots(vec![Slot::new("Everything", Dock::Centre).order(3)])
    .block(LANG)
    .takes(Takes::new("on the task board", "The tasks among them, as cards"))
}

/// What the board keeps while it is shut, besides the query.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    list: bool,
    ready: bool,
    /// Whose tasks: everybody's when empty, or [`NOBODY`]'s.
    owner: String,
    /// The list's order, by one of [`HEADS`]; the board's own when empty.
    sort: String,
    descending: bool,
}

#[derive(Default)]
struct BoardPanel {
    /// What it shows, for a board inside a note.
    block: Option<InNote>,
    kept: Kept,
    query: String,
    /// The card that is open, by path.
    open: Option<String>,
    /// What is being typed in one of its fields.
    draft: Option<Draft>,
    /// The column a card is being added to, and the name that couldn't be used, with why.
    adding: Option<usize>,
    refused: Option<(String, String)>,
    /// The list's rows, by path, as last drawn.
    rows: Vec<String>,
    chosen: Vec<String>,
}

/// The list's columns: the field, its heading and its width.
const HEADS: [(&str, &str, f32); 6] = [
    ("status", "Status", 90.),
    ("priority", "Priority", 90.),
    ("owner", "Owner", 110.),
    ("due", "Due", 90.),
    ("about", "About", 0.),
    ("waits", "Waits for", 0.),
];

/// The colour a priority wears, for those that stand out: the same as in a table.
fn priority_colour(priority: &str) -> Option<&'static str> {
    ["urgent", "high"]
        .contains(&priority)
        .then(|| colour_of(&[], priority))
}

/// A tag's colour: any will do, as long as it is always the same.
fn tag_colour(tag: &str) -> &'static str {
    const HUES: [&str; 6] = ["#5DB8B2", "#6FB36F", "#9A8BD0", "#B98A6B", "#C77DBA", "#6C9BD2"];
    // FNV-1a, which is the same in every build.
    let sum = tag
        .to_lowercase()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325, |h: u64, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    HUES[(sum % HUES.len() as u64) as usize]
}

/// The priority and tags of a task, as labels.
pub fn labels(card: &Card) -> Vec<Node> {
    let t = &card.task;
    let priority = match (priority_colour(&t.priority), t.priority.as_str()) {
        _ if t.done => None,
        (Some(hue), p) => Some(badge(title_case(p)).colour(hue)),
        (None, "low") => Some(badge("Low").muted()),
        _ => None,
    };
    let tags = t.tags.iter().map(|tag| badge(tag).colour(tag_colour(tag)));
    priority.into_iter().chain(tags).collect()
}

/// When it is due, and in red once that is past.
pub fn due(card: &Card) -> Option<Node> {
    let t = &card.task;
    let (sign, when, hue) = match t.done {
        true => ("check", &t.finished, "muted"),
        false => ("calendar", &t.due, if card.late() { "danger" } else { "muted" }),
    };
    let tip = if t.done { "Done" } else { "Due" };
    (!when.is_empty()).then(|| sign_and(sign, day(when), hue).tip(format!("{tip} {when}")))
}

/// A small line with an icon before it.
pub fn sign_and(sign: &str, words: impl Into<String>, hue: &str) -> Node {
    row([
        icon(sign).prop("size", 12).colour(hue),
        text(words).small().colour(hue).prop("lines", 1),
    ])
    .gap(4.)
}

/// What it waits for, if anything.
pub fn waits(card: &Card) -> Option<Node> {
    let t = &card.task;
    (!t.done && !t.waiting_for.is_empty())
        .then(|| sign_and("lock", format!("Waits for {}", names(&t.waiting_for)), "muted"))
}

/// The columns to move a card to, as options of a menu.
fn moves(board: &Board, card: &Card) -> Vec<Node> {
    (board.columns.iter().enumerate())
        .map(|(i, c)| option(format!("to:{i}"), c).prop("checked", i == card.column))
        .collect()
}

impl BoardPanel {
    /// The cards to show, in the board's order, or why the query isn't one.
    fn shown<'b>(&self, board: &'b Board, cx: &Cx) -> Result<Vec<&'b Card>, String> {
        if let Some(block) = &self.block {
            return block.cards(board, cx.vault, cx.schema);
        }
        let query = match self.query.trim() {
            "" => None,
            q => Some(query::parse(q)?),
        };
        let wanted = |c: &&Card| {
            let owner = &c.task.owner;
            let theirs = match self.kept.owner.as_str() {
                "" => true,
                NOBODY => owner.is_empty(),
                who => owner.eq_ignore_ascii_case(who),
            };
            theirs
                && (!self.kept.ready || c.task.ready)
                && (query.as_ref()).is_none_or(|q| query::matches(q, &cx.vault.notes[c.index], cx.schema))
        };
        Ok(board.cards.iter().filter(wanted).collect())
    }

    fn bar(&self, board: &Board, wrong: Option<&String>) -> Node {
        let view = if self.kept.list { "list" } else { "board" };
        let mut whose = vec![option("", "Everyone"), option(NOBODY, "Nobody yet")];
        let mut owners = board.owners();
        if !["", NOBODY].contains(&self.kept.owner.as_str()) && !owners.contains(&self.kept.owner) {
            owners.push(self.kept.owner.clone());
        }
        whose.extend(owners.iter().map(|o| option(o, o)));
        row([
            choice("view", view, [option("board", "Board"), option("list", "List")]).prop("small", true),
            button("ready", "Ready to start")
                .small()
                .icon("circle-play")
                .selected(self.kept.ready)
                .tip("Only tasks in the first column that wait for nothing"),
            select("whose", &self.kept.owner, whose).prop("small", true),
            input("query", &self.query)
                .prop(
                    "placeholder",
                    "Narrow: a query, e.g. tags == art && priority == high",
                )
                .prop("small", true)
                .prop("clear", true)
                .maybe("error", wrong.cloned())
                .prop("min-width", 160)
                .grow(),
            icon_button(
                "for-note",
                "copy",
                "Copy this board as a block to paste in a note",
            )
            .small(),
            button("new", "New task").small().style("primary").icon("plus"),
        ])
        .prop("wrap", true)
        .prop("pad-x", 12)
        .prop("pad-y", 8)
    }

    /// The line over a board in a note.
    fn caption(&self, block: &InNote, cards: &[&Card]) -> Node {
        let title = match block.spec.title.as_str() {
            "" => "Tasks",
            t => t,
        };
        let open = cards.iter().filter(|c| !c.task.done).count();
        row([
            text(title).style("strong").prop("lines", 1),
            text(format!("{open} open")).small().muted().grow(),
            button("tab", "Open as tab")
                .icon("arrow-up-right")
                .style("ghost")
                .small(),
        ])
        .gap(8.)
        .prop("pad-x", 10)
        .prop("pad-y", 5)
    }

    /// A board inside a note: the columns it asks for, as tall as their cards.
    fn in_note(&self, block: &InNote, board: &Board, cx: &Cx) -> Node {
        let read = (self.shown(board, cx)).and_then(|cards| Ok((cards, block.columns(board)?)));
        let (cards, columns) = match read {
            Ok(read) => read,
            Err(why) => {
                return text(format!("This board can't be shown: {why}"))
                    .colour("warning")
                    .pad(12.);
            }
        };
        let columns = columns.into_iter().map(|at| {
            let here: Vec<&Card> = cards.iter().copied().filter(|c| c.column == at).collect();
            self.column(board, at, &here)
        });
        let columns = row(columns).align("stretch").gap(10.).pad(10.);
        column([
            self.caption(block, &cards),
            divider(),
            scroll("board", [columns]).prop("axis", "x"),
        ])
        .gap(0.)
        .prop("border", "border")
        .prop("rounded", 6)
    }

    fn column(&self, board: &Board, at: usize, cards: &[&Card]) -> Node {
        let done = at == board.last();
        let shown = match done {
            true if self.block.is_some() => DONE_IN_NOTE,
            true => DONE_SHOWN,
            false => usize::MAX,
        };
        let head = row([
            text(&board.columns[at]).style("strong").prop("lines", 1),
            space().grow(),
            text(cards.len().to_string()).small().muted(),
        ])
        .prop("pad-x", 4);
        let more = cards.len().saturating_sub(shown);
        let more = (more > 0).then(|| {
            let (key, whole) = match self.block {
                Some(_) => ("tab", "on the board"),
                None => ("all-done", "in the list"),
            };
            button(key, format!("{more} more {whole}")).style("link").small()
        });
        let faces = cards.iter().take(shown).map(|c| self.face(board, c));
        let stack = scroll(&format!("cards:{at}"), faces.chain(more))
            .gap(8.)
            .prop("fit", true);
        let foot = match (&self.adding, &self.refused) {
            (Some(to), refused) if *to == at => row([
                input(
                    format!("name:{at}"),
                    refused.as_ref().map_or("", |(typed, _)| typed),
                )
                .prop("placeholder", "What is there to do?")
                .prop("enter", true)
                .prop("focus", true)
                .maybe("error", refused.as_ref().map(|(_, why)| why.clone()))
                .grow(),
                button(format!("add:{at}"), "Add").small().prop("enter", true),
                icon_button("stop-adding", "x", "Stop adding").small(),
            ]),
            _ => row([button(format!("start-adding:{at}"), "Add a card")
                .style("ghost")
                .small()
                .icon("plus")]),
        };
        let takes = vec!["note".to_string()];
        let face = column([head, stack, foot])
            .key(format!("column:{at}"))
            .prop("accept", takes.clone())
            .prop("fit", true)
            .background("surface")
            .prop("rounded", 8)
            .pad(8.)
            .gap(8.);
        // The empty room under the cards takes one too.
        column([face])
            .key(format!("under:{at}"))
            .prop("accept", takes)
            .prop("rounded", 8)
            .prop("min-width", 220)
            .prop("max-width", 360)
            .grow()
    }

    /// A card as it lies on the board.
    fn face(&self, board: &Board, c: &Card) -> Node {
        let t = &c.task;
        let labels = labels(c);
        let labels = (!labels.is_empty()).then(|| row(labels).prop("wrap", true).gap(4.));
        let about = t
            .about
            .iter()
            .map(|n| note(n).prop("text", named(n)).small().prop("lines", 1));
        let ticks = (c.ticks.1 > 0).then(|| {
            let hue = if c.ticks.0 == c.ticks.1 {
                "success"
            } else {
                "muted"
            };
            sign_and("square-check", format!("{}/{}", c.ticks.0, c.ticks.1), hue)
        });
        let owner = (!t.owner.is_empty()).then(|| [space().grow(), badge(&t.owner).tip("Whose it is")]);
        let foot: Vec<Node> = (about.chain(ticks).chain(due(c)))
            .chain(owner.into_iter().flatten())
            .collect();
        let foot = (!foot.is_empty()).then(|| row(foot).prop("wrap", true).gap(10.));
        let name = text(&t.name).prop("lines", 4);
        let dim = t.done || !t.waiting_for.is_empty();
        card(labels.into_iter().chain([name]).chain(foot).chain(waits(c)))
            .key(format!("card:{}", t.note))
            .prop("clicks", true)
            .prop("drag", format!("note:{}", t.note))
            .prop("accept", vec!["note".to_string()])
            .background("background")
            .gap(6.)
            .when(dim, |n| n.prop("opacity", if t.done { 0.75 } else { 0.62 }))
            .child(menu(format!("menu:{}", t.note), board, c))
    }

    fn table(&mut self, cards: &[&Card]) -> Node {
        let mut cards = cards.to_vec();
        let rank = |c: &Card| PRIORITIES.iter().position(|p| *p == c.task.priority);
        let low = |s: &str| s.to_lowercase();
        match self.kept.sort.as_str() {
            "name" => cards.sort_by_key(|c| low(&c.task.name)),
            "status" => cards.sort_by_key(|c| c.column),
            "priority" => cards.sort_by_key(|c| rank(c)),
            "owner" => cards.sort_by_key(|c| (c.task.owner.is_empty(), low(&c.task.owner))),
            "due" => cards.sort_by(|a, b| due_first(&a.task.due, &b.task.due)),
            "about" => cards.sort_by_key(|c| (c.task.about.is_empty(), low(&names(&c.task.about)))),
            "waits" => cards.sort_by_key(|c| std::cmp::Reverse(c.task.waiting_for.len())),
            _ => {}
        }
        if self.kept.descending {
            cards.reverse();
        }
        self.rows = cards.iter().map(|c| c.task.note.clone()).collect();
        let head = |field: &str, label: &str| {
            Node::new("column-head")
                .key(format!("sort:{field}"))
                .prop("value", field)
                .prop("text", label)
                .prop("sortable", true)
        };
        let rest = HEADS.iter().map(|&(field, label, width)| match width {
            0. => head(field, label).prop("min-width", 100).grow(),
            w => head(field, label).width(w),
        });
        let name = head("name", "Task").prop("min-width", 200).prop("grow", 2);
        Node::new("table")
            .key("tasks")
            .prop("count", self.rows.len())
            .prop("row-height", 28)
            .prop("select", "one")
            .prop("selected", self.chosen.clone())
            .prop("sort", self.kept.sort.as_str())
            .prop("descending", self.kept.descending)
            .grow()
            .children([name].into_iter().chain(rest))
    }

    /// Add what was typed under a column.
    fn add(&mut self, name: &str, column: usize, cx: &mut Cx) {
        self.refused = None;
        if name.trim().is_empty() {
            return;
        }
        let owner = match self.kept.owner.as_str() {
            NOBODY => "",
            who => who,
        };
        let new = New {
            title: name,
            column,
            owner,
            given: match &self.block {
                Some(block) => block.given(cx.vault),
                None => block::settled(&Spec {
                    query: self.query.trim().into(),
                    ..Default::default()
                }),
            },
            ..Default::default()
        };
        let board = Board::read(cx.vault, cx.schema);
        if column >= board.columns.len() {
            self.adding = None;
            return;
        }
        let label = format!("new task: {}", name.trim());
        if let Err(why) = cx.change_here("change", &label, |ops| write::add(ops, &board, &new).map(|_| ())) {
            self.refused = Some((name.into(), why));
        }
    }

    fn dropped(&mut self, on: &str, what: &str, cx: &mut Cx) {
        let board = Board::read(cx.vault, cx.schema);
        let done = match (on.split_once(':'), board.card(what)) {
            (Some(("card", to)), _) if to == what => return,
            (Some(("card", to)), Some(moved)) => {
                let Some(under) = board.card(to) else { return };
                // One in an order of its own goes where that puts it.
                let sorted = self.block.as_ref().is_some_and(|b| b.spec.sort.is_some());
                let spot = if sorted { Spot::Usual } else { Spot::Above(to) };
                shift(cx, &board, moved, under.column, spot)
            }
            // A page dropped on a card: the task is about it.
            (Some(("card", to)), None) => opened::link(cx, to, "about", what),
            (Some(("column" | "under", at)), Some(moved)) => match at.parse() {
                Ok(at) if at < board.columns.len() => shift(cx, &board, moved, at, Spot::End),
                _ => return,
            },
            _ => Err("Drop a page on a card to say the task is about it.".into()),
        };
        if let Err(why) = done {
            cx.say_error(why);
        }
    }

    fn clicked(&mut self, key: &str, cx: &mut Cx) {
        match key.split_once(':').unwrap_or((key, "")) {
            ("ready", _) => self.kept.ready = !self.kept.ready,
            ("new", _) => {
                self.kept.list = false;
                (self.adding, self.refused) = (Some(0), None);
            }
            ("start-adding", at) => (self.adding, self.refused) = (at.parse().ok(), None),
            ("stop-adding", _) => (self.adding, self.refused) = (None, None),
            ("all-done", _) => {
                self.kept.list = true;
                (self.kept.sort, self.kept.descending) = ("status".into(), true);
            }
            ("tab", _) => {
                if let Some(block) = &self.block {
                    cx.hand("tasks.board", block.query(cx.vault));
                }
            }
            ("for-note", _) => {
                let spec = Spec {
                    query: self.asked(),
                    ..Default::default()
                };
                cx.copy(format!("```{LANG}\n{}```\n", spec.text()));
            }
            ("card", note) => (self.open, self.draft) = (Some(note.into()), None),
            ("sort", field) => {
                self.kept.descending = self.kept.sort == field && !self.kept.descending;
                self.kept.sort = field.into();
            }
            // Its input has sent the name already.
            ("add", _) => {}
            _ => match opened::clicked(key, cx) {
                opened::Then::Shut => self.open = None,
                opened::Then::Stay => {}
            },
        }
    }

    /// What the bar narrows the board to, as one query.
    fn asked(&self) -> String {
        let query = self.query.trim();
        let whose = match self.kept.owner.as_str() {
            "" | NOBODY => return query.into(),
            who => format!("owner == \"{who}\""),
        };
        match query {
            "" => whose,
            q => format!("({q}) && {whose}"),
        }
    }

    fn changed(&mut self, key: &str, value: Value, done: bool, cx: &mut Cx) {
        let words = match &value {
            Value::Text(t) => t.as_str(),
            _ => "",
        };
        match key.split_once(':').unwrap_or((key, "")) {
            ("view", _) => self.kept.list = words == "list",
            ("whose", _) => self.kept.owner = words.into(),
            ("query", _) => self.query = words.into(),
            ("name", at) => {
                if let Ok(at) = at.parse() {
                    self.add(words, at, cx);
                }
            }
            ("menu", note) => {
                if words == "open-card" {
                    (self.open, self.draft) = (Some(note.into()), None);
                } else {
                    pick(note, words, cx);
                }
            }
            ("rows-menu", _) => {
                if let Some(note) = self.chosen.last().cloned() {
                    pick(&note, words, cx);
                }
            }
            ("field", rest) => self.draft = opened::typed(rest, words, done, cx),
            _ => opened::changed(key, &value, cx),
        }
    }
}

/// What a right click on a card offers.
fn menu(key: String, board: &Board, c: &Card) -> Node {
    let priorities = PRIORITIES
        .map(|p| option(format!("priority:{p}"), title_case(p)).prop("checked", p == c.task.priority));
    Node::new("context-menu")
        .key(key)
        .child(option("open-card", "Open the card"))
        .child(option("open", "Open the note"))
        .child(divider())
        .children(moves(board, c))
        .child(divider())
        .children(priorities)
        .child(divider())
        .child(option("rename", "Rename…"))
        .child(option("delete", "Delete…").prop("danger", true))
}

/// Do what was picked from a card's menu.
fn pick(note: &str, what: &str, cx: &mut Cx) {
    let done = match what.split_once(':').unwrap_or((what, "")) {
        ("open", _) => {
            cx.open_as(note, false, true);
            Ok(())
        }
        ("to", at) => {
            let board = Board::read(cx.vault, cx.schema);
            match (board.card(note), at.parse::<usize>()) {
                (Some(card), Ok(at)) if at < board.columns.len() => shift(cx, &board, card, at, Spot::Usual),
                _ => Ok(()),
            }
        }
        ("priority", p) => cx.change("change", &format!("{}: {p}", named(note)), |ops| {
            write::prioritise(ops, note, p)
        }),
        (what @ ("rename" | "delete"), _) => {
            cx.ask(what, Props::new().with("note", note));
            Ok(())
        }
        _ => Ok(()),
    };
    if let Err(why) = done {
        cx.say_error(why);
    }
}

/// A box to tick.
pub fn checkbox(key: String, words: String, on: bool) -> Node {
    Node::new("checkbox").key(key).prop("text", words).prop("on", on)
}

/// Move a card, as one change to undo.
pub fn shift(cx: &mut Cx, board: &Board, card: &Card, to: usize, spot: Spot) -> Result<(), String> {
    let label = format!("{} to {}", card.task.name, board.columns[to]);
    cx.change("change", &label, |ops| {
        write::place(ops, board, &card.task.note, to, spot)
    })
}

impl Panel for BoardPanel {
    fn view(&mut self, cx: &Cx) -> Node {
        let board = Board::read(cx.vault, cx.schema);
        // A card that was deleted shuts.
        let open = self.open.as_ref().and_then(|n| board.card(n));
        let open = open.map(|c| opened::view(cx, &board, c, self.draft.as_ref()));
        if let Some(block) = &self.block {
            return column([self.in_note(block, &board, cx)].into_iter().chain(open));
        }
        let (cards, wrong) = match self.shown(&board, cx) {
            Ok(cards) => (cards, None),
            // A query being put right leaves the board as it is.
            Err(why) => (board.cards.iter().collect(), Some(why)),
        };
        let bar = self.bar(&board, wrong.as_ref());
        let body = if self.kept.list {
            let table = self.table(&cards);
            match cards.is_empty() {
                true => nothing("No tasks here."),
                false => table,
            }
        } else {
            let columns = (0..board.columns.len()).map(|at| {
                let here: Vec<&Card> = cards.iter().copied().filter(|c| c.column == at).collect();
                self.column(&board, at, &here)
            });
            scroll(
                "board",
                [row(columns).align("stretch").gap(10.).prop("pad-x", 12).grow()],
            )
            .prop("axis", "x")
            .grow()
        };
        column([bar, body].into_iter().chain(open))
            .gap(0.)
            .grow()
            .prop("pad-y", 2)
    }

    fn rows(&mut self, _: &str, range: Range<usize>, cx: &Cx) -> Vec<Node> {
        let board = Board::read(cx.vault, cx.schema);
        let cell = |t: &str| text(t).prop("lines", 1);
        let some = self.rows.iter().skip(range.start).take(range.len());
        some.filter_map(|n| board.card(n))
            .map(|c| {
                let t = &c.task;
                let label = |t: &str, hue: &str| row([badge(t).colour(hue)]);
                let when = cell(&day(&t.due)).colour(if c.late() { "danger" } else { "text" });
                let name = cell(&t.name).when(t.done, Node::muted);
                item(
                    format!("row:{}", t.note),
                    [
                        name,
                        label(&t.status, colour_of(&board.columns, &t.status)),
                        label(&title_case(&t.priority), colour_of(&[], &t.priority)),
                        cell(&t.owner),
                        when,
                        cell(&names(&t.about)),
                        cell(&names(&t.waiting_for)).muted(),
                        menu(format!("menu:{}", t.note), &board, c),
                    ],
                )
                .prop("drag", format!("note:{}", t.note))
            })
            .collect()
    }

    fn keys(&mut self, _: &str, range: Range<usize>, _: &Cx) -> Vec<String> {
        let some = self.rows.iter().skip(range.start).take(range.len());
        some.map(|n| format!("row:{n}")).collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Clicked(click) => self.clicked(&click.key, cx),
            Event::Changed { key, value, done, .. } => self.changed(&key, value, done, cx),
            Event::Selected { keys, .. } => self.chosen = keys,
            Event::Opened { row, .. } => {
                (self.open, self.draft) = (row.strip_prefix("row:").map(String::from), None);
            }
            Event::Dropped(drop) => {
                for what in drop.items.iter().filter_map(|i| i.strip_prefix("note:")).take(1) {
                    self.dropped(&drop.key, what, cx);
                }
            }
            Event::Dismissed { key, .. } if key == opened::KEY => self.open = None,
            Event::Query(query) | Event::View { query, .. } => self.query = query,
            Event::Done { result: Err(why), .. } => cx.say_error(why),
            Event::Started | Event::VaultChanged | Event::SettingsChanged => {}
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        let own = serde_json::to_string(&self.kept).unwrap_or_default();
        Saved::own(own).with(Props::new().with("query", self.query.as_str()))
    }
}
