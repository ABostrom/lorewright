//! The results: tiles or a table, whose rows are asked for as they scroll into view, and the
//! right-click menu over them.

use lorewright_core::browse::{self, Mode};
use lorewright_panel::*;

use super::Browser;
use super::dialogs::What;

/// The list of results, as tiles or as a table.
pub const LIST: &str = "results";

const TILE_W: usize = 132;
const NAME_W: f32 = 220.;
/// Table columns share the width left after Name, within these bounds.
const COL_MIN: f32 = 130.;
const COL_MAX: f32 = 260.;

/// A result's row.
pub fn key(rel: &str) -> String {
    format!("n:{rel}")
}

impl Browser {
    pub(super) fn results(&self, cx: &Cx) -> Node {
        let count = self.out.results.len();
        let list = match self.state.mode {
            Mode::Grid => list(LIST, count, 128.).prop("tile-width", TILE_W).gap(8.),
            Mode::Table => list(LIST, count, 24.)
                .children(self.columns(cx))
                .prop("sort", self.out.sort.field.clone())
                .prop("descending", self.out.sort.desc),
        };
        let picked: Vec<String> = self.picked.iter().map(|r| key(r)).collect();
        let mut list = list
            .prop("select", "many")
            .prop("selected", picked)
            .prop("rev", self.rev)
            .grow()
            .child(self.menu(cx));
        if self.state.mode == Mode::Table {
            list.kind = "table".into();
        }
        list
    }

    /// Column names (click to sort) over a row of column filters: a box for numbers and text, a
    /// dropdown for the rest.
    fn columns(&self, cx: &Cx) -> Vec<Node> {
        let head = |field: &str, label: &str| {
            Node::new("column-head")
                .key(format!("sort:{field}"))
                .prop("value", field)
                .prop("text", label)
                .prop("sortable", true)
        };
        let mut all = vec![head("name", "Name").width(NAME_W)];
        for c in &self.out.columns {
            let filter = if self.is_typed(&c.field, cx) {
                self.filter_box("box", &c.field, cx)
            } else {
                // What's chosen, in words; the column's width cuts a long list short.
                let values = self.state.values(&c.field);
                let chosen: Vec<String> = values.iter().map(|v| browse::display(v)).collect();
                let label = if chosen.is_empty() {
                    "Any".into()
                } else {
                    chosen.join(", ")
                };
                button(format!("filter:{}", c.field), format!("{label} ▾"))
                    .style("ghost")
                    .small()
            };
            all.push(
                head(&c.field, &c.label)
                    .prop("min-width", COL_MIN)
                    .prop("max-width", COL_MAX)
                    .grow()
                    .child(filter),
            );
        }
        all
    }

    pub(super) fn table_row(&self, i: usize, cx: &Cx) -> Node {
        let n = &cx.vault.notes[i];
        let cell = |t: String| text(t).prop("lines", 1);
        let cells = (self.out.columns.iter()).map(|c| cell(browse::cell(n, &c.field)));
        item(key(&n.rel), [cell(n.stem.clone())].into_iter().chain(cells))
            .prop("clicks", true)
            .prop("drag", carried(cx, i))
            .prop("strong", cx.note == Some(i))
    }

    pub(super) fn tile(&mut self, i: usize, cx: &Cx) -> Node {
        let n = &cx.vault.notes[i];
        let picture = match self.picture(i, cx) {
            Some(p) => Node::new("image").prop("path", p).prop("fit", "cover"),
            None => row([text(crate::notes::monogram(&n.stem)).style("heading2").muted()])
                .align("center")
                .prop("justify", "center")
                .background("surface"),
        };
        let name = text(n.stem.clone()).style("small").prop("lines", 1);
        item(
            key(&n.rel),
            [column([
                picture.height(96.),
                name.prop("pad-x", 6).prop("pad-y", 4),
            ])],
        )
        .prop("clicks", true)
        .prop("drag", carried(cx, i))
        .prop("strong", cx.note == Some(i))
        .prop("border", "border")
        .prop("rounded", true)
    }

    /// The note's picture, by its path from the vault's folder.
    pub(super) fn picture(&mut self, i: usize, cx: &Cx) -> Option<String> {
        let rel = &cx.vault.notes[i].rel;
        if let Some(known) = self.pictures.get(rel) {
            return known.clone();
        }
        let found = crate::notes::picture(cx.vault, i).map(|p| {
            let inside = p.strip_prefix(&cx.vault.root).unwrap_or(p);
            let parts: Vec<_> = inside.iter().map(|c| c.to_string_lossy()).collect();
            parts.join("/")
        });
        self.pictures.insert(rel.clone(), found.clone());
        found
    }

    // ---- the menu ----

    /// The picked notes: those on show in their order, then any the filters now hide.
    pub(super) fn picked_notes(&self, cx: &Cx) -> Vec<usize> {
        // One walk of the vault, as every note may be picked.
        let rels: std::collections::HashSet<&str> = self.picked.iter().map(String::as_str).collect();
        let notes = cx.vault.notes.iter().enumerate();
        let set: std::collections::BTreeSet<usize> = notes
            .filter(|(_, n)| rels.contains(n.rel.as_str()))
            .map(|(i, _)| i)
            .collect();
        let mut out: Vec<usize> = (self.out.results.iter().copied())
            .filter(|i| set.contains(i))
            .collect();
        let shown: std::collections::BTreeSet<usize> = out.iter().copied().collect();
        out.extend(set.difference(&shown));
        out
    }

    /// Right click: what to do with every picked note.
    fn menu(&self, cx: &Cx) -> Node {
        let picked = self.picked_notes(cx);
        let n = picked.len();
        let one = n <= 1;
        let mut all = if one {
            vec![
                option("open", "Open"),
                option("tab", "Open in new tab"),
                option("copy", "Copy link"),
            ]
        } else {
            vec![
                option("tab", format!("Open {n} in tabs")),
                option("copy", format!("Copy {n} links")),
            ]
        };
        all.push(divider());
        let takers = cx.takers().iter().filter(|t| t.takes.picked);
        all.extend(takers.map(|t| option(format!("show-in:{}", t.role), t.label(n))));
        if let [i] = picked.as_slice()
            && let Some(kind) = cx.vault.notes[*i].components.first()
        {
            let label = browse::label(kind);
            all.push(option("only", format!("Show only {label} notes")));
        }
        all.push(divider());
        if one {
            all.push(option("rename", "Rename…"));
        }
        let of = |one_says: &str, many_say: String| if one { one_says.to_string() } else { many_say };
        all.extend([
            option("move", of("Move to folder…", format!("Move {n} to folder…"))),
            option("set", of("Set a field…", format!("Set a field on {n}…"))),
            option("add", of("Add a trait…", format!("Add a trait to {n}…"))),
            divider(),
            option("delete", of("Delete…", format!("Delete {n}…"))).prop("danger", true),
        ]);
        Node::new("context-menu").key("menu").children(all)
    }

    pub(super) fn menu_pick(&mut self, what: &str, cx: &mut Cx) {
        let picked = self.picked_notes(cx);
        let Some(&first) = picked.first() else { return };
        let vault = cx.vault;
        let stems = picked.iter().map(|&i| &vault.notes[i].stem);
        match what {
            "open" => cx.open_as(first, false, true),
            "tab" => picked.iter().for_each(|&i| cx.open_as(i, true, false)),
            "copy" => {
                let links: Vec<String> = stems.map(|s| format!("[[{s}]]")).collect();
                cx.copy(links.join("\n"));
            }
            "only" => {
                let kind = vault.notes[first].components.first().cloned();
                self.edit(cx, |s| {
                    s.traits = kind.into_iter().collect();
                    s.filters.clear();
                });
            }
            "rename" => cx.ask(
                "rename",
                Props::new().with("note", vault.notes[first].rel.clone()),
            ),
            "move" => self.ask(What::Move, cx),
            "set" => self.ask(What::Set, cx),
            "add" => self.ask(What::Add, cx),
            "delete" => self.ask(What::Delete, cx),
            _ => {
                if let Some(role) = what.strip_prefix("show-in:") {
                    let names = stems.map(|s| format!("name == \"{}\"", s.replace('"', "\\\"")));
                    cx.hand(role, names.collect::<Vec<_>>().join(" || "));
                }
            }
        }
    }
}

/// What a result carries when it is dragged: the note, named as a link would.
fn carried(cx: &Cx, i: usize) -> String {
    format!("note:{}", cx.link_name(i))
}
