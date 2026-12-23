//! The Whiteboard panel: the board, and beside it what is chosen on it. Every change is written to the
//! board's file as one step the user can undo, on the file as it is by then.

use std::time::Duration;

use lorewright_core::Vault;
use lorewright_core::ops::Ops;
use lorewright_core::vault::name_problem;
use lorewright_panel::{
    Camera, Click, Cx, Dock, Drag, Event, Node, Panel, PanelSpec, Point, Request, Saved, Shape, Slot, Value,
    at, button, canvas, column, dialog, divider, icon_button, layer, menu, nothing, option, pick_note, row,
    select, space, text,
};
use lorewright_parts::{
    UNDO, as_tab, bar, beside, block as framed, cant_show, caption, count, foot, in_a_note, in_new_tab, page,
    under, undo, undone,
};
use serde::{Deserialize, Serialize};

use crate::block::{InNote, LANG, extent};
use crate::canvas::{Board, Heads, Kind, Rect, Side};
use crate::draw::{Drawn, Hit, Moving, Scene, hit};
use crate::files::{self, Leads, leads};
use crate::side::{self, Form};
use crate::{CARD, GROUP, NOTE};

const ROLE: &str = "whiteboard.board";
/// Cards are put on whole tens, so that they line up.
const GRID: f64 = 10.;
/// How far from the edge a card is brought in from under the side.
const EDGE: f64 = 16.;
/// How wide the side is, and how narrow a panel has it underneath.
const SIDE: f64 = 310.;
const NARROW: f64 = 640.;
/// As long as a double click takes.
const TWO_CLICKS: Duration = Duration::from_millis(350);
const LEAST: (f64, f64) = (60., 40.);

pub fn spec() -> PanelSpec {
    PanelSpec::new(ROLE, "Whiteboard", Dock::Centre, &|_, saved| {
        Box::new(Whiteboard {
            // What another version wrote is no reason not to open.
            kept: serde_json::from_str(&saved.own).unwrap_or_default(),
            block: saved.shared.text("block").map(InNote::new),
            ..Default::default()
        })
    })
    .tip("A free canvas for notes, cards and arrows")
    .icon("presentation")
    .block(LANG)
    .slots(vec![Slot::new("Everything", Dock::Centre).order(6)])
    .keys(&[
        UNDO[0],
        UNDO[1],
        ("delete", "remove"),
        ("backspace", "remove"),
        ("escape", "let-go"),
        ("ctrl-a", "all"),
        ("cmd-a", "all"),
    ])
}

/// What the panel keeps while it is shut.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// The board on show, by path.
    board: Option<String>,
    /// Dragging bare canvas chooses what is in the box, and doesn't move the board.
    boxes: bool,
}

/// The board on show.
struct Open {
    path: String,
    /// The file as it was last read or written.
    text: String,
    board: Board,
}

#[derive(Default)]
struct Whiteboard {
    /// The block it stands in for, when it is in a note.
    block: Option<InNote>,
    /// How much of the board a note shows while something is dragged: what is under the pointer stays there.
    held: Option<Rect>,
    kept: Kept,
    all: Vec<String>,
    open: Option<Open>,
    /// Why the board isn't on show.
    trouble: Option<String>,
    /// The ids of the cards and arrows chosen.
    chosen: Vec<String>,
    moving: Moving,
    drawn: Option<Drawn>,
    /// Goes up when the cards change, and when the arrows do: they follow a card while it is dragged.
    rev: u64,
    arrows_rev: u64,
    /// What is on screen, in the board's units. New cards go in the middle of it.
    seen: Option<Rect>,
    /// How many pixels one unit of the board takes.
    zoom: f64,
    /// The side is to open, but not until a second click could have come: it would land on the side.
    waits: bool,
    /// The side has just opened, maybe over the card it is about.
    opened: bool,
    form: Option<Form>,
    wrong: Option<String>,
    /// The board is about to be deleted, if they say so.
    deleting: bool,
    /// What was sent to be written, until it is; and what to call the change that waits behind it.
    sent: Option<String>,
    next: Option<String>,
    /// Typing that isn't in the file yet.
    typed: bool,
    /// The board to show once this one is written.
    then: Option<String>,
}

fn snap(n: f64) -> f64 {
    (n / GRID).round() * GRID
}

fn moved(r: Rect, by: (f64, f64)) -> Rect {
    Rect::new(snap(r.x + by.0), snap(r.y + by.1), r.w, r.h)
}

impl Whiteboard {
    /// The key of the canvas: one for each board, so that each stays where it was left.
    fn key(&self) -> String {
        format!("board:{}", self.open.as_ref().map_or("", |o| &o.path))
    }

    fn redraw(&mut self) {
        self.rev += 1;
        self.arrows_rev += 1;
    }

    /// Whether the board here is ahead of its file.
    fn ahead(&self) -> bool {
        self.sent.is_some() || self.next.is_some() || self.typed
    }

    /// Read the boards there are, and the one on show if its file isn't as it was.
    fn renew(&mut self, vault: &Vault) {
        self.all = files::boards(vault);
        // The notes on the cards may have changed.
        self.redraw();
        if self.ahead() {
            return;
        }
        if let Some(block) = &self.block {
            match block.find(vault) {
                Ok(path) => self.show(vault, Some(path)),
                Err(why) => {
                    self.show(vault, None);
                    self.trouble = Some(why);
                }
            }
            return;
        }
        let there = |p: &String| self.all.contains(p);
        let path = (self.kept.board.clone().filter(there)).or_else(|| self.all.first().cloned());
        self.show(vault, path);
    }

    fn show(&mut self, vault: &Vault, path: Option<String>) {
        self.kept.board = path.clone();
        self.trouble = None;
        let Some(path) = path else {
            self.open = None;
            self.chosen.clear();
            return;
        };
        let text = vault.read_file(&path).unwrap_or_default();
        if self
            .open
            .as_ref()
            .is_some_and(|o| o.path == path && o.text == text)
        {
            return;
        }
        match files::read(vault, &path) {
            Ok((text, board)) => {
                self.chosen
                    .retain(|id| board.node(id).is_some() || board.edge(id).is_some());
                self.open = Some(Open { path, text, board });
            }
            Err(why) => {
                // Never written over: there may be work in it.
                self.open = None;
                self.chosen.clear();
                self.trouble = Some(why);
            }
        }
        self.moving = Moving::default();
        self.drawn = None;
        self.redraw();
    }

    /// Go to another board, once this one is written.
    fn go_to(&mut self, path: String, cx: &mut Cx) {
        self.finish_typing(cx);
        self.form = None;
        if self.ahead() {
            self.then = Some(path);
            return;
        }
        self.chosen.clear();
        self.show(cx.vault, Some(path));
    }

    /// Change the board and write it. Gives back what `f` does, and None without a board.
    fn edit<T>(&mut self, label: &str, cx: &mut Cx, f: impl FnOnce(&mut Board) -> T) -> Option<T> {
        self.finish_typing(cx);
        if !self.ahead() {
            // Somebody else may have changed the file since.
            let path = self.open.as_ref()?.path.clone();
            self.show(cx.vault, Some(path));
        }
        let out = f(&mut self.open.as_mut()?.board);
        self.redraw();
        self.write(label, cx);
        Some(out)
    }

    fn write(&mut self, label: &str, cx: &mut Cx) {
        let Some(open) = &mut self.open else { return };
        if self.sent.is_some() {
            // One at a time, or the second would be a change to a file the first hasn't written yet.
            self.next = Some(label.into());
            return;
        }
        files::mend(cx.vault, &mut open.board);
        let now = open.board.write();
        if now == open.text {
            return;
        }
        let label = format!("{}: {label}", files::name(&open.path));
        let asked = cx.change_here("save", &label, |ops| {
            ops.tx_mut().write(&open.path, now.clone());
            Ok(())
        });
        match asked {
            Ok(()) => self.sent = Some(now),
            Err(why) => cx.say_error(why),
        }
    }

    /// A change was written, or wasn't.
    fn written(&mut self, result: Result<(), String>, cx: &mut Cx) {
        let sent = self.sent.take();
        if let Err(why) = result {
            // Back to what the file has.
            (self.next, self.typed) = (None, false);
            if let Some(open) = &mut self.open {
                open.text.clear();
            }
            cx.say_error(why);
        } else if let (Some(open), Some(sent)) = (&mut self.open, sent) {
            open.text = sent;
        }
        if let Some(label) = self.next.take() {
            self.write(&label, cx);
        }
        if self.ahead() {
            return;
        }
        match self.then.take() {
            Some(path) => {
                self.chosen.clear();
                self.show(cx.vault, Some(path));
            }
            None => self.renew(cx.vault),
        }
    }

    /// Write what has been typed, as one change.
    fn finish_typing(&mut self, cx: &mut Cx) {
        if std::mem::take(&mut self.typed) {
            self.write("words", cx);
        }
    }

    /// What was typed in one of the boxes at the side, shown on the board as it is typed.
    fn type_in(&mut self, what: &str, id: &str, said: &str, done: bool, cx: &mut Cx) {
        if let Some(open) = &mut self.open {
            let of = match open.board.nodes.iter().any(|n| n.id() == id) {
                true => open.board.node_mut(id),
                false => open.board.edge_mut(id),
            };
            if let Some(of) = of
                && of.text(what) != said
            {
                match what {
                    // A card of text has its text, even an empty one.
                    "text" | "url" => of.set(what, said),
                    _ => of.say(what, said),
                }
                self.typed = true;
                self.redraw();
            }
        }
        if done {
            self.finish_typing(cx);
        }
    }

    fn choose(&mut self, ids: Vec<String>) {
        if self.chosen != ids {
            self.opened = self.chosen.is_empty() && !ids.is_empty() && self.form.is_none();
            self.chosen = ids;
            self.redraw();
        }
    }

    /// Put a card on the board and choose it. `at` is its middle; without it, it goes to the middle of what is on
    /// screen, or beside what is there.
    fn add(&mut self, type_: &'static str, what: &str, size: (f64, f64), at: Option<Point>, cx: &mut Cx) {
        let middle = at.unwrap_or(self.middle());
        let (x, y) = (snap(middle.x - size.0 / 2.), snap(middle.y - size.1 / 2.));
        let r = Rect::new(x, y, size.0, size.1);
        let label = if type_ == "group" { "new group" } else { "new card" };
        let in_note = self.block.is_some();
        let id = self.edit(label, cx, |b| {
            // Wider, all of a board in a note would be smaller.
            if in_note
                && at.is_none()
                && let Some(all) = b.bounds()
            {
                return b.add(type_, what, Rect::new(all.x, all.bottom() + 20., size.0, size.1));
            }
            let r = if at.is_some() || type_ == "group" {
                r
            } else {
                b.room(r)
            };
            b.add(type_, what, r)
        });
        if let Some(id) = id {
            match type_ {
                "text" => cx.focus(&format!("text:{id}")),
                "group" => cx.focus(&format!("label:{id}")),
                _ => {}
            }
            self.show_card(&id, cx);
            self.choose(vec![id]);
        }
    }

    /// Notes, side by side from a point.
    fn add_notes(&mut self, notes: &[String], at: Option<Point>, cx: &mut Cx) {
        let vault = cx.vault;
        let Some(open) = &self.open else { return };
        let paths: Vec<String> = notes
            .iter()
            .map(|n| files::path_for(vault, &open.board, n))
            .collect();
        let from = at.unwrap_or(self.middle());
        let across = (paths.len() as f64).sqrt().ceil().max(1.) as usize;
        let ids = self.edit("notes", cx, |b| {
            let place = |i: usize| {
                let (column, line) = ((i % across) as f64, (i / across) as f64);
                Rect::new(
                    snap(from.x - NOTE.0 / 2. + column * (NOTE.0 + 20.)),
                    snap(from.y - NOTE.1 / 2. + line * (NOTE.1 + 20.)),
                    NOTE.0,
                    NOTE.1,
                )
            };
            let mut ids = Vec::new();
            for (i, p) in paths.iter().enumerate() {
                // One dropped goes where it was let go.
                let r = if at.is_some() && paths.len() == 1 {
                    place(i)
                } else {
                    b.room(place(i))
                };
                ids.push(b.add("file", p, r));
            }
            ids
        });
        self.choose(ids.unwrap_or_default());
    }

    fn middle(&self) -> Point {
        let all = || self.open.as_ref().map(|o| extent(&o.board));
        let r = self.seen.or_else(all).unwrap_or_default();
        at(r.x + r.w / 2., r.y + r.h / 2.)
    }

    /// Bring a card into view, if it isn't there.
    fn show_card(&self, id: &str, cx: &mut Cx) {
        // A note has all of it on show.
        if self.block.is_some() {
            return;
        }
        if let Some(n) = self.open.as_ref().and_then(|o| o.board.node(id)) {
            let r = n.rect();
            if self.seen.is_some_and(|s| s.holds(&r)) {
                return;
            }
            cx.show(&self.key(), vec![at(r.x, r.y), at(r.right(), r.bottom())]);
        }
    }

    fn remove(&mut self, cx: &mut Cx) {
        let ids = std::mem::take(&mut self.chosen);
        if !ids.is_empty() {
            self.edit("taken off", cx, |b| b.remove(&ids));
        }
    }

    /// A group round what is chosen, or an empty one.
    fn group(&mut self, cx: &mut Cx) {
        let chosen = |o: &Open| {
            let rects = self.chosen.iter().filter_map(|id| o.board.node(id));
            Rect::around(rects.map(|n| n.rect()))
        };
        let Some(r) = self.open.as_ref().and_then(chosen) else {
            return self.add("group", "", GROUP, None, cx);
        };
        // Room for its name at the top.
        let r = Rect::new(r.x - 20., r.y - 40., r.w + 40., r.h + 60.);
        if let Some(id) = self.edit("new group", cx, |b| b.add("group", "", r)) {
            cx.focus(&format!("label:{id}"));
            self.choose(vec![id]);
        }
    }

    /// Open what a card is of.
    fn open_card(&mut self, id: &str, tab: bool, cx: &mut Cx) {
        let Some(n) = self.open.as_ref().and_then(|o| o.board.node(id)) else {
            return;
        };
        match n.kind() {
            Kind::File(f, _) => match leads(cx.vault, f) {
                Leads::Note(i) => {
                    let rel = cx.vault.notes[i].rel.clone();
                    cx.open_as(&rel, tab, !tab);
                }
                Leads::File(path) => cx.request(Request::OpenFile(path)),
                Leads::Nowhere => cx.say(format!("{f} isn't in the vault")),
            },
            Kind::Link(url) => cx.request(Request::OpenUrl(url.into())),
            Kind::Text(_) => cx.focus(&format!("text:{id}")),
            Kind::Group(_) => cx.focus(&format!("label:{id}")),
            Kind::Other(_) => {}
        }
    }

    /// Make a note of a card's text, and have the card show it.
    fn make_note(&mut self, cx: &mut Cx) {
        self.finish_typing(cx);
        let [id] = self.chosen.as_slice() else { return };
        let id = id.clone();
        let Some(open) = &self.open else { return };
        let Some(n) = open.board.node(&id) else { return };
        let Kind::Text(said) = n.kind() else { return };
        if self.ahead() {
            return cx.say("The board is still being written. Try again in a moment.");
        }
        let (name, rest) = named(said);
        if let Some(why) = name_problem(&name) {
            return cx.say_error(why);
        }
        let mut board = open.board.clone();
        let path = open.path.clone();
        let vault = cx.vault;
        let mut now = String::new();
        let done = cx.change_here("save", &format!("{name}, from a card"), |ops: &mut Ops| {
            let note = ops.create(&[], &name, "", &[])?;
            if !rest.is_empty() {
                ops.set_body(&note, &format!("# {name}\n\n{rest}\n"))?;
            }
            let file = files::path_for(vault, &board, &note);
            if let Some(n) = board.node_mut(&id) {
                n.say("text", "");
                n.set("type", "file");
                n.set("file", file);
                let r = n.rect();
                n.put(Rect::new(r.x, r.y, r.w, r.h.max(NOTE.1)));
            }
            now = board.write();
            ops.tx_mut().write(&path, now.clone());
            Ok(())
        });
        match done {
            Ok(()) => {
                self.sent = Some(now);
                if let Some(open) = &mut self.open {
                    open.board = board;
                }
                self.redraw();
            }
            Err(why) => cx.say_error(why),
        }
    }

    /// Start a board or give this one another name.
    fn name(&mut self, cx: &mut Cx) {
        let Some(form) = self.form.clone() else { return };
        let (Form::New { name } | Form::Rename { name }) = &form;
        let to = match files::new_path(cx.vault, name) {
            Ok(to) => to,
            Err(why) => {
                self.wrong = Some(why);
                return;
            }
        };
        self.finish_typing(cx);
        if self.ahead() {
            return cx.say("The board is still being written. Try again in a moment.");
        }
        let vault = cx.vault;
        let (label, path) = match (&form, &self.open) {
            (Form::Rename { .. }, Some(open)) => {
                // It stays in its folder.
                let file = to.rsplit('/').next().unwrap_or(&to);
                let to = match open.path.rsplit_once('/') {
                    Some((folder, _)) => format!("{folder}/{file}"),
                    None => file.to_string(),
                };
                (format!("{} is now {}", files::name(&open.path), name.trim()), to)
            }
            _ => (format!("new board: {}", name.trim()), to),
        };
        let from = match &form {
            Form::Rename { .. } => self.open.as_ref().map(|o| (o.path.clone(), o.board.write())),
            Form::New { .. } => None,
        };
        let asked = cx.change_here("named", &label, |ops| {
            match &from {
                Some((old, text)) => files::rename(vault, ops, old, &path, text),
                None => ops.tx_mut().write(&path, Board::default().write()),
            }
            Ok(())
        });
        match asked {
            Ok(()) => self.then = Some(path),
            Err(why) => self.wrong = Some(why),
        }
    }

    fn delete(&mut self, cx: &mut Cx) {
        self.deleting = false;
        let Some(open) = &self.open else { return };
        let label = format!("delete the board {}", files::name(&open.path));
        let asked = cx.change_here("deleted", &label, |ops| {
            ops.tx_mut().delete(&open.path);
            Ok(())
        });
        if let Err(why) = asked {
            cx.say_error(why);
        }
    }

    fn clicked(&mut self, click: &Click, cx: &mut Cx) {
        if click.key == self.key() {
            return self.on_board(click, cx);
        }
        let one = self.chosen.first().cloned().unwrap_or_default();
        match click.key.split_once(':').unwrap_or((&click.key, "")) {
            ("new", _) => {
                self.finish_typing(cx);
                self.wrong = None;
                self.form = Some(Form::New { name: String::new() });
                cx.focus("form:name");
            }
            ("cancel", _) => self.form = None,
            ("name", _) => self.name(cx),
            ("card", _) => self.add("text", "", CARD, None, cx),
            ("add-group", _) => self.group_at_middle(cx),
            ("group", _) => self.group(cx),
            ("boxes", _) => self.kept.boxes = !self.kept.boxes,
            ("tab", _) => {
                self.finish_typing(cx);
                if let Some(open) = &self.open {
                    cx.hand(ROLE, open.path.clone());
                }
            }
            ("shut", _) => {
                self.finish_typing(cx);
                self.choose(Vec::new());
            }
            ("open", _) => self.open_card(&one, in_new_tab(click), cx),
            ("into-note", _) => self.make_note(cx),
            ("remove", _) => self.remove(cx),
            ("cut", id) => {
                self.edit("arrow taken off", cx, |b| b.remove(&[id.into()]));
            }
            ("go", rest) => {
                let id = rest.rsplit(':').next().unwrap_or_default().to_string();
                self.finish_typing(cx);
                self.show_card(&id, cx);
                self.choose(vec![id]);
            }
            ("join", id) => self.join_linked(&one, id, cx),
            ("turn", _) => {
                self.edit("arrow turned", cx, |b| {
                    if let Some(e) = b.edge_mut(&one) {
                        for (a, b) in [("fromNode", "toNode"), ("fromSide", "toSide")] {
                            let (was, now) = (e.text(a).to_string(), e.text(b).to_string());
                            e.say(a, &now);
                            e.say(b, &was);
                        }
                    }
                });
            }
            ("colour", to) => {
                let ids = self.chosen.clone();
                self.edit("colour", cx, |b| {
                    for id in &ids {
                        if let Some(n) = b.node_mut(id) {
                            n.say("color", to);
                        } else if let Some(e) = b.edge_mut(id) {
                            e.say("color", to);
                        }
                    }
                });
            }
            ("keep", _) => self.deleting = false,
            ("delete", _) => self.delete(cx),
            _ => cx.same(),
        }
    }

    fn group_at_middle(&mut self, cx: &mut Cx) {
        if self.chosen.len() > 1 {
            self.group(cx);
        } else {
            self.add("group", "", GROUP, None, cx);
        }
    }

    /// An arrow the way the link goes.
    fn join_linked(&mut self, from: &str, to: &str, cx: &mut Cx) {
        let Some(open) = &self.open else { return };
        let Some(n) = open.board.node(from) else { return };
        let back = (side::linked(cx.vault, &open.board, n).iter()).any(|(o, back)| o.id() == to && *back);
        let (a, b) = if back { (to, from) } else { (from, to) };
        self.edit("new arrow", cx, |board| board.join(a, b, None));
    }

    /// Whether the side would open where a click was.
    fn under_side(&self, at: Point) -> bool {
        self.seen
            .is_some_and(|s| s.w * self.zoom < NARROW || at.x > s.right() - SIDE / self.zoom)
    }

    fn on_board(&mut self, click: &Click, cx: &mut Cx) {
        let shut = self.chosen.is_empty() && self.form.is_none();
        self.click_board(click, cx);
        if shut && !self.chosen.is_empty() && click.count == 1 && self.under_side(click.at) {
            self.waits = true;
            cx.after("side", TWO_CLICKS);
        }
    }

    fn click_board(&mut self, click: &Click, cx: &mut Cx) {
        self.finish_typing(cx);
        self.form = None;
        let id = match hit(&click.shape) {
            Hit::Card(id) | Hit::Edge(id) => id.to_string(),
            Hit::Port(_) | Hit::Size => return,
            Hit::Nothing => {
                if click.count == 2 && !click.right {
                    self.add("text", "", CARD, Some(click.at), cx);
                } else if !click.mods.shift {
                    self.choose(Vec::new());
                }
                return;
            }
        };
        let is_card = matches!(hit(&click.shape), Hit::Card(_));
        if click.right {
            if !self.chosen.contains(&id) {
                self.choose(vec![id]);
            }
        } else if in_new_tab(click) {
            self.open_card(&id, true, cx);
        } else if click.count == 2 && is_card {
            self.choose(vec![id.clone()]);
            self.open_card(&id, false, cx);
        } else if click.count == 2 {
            self.choose(vec![id.clone()]);
            cx.focus(&format!("label:{id}"));
        } else if click.mods.shift {
            let mut ids = self.chosen.clone();
            match ids.iter().position(|c| *c == id) {
                Some(i) => {
                    ids.remove(i);
                }
                None => ids.push(id),
            }
            self.choose(ids);
        } else {
            self.choose(vec![id]);
        }
    }

    fn dragged(&mut self, d: &Drag, cx: &mut Cx) {
        let by = (d.to.x - d.from.x, d.to.y - d.from.y);
        self.held = match (&self.open, d.ended) {
            (Some(open), false) => self.held.or_else(|| Some(extent(&open.board))),
            _ => None,
        };
        match hit(&d.shape) {
            Hit::Card(id) => {
                let Some(open) = &self.open else { return };
                let one = [id.to_string()];
                let on = self.chosen.contains(&one[0]);
                let ids = open.board.with_contents(if on { &self.chosen } else { &one });
                if !d.ended {
                    // Lorewright moves the cards; the arrows are drawn again after them.
                    self.moving = Moving { ids, by };
                    self.arrows_rev += 1;
                    return;
                }
                let from = open.board.node(id).map(|n| n.rect()).unwrap_or_default();
                self.moving = Moving::default();
                self.redraw();
                if by == (0., 0.) {
                    return;
                }
                // What is dragged goes to a whole ten, and the rest by as much.
                let to = moved(from, by);
                let by = (to.x - from.x, to.y - from.y);
                self.edit("moved", cx, |b| {
                    for id in &ids {
                        if let Some(n) = b.node_mut(id) {
                            let r = n.rect();
                            n.put(Rect::new(r.x + by.0, r.y + by.1, r.w, r.h));
                        }
                    }
                });
            }
            Hit::Size => {
                let [id] = self.chosen.as_slice() else { return };
                let id = id.clone();
                let size = |r: Rect| {
                    let (w, h) = (snap(d.to.x - r.x), snap(d.to.y - r.y));
                    Rect::new(r.x, r.y, w.max(LEAST.0), h.max(LEAST.1))
                };
                if d.ended {
                    let was = (d.from.x, d.from.y);
                    self.edit("size", cx, |b| {
                        if let Some(n) = b.node_mut(&id) {
                            let r = n.rect();
                            // Let go of by Escape, it is as it was.
                            let back = Rect::new(r.x, r.y, was.0 - r.x, was.1 - r.y);
                            n.put(if by == (0., 0.) { back } else { size(r) });
                        }
                    });
                } else if let Some(n) = self.open.as_mut().and_then(|o| o.board.node_mut(&id)) {
                    n.put(size(n.rect()));
                    self.redraw();
                }
            }
            Hit::Port(side) => self.draw_arrow(side, d, by, cx),
            _ => cx.same(),
        }
    }

    fn draw_arrow(&mut self, side: Side, d: &Drag, by: (f64, f64), cx: &mut Cx) {
        let [from] = self.chosen.as_slice() else { return };
        let from = from.clone();
        let Some(open) = &self.open else { return };
        if !d.ended {
            self.drawn = Some(Drawn { from, side, to: d.to });
            self.arrows_rev += 1;
            return;
        }
        self.drawn = None;
        self.rev += 1;
        self.arrows_rev += 1;
        if by.0.hypot(by.1) < 20. {
            return;
        }
        let on = |n: &&crate::canvas::Obj| n.rect().has(d.to.x, d.to.y);
        let card = open.board.cards().filter(on).last();
        let onto = card.or_else(|| {
            // The smallest group, and not the one the card is in.
            let mut groups: Vec<_> = (open.board.groups().filter(on))
                .filter(|g| g.id() != from && !open.board.inside(g.id()).contains(&from.as_str()))
                .collect();
            groups.sort_by(|a, b| a.rect().w.total_cmp(&b.rect().w));
            groups.into_iter().next()
        });
        match onto.map(|n| n.id().to_string()) {
            Some(to) => {
                let id = self.edit("new arrow", cx, |b| b.join(&from, &to, Some(side)));
                if let Some(Some(id)) = id {
                    cx.focus(&format!("label:{id}"));
                    self.choose(vec![id]);
                }
            }
            // Let go of over nothing, it leads to a new card there.
            None => {
                let (out, (w, h)) = (side.out(), CARD);
                let r = Rect::new(
                    snap(d.to.x - w / 2. + out.0 * w / 2.),
                    snap(d.to.y - h / 2. + out.1 * h / 2.),
                    w,
                    h,
                );
                let id = self.edit("new card", cx, |b| {
                    let id = b.add("text", "", r);
                    b.join(&from, &id, Some(side));
                    id
                });
                if let Some(id) = id {
                    cx.focus(&format!("text:{id}"));
                    self.choose(vec![id]);
                }
            }
        }
    }

    fn bar(&self) -> Node {
        let on = self.open.as_ref().map_or("", |o| o.path.as_str());
        // A folder is said where two boards have one name.
        let twice = |p: &String| {
            self.all
                .iter()
                .filter(|o| files::name(o) == files::name(p))
                .count()
                > 1
        };
        let boards = self.all.iter().map(|p| {
            let name = if twice(p) {
                p.trim_end_matches(files::EXTENSION)
            } else {
                files::name(p)
            };
            option(p, name)
        });
        let ready = self.open.is_some();
        let mut out = vec![
            select("board", on, boards)
                .prop("small", true)
                .prop("placeholder", "Choose a board")
                .prop("search", self.all.len() > 8)
                .prop("min-width", 180),
            menu(
                "more",
                "",
                [
                    option("rename", "Rename the board"),
                    option("delete", "Delete the board").prop("danger", true),
                ],
            )
            .icon("ellipsis")
            .small()
            .style("ghost")
            .tip("More for this board")
            .disabled(!ready),
            button("new", "New board").small().icon("plus"),
            space().grow(),
        ];
        if ready {
            out.extend([
                icon_button(
                    "boxes",
                    "square-dashed-mouse-pointer",
                    "Drag a box to choose several cards. Shift click adds one",
                )
                .small()
                .selected(self.kept.boxes),
                button("add-group", "Group").small().icon("group"),
                pick_note("add-note", "Note", "Put a note on the board")
                    .small()
                    .icon("file-text"),
                button("card", "Card").small().icon("plus").style("primary"),
            ]);
        }
        bar(out)
    }

    fn foot(&self, board: &Board, vault: &Vault) -> Node {
        let cards = board.cards().count();
        let notes = board.cards().filter(|n| match n.kind() {
            Kind::File(f, _) => matches!(leads(vault, f), Leads::Note(_)),
            _ => false,
        });
        let mut said = vec![if cards == 0 {
            "No cards yet".into()
        } else {
            count(cards, "card")
        }];
        match notes.count() {
            0 => {}
            n if n == cards => said[0] += ", all of them notes",
            n => said[0] += &format!(", {n} of them notes"),
        }
        if !board.edges.is_empty() {
            said.push(count(board.edges.len(), "arrow"));
        }
        let small = |t: String| text(t).small().muted();
        let hint = "Double click for a new card. Drag a note here from any list";
        foot([small(said.join(" · ")), space().grow(), small(hint.into())])
    }

    fn canvas(&self, r: Rect) -> Node {
        let layers = [
            layer("groups", self.rev),
            layer("arrows", self.arrows_rev),
            layer("cards", self.rev),
            layer("words", self.arrows_rev),
            layer("grips", self.rev),
        ];
        let [from, to] = r.corners();
        canvas(&self.key(), from, to, layers).prop("accept", vec!["note".to_string()])
    }

    /// The board inside a note, and under it what is chosen on it.
    fn in_note(&self, block: &InNote, vault: &Vault) -> Node {
        let Some(open) = &self.open else {
            return cant_show("whiteboard", self.trouble.as_deref().unwrap_or("it isn't there"));
        };
        let title = match block.title.as_str() {
            "" => files::name(&open.path),
            title => title,
        };
        let buttons = [
            button("card", "Card").icon("plus").small().style("ghost"),
            as_tab(),
        ];
        let caption = caption(title, count(open.board.cards().count(), "card"), buttons);
        let board = in_a_note(self.canvas(self.held.unwrap_or_else(|| extent(&open.board))));
        let about = side::about(vault, &open.board, &self.chosen);
        framed(
            [caption, divider(), board]
                .into_iter()
                .chain(about.into_iter().flat_map(|a| [divider(), under(a)])),
        )
    }

    fn sure(&self) -> Option<Node> {
        let open = self.open.as_ref().filter(|_| self.deleting)?;
        let what = format!(
            "{} and its {} go. The notes on it stay, and undo brings the board back.",
            files::name(&open.path),
            count(open.board.cards().count(), "card")
        );
        Some(
            dialog(
                "sure",
                "Delete this board?",
                [
                    text(what),
                    row([
                        space().grow(),
                        button("keep", "Keep it"),
                        button("delete", "Delete").style("danger").prop("enter", true),
                    ]),
                ],
            )
            .prop("danger", true),
        )
    }
}

/// A card's text as a note: its first line for a name, and the rest.
fn named(said: &str) -> (String, String) {
    let said = said.trim();
    let (first, rest) = said.split_once('\n').unwrap_or((said, ""));
    let name = lorewright_core::note::plain_links(first).replace(['*', '`'], "");
    let name = name
        .trim_start_matches('#')
        .replace(['’', '‘'], "'")
        .replace(": ", ", ");
    let name = name.replace(['/', '\\'], " ");
    let name: String = (name.chars())
        .filter(|c| !c.is_control() && !":?\"<>|#^[]".contains(*c))
        .collect();
    let name = name.trim().trim_end_matches('.').to_string();
    // A name cut short keeps the whole line in the text.
    if name.chars().count() > 80 {
        let short = lorewright_core::note::shorten(&name, 60);
        return (short.trim_end_matches('…').to_string(), said.to_string());
    }
    (name, rest.trim().to_string())
}

impl Panel for Whiteboard {
    fn view(&mut self, cx: &Cx) -> Node {
        if let Some(block) = &self.block {
            return self.in_note(block, cx.vault);
        }
        let form = self.form.as_ref().map(|f| side::form(f, self.wrong.as_deref()));
        let main = match (&self.open, &self.trouble) {
            (Some(open), _) => {
                let r = extent(&open.board);
                // About how close the first view is, so that a card of any board can fill the panel.
                let first = (900. / r.w).min(600. / r.h).min(1.);
                self.canvas(r)
                    .prop("max-scale", 1)
                    .prop("min-zoom", 0.1)
                    .prop("max-zoom", 4. / first)
                    .prop("pick", if self.kept.boxes { "box" } else { "pan" })
                    .prop("watch-camera", true)
                    // A click opens the side, and a second one is still for the same card.
                    .prop("steady", true)
                    .grow()
            }
            (_, Some(why)) => nothing(format!("{why}. It is left as it is.")).grow(),
            _ => column([
                text("No boards yet. A board is a free canvas for notes, cards and arrows. It is kept as a .canvas file, which other apps open too.")
                    .muted(),
                row([button("new-first", "New board").icon("plus").style("primary")]),
            ])
            .pad(12.)
            .grow(),
        };
        let about = form.or_else(|| {
            let open = self.open.as_ref().filter(|_| !self.waits)?;
            side::about(cx.vault, &open.board, &self.chosen)
        });
        let foot = self.open.as_ref().map(|o| self.foot(&o.board, cx.vault));
        let page = page(self.bar(), beside(main, about), foot);
        column([page].into_iter().chain(self.sure())).gap(0.).grow()
    }

    fn layer(&mut self, _: &str, layer: &str, cx: &Cx) -> Vec<Shape> {
        let Some(open) = &self.open else {
            return Vec::new();
        };
        let scene = Scene {
            vault: cx.vault,
            board: &open.board,
            chosen: &self.chosen,
            moving: &self.moving,
            drawn: self.drawn.as_ref(),
            still: false,
        };
        match layer {
            "groups" => scene.groups(),
            "arrows" => scene.arrows().0,
            "words" => scene.arrows().1,
            "cards" => scene.cards(),
            _ => scene.grips(),
        }
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Started | Event::VaultChanged => self.renew(cx.vault),
            Event::Clicked(click) if click.key == "new-first" => {
                self.clicked(&Click::on("new"), cx);
            }
            Event::Clicked(click) => self.clicked(&click, cx),
            // From a block in a note: the path of its board.
            Event::Query(path) if self.block.is_none() => {
                self.all = files::boards(cx.vault);
                if self.all.contains(&path) {
                    self.go_to(path, cx);
                }
            }
            Event::Dragged(d) => self.dragged(&d, cx),
            Event::Dropped(d) => {
                let notes: Vec<String> = (d.items.iter())
                    .filter_map(|i| i.strip_prefix("note:"))
                    .map(str::to_string)
                    .collect();
                self.add_notes(&notes, Some(d.at), cx);
            }
            Event::Camera {
                camera,
                width,
                height,
                ..
            } => {
                let (w, h) = (width as f64 / camera.zoom_x, height as f64 / camera.zoom_y);
                let seen = Rect::new(camera.x - w / 2., camera.y - h / 2., w, h);
                (self.seen, self.zoom) = (Some(seen), camera.zoom_x);
                if !self.waits
                    && std::mem::take(&mut self.opened)
                    && let [id] = self.chosen.as_slice()
                    && let Some(n) = self.open.as_ref().and_then(|o| o.board.node(id))
                    && let Some((x, y)) = seen.shift_to_hold(&n.rect().grown(EDGE))
                {
                    let camera = Camera {
                        x: camera.x + x,
                        y: camera.y + y,
                        ..camera
                    };
                    cx.camera(&self.key(), camera);
                }
                cx.same();
            }
            Event::Selected { keys, .. } => {
                let ids = keys.iter().filter_map(|k| match hit(k) {
                    Hit::Card(id) | Hit::Edge(id) => Some(id.to_string()),
                    _ => None,
                });
                let mut ids: Vec<String> = ids.collect();
                // The box was drawn in a group to choose what is in it.
                if let Some(open) = &self.open
                    && ids
                        .iter()
                        .any(|id| open.board.node(id).is_some_and(|n| !n.is_group()))
                {
                    let edges_too = ids.clone();
                    ids.retain(|id| match (open.board.node(id), open.board.edge(id)) {
                        (Some(n), _) => {
                            !n.is_group()
                                || open
                                    .board
                                    .inside(id)
                                    .iter()
                                    .all(|i| edges_too.iter().any(|e| e == i))
                        }
                        (_, Some(e)) => [e.from(), e.to()]
                            .iter()
                            .all(|n| edges_too.iter().any(|e| e == n)),
                        _ => false,
                    });
                }
                self.choose(ids);
            }
            Event::Changed {
                key,
                value: Value::Text(said),
                done,
                ..
            } => match key.split_once(':').unwrap_or((&key, "")) {
                ("form", _) => {
                    self.wrong = None;
                    if let Some(Form::New { name } | Form::Rename { name }) = &mut self.form {
                        *name = said;
                    }
                }
                ("board", _) => self.go_to(said, cx),
                ("add-note", _) => self.add_notes(&[said], None, cx),
                ("more", _) if said == "delete" => self.deleting = true,
                ("more", _) => {
                    let name = self.open.as_ref().map_or("", |o| files::name(&o.path));
                    self.wrong = None;
                    self.form = Some(Form::Rename { name: name.into() });
                    cx.focus("form:name");
                }
                ("heads", _) => {
                    let heads = match said.as_str() {
                        "none" => Heads::None,
                        "both" => Heads::Both,
                        _ => Heads::One,
                    };
                    let ids = self.chosen.clone();
                    self.edit("arrow heads", cx, |b| {
                        for id in &ids {
                            if let Some(e) = b.edge_mut(id) {
                                e.set_heads(heads);
                            }
                        }
                    });
                }
                (what @ ("text" | "label" | "url"), id) => {
                    let (what, id) = (what.to_string(), id.to_string());
                    self.type_in(&what, &id, &said, done, cx);
                }
                _ => {}
            },
            Event::Command { name, .. } => match name.as_str() {
                "undo" => {
                    self.finish_typing(cx);
                    if !self.ahead() {
                        undo(cx);
                    }
                }
                "remove" => self.remove(cx),
                "all" => {
                    let all = self.open.as_ref().map(|o| &o.board);
                    let ids = all.map(|b| b.nodes.iter().map(|n| n.id().to_string()).collect());
                    self.choose(ids.unwrap_or_default());
                }
                _ => {
                    self.form = None;
                    self.choose(Vec::new());
                }
            },
            Event::Tick { key, .. } if key == "side" => self.waits = false,
            Event::Dismissed { key, .. } if key == "sure" => self.deleting = false,
            Event::Done { key, result, .. } if key == "save" => {
                self.written(result.map(|_| ()), cx);
            }
            Event::Done { key, result, .. } if key == "named" => match result {
                Ok(_) => {
                    self.form = None;
                    self.chosen.clear();
                    self.all = files::boards(cx.vault);
                    let to = self.then.take();
                    self.show(cx.vault, to);
                }
                Err(why) => {
                    self.then = None;
                    self.wrong = Some(why);
                }
            },
            Event::Done {
                key, result: Ok(a), ..
            } if key == "undo" => undone(cx, &a),
            Event::Done { result: Err(why), .. } => cx.say_error(why),
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        Saved::own(serde_json::to_string(&self.kept).unwrap_or_default())
    }

    fn unsaved(&self) -> bool {
        self.ahead()
    }
}

#[cfg(test)]
mod tests {
    use super::named;

    #[test]
    fn a_cards_first_line_names_its_note() {
        assert_eq!(
            named("**Who's there?**\nA knock.\n"),
            ("Who's there".into(), "A knock.".into())
        );
        let long = "word ".repeat(40);
        let (name, rest) = named(&long);
        assert!(name.chars().count() <= 60 && rest == long.trim());
    }
}
