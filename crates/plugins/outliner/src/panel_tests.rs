//! The panel, driven: every control the gpui view has, one test for each thing a user does.

use std::path::PathBuf;

use lorewright_core::Vault;
use lorewright_core::views::{Saved as Views, View};
use lorewright_panel::*;

use crate::panel::make;

/// A vault in a folder of its own, gone when the test ends.
struct Folder(PathBuf);

impl std::ops::Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn folder(name: &str) -> Folder {
    let root = std::env::temp_dir().join(format!("lw-outliner-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for n in [
        "Start",
        "People/Mira",
        "People/Edda Vey",
        "People/Dwarves/Borin",
        "Places/Vey Harbour",
        "Places/Old/Mira",
    ] {
        let path = root.join(format!("docs/{n}.md"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "Words about [[Mira]].\n").unwrap();
    }
    Folder(root)
}

fn open(name: &str) -> (Folder, Driver) {
    let f = folder(name);
    let d = Driver::open(make, Vault::open(&f.0).unwrap(), None);
    (f, d)
}

/// The rows' labels, set in by their depth.
fn rows(d: &mut Driver) -> Vec<String> {
    let mut out = Vec::new();
    for key in d.row_keys("tree") {
        let n = d.node(&key);
        let depth = n.props.number("depth").unwrap() as usize;
        let label = n.walk().find(|n| n.kind == "text").unwrap();
        out.push("  ".repeat(depth) + label.props.text("text").unwrap());
    }
    out
}

fn chosen(d: &Driver) -> String {
    d.node("tree").props.texts("selected")[0].clone()
}

/// Write the changes asked for to the vault, and tell the panel as the app would.
fn write(f: &Folder, d: &mut Driver) {
    for r in d.asked() {
        let Request::Change { key, change, .. } = r else {
            continue;
        };
        for e in &change.edits {
            let path = f.0.join("docs").join(&e.rel);
            match &e.after {
                Some(text) => {
                    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                    std::fs::write(path, text).unwrap();
                }
                None => std::fs::remove_file(path).unwrap(),
            }
        }
        d.change_vault(Vault::open(&f.0).unwrap());
        d.done(&key, Ok(&change.log.join("; ")));
    }
}

fn opens(note: &str, tab: bool, front: bool) -> Request {
    let note = note.into();
    Request::OpenNote { note, tab, front }
}

fn asks(what: &str, prop: &str, value: &str) -> Request {
    Request::Ask {
        what: what.into(),
        props: Props::new().with(prop, value),
    }
}

const TOP: [&str; 8] = [
    "People",
    "  Dwarves",
    "  Edda Vey",
    "  Mira",
    "Places",
    "  Old",
    "  Vey Harbour",
    "Start",
];

#[test]
fn folders_open_and_shut() {
    let (f, mut d) = open("fold");
    assert_eq!(rows(&mut d), TOP);
    // A click, the arrow and Enter all do it.
    d.click("d:People/Dwarves");
    assert!(rows(&mut d).contains(&"    Borin".to_string()));
    d.fold("d:People");
    assert_eq!(rows(&mut d)[..2], ["People", "Places"]);
    d.open_row("d:People");
    assert!(rows(&mut d).contains(&"    Borin".to_string()), "as it was left");
    assert_eq!(d.asked(), []);

    // They are still open next time.
    d.click("d:Places");
    let was = rows(&mut d);
    let mut d = Driver::reopen(make, d.panel().save(), Vault::open(&f.0).unwrap(), None);
    assert_eq!(rows(&mut d), was);
}

#[test]
fn notes_open_by_click_and_key() {
    let (_f, mut d) = open("click");
    d.click("n:People/Mira.md");
    d.open_row("n:Start.md");
    let ctrl = Mods {
        ctrl: true,
        ..Default::default()
    };
    d.click_as(
        "n:Start.md",
        Click {
            mods: ctrl,
            ..Default::default()
        },
    );
    d.click_as(
        "n:Start.md",
        Click {
            middle: true,
            ..Default::default()
        },
    );
    assert_eq!(
        d.asked(),
        [
            opens("People/Mira.md", false, false),
            opens("Start.md", false, false),
            opens("Start.md", true, false),
            opens("Start.md", true, false),
        ]
    );
    // The arrow keys only move.
    d.choose("tree", &["d:Places"]);
    assert_eq!((chosen(&d), d.asked()), ("d:Places".into(), vec![]));
}

#[test]
fn the_filter_lists_names_that_start_with_it_first() {
    let (_f, mut d) = open("filter");
    d.fold("d:Places");
    d.typing("filter", "VEY ");
    assert_eq!(
        d.node("filter").props.text("value"),
        Some("VEY "),
        "typing is left alone"
    );
    assert_eq!(rows(&mut d), ["Vey Harbour", "Edda Vey"]);
    d.set("filter", "zzz");
    assert!(rows(&mut d).is_empty());
    d.set("filter", "");
    assert_eq!(
        rows(&mut d)[4..],
        ["Places", "Start"],
        "the folders are as they were"
    );
}

#[test]
fn it_follows_the_open_note() {
    let (_f, mut d) = open("follow");
    // The vault's start note is marked, but the list stays at the top.
    d.open_note("Start");
    assert_eq!((chosen(&d), d.asked()), ("n:Start.md".into(), vec![]));
    assert!(d.node("n:Start.md").props.flag("strong"));
    d.open_note("Start");
    assert_eq!(d.asked(), vec![], "the app may say it twice");

    d.fold("d:People");
    d.open_note("Borin");
    assert_eq!(chosen(&d), "n:People/Dwarves/Borin.md");
    let row = 2;
    let key = "tree".into();
    assert_eq!(d.asked(), [Request::Reveal { key, row }]);
    assert!(rows(&mut d)[row].ends_with("Borin"));
    assert!(!d.node("n:Start.md").props.flag("strong"));

    // An edit leaves the scrolling alone.
    d.choose("tree", &["d:Places"]);
    d.change_vault(Vault::open(&_f.0).unwrap());
    assert_eq!(
        (chosen(&d), d.asked()),
        ("n:People/Dwarves/Borin.md".into(), vec![])
    );
}

#[test]
fn a_notes_menu() {
    let (_f, mut d) = open("menu");
    let note = "n:People/Edda Vey.md";
    let rel = "People/Edda Vey.md";
    let show = opens(rel, false, true);
    for (pick, asked) in [
        ("open", vec![show.clone()]),
        ("tab", vec![opens(rel, true, false)]),
        ("rename", vec![show.clone(), asks("rename", "note", rel)]),
        ("move", vec![asks("move", "note", rel)]),
        ("copy", vec![Request::Copy("[[Edda Vey]]".into())]),
        ("delete", vec![show.clone(), asks("delete", "note", rel)]),
    ] {
        d.right_click(note, pick);
        assert_eq!(d.asked(), asked, "{pick}");
    }
}

#[test]
fn a_folders_menu() {
    let (_f, mut d) = open("folder-menu");
    d.right_click("d:People/Dwarves", "new");
    d.right_click("d:People/Dwarves", "rename");
    assert_eq!(
        d.asked(),
        [
            asks("new-note", "folder", "People/Dwarves"),
            asks("move-folder", "folder", "People/Dwarves"),
        ]
    );
}

#[test]
fn dragging_moves_notes_and_folders() {
    let (f, mut d) = open("drag");
    let there = |rel: &str| f.0.join("docs").join(rel).is_file();
    d.drag_onto("n:People/Mira.md", "d:Places");
    write(&f, &mut d);
    assert!(there("Places/Mira.md") && !there("People/Mira.md"));
    assert!(matches!(&d.asked()[..], [Request::Say { error: false, .. }]));

    // Onto a note: into its folder. At the top, that is out of every folder.
    d.drag_onto("d:People/Dwarves", "n:Places/Vey Harbour.md");
    write(&f, &mut d);
    assert!(there("Places/Dwarves/Borin.md"));
    d.drag_onto("d:Places/Dwarves", "n:Start.md");
    write(&f, &mut d);
    assert!(there("Dwarves/Borin.md"));

    // Two notes share a name, and the one dragged is the one moved.
    d.asked();
    d.click("d:Places/Old");
    d.drag_onto("n:Places/Old/Mira.md", "d:People");
    write(&f, &mut d);
    assert!(there("People/Mira.md") && there("Places/Mira.md") && !there("Places/Old/Mira.md"));

    // Several from another panel are one change.
    d.asked();
    d.drop(&["note:Start.md", "note:People/Dwarves/Borin.md"], "d:People");
    assert_eq!(d.asked().len(), 1);
}

#[test]
fn a_drop_that_changes_nothing_or_cannot_be_made() {
    let (_f, mut d) = open("no-drag");
    d.drag_onto("n:People/Mira.md", "d:People");
    d.drag_onto("n:People/Mira.md", "n:People/Edda Vey.md");
    d.drag_onto("d:People", "d:People");
    d.drag_onto("d:People", "d:People/Dwarves");
    d.drag_onto("d:People", "d:Places");
    d.drag_onto("d:People", "n:Start.md");
    assert_eq!(d.asked().len(), 1, "only People into Places is a move");

    d.click("d:Places/Old");
    d.drag_onto("n:Places/Old/Mira.md", "d:People");
    let asked = d.asked();
    assert!(
        matches!(&asked[..], [Request::Say { error: true, line }] if line.starts_with("Not moved: ")),
        "{asked:?}"
    );
    d.done("moved", Err("it would break a link"));
    assert!(matches!(&d.asked()[..], [Request::Say { error: true, .. }]));
}

#[test]
fn saved_views_are_listed_opened_and_deleted() {
    let (_f, mut d) = open("views");
    assert!(!d.shows("SAVED VIEWS"));
    let view = |name: &str| View {
        name: name.into(),
        query: format!("name == {name}"),
        state: None,
    };
    let mut views = Views::new(vec![view("Towns"), view("Dead")]);
    views.loaded = Some("Dead".into());
    d.set_saved_views(views);
    assert!(d.shows("SAVED VIEWS") && d.shows("Towns"));
    let lit = |d: &Driver, k: &str| d.node(k).props.get("background").is_some();
    assert!(lit(&d, "view:1") && !lit(&d, "view:0"));

    d.click("view:0");
    assert_eq!(
        d.asked(),
        [Request::HandView {
            to: "content-browser".into(),
            name: "Towns".into(),
            query: "name == Towns".into(),
        }]
    );
    d.click("unsave:0");
    assert!(!d.shows("Towns") && d.shows("Dead"));
    assert_eq!(d.saved_views().deleted, Some((0, view("Towns"))));
}
