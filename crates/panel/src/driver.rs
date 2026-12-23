//! Tests a panel without a window: open it on a vault, click what a user would, read what it shows.
//!
//! ```
//! use lorewright_panel::{Cx, Driver, Event, Node, Panel, Saved, button, column, text};
//!
//! struct Counter(u32);
//! impl Panel for Counter {
//!     fn view(&mut self, _: &Cx) -> Node {
//!         column([text(format!("{} so far", self.0)), button("add", "Add one")])
//!     }
//!     fn event(&mut self, e: Event, _: &mut Cx) {
//!         if matches!(&e, Event::Clicked(c) if c.key == "add") {
//!             self.0 += 1;
//!         }
//!     }
//! }
//!
//! let vault = lorewright_core::Vault::empty();
//! let mut d = Driver::open(|_, _| Box::new(Counter(0)), vault, None);
//! d.click("add");
//! assert!(d.shows("1 so far"));
//! ```
//!
//! After every event it asks for the tree, every layer and the rows on show, as the app would, and
//! fails the test on anything the interface doesn't have ([`Node::problems`]).

use lorewright_core::{Schema, Vault};

use crate::canvas::{Point, Shape};
use crate::event::{Answer, Click, Drag, Drop, Event, Mods, Request};
use crate::node::Node;
use crate::panel::{Around, Cx, Found, Panel, Saved, Taker};
use crate::value::{Props, Value};

/// How many rows of a list the driver asks for: a screenful.
const ROWS: usize = 50;

pub struct Driver {
    panel: Box<dyn Panel>,
    vault: Vault,
    schema: Option<Schema>,
    note: Option<usize>,
    around: Around,
    plugin: String,
    tree: Node,
    /// Shapes by canvas and layer, kept until the layer's `rev` changes, as the app keeps them.
    shapes: Vec<Layer>,
    /// The rows last asked for, by list.
    rows: Vec<(String, Vec<Node>)>,
    requests: Vec<Request>,
}

/// What a list's props say about choosing its rows.
struct List {
    key: String,
    count: usize,
    one: bool,
    many: bool,
    cells: bool,
    selected: Vec<String>,
}

impl List {
    fn chooses(&self) -> bool {
        self.one || self.many
    }
}

struct Layer {
    canvas: String,
    key: String,
    rev: Option<String>,
    shapes: Vec<Shape>,
}

impl Driver {
    pub fn open(make: impl Fn(&Cx, Saved) -> Box<dyn Panel>, vault: Vault, schema: Option<Schema>) -> Self {
        Self::reopen(make, Saved::default(), vault, schema)
    }

    /// Open it as it was left.
    pub fn reopen(
        make: impl Fn(&Cx, Saved) -> Box<dyn Panel>,
        saved: Saved,
        vault: Vault,
        schema: Option<Schema>,
    ) -> Self {
        let panel = make(&Cx::new(&vault, schema.as_ref(), None), saved);
        // As the app has them: the vault's own, where it has a folder.
        let mut around = Around::default();
        if vault.root.join(".lorewright").is_dir() {
            around.views.list = lorewright_core::views::load(&vault.root);
        }
        let mut d = Driver {
            panel,
            vault,
            schema,
            note: None,
            around,
            plugin: "plugin".into(),
            tree: Node::default(),
            shapes: Vec::new(),
            rows: Vec::new(),
            requests: Vec::new(),
        };
        d.tell(Event::Started);
        d.draw();
        d
    }

    pub fn send(&mut self, event: Event) {
        if self.tell(event) {
            self.draw();
        }
    }

    /// Whether to draw it again. What it shares and changes of the views, it hears of at once.
    fn tell(&mut self, event: Event) -> bool {
        let mut cx = Cx::new(
            &self.vault,
            self.schema.as_ref(),
            self.note.map(|i| &self.vault.notes[i]),
        )
        .with(&self.around);
        self.panel.event(event, &mut cx);
        let (requests, redraw) = cx.finish();
        self.requests.extend(requests.iter().cloned());
        for r in requests {
            match r {
                Request::Share { topic, json } if topic.contains('/') => self.share(&topic, json),
                Request::Share { topic, json } => self.share(&format!("{}/{topic}", self.plugin), json),
                Request::EditViews(edit) => {
                    self.around.views.edit(edit);
                    self.send(Event::ViewsChanged);
                }
                _ => {}
            }
        }
        redraw
    }

    /// The plugin the panel belongs to, which its shared topics go under; `plugin` until this says.
    pub fn of(mut self, plugin: &str) -> Self {
        self.plugin = plugin.into();
        self
    }

    /// Share a value as another plugin's panel would, as `<plugin>/<topic>` (None clears it).
    pub fn share(&mut self, topic: &str, json: Option<String>) {
        match json.clone() {
            Some(j) => self.around.shared.insert(topic.into(), j),
            None => self.around.shared.remove(topic),
        };
        self.send(Event::shared(topic, json));
    }

    /// The vault's saved views, as the panel sees them.
    pub fn saved_views(&self) -> &lorewright_core::views::Saved {
        &self.around.views
    }

    pub fn set_saved_views(&mut self, saved: lorewright_core::views::Saved) {
        self.around.views = saved;
        self.send(Event::ViewsChanged);
    }

    /// Say which other panels take queries.
    pub fn set_takers(&mut self, takers: Vec<Taker>) {
        self.around.takers = takers;
        self.draw();
    }

    fn draw(&mut self) {
        let cx = Cx::new(
            &self.vault,
            self.schema.as_ref(),
            self.note.map(|i| &self.vault.notes[i]),
        )
        .with(&self.around);
        self.tree = self.panel.view(&cx);
        let mut problems = self.tree.problems();
        let mut layers = Vec::new();
        for canvas in self.tree.walk().filter(|n| n.kind == "canvas") {
            for layer in canvas.children.iter().filter(|l| l.kind == "layer") {
                let rev = layer.props.text("rev").map(str::to_string);
                let known = self
                    .shapes
                    .iter_mut()
                    .find(|l| l.canvas == canvas.key && l.key == layer.key && l.rev == rev);
                let shapes = match known {
                    Some(l) => std::mem::take(&mut l.shapes),
                    None => {
                        let new = self.panel.layer(&canvas.key, &layer.key, &cx);
                        problems.extend(new.iter().flat_map(Shape::problems));
                        new
                    }
                };
                layers.push(Layer {
                    canvas: canvas.key.clone(),
                    key: layer.key.clone(),
                    rev,
                    shapes,
                });
            }
        }
        self.shapes = layers;
        self.rows.clear();
        for list in self
            .tree
            .walk()
            .filter(|n| matches!(n.kind.as_str(), "list" | "table"))
        {
            let count = list.props.number("count").unwrap_or(0.) as usize;
            let want = 0..count.min(ROWS);
            let rows = self.panel.rows(&list.key, want.clone(), &cx);
            if rows.len() != want.len() {
                problems.push(format!(
                    "list '{}' gave {} rows for {want:?}",
                    list.key,
                    rows.len()
                ));
            }
            problems.extend(rows.iter().flat_map(Node::problems));
            let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
            if self.panel.keys(&list.key, want, &cx) != keys {
                problems.push(format!("list '{}': `keys` and `rows` disagree", list.key));
            }
            let mut once = std::collections::BTreeSet::new();
            if let Some(k) = keys.iter().find(|k| !once.insert(**k)) {
                problems.push(format!("list '{}' has two rows with the key '{k}'", list.key));
            }
            self.rows.push((list.key.clone(), rows));
        }
        assert!(problems.is_empty(), "the panel's tree: {}", problems.join("; "));
    }

    /// Click the widget or row with this key; it must be there, not disabled, and answer clicks.
    pub fn click(&mut self, key: &str) {
        self.click_as(key, Click::default());
    }

    /// [`Driver::click`] with keys held down or the middle button: the rest of `how` is filled in.
    pub fn click_as(&mut self, key: &str, how: Click) {
        let n = self.node(key);
        assert!(!n.props.flag("disabled"), "'{key}' is disabled");
        let answers = n.props.flag("clicks") || n.props.flag("sortable") || n.kind == "button";
        let click = Event::Clicked(Click {
            key: key.into(),
            count: how.count.max(1),
            ..how.clone()
        });
        let list = self.list_of(key).filter(|l| l.chooses() && !how.middle);
        assert!(answers || list.is_some(), "'{key}' doesn't answer clicks");
        if let Some(list) = list {
            let chosen = self.chosen_by(&list, key, how.mods);
            self.choose_keys(&list.key, chosen);
        }
        if answers {
            self.send(click);
        }
    }

    /// Click it twice, as the app sends it: a row without `clicks` is opened.
    pub fn double_click(&mut self, key: &str) {
        self.click(key);
        if self.node(key).props.flag("clicks") {
            let count = 2;
            self.send(Event::Clicked(Click::on(key).count(count)));
        } else {
            self.open_row(key);
        }
    }

    /// Enter on a row.
    pub fn open_row(&mut self, row: &str) {
        let key = self
            .list_of(row)
            .unwrap_or_else(|| panic!("'{row}' isn't a row"))
            .key;
        self.send(Event::opened(key, row));
    }

    /// Fold a tree's row that is open, or unfold one that is shut, by its arrow.
    pub fn fold(&mut self, row: &str) {
        let key = self
            .list_of(row)
            .unwrap_or_else(|| panic!("'{row}' isn't a row"))
            .key;
        let Some(Value::Flag(open)) = self.node(row).props.get("open") else {
            panic!("'{row}' doesn't fold")
        };
        let open = !open;
        self.send(Event::folded(key, row, open));
    }

    /// Choose rows of a list, on screen or not, the last one clicked last.
    pub fn choose(&mut self, list: &str, rows: &[&str]) {
        let l = self.list(list);
        assert!(l.chooses(), "the rows of '{list}' can't be chosen");
        assert!(l.many || rows.len() <= 1, "'{list}' takes one chosen row");
        let all = self.keys_of(&l);
        for r in rows {
            assert!(all.iter().any(|k| k == r), "'{list}' has no row '{r}'");
        }
        self.choose_keys(list, rows.iter().map(|r| r.to_string()).collect());
    }

    /// Ctrl A in a list.
    pub fn choose_all(&mut self, list: &str) {
        let l = self.list(list);
        assert!(l.many, "'{list}' takes one chosen row");
        let mut all = self.keys_of(&l);
        // The row the keyboard is on stays it.
        if let Some(i) = l.selected.last().and_then(|s| all.iter().position(|k| k == s)) {
            let at = all.remove(i);
            all.push(at);
        }
        self.choose_keys(list, all);
    }

    /// Choose cells of a table with `select`: cells, by their rows' keys and columns' values: drag from
    /// one corner to the other.
    pub fn choose_cells(&mut self, table: &str, from: (&str, &str), to: (&str, &str)) {
        let keys = [from, to].map(|(row, column)| self.cell(table, row, column));
        self.choose_keys(table, keys.to_vec());
    }

    fn cell(&mut self, table: &str, row: &str, column: &str) -> String {
        let l = self.list(table);
        assert!(l.cells, "the cells of '{table}' can't be chosen");
        assert!(
            self.keys_of(&l).iter().any(|k| k == row),
            "'{table}' has no row '{row}'"
        );
        let heads = self.node(table).children.iter();
        let mut heads = heads.filter(|h| h.kind == "column-head" && !h.props.flag("label"));
        assert!(
            heads.any(|h| h.props.text("value") == Some(column)),
            "'{table}' has no column '{column}' to choose in"
        );
        format!("{row}\t{column}")
    }

    /// Type over the first of the chosen cells, and press Enter. The panel must open a box in it.
    pub fn type_over(&mut self, table: &str, text: &str) {
        let key = self.typing_over(table, text);
        self.set(&key, text);
    }

    /// [`Driver::type_over`], still going on: the key of the box.
    pub fn typing_over(&mut self, table: &str, text: &str) -> String {
        let first: String = text.chars().take(1).collect();
        self.in_table(table, "typed", &[("text", &first)]);
        let is = |n: &&Node| n.kind == "input" && n.props.flag("focus");
        let rows = self.rows.iter().flat_map(|(_, rows)| rows);
        let opened = rows.flat_map(Node::walk).find(is).map(|n| n.key.clone());
        let key = opened.expect("a box opens in the cell");
        self.typing(&key, text);
        key
    }

    /// Paste on the chosen cells.
    pub fn paste(&mut self, table: &str, text: &str) {
        self.in_table(table, "pasted", &[("text", text)]);
    }

    /// Drag the corner of the chosen cells to another row.
    pub fn fill_to(&mut self, table: &str, row: &str) {
        let last = self.list(table).selected.last().cloned().unwrap_or_default();
        let column = last.rsplit('\t').next().unwrap_or_default().to_string();
        let cell = self.cell(table, row, &column);
        self.in_table(table, "filled", &[("cell", &cell)]);
    }

    fn in_table(&mut self, table: &str, what: &str, says: &[(&str, &str)]) {
        let l = self.list(table);
        let first = l.selected.first().cloned();
        let first = first.unwrap_or_else(|| panic!("no cell of '{table}' is chosen"));
        let mut props = Props::new().with("key", table).with("cell", first);
        for (k, v) in says {
            props = props.with(*k, *v);
        }
        self.send(Event::other(what, props));
    }

    fn choose_keys(&mut self, list: &str, keys: Vec<String>) {
        self.send(Event::selected(list, keys));
    }

    /// Right click a widget or row, and pick `value` from the menu that opens.
    pub fn right_click(&mut self, key: &str, value: &str) {
        let list = self.list_of(key);
        if let Some(l) = list.as_ref().filter(|l| l.chooses())
            && !l.selected.iter().any(|s| s == key)
        {
            self.choose_keys(&l.key, vec![key.into()]);
        }
        let menu = |n: &Node| {
            (n.children.iter())
                .find(|c| c.kind == "context-menu")
                .map(|m| m.key.clone())
        };
        let found = menu(self.node(key)).or_else(|| menu(self.node(&list?.key)));
        let menu = found.unwrap_or_else(|| panic!("'{key}' has no menu"));
        self.set(&menu, value);
    }

    /// Drag a widget or row onto another. What it carries, and what the other takes, must agree;
    /// a chosen row carries every chosen row.
    pub fn drag_onto(&mut self, from: &str, to: &str) {
        let chosen = match self.list_of(from) {
            Some(l) if l.selected.iter().any(|s| s == from) => l.selected,
            _ => vec![from.to_string()],
        };
        let items: Vec<String> = chosen
            .iter()
            .filter_map(|k| self.find(k)?.props.text("drag").map(str::to_string))
            .collect();
        assert!(!items.is_empty(), "'{from}' can't be dragged");
        self.drop(&items.iter().map(String::as_str).collect::<Vec<_>>(), to);
    }

    /// Drop things (`note:Edda Vey`, `file:/tmp/map.png`) on a widget or row that takes their kind.
    pub fn drop(&mut self, items: &[&str], key: &str) {
        let accepts = self.node(key).props.texts("accept");
        for i in items {
            let kind = i.split(':').next().unwrap_or(i);
            assert!(
                accepts.iter().any(|a| a == kind),
                "'{key}' doesn't take a {kind}, only {accepts:?}"
            );
        }
        self.send(Event::Dropped(Drop::on(
            key,
            items.iter().map(|i| i.to_string()).collect(),
        )));
    }

    /// Give the control with this key a value, as typing and Enter, a switch or a menu would. A
    /// menu, choice or select must offer it.
    pub fn set(&mut self, key: &str, value: impl Into<Value>) {
        let value = value.into();
        let n = self.node(key);
        assert!(!n.props.flag("disabled"), "'{key}' is disabled");
        if matches!(n.kind.as_str(), "menu" | "context-menu" | "choice" | "select") {
            let options: Vec<&Node> = n.walk().filter(|o| o.kind == "option").collect();
            let found = options.iter().find(|o| o.props.get("value") == Some(&value));
            let Some(found) = found else {
                let offers: Vec<_> = options.iter().filter_map(|o| o.props.get("value")).collect();
                panic!("'{key}' doesn't offer {value:?}, only {offers:?}")
            };
            assert!(!found.props.flag("disabled"), "{value:?} in '{key}' is disabled");
        }
        self.send(Event::changed(key, value, true));
    }

    /// Type in a `live` input, still going on. Fails if the panel calls `cx.same()` on it, which would
    /// wipe what the user is typing.
    pub fn typing(&mut self, key: &str, text: &str) {
        let n = self.node(key);
        assert!(n.props.flag("live"), "'{key}' doesn't send what is being typed");
        let redraw = self.tell(Event::changed(key, text.into(), false));
        if redraw {
            return self.draw();
        }
        let said = self.node(key).props.text("value").unwrap_or_default();
        assert!(
            said == text,
            "'{key}' would go back to {said:?}: the panel took {text:?} and called `cx.same()`"
        );
    }

    /// Type in an input and press Enter, which presses the `enter` button beside it or in its
    /// dialog.
    pub fn enter(&mut self, key: &str, text: &str) {
        self.set(key, text);
        let is = |n: &&Node| n.kind == "button" && n.props.flag("enter");
        let holds = |n: &Node| n.children.iter().any(|c| c.key == key);
        let dialogs = self.tree.walk().filter(|n| n.kind == "dialog");
        let button = dialogs
            .filter(|d| d.find(key).is_some())
            .find_map(|d| d.walk().find(is))
            .or_else(|| {
                self.tree
                    .walk()
                    .filter(|n| holds(n))
                    .find_map(|p| p.children.iter().find(is))
            });
        if let Some(b) = button.map(|b| b.key.clone()) {
            self.click(&b);
        }
    }

    /// Click a shape.
    pub fn click_shape(&mut self, canvas: &str, shape: &str) {
        let at = self.shape(canvas, shape).points[0];
        self.send(Event::Clicked(Click::on(canvas).shape(shape).at(at)));
    }

    /// Drag a shape and let go of it at `to`.
    pub fn drag_shape(&mut self, canvas: &str, shape: &str, to: Point) {
        let s = self.shape(canvas, shape);
        assert!(s.props.get("drag").is_some(), "'{shape}' can't be dragged");
        let from = s.points[0];
        for ended in [false, true] {
            self.send(Event::Dragged(Drag::new(canvas, shape, from, to).ended(ended)));
        }
    }

    /// Make the note called `name` the open one.
    pub fn open_note(&mut self, name: &str) {
        self.note = self.vault.notes.iter().position(|n| n.stem == name);
        assert!(self.note.is_some(), "no note called '{name}'");
        self.send(Event::NoteOpened);
    }

    /// Make the changes asked for, in memory, and tell the panel as the app would: the vault changed,
    /// and each one is done. The other requests stay for [`Driver::asked`].
    pub fn make_changes(&mut self) {
        let (changes, rest) = std::mem::take(&mut self.requests)
            .into_iter()
            .partition(|r| matches!(r, Request::Change { .. }));
        self.requests = rest;
        for r in changes {
            let Request::Change { key, change, .. } = r else {
                continue;
            };
            let mut vault = self.vault.clone();
            vault.put_many(change.edits.iter().map(|e| (e.rel.as_str(), e.after.as_deref())));
            self.change_vault(vault);
            self.done(&key, Ok(&change.log.join("; ")));
        }
    }

    /// What the checker now finds in the open note.
    pub fn set_findings(&mut self, findings: Vec<Found>) {
        self.around.findings = findings;
        self.send(Event::Checked);
    }

    /// The vault as it now is, after something changed it.
    pub fn change_vault(&mut self, vault: Vault) {
        let open = self.note.map(|i| self.vault.notes[i].rel.clone());
        self.vault = vault;
        self.note = open.and_then(|r| self.vault.index_of(&r));
        self.send(Event::VaultChanged);
    }

    /// The vault as the panel sees it, with the changes made so far.
    pub fn vault(&self) -> &Vault {
        &self.vault
    }

    /// Answer a request the panel is waiting on.
    pub fn done(&mut self, key: &str, result: Result<&str, &str>) {
        self.send(Event::done(key, result.map(Answer::new).map_err(str::to_string)));
    }

    /// The list with this key.
    fn list(&self, key: &str) -> List {
        let n = self.node(key);
        assert!(
            matches!(n.kind.as_str(), "list" | "table"),
            "'{key}' isn't a list"
        );
        let select = n.props.text("select").unwrap_or("none");
        List {
            key: key.into(),
            count: n.props.number("count").unwrap_or(0.) as usize,
            one: select == "one",
            many: select == "many",
            cells: select == "cells",
            selected: n.props.texts("selected").to_vec(),
        }
    }

    /// The list whose row on show this is.
    fn list_of(&self, row: &str) -> Option<List> {
        let (key, _) = (self.rows.iter()).find(|(_, rows)| rows.iter().any(|r| r.key == row))?;
        Some(self.list(key))
    }

    /// Every row's key, on screen or not.
    pub fn row_keys(&mut self, list: &str) -> Vec<String> {
        let list = self.list(list);
        self.keys_of(&list)
    }

    fn keys_of(&mut self, list: &List) -> Vec<String> {
        let cx = Cx::new(
            &self.vault,
            self.schema.as_ref(),
            self.note.map(|i| &self.vault.notes[i]),
        )
        .with(&self.around);
        self.panel.keys(&list.key, 0..list.count, &cx)
    }

    /// The rows chosen after a click on `row` with these keys down, a Shift run starting at the last one.
    fn chosen_by(&mut self, list: &List, row: &str, mods: Mods) -> Vec<String> {
        let mut chosen = if list.many && (mods.ctrl || mods.shift) {
            list.selected.clone()
        } else {
            Vec::new()
        };
        if list.many && mods.shift {
            let all = self.keys_of(list);
            let at = |k: &str| all.iter().position(|x| x == k);
            let to = at(row).expect("a row on show is in the list");
            let from = chosen.last().and_then(|k| at(k)).unwrap_or(to);
            if !mods.ctrl {
                chosen.clear();
            }
            let mut run = all[from.min(to)..=from.max(to)].to_vec();
            if to < from {
                run.reverse();
            }
            chosen.retain(|k| !run.contains(k));
            chosen.extend(run);
        } else if chosen.iter().any(|k| k == row) {
            chosen.retain(|k| k != row);
        } else {
            chosen.push(row.into());
        }
        chosen
    }

    /// What the panel asked for since this was last called.
    pub fn asked(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    pub fn tree(&self) -> &Node {
        &self.tree
    }

    pub fn panel(&self) -> &dyn Panel {
        &*self.panel
    }

    /// The widget with this key, in the tree or the rows on show.
    pub fn node(&self, key: &str) -> &Node {
        self.find(key)
            .unwrap_or_else(|| panic!("no widget '{key}' in:\n{}", self.words().join("\n")))
    }

    pub fn find(&self, key: &str) -> Option<&Node> {
        self.tree
            .find(key)
            .or_else(|| self.rows.iter().flat_map(|(_, r)| r).find_map(|r| r.find(key)))
    }

    /// Every shape of a canvas, back to front.
    pub fn shapes(&self, canvas: &str) -> Vec<&Shape> {
        self.shapes
            .iter()
            .filter(|l| l.canvas == canvas)
            .flat_map(|l| &l.shapes)
            .collect()
    }

    pub fn shape(&self, canvas: &str, key: &str) -> &Shape {
        self.shapes(canvas)
            .into_iter()
            .find(|s| s.key == key)
            .unwrap_or_else(|| panic!("no shape '{key}' on '{canvas}'"))
    }

    /// Every piece of text on show, top to bottom, then the rows' and the shapes'.
    pub fn words(&self) -> Vec<String> {
        fn of(n: &Node) -> impl Iterator<Item = String> + '_ {
            n.walk().flat_map(|n| {
                ["title", "text", "note", "value", "placeholder"]
                    .iter()
                    .filter_map(|p| n.props.text(p))
                    .map(str::to_string)
            })
        }
        of(&self.tree)
            .chain(self.rows.iter().flat_map(|(_, r)| r).flat_map(of))
            .chain(self.shapes.iter().flat_map(|l| &l.shapes).map(|s| s.text.clone()))
            .filter(|t| !t.is_empty())
            .collect()
    }

    /// Whether some text on show has `words` in it.
    pub fn shows(&self, words: &str) -> bool {
        self.words().iter().any(|t| t.contains(words))
    }
}
