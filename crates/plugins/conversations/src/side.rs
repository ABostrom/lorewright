//! What stands beside the board: who hears the line that is chosen, what everybody learns, and the forms
//! that change the conversation.

use std::collections::HashMap;

use lorewright_panel::{
    Node, badge, button, card, column, heading, icon_button, input, note, option, row, select, space, text,
};

use crate::board::{Unseen, hue, told};
use crate::hear::{Beat, Conversation, Learnt, Line, Part, Person, Told};
use crate::write::Typed;

/// Something being written, not yet in the note.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// What somebody says: on `line`, or new after it.
    Line {
        line: usize,
        new: bool,
        /// As the note has it, and as it is typed: the name without its link.
        was: Typed,
        now: Typed,
    },
    /// A choice in the part at `from` that leads to another part.
    Way { from: usize, to: String, label: String },
    /// A new part, and the choice that leads to it.
    Part {
        from: usize,
        name: String,
        label: String,
    },
    /// A new conversation.
    Talk { name: String },
}

impl Form {
    /// Whether anything has been typed.
    pub fn begun(&self) -> bool {
        match self {
            Form::Line { was, now, .. } => was.shown() != *now,
            Form::Way { label, .. } => !label.is_empty(),
            Form::Part { name, label, .. } => !(name.is_empty() && label.is_empty()),
            Form::Talk { name } => !name.is_empty(),
        }
    }

    /// Take what was typed in one of its boxes.
    pub fn typed(&mut self, field: &str, said: String) {
        let of = match (self, field) {
            (Form::Line { now, .. }, "who") => &mut now.who,
            (Form::Line { now, .. }, "how") => &mut now.how,
            (Form::Line { now, .. }, "words") => &mut now.words,
            (Form::Line { now, .. }, "tells") => &mut now.tells,
            (Form::Way { to, .. }, "to") => to,
            (Form::Way { label, .. } | Form::Part { label, .. }, "label") => label,
            (Form::Part { name, .. } | Form::Talk { name }, "name") => name,
            _ => return,
        };
        *of = said;
    }

    /// The box to begin in.
    pub fn first(&self) -> &'static str {
        match self {
            Form::Line { new: false, .. } => "form:words",
            Form::Line { .. } => "form:who",
            Form::Way { .. } => "form:label",
            _ => "form:name",
        }
    }
}

/// Everything about a conversation that its side shows.
pub struct Shown<'a> {
    pub talk: &'a Conversation,
    pub names: &'a HashMap<String, String>,
    pub unseen: &'a Unseen,
}

fn small(t: impl Into<String>) -> Node {
    text(t).small().muted()
}

fn section(t: &str) -> Node {
    text(t).style("strong").muted().prop("pad-y", 5)
}

fn pill(t: &Told) -> Node {
    let p = badge(told(t));
    // Without a colour it is a plain one.
    let p = if hue(t) == "muted" { p } else { p.colour(hue(t)) };
    row([p, space().grow()])
}

/// A title with a button that closes what it heads.
fn head(title: &str, more: Option<Node>) -> Node {
    row([heading(3, title).grow()]
        .into_iter()
        .chain(more)
        .chain([icon_button("shut", "x", "Close").small()]))
}

/// The two buttons under a form, and what is wrong with it.
fn buttons(save: &str, ready: bool, saving: bool, wrong: Option<&str>) -> Vec<Node> {
    let mut out: Vec<Node> = wrong
        .map(|w| text(w).small().colour("danger"))
        .into_iter()
        .collect();
    out.push(row([
        space().grow(),
        button("cancel", "Cancel").small(),
        button("save", save)
            .small()
            .style("primary")
            .prop("enter", true)
            .disabled(!ready || saving),
    ]));
    out
}

fn boxed(name: &str, what: Node) -> Node {
    column([small(name), what]).gap(3.)
}

pub fn form(of: &Form, talk: Option<&Conversation>, saving: bool, wrong: Option<&str>) -> Vec<Node> {
    let line = |field: &str, value: &str, hint: &str| {
        input(format!("form:{field}"), value)
            .prop("placeholder", hint)
            .prop("live", true)
    };
    let lines = |field: &str, value: &str, hint: &str| line(field, value, hint).prop("mode", "lines");
    let parts = talk.map(|t| t.parts.as_slice()).unwrap_or_default();
    let named = |line: usize| {
        let p = parts.iter().find(|p| p.line == line);
        p.map_or("", |p| p.name.as_str())
    };
    let (title, mut rows, save, ready) = match of {
        Form::Line { new, now, .. } => {
            let people = talk.map(|t| t.people.as_slice()).unwrap_or_default();
            let people = people.iter().map(|p| option(&p.name, &p.name));
            let rows = vec![
                boxed("Who speaks", line("who", &now.who, "A name").children(people)),
                boxed(
                    "How, and to whom",
                    line("how", &now.how, "e.g. quietly to Linnet"),
                ),
                boxed("What they say", lines("words", &now.words, "")),
                boxed(
                    "What it gives away, one thing on a line",
                    lines(
                        "tells",
                        &now.tells,
                        "A few words, or a link to a claim: [[Note#^claim]]",
                    ),
                ),
            ];
            let ready = !now.who.trim().is_empty() && of.begun();
            let title = if *new { "A new line" } else { "Edit the line" };
            (title, rows, if *new { "Add" } else { "Save" }, ready)
        }
        Form::Way { from, to, label } => {
            let to_ = parts.iter().map(|p| option(&p.name, &p.name));
            let rows = vec![
                small(format!("At the end of {}", named(*from))),
                boxed(
                    "What is chosen",
                    line("label", label, "The part's name, if empty"),
                ),
                boxed(
                    "Leads to",
                    select("form:to", to, to_).prop("placeholder", "Choose a part"),
                ),
            ];
            ("A new choice", rows, "Add", !to.is_empty())
        }
        Form::Part { from, name, label } => {
            let rows = vec![
                boxed("What the part is called", line("name", name, "")),
                boxed(
                    &format!("The choice that leads to it, from {}", named(*from)),
                    line("label", label, "The part's name, if empty"),
                ),
            ];
            ("A new part", rows, "Add", !name.trim().is_empty())
        }
        Form::Talk { name } => {
            let rows = vec![boxed("What to call it", line("name", name, ""))];
            ("A new conversation", rows, "Start", !name.trim().is_empty())
        }
    };
    rows.insert(0, heading(3, title));
    rows.extend(buttons(save, ready, saving, wrong));
    rows
}

impl Shown<'_> {
    fn short<'a>(&'a self, name: &'a str) -> &'a str {
        self.names.get(name).map_or(name, |s| s)
    }

    /// Somebody's name, which opens their note when they have one.
    fn link(&self, name: &str) -> Node {
        let person = self.talk.people.iter().find(|p| p.name == name);
        match person.and_then(|p| p.note.as_ref()) {
            Some(n) => note(n).prop("text", name),
            None => text(name),
        }
    }

    fn who(&self, name: &str, how: &str, colour: &str) -> Node {
        row([self.link(name).grow(), text(how).small().colour(colour)])
    }

    /// The part something is said in, and the line.
    pub fn line(&self, at: usize) -> Option<(&Part, &Line)> {
        let mut lines = self.talk.parts.iter().flat_map(|p| {
            p.steps.iter().filter_map(move |b| match b {
                Beat::Line(l) => Some((p, l)),
                _ => None,
            })
        });
        lines.find(|(_, l)| l.line == at)
    }

    /// A line that is chosen: what it is, and who hears it.
    pub fn about_line(&self, l: &Line) -> Vec<Node> {
        let edit = button(format!("edit:{}", l.line), "Edit").small();
        let said = match l.how.is_empty() {
            true => l.speaker.clone(),
            false => format!("{}, {}", l.speaker, l.how),
        };
        let mut out = vec![
            head("The line", Some(edit)),
            small(said),
            text(&l.text).prop("select", true),
        ];
        out.extend(l.tells.iter().map(pill));
        out.push(section("Hears it"));
        if l.heard_by.is_empty() {
            out.push(small("Nobody"));
        }
        for h in &l.heard_by {
            let (how, colour) = match (h.hidden, l.to.contains(&h.name), h.sometimes) {
                (true, ..) => ("hidden", "warning"),
                (_, _, true) => ("if they are there", "muted"),
                (_, true, _) => ("spoken to", "muted"),
                _ if l.quiet => ("overhears", "warning"),
                _ => ("there", "muted"),
            };
            out.push(self.who(&h.name, how, colour));
        }
        if !l.missed_by.is_empty() {
            out.push(section("Doesn't hear it"));
            out.extend(
                l.missed_by
                    .iter()
                    .map(|n| self.who(n, "there, but it's quiet", "muted")),
            );
        }
        out.push(row([
            button(format!("after:{}", l.line), "Add a line after")
                .small()
                .icon("plus"),
            space().grow(),
            icon_button(
                format!("remove:{}", l.line),
                "trash",
                "Take this line out. Undo brings it back",
            )
            .small(),
        ]));
        out
    }

    pub fn about_part(&self, p: &Part) -> Vec<Node> {
        let mut out = vec![head(&p.name, None)];
        for h in &p.here {
            let (how, colour) = match (h.hidden, h.sometimes) {
                (true, _) => ("hidden", "warning"),
                (_, true) => ("on some ways here", "muted"),
                _ => ("there", "muted"),
            };
            out.push(self.who(&h.name, how, colour));
        }
        let add = |key: &str, what: &str| button(format!("{key}:{}", p.line), what).small().icon("plus");
        out.push(row([add("after", "Add a line"), add("choice", "Add a choice")]).prop("wrap", true));
        out
    }

    fn learnt(&self, l: &Learnt, sources: bool) -> Node {
        let mut out = vec![pill(&l.told)];
        if sources {
            let from: Vec<String> = (l.from.iter())
                .map(|s| format!("{}, in {}", self.short(&s.speaker), s.part))
                .collect();
            out.push(small(format!("From {}", from.join("; and "))));
        }
        if let Some(already) = &l.already {
            let already = match already.as_str() {
                "believes" => "Already believes it",
                "doubts" => "Already doubts it",
                _ => "Already knows it's false",
            };
            out.push(small(match &l.via {
                Some(group) => format!("{already}, as {group} does"),
                None => already.into(),
            }));
        }
        if l.sometimes {
            let only = match &l.from[..] {
                [one] => format!("Only on a way through {}", one.part),
                _ => "Not on every way".into(),
            };
            out.push(text(only).small().colour("warning"));
        }
        column(out).gap(2.)
    }

    /// What each of them knows by the end that they didn't.
    pub fn everyone(&self) -> Vec<Node> {
        let mut out = vec![section("What each one learns by the end")];
        for p in &self.talk.people {
            let mut rows = vec![text(&p.name).style("strong")];
            rows.extend(p.learns.iter().map(|l| self.learnt(l, false)));
            if p.learns.is_empty() {
                rows.push(small("Nothing"));
            }
            let all = card(rows).gap(8.).key(format!("hear:{}", p.name));
            out.push(all.prop("clicks", true).tip(format!("Hear it as {}", p.name)));
        }
        if self.talk.people.is_empty() {
            out.push(small(
                "Nobody is in it yet. Add a line, or fill in present on its note.",
            ));
        }
        out
    }

    /// Why something said never reaches somebody.
    fn missed(&self, t: &Told) -> Option<String> {
        let same = |o: &Told| (&o.link, &o.says) == (&t.link, &t.says);
        let mut lines = self.talk.parts.iter().filter(|p| p.reached).flat_map(|p| {
            p.steps.iter().filter_map(move |b| match b {
                Beat::Line(l) => Some((p, l)),
                _ => None,
            })
        });
        let (part, l) = lines.find(|(_, l)| l.tells.iter().any(same))?;
        let how = if l.quiet { "says it quietly" } else { "says it" };
        let heard: Vec<&str> = l.heard_by.iter().map(|h| self.short(&h.name)).collect();
        let heard = match heard.is_empty() {
            true => String::new(),
            false => format!(". Heard by {}", heard.join(", ")),
        };
        Some(format!(
            "{} {how}, in {}{heard}",
            self.short(&l.speaker),
            part.name
        ))
    }

    /// One of them: what they learn, say and miss.
    pub fn one(&self, p: &Person) -> Vec<Node> {
        let open = p
            .note
            .as_ref()
            .map(|n| button(format!("open:{n}"), "Open note").small());
        let mut out = vec![head(&p.name, open), small(self.while_there(p))];
        let boxes = |rows: Vec<Node>| card(rows).gap(8.);
        out.push(section("Learns"));
        out.push(match p.learns.is_empty() {
            true => small("Nothing"),
            false => boxes(p.learns.iter().map(|l| self.learnt(l, true)).collect()),
        });
        if !p.tells.is_empty() {
            out.push(section("Says"));
            out.push(boxes(p.tells.iter().map(pill).collect()));
        }
        if !p.misses.is_empty() {
            out.push(section("Misses"));
            let rows = p
                .misses
                .iter()
                .map(|t| column([pill(t)].into_iter().chain(self.missed(t).map(small))).gap(2.));
            out.push(boxes(rows.collect()));
        }
        out
    }

    fn while_there(&self, p: &Person) -> String {
        let reached = self.talk.parts.iter().filter(|p| p.reached);
        let all = reached.clone().count();
        let there = reached
            .clone()
            .filter(|q| !self.unseen.parts.contains(&q.line))
            .count();
        let hidden = (reached.flat_map(|q| &q.here)).any(|h| h.name == p.name && h.hidden);
        let how = if hidden { "Listening in secret" } else { "There" };
        match there {
            0 => "Never there".into(),
            _ if there == all => format!("{how} in every part"),
            _ => format!("{how} in {there} of {all} parts"),
        }
    }
}
