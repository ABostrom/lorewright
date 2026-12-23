//! The Conversation panel: the board, or the same as a script, and beside it whatever is chosen. It shows
//! the open note's conversation, and keeps to it while other notes are open.

use std::collections::HashMap;

use lorewright_panel::{
    Click, Cx, Dock, Event, Node, Panel, PanelSpec, Saved, Shape, Slot, Value, at, button, canvas, choice,
    column, dialog, divider, layer, note, option, row, scroll, select, space, text,
};
use lorewright_parts::{
    UNDO, as_tab, bar, beside, block as framed, cant_show, caption, foot, in_a_note, in_new_tab, name_of,
    page, side as at_the_side, under, undo, undone,
};
use lorewright_plugin::contract::Seat;
use serde::{Deserialize, Serialize};

use crate::block::{InNote, LANG};
use crate::board::{Board, Look, Spot, Unseen, heard, short_names, told};
use crate::cli::size;
use crate::hear::{self, Beat, Claims, Conversation, Part};
use crate::side::{self, Form, Shown};
use crate::write::{self, Text, Typed};

const ROLE: &str = "conversations.board";
const BOARD: &str = "board";
/// The dialog that a line is written in, in a note.
const FORM: &str = "form";
/// Hearing it as everybody at once.
const ALL: &str = "*";

pub fn spec() -> PanelSpec {
    PanelSpec::new(ROLE, "Conversation", Dock::Centre, &|_, saved| {
        Box::new(Talk {
            // What another version wrote is no reason not to open.
            kept: serde_json::from_str(&saved.own).unwrap_or_default(),
            block: (saved.shared.text("block"))
                .map(|text| InNote::new(text, saved.shared.text("note").map(Into::into))),
            ..Default::default()
        })
    })
    .tip("A conversation as a board: who hears each line, and what they learn")
    .icon("messages-square")
    .block(LANG)
    .keys(&UNDO)
    .slots(vec![Slot::new("Everything", Dock::Centre).order(5)])
}

/// What the panel keeps while it is shut.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// The conversation's note.
    note: Option<String>,
    /// Whose ears it is heard with. None: everybody's.
    who: Option<String>,
    script: bool,
}

/// The conversation as it was last read, and as it is shown.
struct Now {
    whole: Conversation,
    /// As the one chosen hears it, or the whole.
    shown: Conversation,
    unseen: Unseen,
    names: HashMap<String, String>,
    board: Board,
}

#[derive(Default)]
struct Talk {
    /// The block it stands in for, when it is in a note, and why that can't be shown.
    block: Option<InNote>,
    problem: Option<String>,
    kept: Kept,
    now: Option<Now>,
    chosen: Option<Spot>,
    form: Option<Form>,
    /// What is wrong with the form, and whether it is being written.
    wrong: Option<String>,
    saving: bool,
    /// What to choose once a change is made.
    then: Option<Spot>,
    /// Goes up when the shapes change.
    rev: u64,
}

impl Talk {
    fn renew(&mut self, cx: &Cx) {
        self.rev += 1;
        self.now = None;
        self.problem = None;
        if let Some(block) = &self.block {
            match block.find(cx.vault) {
                Ok(i) => self.kept.note = Some(cx.vault.notes[i].rel.clone()),
                Err(why) => {
                    self.problem = Some(why);
                    return;
                }
            }
        }
        let Some(rel) = &self.kept.note else { return };
        let Some(i) = hear::all(cx.vault).find(|&i| cx.vault.notes[i].rel == *rel) else {
            return;
        };
        let seat = Seat::new(cx.vault, cx.schema);
        let whole = hear::read(&seat, i, &Claims::of(&seat));
        if let Some(block) = &self.block {
            match block.who(&whole) {
                Ok(who) => self.kept.who = who,
                Err(why) => {
                    self.problem = Some(why);
                    return;
                }
            }
        }
        let who = (self.kept.who.as_deref()).filter(|w| whole.people.iter().any(|p| p.name == *w));
        let (shown, unseen) = match who {
            Some(who) => heard(&whole, who),
            None => (whole.clone(), Unseen::default()),
        };
        let names = short_names(&whole);
        let look = Look {
            names: &names,
            unseen: &unseen,
            who,
        };
        let board = Board::new(&shown, &look);
        self.now = Some(Now {
            whole,
            shown,
            unseen,
            names,
            board,
        });
    }

    /// Show the open note's conversation, unless something is being written in this one.
    fn follow(&mut self, cx: &mut Cx) {
        if self.block.is_some() {
            return;
        }
        let open = cx
            .note
            .filter(|n| n.is_a(hear::CONVERSATION))
            .map(|n| n.rel.clone());
        if let Some(open) = open
            && !self.form.as_ref().is_some_and(Form::begun)
        {
            self.show(open, cx);
        }
    }

    fn show(&mut self, rel: String, cx: &mut Cx) {
        if self.kept.note.as_ref() != Some(&rel) {
            self.kept.note = Some(rel);
            (self.chosen, self.form, self.wrong) = (None, None, None);
            self.renew(cx);
            if let Some(now) = &self.now {
                cx.show(BOARD, now.board.view().0.to_vec());
            }
        }
    }

    fn choose(&mut self, spot: Option<Spot>) {
        if self.chosen != spot {
            self.chosen = spot;
            self.rev += 1;
        }
    }

    /// Shut a form nothing was typed in. What is being written stays until it is saved or cancelled.
    fn put_away(&mut self) {
        if !self.form.as_ref().is_some_and(Form::begun) {
            self.form = None;
        }
    }

    fn hear_as(&mut self, who: Option<String>, cx: &mut Cx) {
        self.kept.who = who;
        self.chosen = None;
        self.put_away();
        self.renew(cx);
        // The cards have other heights now.
        if let Some(now) = &self.now {
            cx.show(BOARD, now.board.view().0.to_vec());
        }
    }

    /// The part that is chosen, or that has the chosen line in it.
    fn part(&self) -> Option<&Part> {
        let now = self.now.as_ref()?;
        let has = |p: &&Part| match self.chosen {
            Some(Spot::Part(n)) => p.line == n,
            Some(Spot::Line(n)) => p.steps.iter().any(|b| matches!(b, Beat::Line(l) if l.line == n)),
            Some(Spot::Way(n)) => p.ways.iter().any(|w| w.line == n),
            None => false,
        };
        now.whole.parts.iter().find(has)
    }

    fn write(&mut self, form: Form, cx: &mut Cx) {
        let first = form.first();
        self.form = Some(form);
        (self.wrong, self.saving) = (None, false);
        cx.focus(first);
    }

    fn bar(&self, now: &Now) -> Node {
        let people = now.whole.people.iter().map(|p| option(&p.name, &p.name));
        let who = self
            .kept
            .who
            .as_deref()
            .filter(|w| now.whole.people.iter().any(|p| p.name == *w));
        bar([
            choice(
                "mode",
                if self.kept.script { "script" } else { "board" },
                [option("board", "Board"), option("script", "Script")],
            )
            .prop("small", true),
            text("Hear it as").small().muted(),
            select(
                "hear",
                who.unwrap_or(ALL),
                [option(ALL, "Everyone")].into_iter().chain(people),
            )
            .prop("small", true)
            .prop("min-width", 150),
            space().grow(),
            button("add-part", "Add a part")
                .small()
                .style("primary")
                .icon("plus")
                .disabled(now.whole.parts.is_empty()),
        ])
    }

    fn foot(&self, now: &Now) -> Node {
        let mut said = size(&now.whole).replace(", ", " · ");
        if !now.whole.location.is_empty() {
            said = format!("{said} · at {}", now.whole.location);
        }
        foot([
            note(&now.whole.note)
                .prop("text", now.whole.name.as_str())
                .small(),
            text(said).small().muted(),
        ])
    }

    /// Everything one after another, as it would be read out.
    fn script(&self, now: &Now) -> Node {
        let chosen = match self.chosen {
            Some(Spot::Line(n)) => Some(n),
            _ => None,
        };
        let aside = |t: String| text(t).muted().prop("italic", true);
        let mut out = Vec::new();
        for p in &now.shown.parts {
            out.push(
                text(&p.name)
                    .style("heading3")
                    .key(Spot::Part(p.line).key())
                    .prop("clicks", true)
                    .prop("pad-y", 6),
            );
            if now.unseen.parts.contains(&p.line) {
                out.push(aside("Not there for this".into()));
            }
            for beat in &p.steps {
                let moved = |who: &[String], what: &str| aside(format!("{} {what}", who.join(", ")));
                out.push(match beat {
                    Beat::Text { text } => aside(text.clone()),
                    Beat::Enters { who } => moved(who, if who.len() == 1 { "comes in" } else { "come in" }),
                    Beat::Leaves { who } => moved(who, if who.len() == 1 { "leaves" } else { "leave" }),
                    Beat::Listens { who } => moved(
                        who,
                        if who.len() == 1 {
                            "listens in secret"
                        } else {
                            "listen in secret"
                        },
                    ),
                    Beat::Line(l) => {
                        let mut head = vec![text(&l.speaker).style("strong")];
                        if !l.how.is_empty() {
                            head.push(text(&l.how).muted());
                        }
                        let mut rows = vec![row(head).prop("wrap", true)];
                        if now.unseen.lines.contains(&l.line) {
                            rows.push(aside("Can't be heard".into()));
                        } else {
                            rows.push(text(&l.text));
                            let tells: Vec<String> = l.tells.iter().map(told).collect();
                            if !tells.is_empty() {
                                rows.push(text(format!("Gives away: {}", tells.join("; "))).small().muted());
                            }
                        }
                        let line = column(rows)
                            .gap(2.)
                            .pad(6.)
                            .prop("rounded", 5)
                            .key(Spot::Line(l.line).key())
                            .prop("clicks", true);
                        line.when(chosen == Some(l.line), |n| n.background("hover"))
                    }
                });
            }
            for w in &p.ways {
                let to = match (&w.to, &w.note) {
                    (Some(to), _) | (None, Some(to)) if *to != w.label => format!("→ {}: {to}", w.label),
                    _ => format!("→ {}", w.label),
                };
                out.push(row([button(Spot::Way(w.line).key(), to).style("link").small()]));
            }
        }
        scroll(&format!("script:{}", now.whole.note), out)
            .pad(16.)
            .gap(8.)
            .grow()
    }

    fn beside(&self, now: &Now) -> Node {
        let shown = Shown {
            talk: &now.whole,
            names: &now.names,
            unseen: &now.unseen,
        };
        let who = (self.kept.who.as_ref()).and_then(|w| now.whole.people.iter().find(|p| p.name == *w));
        let line = match self.chosen {
            Some(Spot::Line(n)) => shown.line(n).map(|(_, l)| l),
            _ => None,
        };
        // The key has what it is about, so that another one starts at the top.
        let (key, rows) = if let Some(form) = self.form.as_ref().filter(|_| self.block.is_none()) {
            (
                "form".into(),
                side::form(form, Some(&now.whole), self.saving, self.wrong.as_deref()),
            )
        } else if let Some(l) = line {
            let mut rows = shown.about_line(l);
            if who.is_none() {
                rows.extend(shown.everyone());
            }
            (format!("line:{}", l.line), rows)
        } else if let Some(p) = self.part() {
            let mut rows = shown.about_part(p);
            if who.is_none() {
                rows.extend(shown.everyone());
            }
            (format!("part:{}", p.line), rows)
        } else if let Some(p) = who {
            (format!("who:{}", p.name), shown.one(p))
        } else {
            ("all".into(), shown.everyone())
        };
        at_the_side(&key, rows)
    }

    /// The conversation inside a note, and under it what is known of whatever is chosen.
    fn in_note(&self, block: &InNote, now: &Now) -> Node {
        let title = match block.spec.title.as_str() {
            "" => now.whole.name.as_str(),
            title => title,
        };
        let mut about = size(&now.whole).replace(", ", " · ");
        if let Some(who) = &self.kept.who {
            about = format!("{about} · as {who} hears it");
        }
        let main = if block.script {
            self.script(now).prop("fit", true).prop("max-height", 640)
        } else {
            let [from, to] = now.board.whole();
            in_a_note(canvas(BOARD, from, to, [layer("cards", self.rev)]))
        };
        let about_it = self.chosen.is_some().then(|| under(self.beside(now)));
        let form = (self.form.as_ref()).map(|form| {
            let rows = side::form(form, Some(&now.whole), self.saving, self.wrong.as_deref());
            dialog(FORM, &now.whole.name, rows).width(460.)
        });
        let framed = framed(
            [caption(title, about, [as_tab()]), divider(), main]
                .into_iter()
                .chain(about_it.into_iter().flat_map(|a| [divider(), a])),
        );
        column([framed].into_iter().chain(form))
    }

    /// With no conversation to show: those there are, and a way to start one.
    fn none(&self, cx: &Cx) -> Node {
        let start = || {
            button("new", "New conversation")
                .icon("plus")
                .style("primary")
                .small()
        };
        let mut rows = match &self.form {
            Some(form) => side::form(form, None, self.saving, self.wrong.as_deref()),
            None => vec![row([
                lorewright_panel::heading(3, "Conversations").grow(),
                start(),
            ])],
        };
        let mut all: Vec<_> = hear::all(cx.vault).map(|i| &cx.vault.notes[i]).collect();
        all.sort_by(|a, b| a.stem.cmp(&b.stem));
        if all.is_empty() && self.form.is_none() {
            let why = "None yet. One is a note with who is there, a heading for each part, and a line for everything somebody says.";
            rows.push(text(why).muted());
        }
        let link =
            |n: &&lorewright_core::Note| row([button(format!("talk:{}", n.rel), &n.stem).style("link")]);
        rows.extend(all.iter().map(link));
        scroll("none", rows)
            .pad(16.)
            .gap(8.)
            .prop("max-width", 480)
            .grow()
    }

    fn clicked(&mut self, click: &Click, cx: &mut Cx) {
        if click.key == BOARD {
            return self.on_board(click, cx);
        }
        if let Some(spot) = Spot::of(&click.key) {
            return self.go(spot, cx);
        }
        let (what, rest) = click.key.split_once(':').unwrap_or((&click.key, ""));
        let line = rest.parse::<usize>().unwrap_or_default();
        match what {
            "add-part" => {
                let last = self.now.as_ref().and_then(|n| n.whole.parts.last());
                if let Some(from) = self.part().or(last).map(|p| p.line) {
                    let (name, label) = Default::default();
                    self.write(Form::Part { from, name, label }, cx);
                }
            }
            "choice" => {
                let (to, label) = Default::default();
                self.write(
                    Form::Way {
                        from: line,
                        to,
                        label,
                    },
                    cx,
                );
            }
            "after" => self.write(
                Form::Line {
                    line,
                    new: true,
                    was: Typed::default(),
                    now: Typed::default(),
                },
                cx,
            ),
            "edit" => {
                if let Some(was) = self.typed(line, cx) {
                    let now = was.shown();
                    self.write(
                        Form::Line {
                            line,
                            new: false,
                            was,
                            now,
                        },
                        cx,
                    );
                }
            }
            "new" => self.write(Form::Talk { name: String::new() }, cx),
            "remove" => {
                let Some(rel) = self.kept.note.clone() else { return };
                self.then = None;
                self.choose(None);
                let done = cx.change("change", &self.named("a line taken out"), |ops| {
                    write::edit(ops, &rel, |text, above| text.remove(line - above))
                });
                if let Err(why) = done {
                    cx.say_error(why);
                }
            }
            "save" => self.save_form(cx),
            "cancel" => (self.form, self.wrong) = (None, None),
            "shut" => match self.chosen {
                Some(_) => self.choose(None),
                None => self.hear_as(None, cx),
            },
            "hear" => self.hear_as(Some(rest.into()), cx),
            "tab" => {
                if let Some(rel) = &self.kept.note {
                    cx.hand(ROLE, format!("path == \"{rel}\""));
                }
            }
            "open" => cx.open_as(rest, false, true),
            "talk" => {
                self.show(rest.into(), cx);
                cx.open(rest);
            }
            _ => cx.same(),
        }
    }

    fn on_board(&mut self, click: &Click, cx: &mut Cx) {
        match Spot::of(&click.shape) {
            Some(Spot::Line(n)) if click.count == 2 => {
                if let Some(was) = self.typed(n, cx) {
                    self.choose(Some(Spot::Line(n)));
                    let now = was.shown();
                    self.write(
                        Form::Line {
                            line: n,
                            new: false,
                            was,
                            now,
                        },
                        cx,
                    );
                }
            }
            // Two on anything else open its note, as on any board.
            Some(Spot::Part(_)) if click.count == 2 || in_new_tab(click) => {
                if let Some(rel) = &self.kept.note {
                    let tab = in_new_tab(click);
                    cx.open_as(rel, tab, !tab);
                }
            }
            Some(spot) => self.go(spot, cx),
            None => self.choose(None),
        }
    }

    /// What a change is called, for Undo.
    fn named(&self, what: &str) -> String {
        let note = self.kept.note.as_deref().unwrap_or_default();
        format!("{}: {what}", name_of(note))
    }

    /// Choose a line or a part, or follow a choice to where it leads.
    fn go(&mut self, spot: Spot, cx: &mut Cx) {
        self.put_away();
        let Spot::Way(n) = spot else {
            return self.choose(Some(spot));
        };
        let Some(now) = &self.now else { return };
        let Some(way) = now.whole.parts.iter().flat_map(|p| &p.ways).find(|w| w.line == n) else {
            return;
        };
        if let Some(to) = &way.to {
            let to = now.whole.parts.iter().find(|p| p.name == *to).map(|p| p.line);
            if let Some(r) = to
                .and_then(|to| now.board.part(to))
                .filter(|_| self.block.is_none())
            {
                cx.show(BOARD, vec![at(r.x0, r.y0), at(r.x1, r.y1)]);
            }
            self.choose(to.map(Spot::Part));
        } else if let Some(name) = &way.note {
            let next = hear::all(cx.vault).find(|&i| cx.vault.notes[i].stem == *name);
            if let Some(i) = next {
                let rel = cx.vault.notes[i].rel.clone();
                if self.block.is_none() {
                    self.show(rel.clone(), cx);
                }
                cx.open(&rel);
            }
        }
    }

    /// What is said on a line of the note, as it is written there.
    fn typed(&self, line: usize, cx: &Cx) -> Option<Typed> {
        let rel = self.kept.note.as_ref()?;
        let n = cx.vault.notes.iter().find(|n| n.rel == *rel)?;
        Text::new(cx.vault, &n.stem, &n.body).typed(line + 1 - n.body_line)
    }

    fn save_form(&mut self, cx: &mut Cx) {
        let Some(form) = self.form.clone() else { return };
        let rel = self.kept.note.clone().unwrap_or_default();
        let mut then = None;
        let vault = cx.vault;
        let done = match &form {
            Form::Talk { name } => cx.change("save", &format!("new conversation: {name}"), |ops| {
                write::start(ops, name, &[], &[], None, "Opening")
            }),
            Form::Line { line, new, was, now } => {
                // Somebody whose name was left as it was stays written as they were.
                let mut typed = now.clone();
                typed.who = match now.who == was.shown().who {
                    true => was.who.clone(),
                    false => write::name(vault, &now.who),
                };
                let stranger = !self.is_in_it(&now.who);
                cx.change("save", &self.named("a line"), |ops| {
                    let at = write::edit(ops, &rel, |text, above| {
                        let at = line - above;
                        if *new {
                            return Ok(text.add(at, &typed)? + above);
                        }
                        if text.typed(at).as_ref() != Some(was) {
                            return Err("The note has changed since. Cancel, and edit the line again".into());
                        }
                        Ok(text.change(at, &typed)? + above)
                    })?;
                    // Whoever speaks and was never said to be there is there from the start.
                    let before = ops.note(&rel)?.body_line;
                    if stranger {
                        write::put(ops, &rel, "present", &now.who)?;
                    }
                    then = Some(Spot::Line(at + ops.note(&rel)?.body_line - before));
                    Ok(())
                })
            }
            Form::Way { from, to, label } => cx.change("save", &self.named("a choice"), |ops| {
                write::edit(ops, &rel, |text, above| text.add_way(from - above, to, label))
            }),
            Form::Part { from, name, label } => {
                cx.change("save", &self.named(&format!("the part {name}")), |ops| {
                    let at = write::edit(ops, &rel, |text, above| {
                        Ok(text.add_part(from - above, name, label)? + above)
                    })?;
                    then = Some(Spot::Part(at));
                    Ok(())
                })
            }
        };
        match done {
            Ok(()) => (self.wrong, self.saving, self.then) = (None, true, then),
            Err(why) => self.wrong = Some(why),
        }
    }

    /// Whether a name means somebody who is in the conversation already.
    fn is_in_it(&self, name: &str) -> bool {
        let Some(now) = &self.now else { return false };
        let name = crate::read::names(name).into_iter().next().unwrap_or_default();
        let words: Vec<String> = name.split_whitespace().map(str::to_lowercase).collect();
        (now.whole.people.iter()).any(|p| {
            let whole: Vec<String> = p.name.split_whitespace().map(str::to_lowercase).collect();
            words.iter().all(|w| whole.contains(w))
        })
    }
}

impl Panel for Talk {
    fn view(&mut self, cx: &Cx) -> Node {
        if self.now.is_none() {
            self.renew(cx);
        }
        if let Some(why) = &self.problem {
            return cant_show("conversation", why);
        }
        let Some(now) = &self.now else {
            return self.none(cx);
        };
        if let Some(block) = &self.block {
            return self.in_note(block, now);
        }
        let main = if self.kept.script {
            self.script(now)
        } else {
            let ([from, to], out) = now.board.view();
            canvas(BOARD, from, to, [layer("cards", self.rev)])
                .prop("max-scale", 1.1)
                .prop("min-zoom", out)
                .prop("max-zoom", 6)
                .grow()
        };
        page(
            self.bar(now),
            beside(main, Some(self.beside(now))),
            Some(self.foot(now)),
        )
    }

    fn layer(&mut self, _: &str, _: &str, _: &Cx) -> Vec<Shape> {
        let Some(now) = &self.now else {
            return Vec::new();
        };
        let line = match self.chosen {
            Some(Spot::Line(n)) => Some(n),
            _ => None,
        };
        now.board.shapes(self.part().map(|p| p.line), line)
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Started => {
                self.follow(cx);
                self.renew(cx);
            }
            Event::VaultChanged | Event::SettingsChanged => self.renew(cx),
            Event::NoteOpened => self.follow(cx),
            // What was typed stays until it is saved or cancelled.
            Event::Dismissed { key, .. } if key == FORM => self.put_away(),
            Event::Clicked(click) => self.clicked(&click, cx),
            // From a block in a note, which asks for its own.
            Event::Query(query) => {
                let asked = lorewright_core::query::parse(&query).ok();
                let fits = |i: &usize| {
                    let note = &cx.vault.notes[*i];
                    asked
                        .as_ref()
                        .is_some_and(|q| lorewright_core::query::matches(q, note, cx.schema))
                };
                if let Some(i) = hear::all(cx.vault).find(fits) {
                    self.show(cx.vault.notes[i].rel.clone(), cx);
                }
            }
            Event::Changed {
                key,
                value: Value::Text(said),
                ..
            } => match key.as_str() {
                "mode" => self.kept.script = said == "script",
                "hear" => self.hear_as((said != ALL).then_some(said), cx),
                _ => {
                    if let (Some(field), Some(form)) = (key.strip_prefix("form:"), &mut self.form) {
                        form.typed(field, said);
                    }
                }
            },
            Event::Done { key, result, .. } if key == "save" => {
                self.saving = false;
                match result {
                    Ok(_) => {
                        self.form = None;
                        let then = self.then.take();
                        self.choose(then);
                    }
                    Err(why) => self.wrong = Some(why),
                }
            }
            Event::Command { name, .. } if name == "undo" => undo(cx),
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
        self.form.as_ref().is_some_and(Form::begun)
    }
}
