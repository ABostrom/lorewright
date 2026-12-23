//! The table as a panel: a tab of its own, or in place of a block in a note.
//!
//! Every cell's key is its note's path and its field ([`Cell`]). What is typed goes to the notes as
//! one change, however many cells it is for, so one undo takes it back.

use std::collections::BTreeSet;

use lorewright_core::browse::{self, Ctx, Mode, Sort, State, label};
use lorewright_core::ops::Ops;
use lorewright_core::query::{self, Expr, Op};
use lorewright_core::views::{Edit, View};
use lorewright_core::{Note, Vault};
use lorewright_fields::{self as fields, Control, Row, name_in_link};
use lorewright_note_block::{Spec, rewrite};
use lorewright_panel::*;

use crate::grid::{Block, Cell, Line, NAME, NEW, read_rows, write_rows};
use crate::markdown::group_title;
use crate::{KEYS, LANG, one_of};

pub const ROLE: &str = "tables.table";
const TABLE: &str = "table";
/// How tall a row is.
const ROW: f32 = 32.;

pub fn spec() -> PanelSpec {
    PanelSpec::new(ROLE, "Table", Dock::Centre, &make)
        .tip("Notes in a table, edited like a spreadsheet")
        .icon("table")
        .takes(Takes::new("in table", "Edit these notes in a table"))
        .block(LANG)
        .keys(&[
            ("ctrl-z", "undo"),
            ("cmd-z", "undo"),
            ("ctrl-c", "copy"),
            ("cmd-c", "copy"),
            ("ctrl-d", "fill"),
            ("cmd-d", "fill"),
            ("delete", "clear"),
            ("backspace", "clear"),
            ("escape", "cancel"),
        ])
}

pub fn make(cx: &Cx, saved: Saved) -> Box<dyn Panel> {
    let mut t = Table::default();
    if let Some(text) = saved.shared.text("block") {
        t.block = Some(text.to_string());
        t.this = saved.shared.text("note").map(str::to_string);
        t.read(text);
    } else {
        t.take(&saved.own);
    }
    t.look(cx);
    Box::new(t)
}

struct Column {
    field: String,
    control: Control,
    number: bool,
}

struct Editing {
    cell: Cell,
    /// What the field had when it was opened.
    was: String,
    now: String,
    problem: Option<String>,
}

#[derive(Default)]
struct Table {
    /// The block's text, for a table in a note.
    block: Option<String>,
    /// The note it is in, or was opened from: its path.
    this: Option<String>,
    spec: Spec,
    /// Why it can't be shown.
    problem: Option<String>,
    /// What the box over it says: a query, or words to look for.
    narrow: String,
    narrowing: bool,
    lines: Vec<Line>,
    columns: Vec<Column>,
    count: usize,
    /// The first and the last of the chosen cells.
    chosen: Option<(Cell, Cell)>,
    editing: Option<Editing>,
    /// What the last change did, or why it wasn't made.
    status: Option<(bool, String)>,
    /// The last change, for the button that takes it back.
    undo: Option<String>,
    /// The name being given to a view.
    naming: Option<String>,
    /// Counts what changed, so that the rows are asked for again.
    turn: u32,
}

/// Whether words are a query rather than something to look for.
fn is_query(s: &str) -> bool {
    s.contains(['=', '<', '>', '&', '|', '!', '(']) || s.contains(" contains ") || s.contains(" in [")
}

impl Table {
    // ---- What it shows ----

    fn read(&mut self, text: &str) {
        match Spec::read(text, KEYS) {
            Ok(s) => (self.spec, self.problem) = (s, None),
            Err(why) => (self.spec, self.problem) = (Spec::default(), Some(why)),
        }
    }

    /// Show what [`Table::text`] wrote.
    fn take(&mut self, text: &str) {
        let (this, block) = match text.strip_prefix("in: ").and_then(|t| t.split_once('\n')) {
            Some((this, rest)) => (Some(this.to_string()), rest),
            None => (None, text),
        };
        self.this = this;
        self.narrow.clear();
        (self.chosen, self.editing) = (None, None);
        self.read(block);
    }

    /// All of it, for keeping and for handing to the tab.
    fn text(&self) -> String {
        match &self.this {
            Some(this) => format!("in: {this}\n{}", self.spec.text()),
            None => self.spec.text(),
        }
    }

    /// Go through the vault for the rows and columns: once for each change, not in `view`.
    fn look(&mut self, cx: &Cx) {
        self.lines.clear();
        self.columns.clear();
        self.count = 0;
        if self.spec == Spec::default() {
            return;
        }
        let v = cx.vault;
        let this = self.this.as_ref().and_then(|t| v.index_of(t));
        let picked = match self.spec.pick(v, cx.schema, this) {
            Ok(p) => p,
            Err(why) => {
                self.problem = Some(why);
                return;
            }
        };
        self.problem = None;
        let all: Vec<usize> = picked.notes().collect();
        self.columns = crate::fields(&self.spec, v, cx.schema, &picked)
            .into_iter()
            .map(|field| {
                let control = fields::control_of(v, cx.schema, &all, &field);
                let mut said = all
                    .iter()
                    .flat_map(|&i| browse::cell_values(&v.notes[i], &field))
                    .peekable();
                let number = control == Control::Number
                    || said.peek().is_some() && said.all(|s| s.replace(',', "").parse::<f64>().is_ok());
                Column {
                    field,
                    control,
                    number,
                }
            })
            .collect();
        let narrow = self.narrow.trim().to_lowercase();
        let ask = match is_query(&narrow) {
            true => query::parse(self.narrow.trim()).ok(),
            false => None,
        };
        let fits = |i: usize| {
            let n = &v.notes[i];
            if is_query(&narrow) {
                // One still being typed narrows nothing.
                return ask.as_ref().is_none_or(|q| query::matches(q, n, cx.schema));
            }
            let mut said = vec![n.stem.clone()];
            said.extend(self.columns.iter().flat_map(|c| browse::cell_values(n, &c.field)));
            let said = said.join("\n").to_lowercase();
            narrow.split_whitespace().all(|w| said.contains(w))
        };
        let limit = self.spec.own("limit").parse().unwrap_or(usize::MAX);
        for g in &picked.groups {
            let room = limit.saturating_sub(self.count);
            let notes: Vec<usize> = g.notes.iter().copied().filter(|&i| fits(i)).take(room).collect();
            self.count += notes.len();
            if let Some(t) = g.title.as_ref().filter(|_| !notes.is_empty()) {
                self.lines.push(Line::Group {
                    title: group_title(t, &self.spec.group),
                    count: notes.len(),
                });
            }
            self.lines
                .extend(notes.into_iter().map(|i| Line::Note(v.notes[i].rel.clone())));
        }
        if self.kind().is_some() {
            self.lines.push(Line::New);
        }
        let fields = self.fields();
        let gone = |c: &Cell| !fields.contains(&c.field) || !self.lines.iter().any(|l| l.key() == c.row);
        let stays = |c: &Option<(Cell, Cell)>| c.as_ref().is_none_or(|(a, b)| !gone(a) && !gone(b));
        let (chosen, editing) = (
            stays(&self.chosen),
            self.editing.as_ref().is_none_or(|e| !gone(&e.cell)),
        );
        if !chosen {
            self.chosen = None;
        }
        if !editing {
            self.editing = None;
        }
    }

    /// The kind of note a new row makes.
    fn kind(&self) -> Option<&String> {
        self.spec.from.first()
    }

    /// The fields across, names first.
    fn fields(&self) -> Vec<String> {
        let rest = self.columns.iter().map(|c| c.field.clone());
        std::iter::once(NAME.to_string()).chain(rest).collect()
    }

    fn control(&self, field: &str) -> Control {
        let c = self.columns.iter().find(|c| c.field == field);
        c.map_or(Control::Text, |c| c.control.clone())
    }

    /// The text one starts from when typing in a cell.
    fn typed(&self, vault: &Vault, cell: &Cell) -> String {
        let Some(n) = vault.index_of(&cell.row).map(|i| &vault.notes[i]) else {
            return String::new();
        };
        match cell.field.as_str() {
            NAME => n.stem.clone(),
            f => fields::typed(&self.control(f), n.field(f)),
        }
    }

    fn chosen_cells(&self) -> Option<Block> {
        let (a, b) = self.chosen.as_ref()?;
        Block::between(&self.lines, &self.fields(), a, b).filter(|b| b.count() > 0)
    }

    /// What it shows, as a query: for a saved view, and for the panels that take one.
    fn query(&self, cx: &Cx) -> (String, State) {
        let mut asks = Vec::new();
        if let Some(name) = self.this.as_ref().map(|t| name_in_link(cx.vault, t)) {
            let via: Vec<String> = self
                .spec
                .via
                .iter()
                .map(|f| format!("{f} == \"[[{name}]]\""))
                .collect();
            match via.as_slice() {
                [] => {}
                [one] => asks.push(one.clone()),
                many => asks.push(format!("({})", many.join(" || "))),
            }
        }
        if !self.spec.query.is_empty() {
            asks.push(match asks.is_empty() {
                true => self.spec.query.clone(),
                false => format!("({})", self.spec.query),
            });
        }
        let config = browse::Config::default();
        let ctx = Ctx::new(&cx.vault.notes, cx.schema, &config);
        let state = State {
            traits: self.spec.from.clone(),
            query: asks.join(" && "),
            sort: self.spec.sort.clone(),
            mode: Mode::Table,
            ..Default::default()
        };
        (browse::to_query(&ctx, &state), state)
    }

    /// Show the notes of a query, as another panel or a saved view gives one.
    fn show_query(&mut self, text: &str, state: Option<&State>, cx: &Cx) {
        if let Some(t) = text.strip_prefix("```table\n") {
            return self.take(t);
        }
        let config = browse::Config::default();
        let ctx = Ctx::new(&cx.vault.notes, cx.schema, &config);
        let base = state.cloned().unwrap_or_default();
        let read = match state {
            Some(s) => Ok(s.clone()),
            None => browse::from_query(&ctx, &base, text),
        };
        self.take("");
        match read {
            Ok(mut s) => {
                self.spec.from = std::mem::take(&mut s.traits);
                self.spec.sort = s.sort.take();
                self.spec.query = browse::to_query(&ctx, &s);
            }
            Err(why) => self.problem = Some(why),
        }
    }

    // ---- Changing notes ----

    /// Write what was typed, or came in, to these cells as one change.
    fn write(&mut self, label: String, cells: Vec<(Cell, String)>, cx: &mut Cx) -> Result<(), String> {
        let vault = cx.vault;
        let mut names = Vec::new();
        let mut asks = Vec::new();
        for (cell, said) in cells {
            if said.trim() == self.typed(vault, &cell) {
                continue;
            }
            if cell.field == NAME {
                if said.trim().is_empty() {
                    return Err("a note needs a name".into());
                }
                names.push((cell.row, said));
                continue;
            }
            let control = self.control(&cell.field);
            let read = fields::read(&control, &cell.field, &said, vault).map_err(|why| {
                let name = cell.row.rsplit('/').next().unwrap_or("").trim_end_matches(".md");
                format!("{name}: {why}")
            })?;
            asks.push((cell, control, read));
        }
        if asks.is_empty() && names.is_empty() {
            self.status = None;
            return Ok(());
        }
        let shown = label.clone();
        cx.change_here("write", &label, |ops| {
            for (cell, control, read) in &asks {
                make_notes(ops, control, &read.make, &cell.row)?;
                ops.set(&cell.row, &cell.field, &read.values)?;
            }
            // Last, since a note is found by its path until then.
            for (rel, name) in &names {
                ops.rename(rel, name.trim(), false)?;
            }
            Ok(())
        })?;
        self.undo = Some(shown);
        Ok(())
    }

    /// Make a note for each line: its name, and what is in the columns after.
    fn add(&mut self, lines: &[Vec<String>], cx: &mut Cx) -> Result<(), String> {
        let kind = self.kind().cloned().ok_or("say which kind of note first")?;
        let vault = cx.vault;
        let this = self.this.clone();
        let mut given: Vec<(String, Vec<String>)> = Vec::new();
        if let (Some(via), Some(this)) = (self.spec.via.first(), &this) {
            given.push((via.clone(), vec![format!("[[{}]]", name_in_link(vault, this))]));
        }
        given.extend(self.settled());
        let mut notes = Vec::new();
        for line in lines.iter().filter(|l| l.iter().any(|c| !c.trim().is_empty())) {
            let mut values = given.clone();
            let name = line[0].trim().to_string();
            let mut make = Vec::new();
            for (c, said) in self.columns.iter().zip(&line[1..]) {
                let read =
                    fields::read(&c.control, &c.field, said, vault).map_err(|e| format!("{name}: {e}"))?;
                if !read.values.is_empty() {
                    values.retain(|(f, _)| *f != c.field);
                    values.push((c.field.clone(), read.values));
                }
                make.push((c.control.clone(), read.make));
            }
            notes.push((name, values, make));
        }
        let label = match notes.as_slice() {
            [] => return Ok(()),
            [(name, ..)] => format!("new {} {name}", one_of(&self.spec)),
            many => format!("{} new notes", many.len()),
        };
        cx.change_here("write", &label, |ops| {
            for (name, values, make) in notes {
                // Without a note to be near, where its kind usually lives.
                let folder = match &this {
                    Some(_) => String::new(),
                    None => ops.usual_folder(&kind),
                };
                let rel = ops.create_from(
                    std::slice::from_ref(&kind),
                    &name,
                    &folder,
                    vec![],
                    this.as_deref(),
                )?;
                for (control, names) in &make {
                    make_notes(ops, control, names, &rel)?;
                }
                for (field, value) in values {
                    ops.set(&rel, &field, &value)?;
                }
            }
            Ok(())
        })?;
        self.undo = Some(label);
        Ok(())
    }

    /// What every note shown has, by the query: `rank == heir` makes a new one an heir.
    fn settled(&self) -> Vec<(String, Vec<String>)> {
        let Ok(q) = query::parse(&self.spec.query) else {
            return Vec::new();
        };
        let all = query::conjuncts(q).into_iter();
        all.filter_map(|e| match e {
            Expr::Cmp {
                field,
                op: Op::Eq,
                value,
                ..
            } if value.len() == 1
                && !value[0].is_empty()
                && !["name", "path", "traits", "body", "links"].contains(&field.as_str()) =>
            {
                Some((field, value))
            }
            _ => None,
        })
        .collect()
    }

    fn tell(&mut self, result: Result<(), String>) {
        self.status = result.err().map(|why| (false, why));
    }

    /// What is typed is done: write it to every chosen cell under it, or keep it open and say why not.
    fn finish(&mut self, said: String, cx: &mut Cx) {
        let Some(e) = self.editing.take() else { return };
        let cell = e.cell.clone();
        if cell.row == NEW {
            if said.trim().is_empty() {
                return cx.focus(TABLE);
            }
            cx.focus(TABLE);
            let (name, rows) = (said.trim().to_string(), vec![vec![said.clone()]]);
            if let Err(why) = self.add(&rows, cx) {
                self.editing = Some(Editing {
                    now: name,
                    problem: Some(why),
                    ..e
                });
            }
            return;
        }
        // Several cells of one column are typed in together.
        let block = self
            .chosen_cells()
            .filter(|b| cell.field != NAME && b.fields == [cell.field.clone()] && b.rows.contains(&cell.row));
        let cells: Vec<Cell> = match block {
            Some(b) => b.cells().collect(),
            None => vec![cell.clone()],
        };
        if cells.len() == 1 && said.trim() == e.was.trim() {
            return self.step_down(&cell, cx);
        }
        let label = on_notes(&cell.field, cells.len());
        let many = cells.len() > 1;
        let asked = self.write(label, cells.into_iter().map(|c| (c, said.clone())).collect(), cx);
        match asked {
            Ok(()) if !many => self.step_down(&cell, cx),
            Ok(()) => cx.focus(TABLE),
            Err(why) => {
                self.editing = Some(Editing {
                    now: said,
                    problem: Some(why),
                    ..e
                });
            }
        }
    }

    /// On to the cell under it, as Enter does in a spreadsheet.
    fn step_down(&mut self, cell: &Cell, cx: &mut Cx) {
        let at = self.lines.iter().position(|l| l.key() == cell.row);
        let next = at.and_then(|at| {
            let mut below = self.lines[at + 1..].iter();
            below.find_map(|l| match l {
                Line::Note(rel) => Some(Cell::new(rel, &cell.field)),
                _ => None,
            })
        });
        let to = next.unwrap_or_else(|| cell.clone());
        if let Some(row) = self.lines.iter().position(|l| l.key() == to.row) {
            cx.reveal(TABLE, row);
        }
        self.chosen = Some((to.clone(), to));
        cx.focus(TABLE);
    }

    /// Start typing in a cell, with what it has or over it.
    fn edit(&mut self, cell: Cell, over: Option<String>, cx: &Cx) {
        let was = self.typed(cx.vault, &cell);
        self.status = None;
        self.editing = Some(Editing {
            now: over.unwrap_or_else(|| was.clone()),
            was,
            cell,
            problem: None,
        });
    }

    fn paste(&mut self, text: &str, cx: &mut Cx) {
        let Some((a, b)) = self.chosen.clone() else { return };
        let rows = read_rows(text);
        if a.row == NEW {
            let asked = self.add(&rows, cx);
            return self.tell(asked);
        }
        let Some(block) = self.chosen_cells() else { return };
        let cells: Vec<(Cell, String)> = if let [row] = rows.as_slice()
            && let [one] = row.as_slice()
        {
            // One value goes in every chosen cell.
            block.cells().map(|c| (c, one.clone())).collect()
        } else {
            let fields = self.fields();
            let left = fields.iter().position(|f| *f == block.fields[0]).unwrap_or(0);
            let top = self
                .lines
                .iter()
                .position(|l| l.key() == block.rows[0])
                .unwrap_or(0);
            let under = self.lines[top..].iter().filter_map(|l| match l {
                Line::Note(rel) => Some(rel.clone()),
                _ => None,
            });
            let under: Vec<String> = under.collect();
            let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
            if rows.len() > under.len() || wide > fields.len() - left {
                let why = format!(
                    "{} rows of {wide} don't fit from here: there are {} rows and {} columns. To make new notes, paste on “+ New”.",
                    rows.len(),
                    under.len(),
                    fields.len() - left
                );
                return self.status = Some((false, why));
            }
            let end = Cell::new(&under[rows.len() - 1], &fields[left + wide - 1]);
            self.chosen = Some((Cell::new(&under[0], &fields[left]), end));
            let each = under.iter().zip(&rows).flat_map(|(rel, row)| {
                let across = fields[left..].iter().zip(row);
                across
                    .map(|(f, said)| (Cell::new(rel.clone(), f.clone()), said.clone()))
                    .collect::<Vec<_>>()
            });
            each.collect()
        };
        let label = match a.field == b.field {
            true => on_notes(&a.field, cells.len()),
            false => format!("{} cells pasted", cells.len()),
        };
        let asked = self.write(label, cells, cx);
        self.tell(asked);
    }

    /// Repeat `from` down to the row `to`, or up to it.
    fn fill(&mut self, from: &Block, to: &str, cx: &mut Cx) {
        let notes: Vec<String> = (self.lines.iter())
            .filter_map(|l| match l {
                Line::Note(rel) => Some(rel.clone()),
                _ => None,
            })
            .collect();
        let at = |r: &str| notes.iter().position(|n| n == r);
        let (Some(first), Some(last)) = (
            from.rows.first().and_then(|r| at(r)),
            from.rows.last().and_then(|r| at(r)),
        ) else {
            return;
        };
        let to = match to {
            NEW => notes.len() - 1,
            to => match at(to) {
                Some(to) => to,
                None => return,
            },
        };
        let range = if to > last { last + 1..to + 1 } else { to..first };
        let height = from.rows.len();
        let cells: Vec<(Cell, String)> = range
            .clone()
            .flat_map(|r| {
                // The pattern goes on in step with where it started.
                let like = &from.rows[(r + height * notes.len() - first) % height];
                let of = |f: &String| {
                    let said = self.typed(cx.vault, &Cell::new(like, f));
                    (Cell::new(&notes[r], f), said)
                };
                from.fields
                    .iter()
                    .filter(|f| *f != NAME)
                    .map(of)
                    .collect::<Vec<_>>()
            })
            .collect();
        if cells.is_empty() {
            return;
        }
        let ends = (first.min(range.start), last.max(range.end - 1));
        let corner = |r: usize, f: &String| Cell::new(&notes[r], f);
        self.chosen = Some((
            corner(ends.0, &from.fields[0]),
            corner(ends.1, &from.fields[from.fields.len() - 1]),
        ));
        let label = match from.fields.as_slice() {
            [one] => on_notes(one, cells.len()),
            _ => format!("filled {} cells", cells.len()),
        };
        let asked = self.write(label, cells, cx);
        self.tell(asked);
    }

    fn command(&mut self, name: &str, cx: &mut Cx) {
        if name == "cancel" {
            self.editing = None;
            self.status = None;
            return cx.focus(TABLE);
        }
        if name == "undo" {
            self.undo = None;
            self.status = None;
            return cx.request(Request::Undo { key: "undo".into() });
        }
        let Some(block) = self.chosen_cells() else { return };
        match name {
            "copy" => {
                let row = |r: &String| -> Vec<String> {
                    let cells = block
                        .fields
                        .iter()
                        .map(|f| self.typed(cx.vault, &Cell::new(r, f)));
                    cells.collect()
                };
                cx.copy(write_rows(&block.rows.iter().map(row).collect::<Vec<_>>()));
            }
            "clear" => {
                let cells: Vec<_> = (block.cells().filter(|c| c.field != NAME))
                    .map(|c| (c, String::new()))
                    .collect();
                let label = match block.fields.as_slice() {
                    [one] => on_notes(one, cells.len()),
                    _ => format!("{} cells cleared", cells.len()),
                };
                let asked = self.write(label, cells, cx);
                self.tell(asked);
            }
            "fill" if block.rows.len() > 1 => {
                let first = Block {
                    rows: vec![block.rows[0].clone()],
                    fields: block.fields.clone(),
                };
                self.fill(&first, &block.rows[block.rows.len() - 1], cx);
            }
            _ => {}
        }
    }

    // ---- What it is a table of ----

    /// The table's columns or groups were changed: write that in the note, when its block is there.
    fn keep(&mut self, cx: &mut Cx) {
        let (Some(old), Some(this)) = (&self.block, &self.this) else {
            return;
        };
        let new = self.spec.text();
        let asked = cx.vault.index_of(this).map(|i| &cx.vault.notes[i].body);
        let Some(body) = asked.and_then(|b| rewrite(b, LANG, old, &new)) else {
            return;
        };
        let asked = cx.change("keep", "table's columns", |ops| ops.set_body(this, &body));
        self.tell(asked);
    }

    fn sort_by(&mut self, field: &str) {
        let now = self.spec.sort.take();
        self.spec.sort = match now {
            Some(s) if s.field == field && !s.desc => Some(Sort {
                field: field.into(),
                desc: true,
            }),
            Some(s) if s.field == field => None,
            _ => Some(Sort {
                field: field.into(),
                desc: false,
            }),
        };
    }

    /// Every field its notes have or could have.
    fn could_show(&self, cx: &Cx) -> Vec<String> {
        let mut all: BTreeSet<String> = self.columns.iter().map(|c| c.field.clone()).collect();
        for t in self.spec.from.iter().filter_map(|t| cx.schema?.traits.get(t)) {
            all.extend(t.fields.keys().cloned());
        }
        let notes = self.lines.iter().filter_map(|l| match l {
            Line::Note(rel) => cx.vault.index_of(rel),
            _ => None,
        });
        for i in notes.take(200) {
            all.extend(cx.vault.notes[i].meta.iter().map(|(k, _)| k.clone()));
        }
        all.retain(|f| !["components", "aliases", "cssclasses"].contains(&f.as_str()));
        all.into_iter().collect()
    }

    fn picked(&mut self, key: &str, value: &str, cx: &mut Cx) {
        match key {
            "from" => {
                self.take("");
                self.spec.from = vec![value.into()];
            }
            "columns" => {
                let mut now: Vec<String> = self.columns.iter().map(|c| c.field.clone()).collect();
                match now.iter().position(|f| f == value) {
                    Some(i) => {
                        now.remove(i);
                    }
                    None => now.push(value.into()),
                }
                // "name" alone: no columns, rather than the usual ones.
                let now = if now.is_empty() {
                    NAME.into()
                } else {
                    now.join(", ")
                };
                self.spec.own.insert("columns".into(), now);
                self.keep(cx);
            }
            "group" => {
                self.spec.group = value.into();
                self.keep(cx);
            }
            "views" => match value {
                "+" => self.naming = Some(label(&one_of(&self.spec))),
                name => {
                    if let Some(v) = cx.saved_views().list.iter().find(|v| v.name == name) {
                        let v = v.clone();
                        self.show_query(&v.query, v.state.as_ref(), cx);
                    }
                }
            },
            "menu" => match value {
                "open" | "tab" => {
                    if let Some((_, at)) = &self.chosen {
                        cx.open_as(&at.row, value == "tab", value == "open");
                    }
                }
                what => self.command(what, cx),
            },
            _ => {}
        }
    }

    fn clicked(&mut self, c: &Click, cx: &mut Cx) {
        if let Some(field) = c.key.strip_prefix("head\t") {
            return self.sort_by(field);
        }
        match c.key.as_str() {
            "undo" => self.command("undo", cx),
            "new" => {
                self.edit(Cell::new(NEW, NAME), None, cx);
                cx.reveal(TABLE, self.lines.len().saturating_sub(1));
            }
            "narrowing" => {
                self.narrowing = !self.narrowing;
                self.narrow.clear();
            }
            "tab" => cx.hand(ROLE, format!("```table\n{}", self.text())),
            "unfilter" => {
                self.spec.query.clear();
                self.spec.via.clear();
                self.this = None;
            }
            "for-note" => {
                let mut spec = self.spec.clone();
                if self.this.is_some() {
                    // Fixed to the note it came from, since it may be pasted in any.
                    spec.query = self.query(cx).1.query;
                    spec.via.clear();
                }
                cx.copy(format!("```{LANG}\n{}```\n", spec.text()));
                cx.say("Copied. Paste it in any note, and the table is there.");
            }
            "save" => self.save_view(cx),
            "no-save" => self.naming = None,
            // Ctrl click on a cell: the note it is about, or links to.
            key => {
                let Some(cell) = Cell::read(key) else {
                    return cx.same();
                };
                let note = match cell.field.as_str() {
                    NAME => Some(cell.row.clone()),
                    f => (cx.vault.index_of(&cell.row))
                        .and_then(|i| cx.vault.linked(i, f).first().copied())
                        .map(|i| cx.vault.notes[i].rel.clone()),
                };
                if let Some(rel) = note {
                    cx.open_as(&rel, true, false);
                }
            }
        }
    }

    fn save_view(&mut self, cx: &mut Cx) {
        let Some(name) = self.naming.take().filter(|n| !n.trim().is_empty()) else {
            return;
        };
        let (query, state) = self.query(cx);
        let view = View {
            name: name.trim().into(),
            query,
            state: Some(state),
        };
        cx.edit_views(Edit::Add { view, after: None });
        cx.say(format!("Saved the view “{}”.", name.trim()));
    }

    // ---- Drawing ----

    fn table(&self) -> Node {
        let sort = self.spec.sort.clone();
        let chosen = self.chosen.iter().flat_map(|(a, b)| [a.key(), b.key()]);
        let head = |field: &str, title: &str| {
            Node::new("column-head")
                .key(format!("head\t{field}"))
                .prop("value", field)
                .prop("text", title)
                .prop("sortable", true)
                .prop("resizable", true)
        };
        let numbered = self.block.is_none();
        let number = Node::new("column-head")
            .prop("value", "#")
            .prop("label", true)
            .prop("end", true)
            .width(44.);
        Node::new("table")
            .key(TABLE)
            .prop("count", self.lines.len())
            .prop("row-height", ROW)
            .prop("select", "cells")
            .prop("selected", chosen.collect::<Vec<String>>())
            .prop("descending", sort.as_ref().is_some_and(|s| s.desc))
            .prop("sort", sort.map_or(String::new(), |s| s.field))
            .prop("rev", self.turn)
            .children(numbered.then_some(number))
            .child(head(NAME, "Name").prop("grow", 1.4).prop("min-width", 150))
            .children(self.columns.iter().map(|c| {
                let h = head(&c.field, &label(&c.field)).prop("min-width", if c.number { 70 } else { 110 });
                h.prop("grow", if c.number { 0.6 } else { 1. })
                    .when(c.number, |h| h.prop("end", true))
            }))
            .child(self.menu())
    }

    fn menu(&self) -> Node {
        let n = self.chosen_cells().map_or(0, |b| b.count());
        let of = |what: &str| {
            if n > 1 {
                format!("{what} {n} cells")
            } else {
                what.into()
            }
        };
        Node::new("context-menu").key("menu").children([
            option("open", "Open the note"),
            option("tab", "Open it in a new tab"),
            divider(),
            option("copy", of("Copy")).prop("keys", "Ctrl C"),
            option("fill", "Fill down").prop("keys", "Ctrl D").disabled(n < 2),
            option("clear", of("Clear")).prop("keys", "Delete"),
        ])
    }

    /// The box in a cell being typed in, or what is in it.
    fn cell(&self, cell: Cell, note: &Note, cx: &Cx) -> Node {
        if let Some(e) = self.editing.as_ref().filter(|e| e.cell == cell) {
            return self.box_for(e, cx.vault);
        }
        if cell.field == NAME {
            return text(&note.stem).style("strong");
        }
        fields::shown(&self.control(&cell.field), &Row::of(note, cx.schema, &cell.field))
    }

    fn box_for(&self, e: &Editing, vault: &Vault) -> Node {
        let control = self.control(&e.cell.field);
        let key = format!("edit\t{}", e.cell.key());
        let hint = match e.cell.row == NEW {
            true => format!("Name the new {}", one_of(&self.spec)),
            false => String::new(),
        };
        // What is wrong is said under the table: a cell has room for one line.
        let edit = fields::editor(key, &control, &e.now, &e.was, vault, None)
            .prop("focus", true)
            .grow();
        edit.when(!hint.is_empty(), |i| i.prop("placeholder", hint))
    }

    /// What it shows, in words: "characters whose house is House Vey · 6".
    fn about(&self, vault: &Vault) -> String {
        let kinds: Vec<String> = self
            .spec
            .from
            .iter()
            .map(|t| plural(&t.replace(['_', '-'], " ")))
            .collect();
        let kinds = if kinds.is_empty() {
            "notes".into()
        } else {
            kinds.join(" and ")
        };
        let this = self
            .this
            .as_ref()
            .and_then(|t| Some(&vault.notes[vault.index_of(t)?].stem));
        let via: Vec<String> = self.spec.via.iter().map(|f| label(f).to_lowercase()).collect();
        let n = self.count;
        match this.filter(|_| !via.is_empty()) {
            Some(name) => match linked_by(&via) {
                Some(how) => format!("{kinds} {how} {name} · {n}"),
                None if n == 1 => format!("1 {}", one_of(&self.spec)),
                None => format!("{n} {kinds}"),
            },
            None => {
                let count = if n == 1 {
                    "1 note".into()
                } else {
                    format!("{n} notes")
                };
                match self.spec.query.as_str() {
                    "" => count,
                    q => format!("where {q} · {count}"),
                }
            }
        }
    }

    fn chooser(&self, key: &str, title: &str, now: &[String], options: Vec<String>) -> Node {
        let options = options
            .into_iter()
            .map(|f| option(&f, label(&f)).prop("checked", now.contains(&f)));
        menu(key, title, options).style("ghost").small()
    }

    fn pickers(&self, cx: &Cx) -> [Node; 2] {
        let now: Vec<String> = self.columns.iter().map(|c| c.field.clone()).collect();
        let could = self.could_show(cx);
        let group = self.chooser(
            "group",
            "Group",
            std::slice::from_ref(&self.spec.group),
            could.clone(),
        );
        let none = option("", "Not grouped").prop("checked", self.spec.group.is_empty());
        let mut group = group;
        group.children.splice(0..0, [none, divider()]);
        [self.chooser("columns", "Columns", &now, could), group]
    }

    /// The bar over a table in a note.
    fn caption(&self, cx: &Cx) -> Node {
        let title = match self.spec.title.as_str() {
            "" => label(&plural(&one_of(&self.spec))),
            t => t.into(),
        };
        let narrow = button("narrowing", "Filter")
            .style("ghost")
            .small()
            .selected(self.narrowing);
        let tab = button("tab", "Open as tab")
            .icon("arrow-up-right")
            .style("ghost")
            .small();
        let [columns, group] = self.pickers(cx);
        row([
            text(title).style("strong").prop("lines", 1),
            text(self.about(cx.vault)).small().muted().prop("lines", 1).grow(),
            row([narrow, columns, group, tab]).gap(8.).align("center"),
        ])
        .prop("wrap", true)
        .gap(8.)
        .align("center")
        .prop("pad-x", 10)
        .prop("pad-y", 5)
    }

    /// The bar over a table in its own tab.
    fn toolbar(&self, cx: &Cx) -> Node {
        let mut kinds: BTreeSet<String> = cx.schema.iter().flat_map(|s| s.traits.keys().cloned()).collect();
        kinds.extend(cx.vault.notes.iter().flat_map(|n| n.traits.iter().cloned()));
        let from = self.kind().cloned().unwrap_or_default();
        let kinds = kinds.into_iter().map(|t| {
            let title = label(&plural(&t.replace(['_', '-'], " ")));
            option(t, title)
        });
        let from = select("from", from, kinds)
            .prop("placeholder", "Pick a kind of note…")
            .prop("search", true)
            .width(170.);
        let mut bar = vec![from];
        let views = cx.saved_views().list.iter().map(|v| option(&v.name, &v.name));
        let mut views: Vec<Node> = views.collect();
        let shows = self.spec != Spec::default();
        if shows {
            if !views.is_empty() {
                views.push(divider());
            }
            views.push(option("+", "Save this view…").prop("icon", "plus"));
        }
        if !views.is_empty() {
            bar.push(menu("views", "Views", views).small());
        }
        if !shows {
            return bar_of(bar);
        }
        let filtered = !self.spec.via.is_empty() || !self.spec.query.is_empty();
        if filtered {
            let mut said = Vec::new();
            if let Some(this) = self.this.as_ref().filter(|_| !self.spec.via.is_empty()) {
                let via: Vec<String> = self.spec.via.iter().map(|f| label(f)).collect();
                said.push(format!("{} is {}", either(&via), name_in_link(cx.vault, this)));
            }
            if !self.spec.query.is_empty() {
                said.push(self.spec.query.clone());
            }
            let chip = button("unfilter", said.join(", ")).icon("x").small();
            bar.push(chip.tip("Take the filter off").prop("max-width", 320));
        }
        bar.push(self.narrow_box().grow().prop("min-width", 170));
        bar.extend(self.pickers(cx));
        let copy = icon_button(
            "for-note",
            "copy",
            "Copy this table as a block to paste in a note",
        );
        bar.push(copy.small());
        if self.kind().is_some() {
            bar.push(
                button("new", format!("+ New {}", one_of(&self.spec)))
                    .style("primary")
                    .small(),
            );
        }
        bar_of(bar)
    }

    fn narrow_box(&self) -> Node {
        let wrong = is_query(&self.narrow)
            .then(|| query::parse(self.narrow.trim()).err())
            .flatten();
        input("narrow", &self.narrow)
            .prop("mode", "search")
            .prop("live", true)
            .prop("clear", true)
            .prop("placeholder", "Narrow it: words, or a query like age > 30")
            .maybe("tip", wrong)
            .small()
    }

    /// The bar under it: what is chosen and what one can do with it, and the last change.
    fn footer(&self) -> Option<Node> {
        let mut said: Vec<Node> = Vec::new();
        let quiet = |t: &str| text(t).small().muted();
        let problem = self.editing.as_ref().and_then(|e| e.problem.as_ref());
        if let Some(why) = problem {
            said.push(text(why).small().colour("danger"));
        } else if let Some((ok, line)) = &self.status {
            said.push(text(line).small().colour(if *ok { "muted" } else { "danger" }));
        } else if let Some(b) = self.chosen_cells().filter(|b| b.count() > 1) {
            let n = b.count();
            match b.fields.as_slice() {
                [one] => {
                    said.push(text(format!("{n} cells in {}", label(one))).style("strong"));
                    if one != NAME {
                        said.push(quiet(&format!("Type to change all {n}")));
                    }
                }
                _ => said.push(text(format!("{n} cells")).style("strong")),
            }
            said.push(quiet("Ctrl V pastes rows from a spreadsheet"));
            said.push(quiet("Delete clears"));
        } else if self.chosen.as_ref().is_some_and(|(a, _)| a.row == NEW) {
            said.push(quiet(
                "Type a name, or paste rows from a spreadsheet to make a note of each",
            ));
        }
        if let Some(what) = &self.undo {
            let undo = button("undo", format!("Undo: {what}")).small().tip("Ctrl Z");
            said.extend([space().grow(), undo]);
        }
        let bar = row(said.clone())
            .gap(14.)
            .align("center")
            .prop("pad-x", 12)
            .prop("pad-y", 6);
        // Always there in a tab, so that the rows don't move when one is chosen.
        (self.block.is_none() || !said.is_empty()).then(|| match self.block {
            None => bar.prop("min-height", 38),
            Some(_) => bar,
        })
    }

    fn asks_name(&self) -> Option<Node> {
        let name = self.naming.as_ref()?;
        let save = button("save", "Save")
            .style("primary")
            .prop("enter", true)
            .disabled(name.trim().is_empty());
        let boxed = input("view-name", name).prop("live", true).prop("focus", true);
        let about = text("It is in the Content Browser too, and in this table's Views.")
            .small()
            .muted();
        let buttons = row([button("no-save", "Cancel"), save])
            .gap(8.)
            .prop("justify", "end");
        Some(dialog(
            "naming",
            "Save this view",
            [column([boxed, about, buttons]).gap(10.)],
        ))
    }
}

fn bar_of(parts: Vec<Node>) -> Node {
    row(parts)
        .prop("wrap", true)
        .gap(8.)
        .align("center")
        .prop("pad-x", 12)
        .prop("pad-y", 8)
}

/// "Lives in on 3 notes", for a change's name.
fn on_notes(field: &str, n: usize) -> String {
    match n {
        1 => label(field),
        n => format!("{} on {n} notes", label(field)),
    }
}

fn plural(word: &str) -> String {
    let lower = word.to_lowercase();
    if lower.ends_with(['s', 'x']) || lower.ends_with("ch") || lower.ends_with("sh") {
        format!("{word}es")
    } else if lower.ends_with('y') && !["ay", "ey", "oy", "uy"].iter().any(|e| lower.ends_with(e)) {
        format!("{}ies", &word[..word.len() - 1])
    } else {
        format!("{word}s")
    }
}

/// Make the notes a new link names, if nothing in this change has yet.
fn make_notes(ops: &mut Ops, control: &Control, names: &[String], near: &str) -> Result<(), String> {
    let kinds = match control {
        Control::Link(k) | Control::Links(k) => k.as_slice(),
        _ => &[],
    };
    // Of several kinds it could be, which isn't known: just a note, then.
    let kinds = if kinds.len() == 1 { kinds } else { &[] };
    for name in names {
        if ops.resolve(name).is_err() {
            ops.create_from(kinds, name, "", vec![], Some(near))?;
        }
    }
    Ok(())
}

impl Panel for Table {
    fn view(&mut self, cx: &Cx) -> Node {
        self.turn += 1;
        let in_note = self.block.is_some();
        let mut parts = Vec::new();
        if let Some(why) = &self.problem {
            let line = text(format!("This table can't be shown: {why}"))
                .colour("warning")
                .pad(12.);
            if in_note {
                return line;
            }
            parts.push(line);
        }
        if !in_note {
            parts.insert(0, self.toolbar(cx));
            parts.push(divider());
        } else {
            parts.push(self.caption(cx));
            if self.narrowing {
                let find = self.narrow_box().prop("focus", true);
                parts.push(row([find.grow()]).prop("pad-x", 10).prop("pad-y", 4));
            }
            parts.push(divider());
        }
        if self.spec == Spec::default() && self.problem.is_none() {
            parts.push(nothing(
                "Pick a kind of note to see them all in a table, or open a saved view.",
            ));
            return column(parts);
        }
        if self.problem.is_none() {
            if self.lines.is_empty() {
                parts.push(nothing("Nothing here."));
            } else {
                parts.push(self.table());
            }
            if let Some(f) = self.footer() {
                parts.extend([divider(), f]);
            }
        }
        parts.extend(self.asks_name());
        let all = column(parts).gap(0.);
        match in_note {
            true => all
                .prop("border", "border")
                .prop("rounded", 6)
                .background("surface"),
            false => all,
        }
    }

    fn rows(&mut self, _: &str, range: std::ops::Range<usize>, cx: &Cx) -> Vec<Node> {
        let numbered = self.block.is_none();
        let first = range.start;
        let mut number = self.lines[..first.min(self.lines.len())]
            .iter()
            .filter(|l| matches!(l, Line::Note(_)))
            .count();
        let lines = self.lines[first.min(self.lines.len())..range.end.min(self.lines.len())].iter();
        lines
            .map(|line| match line {
                Line::Group { title, count } => item(
                    line.key(),
                    [
                        text(title).style("strong"),
                        text(count.to_string()).small().muted(),
                    ],
                )
                .prop("whole", true)
                .background("surface"),
                Line::New => {
                    let cell = Cell::new(NEW, NAME);
                    let name = match self.editing.as_ref().filter(|e| e.cell == cell) {
                        Some(e) => self.box_for(e, cx.vault),
                        None => text(format!("+ New {}", one_of(&self.spec))).muted(),
                    };
                    let rest = self.columns.iter().map(|_| text(""));
                    item(
                        NEW,
                        numbered.then(|| text("")).into_iter().chain([name]).chain(rest),
                    )
                }
                Line::Note(rel) => {
                    number += 1;
                    let Some(n) = cx.vault.index_of(rel).map(|i| &cx.vault.notes[i]) else {
                        return item(rel, []);
                    };
                    let nth = numbered.then(|| text(number.to_string()).small().muted());
                    let cells = self
                        .fields()
                        .into_iter()
                        .map(|f| self.cell(Cell::new(rel, f), n, cx));
                    item(rel, nth.into_iter().chain(cells))
                }
            })
            .collect()
    }

    fn keys(&mut self, _: &str, range: std::ops::Range<usize>, _: &Cx) -> Vec<String> {
        self.lines[range.start..range.end.min(self.lines.len())]
            .iter()
            .map(Line::key)
            .collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Clicked(c) => self.clicked(&c, cx),
            Event::Selected { keys, .. } => {
                // Going to another cell is done with this one, unless it can't be.
                let open = self.editing.as_ref().filter(|e| e.problem.is_none());
                if let Some(said) = open.map(|e| e.now.clone()) {
                    self.finish(said, cx);
                }
                self.status = None;
                let mut cells = keys.iter().filter_map(|k| Cell::read(k));
                self.chosen = cells.next().map(|a| {
                    let b = cells.next().unwrap_or_else(|| a.clone());
                    (a, b)
                });
                return;
            }
            Event::Opened { row, .. } => {
                let Some(cell) = Cell::read(&row) else {
                    return cx.same();
                };
                match cell.field.as_str() {
                    NAME if cell.row != NEW => cx.open_as(&cell.row, false, true),
                    _ => self.edit(cell, None, cx),
                }
                return;
            }
            Event::Changed { key, value, done, .. } => {
                let said = match value {
                    Value::Text(t) => t,
                    Value::Number(n) => n.to_string(),
                    Value::Int(n) => n.to_string(),
                    _ => return cx.same(),
                };
                if let Some(cell) = key.strip_prefix("edit\t") {
                    match &mut self.editing {
                        Some(e) if e.cell.key() == cell && done => self.finish(said, cx),
                        Some(e) if e.cell.key() == cell => (e.now, e.problem) = (said, None),
                        _ => return cx.same(),
                    }
                    return;
                }
                match key.as_str() {
                    "narrow" => self.narrow = said,
                    "view-name" => {
                        self.naming = Some(said);
                        return;
                    }
                    key => self.picked(key, &said, cx),
                }
            }
            Event::Dismissed { .. } => self.naming = None,
            Event::Command { name, .. } => return self.command(&name, cx),
            Event::Done { key, result, .. } => match (key.as_str(), result) {
                ("undo", Ok(a)) => self.status = Some((true, format!("Undid: {}", a.line))),
                (_, Ok(_)) => {}
                (_, Err(why)) => {
                    self.undo = None;
                    self.status = Some((false, why));
                }
            },
            Event::Query(q) => self.show_query(&q, None, cx),
            Event::VaultChanged | Event::ViewsChanged | Event::SettingsChanged | Event::Started => {}
            Event::Other { name, props, .. } => {
                let cell = props.text("cell").and_then(Cell::read);
                match (name.as_str(), cell) {
                    ("typed", Some(cell)) => {
                        let over = props.text("text").map(str::to_string);
                        self.edit(cell, over, cx);
                    }
                    ("pasted", _) => {
                        let text = props.text("text").unwrap_or_default().to_string();
                        self.paste(&text, cx);
                    }
                    ("filled", Some(to)) => {
                        if let Some(from) = self.chosen_cells() {
                            self.fill(&from, &to.row, cx);
                        }
                    }
                    _ => cx.same(),
                }
                return;
            }
            _ => return cx.same(),
        }
        self.look(cx);
    }

    fn save(&self) -> Saved {
        Saved::own(self.text())
    }
}

/// How the notes link to the one a table is in: "whose house is", "controlled by", "that are part
/// of". Nothing for a field whose name makes no sentence of itself, such as `participants`.
fn linked_by(fields: &[String]) -> Option<String> {
    match fields {
        [one] if one.ends_with(" by") => Some(one.clone()),
        [one] if one.ends_with(" of") => Some(format!("that are {one}")),
        [one] if one.ends_with('s') && !one.ends_with("ss") => None,
        any => Some(format!("whose {} is", either(any))),
    }
}

/// Names in a line: "house, seat or ally".
fn either(names: &[String]) -> String {
    match names {
        [most @ .., last] if !most.is_empty() => format!("{} or {last}", most.join(", ")),
        _ => names.concat(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_put_in_words() {
        let said = |fields: &[&str]| linked_by(&fields.iter().map(|f| f.to_string()).collect::<Vec<_>>());
        let is = |fields: &[&str], words: &str| assert_eq!(said(fields).as_deref(), Some(words));
        is(&["house"], "whose house is");
        is(&["controlled by"], "controlled by");
        is(&["part of"], "that are part of");
        is(&["house", "seat", "ally"], "whose house, seat or ally is");
        assert_eq!(said(&["participants"]), None);
    }
}
