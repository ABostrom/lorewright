//! The Details panel, as plain data.
//!
//! Every control's key is what it does, then the note it does it to: `set`, `add`, `pick`... So text
//! sent on leaving a box lands on the box's own note, even when another was opened to leave it.

use std::collections::HashMap;

use lorewright_core::Vault;
use lorewright_core::ops::Ops;
use lorewright_core::search::{Mention, readable, unlinked_mentions};
use lorewright_panel::*;

use lorewright_fields::{self as form, Control, Row};

pub fn spec() -> PanelSpec {
    PanelSpec::new("details", "Details", Dock::Right, &make)
        .tip("The current note's traits, fields and links")
        .icon("list")
        // Under the note in the Map workspace; at the side everywhere else.
        .slots(vec![
            Slot::new("*", Dock::Right),
            Slot::new("Map", Dock::Right).stack(1).height(280.),
        ])
        .was(&["Details"])
}

pub fn make(cx: &Cx, _: Saved) -> Box<dyn Panel> {
    let mut d = Details::default();
    d.look(cx);
    Box::new(d)
}

#[derive(Default)]
struct Details {
    /// The notes that link to the open one, by path.
    back: Vec<String>,
    /// The notes that name it without a link, by path, and where.
    named: Vec<(String, Mention)>,
    /// What boxes and menus were given that the vault doesn't say yet, by key.
    typed: HashMap<String, Typed>,
    /// What the last edit did, or why it was refused.
    status: Option<(bool, String)>,
}

struct Typed {
    text: String,
    /// Why it wasn't taken; None while the change is being made.
    refused: Option<String>,
}

/// A key: what the control does, the note's path, and what else it needs to know.
fn key(parts: &[&str]) -> String {
    parts.join("\t")
}

fn small(t: impl Into<String>) -> Node {
    text(t).style("small")
}

fn section(title: &str) -> Node {
    small(title.to_uppercase()).muted().prop("pad-y", 8)
}

/// The small × beside something that can be taken off. Tab passes over it, to go from field to field
/// and never leave Enter on something that deletes.
fn cross(key: String, what: &str) -> Node {
    icon_button(key, "x", format!("Remove {what}"))
        .small()
        .muted()
        .no_tab()
}

impl Details {
    /// Find what refers to the open note: it goes through every note, so once, not in `view`.
    fn look(&mut self, cx: &Cx) {
        let v = cx.vault;
        let path = |i: usize| v.notes[i].rel.clone();
        (self.back, self.named) = match cx.note.and_then(|n| v.index_of(&n.rel)) {
            Some(i) => (
                v.backlinks(i).into_iter().map(path).collect(),
                unlinked_mentions(v, i, 50)
                    .into_iter()
                    .map(|m| (path(m.hit.note), m))
                    .collect(),
            ),
            None => Default::default(),
        };
    }

    /// Show how an edit to the note at `rel` went: here while it is the open one, else only a
    /// refusal, as a message, since nobody would see it otherwise.
    fn tell(&mut self, rel: &str, result: Result<String, String>, cx: &mut Cx) {
        if cx.note.is_some_and(|n| n.rel == rel) {
            self.status = Some(match result {
                Ok(line) => (true, line),
                Err(why) => (false, why),
            });
        } else if let Err(why) = result {
            let name = rel.rsplit('/').next().unwrap_or(rel).trim_end_matches(".md");
            cx.say_error(format!("{name}: {why}"));
        }
    }

    /// Ask for one change to the note at `rel`. False when it was refused outright.
    fn change(
        &mut self,
        done: &str,
        rel: &str,
        label: String,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
        cx: &mut Cx,
    ) -> Result<(), String> {
        let asked = cx.change(done, &label, f);
        if let Err(why) = &asked {
            self.tell(rel, Err(why.clone()), cx);
        }
        asked
    }

    /// Set a field, or empty it with no values.
    fn set(
        &mut self,
        done: &str,
        rel: &str,
        field: &str,
        values: &[String],
        cx: &mut Cx,
    ) -> Result<(), String> {
        let label = format!("set {field}");
        self.change(done, rel, label, |ops| ops.set(rel, field, values), cx)
    }

    fn add(&mut self, done: &str, rel: &str, field: &str, item: &str, cx: &mut Cx) -> Result<(), String> {
        let label = format!("add to {field}");
        self.change(done, rel, label, |ops| ops.add(rel, field, &[item.into()]), cx)
    }

    /// Keep what a control was given until the vault says it too, or say why it can't be.
    fn hold(&mut self, key: &str, text: &str, asked: Result<(), String>) {
        let refused = asked.err();
        self.typed.insert(
            key.into(),
            Typed {
                text: text.into(),
                refused,
            },
        );
    }

    fn clicked(&mut self, key: &str, cx: &mut Cx) {
        let parts: Vec<&str> = key.split('\t').collect();
        let _ = match parts.as_slice() {
            ["drop", rel, t] => {
                let label = format!("drop trait {t}");
                self.change(key, rel, label, |ops| ops.retype(rel, &[], &[t.to_string()]), cx)
            }
            ["clear", rel, field, _] => self.set(key, rel, field, &[], cx),
            ["remove", rel, field, _, item] => {
                let label = format!("remove from {field}");
                self.change(
                    key,
                    rel,
                    label,
                    |ops| ops.remove(rel, field, &[item.to_string()]),
                    cx,
                )
            }
            ["new", rel] => {
                cx.ask("new-note", Props::new().with("like", *rel));
                Ok(())
            }
            ["mend", id] => {
                if let Some(p) = cx.findings().iter().find(|p| p.id == *id) {
                    cx.mend(p);
                }
                Ok(())
            }
            ["link", rel, from, line, said] => {
                let line = line.parse().unwrap_or(0);
                let target = form::name_in_link(cx.vault, rel);
                let label = format!("link {said}");
                self.change(
                    key,
                    rel,
                    label,
                    |ops| ops.link_mention(from, line, said, &target),
                    cx,
                )
            }
            _ => Ok(()),
        };
    }

    fn changed(&mut self, key: &str, text: &str, cx: &mut Cx) {
        let parts: Vec<&str> = key.split('\t').collect();
        let vault = cx.vault;
        let Some(note) = parts.get(1).and_then(|rel| vault.index_of(rel)) else {
            return;
        };
        let (note, text) = (&vault.notes[note], text.trim());
        match parts.as_slice() {
            ["trait", rel] if !text.is_empty() => {
                let label = format!("add trait {text}");
                let _ = self.change(key, rel, label, |ops| ops.retype(rel, &[text.into()], &[]), cx);
            }
            ["pick", rel, field] if !text.is_empty() => {
                // As a link, since a field of plain text can hold one too.
                let to = format!("[[{}]]", form::name_in_link(vault, text));
                let _ = if matches!(Row::of(note, cx.schema, field).control, Control::Links(_)) {
                    self.add(key, rel, field, &to, cx)
                } else {
                    self.set(key, rel, field, &[to], cx)
                };
            }
            ["add", rel, field] => {
                if text.is_empty() {
                    self.typed.remove(key);
                    return;
                }
                let asked = self.add(key, rel, field, text, cx);
                self.hold(key, text, asked);
            }
            ["set", rel, field] => {
                let row = Row::of(note, cx.schema, field);
                let held = self.typed.get(key);
                // Enter and then leaving the box is still one change.
                if held.is_some_and(|t| t.refused.is_none() && t.text == text) {
                    return;
                }
                if held.is_none_or(|t| t.refused.is_some()) && text == row.text() {
                    if self.typed.remove(key).is_some() {
                        self.status = None;
                    }
                    return;
                }
                let asked = match row.control.refuses(field, text) {
                    Some(why) => {
                        self.tell(rel, Err(why.clone()), cx);
                        Err(why)
                    }
                    None => {
                        let values: &[String] = if text.is_empty() { &[] } else { &[text.into()] };
                        self.set(key, rel, field, values, cx)
                    }
                };
                self.hold(key, text, asked);
            }
            _ => {}
        }
    }

    /// One field of the form: its name, then the control its type calls for.
    fn field(&self, vault: &Vault, rel: &str, line: &Row) -> Node {
        let field = line.field.as_str();
        let set = key(&["set", rel, field]);
        let held = |k: &str| self.typed.get(k);
        let now = held(&set).map_or_else(|| line.text(), |t| t.text.clone());
        let refused = |k: &str| held(k).and_then(|t| t.refused.clone());
        let value = match &line.control {
            Control::Choice(values) => {
                let mut options: Vec<Node> = values.iter().map(|v| option(v, v)).collect();
                if !now.is_empty() && !values.contains(&now) {
                    // Written by hand, or from before the trait's values changed.
                    options.push(option(&now, &now).disabled(true));
                }
                // Nothing to take back while it is empty: then the box says "Choose…".
                if !now.is_empty() {
                    options.extend([divider(), option("", "None")]);
                }
                // As wide as its words, not stretched across the column.
                row([select(set, now, options).prop("placeholder", "Choose…").small()])
            }
            Control::Link(kinds) | Control::Links(kinds) => {
                let many = matches!(line.control, Control::Links(_));
                let items = line.items();
                let links = items.iter().enumerate().map(|(n, item)| {
                    let make = (kinds.len() == 1).then(|| kinds[0].clone());
                    let shown = form::link_shown(item);
                    let off = if many {
                        key(&["remove", rel, field, &n.to_string(), item])
                    } else {
                        key(&["clear", rel, field, &n.to_string()])
                    };
                    row([
                        note(form::link_path(vault, item))
                            .prop("text", shown.clone())
                            .maybe("make", make),
                        cross(off, &shown),
                    ])
                    .gap(4.)
                    .align("center")
                });
                let label = match (many, items.is_empty()) {
                    (true, _) => "+ add",
                    (false, true) => "+ choose",
                    (false, false) => "change",
                };
                let pick = pick_note(key(&["pick", rel, field]), label, form::pick_title(field, kinds))
                    .style("ghost")
                    .small()
                    .muted()
                    .when(!kinds.is_empty(), |p| p.prop("traits", kinds.clone()));
                column(links).child(row([pick])).gap(2.)
            }
            Control::List => {
                let items = line.items().into_iter().enumerate().map(|(n, item)| {
                    let off = key(&["remove", rel, field, &n.to_string(), &item]);
                    row([text(item.clone()), cross(off, &item)])
                        .gap(4.)
                        .align("center")
                });
                let add = key(&["add", rel, field]);
                let text = held(&add).map(|t| t.text.clone()).unwrap_or_default();
                let error = refused(&add);
                column(items).gap(2.).child(
                    input(add, text)
                        .prop("placeholder", "Add, then Enter")
                        .prop("enter", true)
                        .maybe("error", error)
                        .small(),
                )
            }
            Control::Number | Control::Date | Control::Text => {
                let error = refused(&set);
                let hint = match line.control {
                    Control::Number => "A number",
                    Control::Date => "YYYY-MM-DD",
                    _ => "",
                };
                input(set, now)
                    .prop("placeholder", hint)
                    .maybe("error", error)
                    .small()
            }
        };
        let name = text(field).muted().prop("lines", 1).width(110.);
        row([
            name.when(line.raw.is_none(), |n| n.prop("opacity", 0.7)),
            column([value]).grow(),
        ])
        .gap(8.)
        .align("start")
    }
}

impl Panel for Details {
    fn view(&mut self, cx: &Cx) -> Node {
        let Some(n) = cx.note else {
            return nothing("No note open.");
        };
        let rel = n.rel.as_str();
        let mut body = vec![heading(3, n.stem.clone()), small(rel).muted()];

        let mut traits: Vec<Node> = Vec::new();
        if n.traits.is_empty() {
            traits.push(badge("no traits").colour("warning"));
        }
        for (k, c) in n.traits.iter().enumerate() {
            if !n.traits[..k].contains(c) {
                let off = cross(key(&["drop", rel, c]), c);
                traits.push(row([badge(c).colour("accent"), off]).align("center"));
            }
        }
        let more = form::traits_to_add(n, cx.schema);
        traits.push(
            select(
                key(&["trait", rel]),
                "",
                more.into_iter()
                    .map(|(t, about)| option(&t, &t).prop("about", about)),
            )
            .prop("placeholder", "+ trait")
            .prop("search", true)
            .small()
            .width(90.),
        );
        body.push(row(traits).prop("wrap", true).gap(4.).align("center"));
        body.push(row([button(key(&["new", rel]), "+ New note from here…")
            .style("link")
            .small()]));
        if let Some((ok, line)) = &self.status {
            body.push(small(line).colour(if *ok { "muted" } else { "danger" }));
        }

        let (has, empty) = form::rows(n, cx.schema);
        body.push(section("Fields"));
        body.extend(has.iter().map(|r| self.field(cx.vault, rel, r)));
        if !empty.is_empty() {
            body.push(section("Still to fill"));
            body.extend(empty.iter().map(|r| self.field(cx.vault, rel, r)));
        }

        if !cx.findings().is_empty() {
            body.push(section("Problems"));
            body.extend(cx.findings().iter().map(|p| {
                let colour = if p.warning { "warning" } else { "danger" };
                let told = column([small(&p.kind).colour(colour), text(&p.message)]).gap(2.);
                if p.fix.is_empty() {
                    return told;
                }
                let mend = button(key(&["mend", &p.id]), &p.fix)
                    .small()
                    .tip("See what this changes before it is made");
                column([told, row([mend])]).gap(4.)
            }));
        }

        let (back, named) = (&self.back, &self.named);
        body.push(section(&format!("Linked from ({})", back.len())));
        body.extend(back.iter().map(note));

        if !named.is_empty() {
            body.push(section(&format!("Unlinked mentions ({})", named.len())));
            body.extend(named.iter().map(|(from, m)| {
                let line = m.hit.line.to_string();
                let link = button(key(&["link", rel, from, &line, &m.said]), "Link it")
                    .style("ghost")
                    .small()
                    .tip(format!("Make “{}” a link to this note", m.said));
                column([
                    row([note(from), link]).prop("justify", "between").gap(8.),
                    small(readable(&m.hit.text)).muted(),
                ])
                .gap(2.)
            }));
        }
        scroll(&key(&["details", rel]), [column(body).gap(4.).pad(12.)])
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Clicked(c) => self.clicked(&c.key, cx),
            Event::Changed {
                key,
                value,
                done: true,
                ..
            } => match value {
                Value::Text(text) => self.changed(&key, &text, cx),
                Value::Number(n) => self.changed(&key, &n.to_string(), cx),
                Value::Int(n) => self.changed(&key, &n.to_string(), cx),
                _ => cx.same(),
            },
            Event::Done { key, result, .. } => {
                match &result {
                    Ok(_) => {
                        self.typed.remove(&key);
                    }
                    Err(why) => {
                        if let Some(t) = self.typed.get_mut(&key) {
                            t.refused = Some(why.clone());
                        }
                    }
                }
                let rel = key.split('\t').nth(1).unwrap_or_default().to_string();
                self.tell(&rel, result.map(|a| a.line), cx);
            }
            Event::NoteOpened => {
                self.status = None;
                self.typed.retain(|_, t| t.refused.is_none());
                self.look(cx);
            }
            Event::VaultChanged => self.look(cx),
            Event::Checked => {}
            _ => cx.same(),
        }
    }
}
