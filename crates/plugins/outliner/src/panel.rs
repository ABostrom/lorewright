//! The Outliner as a 2.0 panel ([`lorewright_panel`]): the same folders, notes, filter box and saved
//! views as [`crate::view`], as plain data.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use lorewright_core::vault::Target;
use lorewright_core::{Note, Vault};
use lorewright_panel::*;

/// The panel that shows a saved view chosen here.
const BROWSER: &str = "content-browser";

const TREE: &str = "tree";

pub fn make(cx: &Cx, saved: Saved) -> Box<dyn Panel> {
    Box::new(Outliner::new(cx, saved))
}

struct Outliner {
    filter: String,
    /// The folders shown open, by path.
    open: BTreeSet<String>,
    /// What the list shows, folded folders left out.
    rows: Vec<Row>,
    /// Goes up when the rows change.
    rev: usize,
    /// The chosen row, by key.
    chosen: String,
    /// The vault just opened: stay at the top rather than go to its start note.
    quiet: bool,
}

/// A folder or a note, by path under docs/.
#[derive(Clone, Debug, PartialEq)]
enum Place {
    Folder(String),
    Note(String),
}

struct Row {
    place: Place,
    label: String,
    depth: usize,
}

impl Place {
    fn key(&self) -> String {
        match self {
            Place::Folder(f) => format!("d:{f}"),
            Place::Note(rel) => format!("n:{rel}"),
        }
    }

    fn read(key: &str) -> Option<Place> {
        match key.split_once(':')? {
            ("d", f) => Some(Place::Folder(f.into())),
            ("n", rel) => Some(Place::Note(rel.into())),
            _ => None,
        }
    }

    /// The folder something dropped here goes into: "" is the top of the vault.
    fn folder(&self) -> &str {
        match self {
            Place::Folder(f) => f,
            Place::Note(rel) => parent(rel),
        }
    }
}

/// The folder a path is in: "" at the top.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(f, _)| f)
}

#[derive(Default)]
struct Dir {
    dirs: BTreeMap<String, Dir>,
    notes: Vec<(String, String)>,
}

impl Dir {
    fn of(notes: &[Note]) -> Dir {
        let mut root = Dir::default();
        for n in notes {
            let mut d = &mut root;
            for part in parent(&n.rel).split('/').filter(|p| !p.is_empty()) {
                d = d.dirs.entry(part.to_string()).or_default();
            }
            d.notes.push((n.stem.clone(), n.rel.clone()));
        }
        root
    }

    /// The rows under this folder: its folders, then its notes, by name.
    fn rows(&self, path: &str, depth: usize, open: &BTreeSet<String>, out: &mut Vec<Row>) {
        for (name, dir) in &self.dirs {
            let p = if path.is_empty() {
                name.clone()
            } else {
                format!("{path}/{name}")
            };
            out.push(Row {
                place: Place::Folder(p.clone()),
                label: name.clone(),
                depth,
            });
            if open.contains(&p) {
                dir.rows(&p, depth + 1, open, out);
            }
        }
        let mut notes = self.notes.clone();
        notes.sort_by_key(|(stem, _)| stem.to_lowercase());
        out.extend(notes.into_iter().map(|(label, rel)| Row {
            place: Place::Note(rel),
            label,
            depth,
        }));
    }
}

impl Outliner {
    fn new(cx: &Cx, saved: Saved) -> Self {
        let mut o = Outliner {
            filter: String::new(),
            // The folders open last time, or those at the top.
            open: serde_json::from_str(&saved.own)
                .unwrap_or_else(|_| Dir::of(&cx.vault.notes).dirs.into_keys().collect()),
            rows: Vec::new(),
            rev: 0,
            chosen: String::new(),
            quiet: cx.note.is_none(),
        };
        o.rebuild(cx);
        o.choose_current(cx);
        o
    }

    fn rebuild(&mut self, cx: &Cx) {
        self.rev += 1;
        self.rows.clear();
        let q = self.filter.trim().to_lowercase();
        if q.is_empty() {
            Dir::of(&cx.vault.notes).rows("", 0, &self.open, &mut self.rows);
            return;
        }
        // Names that start with what was typed come first.
        let mut hits: Vec<(bool, String, &Note)> = (cx.vault.notes.iter())
            .map(|n| (n.stem.to_lowercase(), n))
            .filter(|(name, _)| name.contains(&q))
            .map(|(name, n)| (!name.starts_with(&q), name, n))
            .collect();
        hits.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        self.rows.extend(hits.into_iter().map(|(_, _, n)| Row {
            place: Place::Note(n.rel.clone()),
            label: n.stem.clone(),
            depth: 0,
        }));
    }

    /// Choose the open note's row, where it shows. Gives its place in the list.
    fn choose_current(&mut self, cx: &Cx) -> Option<usize> {
        let place = Place::Note(cx.vault.notes.get(cx.note?)?.rel.clone());
        let at = self.rows.iter().position(|r| r.place == place)?;
        self.chosen = place.key();
        Some(at)
    }

    /// Another note was opened: open the folders down to it and scroll to it, as VS Code does.
    fn follow_note(&mut self, cx: &mut Cx) {
        let quiet = std::mem::take(&mut self.quiet);
        if !quiet && let Some(n) = cx.note.and_then(|i| cx.vault.notes.get(i)) {
            let mut folder = parent(&n.rel);
            while !folder.is_empty() {
                self.open.insert(folder.to_string());
                folder = parent(folder);
            }
        }
        // Also marks the new open note, when no folder opened.
        self.rebuild(cx);
        if let Some(at) = self.choose_current(cx)
            && !quiet
        {
            cx.reveal(TREE, at);
        }
    }

    fn fold(&mut self, folder: &str, open: bool, cx: &Cx) {
        if open {
            self.open.insert(folder.to_string());
        } else {
            self.open.remove(folder);
        }
        self.rebuild(cx);
    }

    /// A click, or Enter: open the note, or open or shut the folder.
    fn go(&mut self, place: Place, tab: bool, cx: &mut Cx) {
        match place {
            Place::Folder(f) => self.fold(&f, !self.open.contains(&f), cx),
            Place::Note(rel) => {
                if let Some(i) = cx.vault.index_of(&rel) {
                    cx.open_as(i, tab, false);
                }
            }
        }
    }

    /// What was picked from a row's menu.
    fn act(&mut self, place: Place, what: &str, cx: &mut Cx) {
        let rel = match place {
            Place::Folder(f) => {
                return match what {
                    "new" => cx.ask("new-note", "folder", f),
                    "rename" => cx.ask("move-folder", "folder", f),
                    _ => {}
                };
            }
            Place::Note(rel) => rel,
        };
        let Some(i) = cx.vault.index_of(&rel) else {
            return;
        };
        match what {
            "open" => cx.open_as(i, false, true),
            "tab" => cx.open_as(i, true, false),
            "copy" => cx.copy(format!("[[{}]]", cx.vault.notes[i].stem)),
            "move" => cx.ask("move", "note", rel),
            // These two are about the note on show.
            "rename" | "delete" => {
                cx.open_as(i, false, true);
                cx.ask(what, "note", rel);
            }
            _ => {}
        }
    }

    /// Move what was dropped into folder `into`, as one change. Links don't change: notes link by
    /// name.
    fn move_into(&mut self, items: &[String], into: &str, cx: &mut Cx) {
        let moves: Vec<Move> = (items.iter())
            .filter_map(|i| Move::new(cx.vault, i, into))
            .collect();
        let label = match moves.as_slice() {
            [] => return,
            [Move::Folder { from, to }] => format!("move {from} to {to}"),
            _ => format!("move to {into}"),
        };
        let asked = cx.change("moved", &label, |ops| {
            moves.iter().try_for_each(|m| match m {
                Move::Note(rel) => ops.move_to(rel, into),
                Move::Folder { from, to } => ops.move_folder(from, to),
            })
        });
        if let Err(e) = asked {
            cx.say_error(format!("Not moved: {e}"));
        }
    }

    fn saved_views(&self, cx: &Cx) -> Option<Node> {
        let saved = cx.saved_views();
        let loaded = saved.loaded();
        let rows = saved.list.iter().enumerate().map(|(k, v)| {
            row([
                icon("search").prop("size", 14).muted(),
                text(v.name.clone()).prop("lines", 1).grow(),
                icon_button(format!("unsave:{k}"), "x", "Delete this view").small(),
            ])
            .key(format!("view:{k}"))
            .prop("clicks", true)
            .gap(6.)
            .prop("pad-x", 4)
            .prop("pad-y", 2)
            .align("center")
            .prop("rounded", true)
            .when(loaded == Some(k), |r| r.background("accent"))
        });
        let title = text("SAVED VIEWS").style("small").muted();
        (!saved.list.is_empty()).then(|| column([title].into_iter().chain(rows)))
    }
}

/// One thing to move into a folder.
enum Move {
    Note(String),
    Folder { from: String, to: String },
}

impl Move {
    /// What moving `item` (`note:Edda Vey`, `folder:People/Dwarves`) into `into` takes. None when it
    /// is there already, or a folder would go into itself.
    fn new(vault: &Vault, item: &str, into: &str) -> Option<Move> {
        match item.split_once(':')? {
            ("note", name) => match vault.resolve(name)? {
                Target::Note(i) => {
                    let rel = &vault.notes[i].rel;
                    (parent(rel) != into).then(|| Move::Note(rel.clone()))
                }
                Target::File => None,
            },
            ("folder", from) => {
                let inside = into == from || into.starts_with(&format!("{from}/"));
                (!inside && parent(from) != into).then(|| {
                    let name = from.rsplit('/').next().unwrap_or(from);
                    let to = if into.is_empty() {
                        name.to_string()
                    } else {
                        format!("{into}/{name}")
                    };
                    Move::Folder {
                        from: from.into(),
                        to,
                    }
                })
            }
            _ => None,
        }
    }
}

/// How a link names a note: by its name, or by its path where two share the name.
fn link_name(vault: &Vault, rel: &str, stem: &str) -> String {
    match vault.resolve(stem) {
        Some(Target::Note(i)) if vault.notes[i].rel == rel => stem.to_string(),
        _ => rel.trim_end_matches(".md").to_string(),
    }
}

/// Right click on a row: what any file tree offers.
fn menu_of(row: &Row) -> Node {
    let options = match &row.place {
        Place::Folder(_) => vec![
            option("new", "New note here…"),
            option("rename", "Rename folder…"),
        ],
        Place::Note(_) => vec![
            option("open", "Open"),
            option("tab", "Open in new tab"),
            option("rename", "Rename…"),
            option("move", "Move to folder…"),
            option("copy", "Copy link"),
            divider(),
            option("delete", "Delete…").prop("danger", true),
        ],
    };
    Node::new("context-menu")
        .key(format!("menu:{}", row.place.key()))
        .children(options)
}

impl Panel for Outliner {
    fn view(&mut self, cx: &Cx) -> Node {
        let filter = input("filter", self.filter.clone())
            .prop("placeholder", "Filter notes…")
            .prop("live", true)
            .prop("clear", true)
            .small();
        let tree = list(TREE, self.rows.len(), 24.)
            .prop("select", "one")
            .prop("selected", vec![self.chosen.clone()])
            .prop("rev", self.rev)
            .grow();
        column(self.saved_views(cx).into_iter().chain([filter, tree]))
            .gap(4.)
            .pad(4.)
            .grow()
    }

    fn rows(&mut self, _: &str, range: Range<usize>, cx: &Cx) -> Vec<Node> {
        let current = cx.note.and_then(|i| cx.vault.notes.get(i)).map(|n| &n.rel);
        let row_of = |r: &Row| {
            let (picture, open, carries, strong) = match &r.place {
                Place::Folder(f) => {
                    let open = self.open.contains(f);
                    let picture = if open { "folder-open" } else { "folder" };
                    (picture, Some(open), format!("folder:{f}"), false)
                }
                Place::Note(rel) => {
                    let name = link_name(cx.vault, rel, &r.label);
                    ("file", None, format!("note:{name}"), current == Some(rel))
                }
            };
            item(
                r.place.key(),
                [
                    icon(picture).prop("size", 14).muted(),
                    text(r.label.clone()).prop("lines", 1),
                    menu_of(r),
                ],
            )
            .prop("depth", r.depth)
            .maybe("open", open)
            .prop("strong", strong)
            .prop("clicks", true)
            // Dropped on a note, a thing goes into that note's folder.
            .prop("drag", carries)
            .prop("accept", vec!["note".to_string(), "folder".to_string()])
            .gap(6.)
        };
        self.rows[range].iter().map(row_of).collect()
    }

    fn keys(&mut self, _: &str, range: Range<usize>, _: &Cx) -> Vec<String> {
        self.rows[range].iter().map(|r| r.place.key()).collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Changed { key, value, .. } => match (key.as_str(), value) {
                ("filter", Value::Text(t)) => {
                    self.filter = t;
                    self.rebuild(cx);
                    self.choose_current(cx);
                }
                (menu, Value::Text(what)) => {
                    if let Some(place) = menu.strip_prefix("menu:").and_then(Place::read) {
                        self.act(place, &what, cx);
                    }
                }
                _ => {}
            },
            Event::Clicked(c) => {
                if let Some(k) = c.key.strip_prefix("unsave:").and_then(|k| k.parse().ok()) {
                    // Undo sits in the content browser's Saved views.
                    cx.edit_views(|s| s.delete(k));
                } else if let Some(k) = c.key.strip_prefix("view:").and_then(|k| k.parse::<usize>().ok()) {
                    if let Some(v) = cx.saved_views().list.get(k) {
                        cx.hand_view(BROWSER, v);
                    }
                } else if let Some(place) = Place::read(&c.key) {
                    // Ctrl click or the middle button opens a note in a new tab, as in a browser.
                    self.go(place, c.mods.ctrl || c.middle, cx);
                }
            }
            Event::Selected { keys, .. } => self.chosen = keys.into_iter().next_back().unwrap_or_default(),
            Event::Opened { row, .. } => {
                if let Some(place) = Place::read(&row) {
                    self.go(place, false, cx);
                }
            }
            Event::Folded { row, open, .. } => {
                if let Some(Place::Folder(f)) = Place::read(&row) {
                    self.fold(&f, open, cx);
                }
            }
            Event::Dropped(d) => {
                if let Some(onto) = Place::read(&d.key) {
                    self.move_into(&d.items, onto.folder(), cx);
                }
            }
            Event::Done { key, result } if key == "moved" => match result {
                Ok(done) => cx.say(done.line),
                Err(e) => cx.say_error(format!("Not moved: {e}")),
            },
            Event::NoteOpened => self.follow_note(cx),
            Event::VaultChanged => {
                self.rebuild(cx);
                self.choose_current(cx);
            }
            Event::Shared { topic, .. } if topic == SAVED_VIEWS => {}
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        Saved {
            own: serde_json::to_string(&self.open).unwrap_or_default(),
            ..Default::default()
        }
    }
}
