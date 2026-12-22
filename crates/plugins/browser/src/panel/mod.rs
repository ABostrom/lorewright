//! The Content Browser as a 2.0 panel ([`lorewright_panel`]): the same controls as [`crate::view`],
//! as plain data. They all edit one filter state (`lorewright_core::browse::State`); the query bar
//! always shows that state as a query, and what is typed there is read back into the controls.
//!
//! This file holds the state and what each event does to it; the others draw it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;

use lorewright_core::browse::{self, Kind, Mode, Output, State};
use lorewright_core::views::{Edit, View};
use lorewright_panel::*;

mod bar;
mod details;
mod dialogs;
mod left;
mod results;
#[cfg(test)]
mod tests;

use dialogs::Asking;
use results::LIST;

pub fn make(cx: &Cx, saved: Saved) -> Box<dyn Panel> {
    Box::new(Browser::new(cx, saved))
}

/// The keys the panel answers while it has the keyboard; the list does the arrows, Home, End, Enter
/// and Ctrl A by itself.
pub const KEYS: &[(&str, &str)] = &[("escape", "let-go"), ("delete", "delete")];

struct Browser {
    /// The vault's content browser settings (`.lorewright/browse.toml`).
    config: browse::Config,
    state: State,
    /// The same as a query: what a replacement of this panel would start from.
    query: String,
    out: Output,
    /// The state the results were last scrolled to the top for.
    shown: State,
    /// Goes up when the results or how they look change.
    rev: usize,
    /// How many notes have each trait: a note counts under each of its own.
    traits: BTreeMap<String, usize>,
    /// Tags among the notes the other filters leave.
    tags: Vec<String>,
    /// Left-column sections folded away by their heading.
    folded: BTreeSet<String>,
    /// The field whose options are open: from the sentence, "narrow by" or a column's button.
    open: Option<String>,
    options: Vec<String>,
    /// The note in Details: the one clicked last, by path.
    at: Option<String>,
    /// Every note picked, by path, the last one clicked last. The menu acts on all of them.
    picked: Vec<String>,
    /// What is in the query bar while someone types there or it can't run. Otherwise it shows the
    /// state.
    bar: Option<String>,
    /// Why the query in the bar can't run. The results stay those of the last one that did.
    bar_error: Option<String>,
    /// The same for the range and contains boxes, by field.
    boxes: HashMap<String, String>,
    /// The saved view being renamed, and its new name so far.
    naming: Option<(String, String)>,
    asking: Option<Asking>,
    /// Pictures by note path, from the vault's folder. None: it has none.
    pictures: HashMap<String, Option<String>>,
}

/// What is kept while the panel is shut.
#[derive(serde::Serialize, serde::Deserialize)]
struct Kept {
    state: State,
    folded: BTreeSet<String>,
}

fn ctx<'a>(cx: &Cx<'a>, config: &'a browse::Config) -> browse::Ctx<'a> {
    browse::Ctx::new(&cx.vault.notes, cx.schema, config)
}

impl Browser {
    fn new(cx: &Cx, saved: Saved) -> Self {
        let config = browse::Config::load(&cx.vault.root);
        let kept = serde_json::from_str::<Kept>(&saved.own).ok();
        let (state, folded) = match kept {
            Some(k) => (k.state, k.folded),
            None => {
                let base = State {
                    mode: match saved.shared.text("mode") {
                        Some("table") => Mode::Table,
                        _ => Mode::Grid,
                    },
                    ..State::default()
                };
                let query = saved.shared.text("query").unwrap_or_default();
                (read_query(&ctx(cx, &config), base, query), BTreeSet::new())
            }
        };
        let out = browse::run(&ctx(cx, &config), &state);
        let mut b = Browser {
            config,
            shown: state.clone(),
            state,
            query: String::new(),
            out,
            rev: 0,
            traits: BTreeMap::new(),
            tags: Vec::new(),
            folded,
            open: None,
            options: Vec::new(),
            at: None,
            picked: Vec::new(),
            bar: None,
            bar_error: None,
            boxes: HashMap::new(),
            naming: None,
            asking: None,
            pictures: HashMap::new(),
        };
        b.read_vault(cx);
        b
    }

    /// Take in the vault as it now is.
    fn read_vault(&mut self, cx: &Cx) {
        self.config = browse::Config::load(&cx.vault.root);
        self.pictures.clear();
        self.traits.clear();
        for c in cx.vault.notes.iter().flat_map(|n| &n.components) {
            *self.traits.entry(c.clone()).or_default() += 1;
        }
        // A note deleted or renamed is let go.
        let there = |rel: &String| cx.vault.index_of(rel).is_some();
        self.picked.retain(there);
        self.at = self.at.take().filter(there);
        self.refresh(cx);
    }

    /// Run the engine for the state as it now is.
    fn refresh(&mut self, cx: &Cx) {
        let ctx = ctx(cx, &self.config);
        self.out = browse::run(&ctx, &self.state);
        self.query = browse::to_query(&ctx, &self.state);
        self.rev += 1;
        let mut tags = browse::options(&ctx, &self.state, "tags");
        for t in self.state.values("tags") {
            if !tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                tags.push(t);
            }
        }
        tags.sort_by_key(|t| t.to_lowercase());
        self.tags = tags;
        self.options = match self.open.as_deref() {
            None | Some("+fields") => Vec::new(),
            Some("traits") => self.traits.keys().cloned().collect(),
            Some(f) => browse::options(&ctx, &self.state, f),
        };
    }

    fn kind(&self, field: &str, cx: &Cx) -> Kind {
        let column = self.out.columns.iter().find(|c| c.field == field);
        column.map_or_else(|| ctx(cx, &self.config).kind(&self.state, field), |c| c.kind)
    }

    /// Whether a field is narrowed by typing in a box, not by picking values.
    fn is_typed(&self, field: &str, cx: &Cx) -> bool {
        matches!(self.kind(field, cx), Kind::Number | Kind::Text)
    }

    // ---- moving the state ----

    /// Change the state from a control. When that moves it, the query bar shows it again.
    fn edit(&mut self, cx: &Cx, f: impl FnOnce(&mut State)) {
        let before = self.state.clone();
        f(&mut self.state);
        if self.state != before {
            self.bar = None;
            self.bar_error = None;
        }
        self.refresh(cx);
    }

    /// Start over from another state: a trait, a saved view, a query handed over.
    fn set_state(&mut self, state: State, cx: &Cx) {
        self.state = state;
        self.bar = None;
        self.bar_error = None;
        self.boxes.clear();
        self.open = None;
        self.refresh(cx);
    }

    fn load_query(&mut self, q: &str, cx: &Cx) {
        let base = State {
            mode: self.state.mode,
            ..State::default()
        };
        let state = read_query(&ctx(cx, &self.config), base, q);
        self.set_state(state, cx);
    }

    /// A trait from the list: a fresh start on it, as if `Settlement` were typed.
    fn pick_trait(&mut self, t: Option<&str>, cx: &mut Cx) {
        // A fresh start isn't an edit of the view that was loaded.
        if cx.saved_views().loaded.is_some() {
            cx.edit_views(Edit::Load { name: None });
        }
        let state = State {
            traits: t.map(str::to_string).into_iter().collect(),
            mode: self.state.mode,
            ..State::default()
        };
        self.set_state(state, cx);
    }

    /// What was typed in the query bar: read back into the controls when it parses, else say why
    /// not and keep the results of the last query that ran. While someone types, the bar keeps
    /// their words; once they are done, it shows the state they came to.
    fn type_query(&mut self, text: String, done: bool, cx: &Cx) {
        if text == self.bar.clone().unwrap_or_else(|| self.query.clone()) {
            // Nothing new was typed: they only left the box.
            if done && self.bar_error.is_none() {
                self.bar = None;
            }
            return;
        }
        match browse::from_query(&ctx(cx, &self.config), &self.state, &text) {
            Ok(state) => {
                // A trait that came or went changes which fields there are.
                if state.traits != self.state.traits {
                    self.open = None;
                }
                self.state = state;
                self.boxes.clear();
                self.bar_error = None;
                self.bar = (!done).then_some(text);
                self.refresh(cx);
            }
            Err(e) => {
                self.bar_error = Some(e);
                self.bar = Some(text);
            }
        }
    }

    /// What a range or contains box holds.
    fn box_text(&self, field: &str) -> String {
        (self.boxes.get(field).cloned()).unwrap_or_else(|| self.state.values(field).join(", "))
    }

    /// Why a range box's text isn't a range.
    fn box_error(&self, field: &str, text: &str, cx: &Cx) -> Option<String> {
        (self.kind(field, cx) == Kind::Number && !text.trim().is_empty())
            .then(|| browse::parse_ranges(text).err())?
    }

    fn type_box(&mut self, field: &str, text: String, done: bool, cx: &Cx) {
        let bad = self.box_error(field, &text, cx).is_some();
        // A range that doesn't parse leaves the last good filter in place.
        if !bad && text != self.box_text(field) {
            self.edit(cx, |s| s.set(field, &text));
        }
        if done && !bad {
            self.boxes.remove(field);
        } else {
            self.boxes.insert(field.to_string(), text);
        }
    }

    /// Take a field's filter off, and empty its box.
    fn clear_field(&mut self, field: &str, cx: &Cx) {
        self.boxes.remove(field);
        self.edit(cx, |s| s.remove(field, None));
    }

    fn open_field(&mut self, field: Option<&str>, cx: &Cx) {
        self.open = field.map(str::to_string);
        self.refresh(cx);
    }

    fn toggle_open(&mut self, field: &str, cx: &Cx) {
        let shut = self.open.as_deref() == Some(field);
        self.open_field((!shut).then_some(field), cx);
    }

    // ---- saved views ----

    /// A name for the current view, read off the sentence: "Deceased characters of the Firebrand
    /// Empire".
    fn suggested_name(&self) -> String {
        // The order isn't part of the name: "…, by importance, highest first" is left off.
        let parts = self.out.sentence.iter().map(|p| p.text.as_str());
        let s: String = parts.filter(|t| !t.starts_with(", by ")).collect();
        let s = s.trim().trim_start_matches("Showing ").trim_end_matches('.');
        let mut c = s.chars();
        match c.next() {
            Some(first) => first.to_uppercase().collect::<String>() + c.as_str(),
            None => "My view".into(),
        }
    }

    /// What is on show, as a saved view.
    fn as_view(&self, name: String) -> View {
        View {
            name,
            query: self.query.clone(),
            state: Some(self.state.clone()),
        }
    }

    /// Whether the browser has moved away from the view it loaded.
    fn view_changed(&self, view: &View) -> bool {
        match &view.state {
            Some(s) => *s != self.state,
            None => view.query != self.state.query,
        }
    }

    fn load_view(&mut self, view: View, cx: &mut Cx) {
        cx.edit_views(Edit::Load {
            name: Some(view.name.clone()),
        });
        self.naming = None;
        match view.state {
            Some(state) => self.set_state(state, cx),
            None => self.load_query(&view.query, cx),
        }
    }

    /// A button of the loaded view, or one of the list's.
    fn view_button(&mut self, act: &str, k: usize, cx: &mut Cx) {
        let Some(view) = cx.saved_views().list.get(k).cloned() else {
            return;
        };
        match act {
            "view" => self.load_view(view, cx),
            "v-upd" => {
                let name = view.name.clone();
                let view = self.as_view(view.name);
                cx.edit_views(Edit::Set { name, view });
            }
            "v-ren" => {
                self.naming = Some((view.name.clone(), view.name));
                cx.focus("name");
            }
            "v-cln" => {
                let after = Some(view.name.clone());
                let name = format!("{} copy", view.name);
                let view = View { name, ..view };
                cx.edit_views(Edit::Add { view, after });
            }
            "v-del" => {
                self.naming = None;
                cx.edit_views(Edit::Remove { name: view.name });
            }
            _ => {}
        }
    }

    // ---- events ----

    fn clicked(&mut self, c: &Click, cx: &mut Cx) {
        match c.key.as_str() {
            "view-mode" => self.edit(cx, |s| {
                s.mode = match s.mode {
                    Mode::Grid => Mode::Table,
                    Mode::Table => Mode::Grid,
                }
            }),
            // One click: the current view goes into Saved views, named from its sentence.
            "save-view" => {
                let view = self.as_view(self.suggested_name());
                cx.edit_views(Edit::Add { view, after: None });
            }
            "undo-delete" => cx.edit_views(Edit::PutBack),
            "name-ok" => {
                // Only the name changes, whatever the view has come to hold meanwhile.
                if let Some((name, to)) = self.naming.take()
                    && let Some(k) = cx.saved_views().index(&name)
                {
                    let old = cx.saved_views().list[k].clone();
                    let view = View { name: to, ..old };
                    cx.edit_views(Edit::Set { name, view });
                }
            }
            "name-cancel" => self.naming = None,
            "add-filter" => self.toggle_open("+fields", cx),
            "opt-done" => self.open_field(None, cx),
            "opt-clear" => {
                if let Some(f) = self.open.clone() {
                    self.clear_field(&f, cx);
                }
            }
            "way-all" => self.pick_trait(None, cx),
            "open-note" => {
                if let Some(rel) = &self.at {
                    cx.open(rel);
                }
            }
            "narrow-like" => self.narrow_like(cx),
            "dialog-ok" => self.dialog_ok(cx),
            "dialog-cancel" => self.asking = None,
            key => {
                if let Some((what, arg)) = key.split_once(':') {
                    self.clicked_one(what, arg, c, cx);
                }
            }
        }
    }

    /// A click on one of several: `what:arg`.
    fn clicked_one(&mut self, what: &str, arg: &str, c: &Click, cx: &mut Cx) {
        match what {
            "show-in" => {
                let q = self.query.clone();
                cx.hand(arg, q);
            }
            "fold" => {
                if !self.folded.remove(arg) {
                    self.folded.insert(arg.into());
                }
            }
            "way" => self.pick_trait(Some(arg), cx),
            "view" | "v-upd" | "v-ren" | "v-cln" | "v-del" => {
                if let Ok(k) = arg.parse() {
                    self.view_button(what, k, cx);
                }
            }
            "tag" => self.edit(cx, |s| s.toggle("tags", arg)),
            // The sentence's words and the table's filter buttons.
            "part" | "filter" => {
                let field = match what {
                    "part" => (arg.parse().ok())
                        .and_then(|k: usize| self.out.sentence.get(k)?.field.clone())
                        .unwrap_or_default(),
                    _ => arg.to_string(),
                };
                self.toggle_open(&field, cx);
            }
            "narrow" => self.open_field(Some(arg), cx),
            "opt" => match self.open.clone().as_deref() {
                Some("traits") => self.edit(cx, |s| {
                    if s.traits.iter().any(|t| t == arg) {
                        s.traits.retain(|t| t != arg);
                    } else {
                        s.traits.push(arg.into());
                    }
                }),
                Some(f) => self.edit(cx, |s| s.toggle(f, arg)),
                None => {}
            },
            // A chip: take a filter off, or put a suggested one on.
            "on" | "try" => {
                let Some((field, value)) = arg.split_once(':') else {
                    return;
                };
                if what == "try" {
                    self.edit(cx, |s| s.add(field, value));
                } else if self.is_typed(field, cx) {
                    self.clear_field(field, cx);
                } else {
                    self.edit(cx, |s| s.remove(field, Some(value)));
                }
            }
            "sort" => {
                let by = self.out.sort.clone();
                self.edit(cx, |s| s.sort_by(arg, &by));
            }
            "value" => {
                if let Some((field, value)) = arg.split_once(':') {
                    self.edit(cx, |s| s.add(field, value));
                }
            }
            "like" => self.pick(arg, c, cx),
            // A result: a middle click opens it in a new tab, as in a web browser.
            "n" if c.middle => cx.open_as(arg, true, false),
            "n" if c.count == 2 => cx.open(arg),
            _ => cx.same(),
        }
    }

    fn changed(&mut self, key: &str, text: String, done: bool, cx: &mut Cx) {
        match key {
            "search" => self.edit(cx, |s| s.search = text),
            "query" => self.type_query(text, done, cx),
            "name" => {
                if let Some((_, name)) = &mut self.naming {
                    *name = text;
                }
            }
            "dialog-text" => {
                if let Some(a) = &mut self.asking {
                    a.text = text;
                }
            }
            "menu" => self.menu_pick(&text, cx),
            _ => match key.split_once(':') {
                // One field's box may be on show twice: under its heading, and as the open options.
                Some(("box" | "openbox", field)) => self.type_box(field, text, done, cx),
                _ => cx.same(),
            },
        }
    }

    fn command(&mut self, what: &str, cx: &mut Cx) {
        match what {
            "let-go" if self.open.is_some() => self.open_field(None, cx),
            "let-go" if self.picked.len() > 1 => self.picked = self.at.iter().cloned().collect(),
            "delete" if !self.picked.is_empty() => self.ask(dialogs::What::Delete, cx),
            _ => cx.same(),
        }
    }
}

/// A query as browser state: what the controls can hold goes into them, the rest stays a query. One
/// that doesn't parse is kept whole, so its error shows.
fn read_query(ctx: &browse::Ctx, base: State, q: &str) -> State {
    browse::from_query(ctx, &base, q).unwrap_or_else(|_| State {
        query: q.to_string(),
        ..base
    })
}

impl Panel for Browser {
    fn view(&mut self, cx: &Cx) -> Node {
        let mut main = vec![self.toolbar(cx)];
        main.extend(self.naming_row());
        main.push(self.query_row());
        main.push(self.sentence());
        main.extend(self.option_strip(cx));
        main.extend(self.chips(cx));
        main.push(self.results(cx));
        let line = || divider().prop("axis", "y");
        let mut all = vec![self.left(cx), line(), column(main).gap(2.).grow()];
        if let Some(d) = self.details(cx) {
            all.extend([line(), d]);
        }
        all.extend(self.dialog(cx));
        row(all).align("stretch").grow()
    }

    fn rows(&mut self, _: &str, range: Range<usize>, cx: &Cx) -> Vec<Node> {
        let notes = self.out.results[range].to_vec();
        match self.state.mode {
            Mode::Grid => notes.into_iter().map(|i| self.tile(i, cx)).collect(),
            Mode::Table => notes.into_iter().map(|i| self.table_row(i, cx)).collect(),
        }
    }

    fn keys(&mut self, _: &str, range: Range<usize>, cx: &Cx) -> Vec<String> {
        let notes = self.out.results[range].iter();
        notes.map(|&i| results::key(&cx.vault.notes[i].rel)).collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Clicked(c) => self.clicked(&c, cx),
            Event::Changed {
                key,
                value: Value::Text(text),
                done,
                ..
            } => self.changed(&key, text, done, cx),
            Event::Selected { keys, .. } => {
                let rels = keys.iter().filter_map(|k| k.strip_prefix("n:"));
                self.picked = rels.map(str::to_string).collect();
                // With nothing left picked, Details keeps the note it shows.
                self.at = self.picked.last().cloned().or(self.at.take());
            }
            Event::Opened { row, .. } => {
                if let Some(rel) = row.strip_prefix("n:") {
                    cx.open(rel);
                }
            }
            Event::Dismissed { key, .. } if key == "dialog" => self.asking = None,
            Event::Command { name, .. } => self.command(&name, cx),
            Event::Done { key, result, .. } => self.done(&key, result, cx),
            // "Show in browser" from another panel: its query becomes ours.
            Event::Query(q) => self.load_query(&q, cx),
            // A saved view chosen in the Outliner.
            Event::View { name, query, .. } => {
                let saved = cx.saved_views();
                match saved.index(&name) {
                    Some(k) => self.load_view(saved.list[k].clone(), cx),
                    None => self.load_query(&query, cx),
                }
            }
            Event::VaultChanged => self.read_vault(cx),
            // The open note is outlined.
            Event::NoteOpened => self.rev += 1,
            Event::ViewsChanged => {}
            _ => cx.same(),
        }
        // New filters start the results at the top; a change to the vault keeps the place.
        if self.shown != self.state && !self.out.results.is_empty() {
            self.shown = self.state.clone();
            cx.reveal(LIST, 0);
        }
    }

    fn save(&self) -> Saved {
        let kept = Kept {
            state: self.state.clone(),
            folded: self.folded.clone(),
        };
        let mode = match self.state.mode {
            Mode::Grid => "grid",
            Mode::Table => "table",
        };
        Saved::own(serde_json::to_string(&kept).unwrap_or_default())
            .with(Props::new().with("mode", mode).with("query", self.query.clone()))
    }
}
