//! The table driven as a user would: cells typed in, filled, pasted on and cleared, new rows, and
//! the same in a note.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use lorewright_core::views::View;
use lorewright_core::{Schema, Vault};
use lorewright_panel::*;
use lorewright_tables::panel::make;

const EDDA: &str = "People/Edda Vey.md";
const HOB: &str = "People/Hob Marrow.md";
const BESS: &str = "People/Old Bess.md";
const TOBIAS: &str = "People/Tobias Quill.md";
const HOUSE: &str = "House Vey.md";
const MEMBERS: &str = "from: character\nvia: house\ncolumns: job, status, home, age\ntitle: Members\n";

fn vault() -> PathBuf {
    let person = |rest: &str| format!("---\ncomponents: [character]\n{rest}---\nWords.\n");
    let notes = [
        (
            EDDA,
            person("house: \"[[House Vey]]\"\njob: Reeve\nstatus: alive\nhome: \"[[Millford]]\"\nage: 41\n"),
        ),
        (
            HOB,
            person("house: \"[[House Vey]]\"\njob: Netmaker\nstatus: alive\nage: 62\n"),
        ),
        (BESS, person("house: \"[[House Vey]]\"\nstatus: dead\nage: 80\n")),
        (TOBIAS, person("job: Harbour master\nstatus: alive\nage: 58\n")),
        (
            HOUSE,
            format!("---\ncomponents: [house]\n---\nThem.\n\n```table\n{MEMBERS}```\n\nAfter.\n"),
        ),
        ("Millford.md", "---\ncomponents: [place]\n---\n".into()),
        ("Saltreach.md", "---\ncomponents: [place]\n---\n".into()),
    ];
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("lw-tables-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (rel, text) in notes {
        let path = root.join("docs").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

/// A panel on a vault on disk, which is taken away when the test ends.
struct Bench(Driver, PathBuf);

impl std::ops::Deref for Bench {
    type Target = Driver;
    fn deref(&self) -> &Driver {
        &self.0
    }
}

impl std::ops::DerefMut for Bench {
    fn deref_mut(&mut self) -> &mut Driver {
        &mut self.0
    }
}

impl std::ops::Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

fn open(saved: Saved) -> Bench {
    let root = vault();
    let vault = Vault::open(&root).unwrap();
    Bench(Driver::reopen(make, saved, vault, Some(schema())), root)
}

/// The panel in a note, for a block of this text.
fn in_note(block: &str) -> Bench {
    let shared = Props::new().with("block", block).with("note", HOUSE);
    open(Saved::default().with(shared))
}

fn schema() -> Schema {
    Schema::from_texts([
        r#"
name = "character"
[fields]
house = { type = "link", to = ["house"] }
job = { type = "text" }
status = { type = "enum", values = ["alive", "missing", "dead"] }
home = { type = "link", to = ["place"] }
age = { type = "number" }
"#,
        "name = \"house\"\n",
        "name = \"place\"\n",
    ])
    .unwrap()
}

/// The panel in its tab.
fn tab() -> Bench {
    let mut d = open(Saved::default());
    assert!(d.shows("Pick a kind of note"));
    d.set("from", "character");
    d
}

/// The house's table, in its note.
fn in_house() -> Bench {
    in_note(MEMBERS)
}

/// The one change asked for: its label, and each note's text after it. It is made.
fn change(d: &mut Driver) -> (String, Vec<(String, String)>) {
    let mut asked = d.asked().into_iter().filter_map(|r| match r {
        Request::Change { change, .. } => Some(change),
        _ => None,
    });
    let c = asked.next().expect("a change is asked for");
    assert!(asked.next().is_none(), "it is one change");
    let mut vault = d.vault().clone();
    vault.put_many(c.edits.iter().map(|e| (e.rel.as_str(), e.after.as_deref())));
    d.change_vault(vault);
    d.done("write", Ok("done"));
    let after = c.edits.into_iter().map(|e| (e.rel, e.after.unwrap_or_default()));
    (c.label, after.collect())
}

fn rows(d: &mut Driver) -> Vec<String> {
    d.row_keys("table")
}

/// What a note has in a field, without the marks of a link.
fn field(d: &Driver, rel: &str, field: &str) -> String {
    let v = d.vault();
    let said = v.notes[v.index_of(rel).unwrap()].field(field);
    let said = said.unwrap_or_default();
    said.trim_matches(['"', '\'', '[', ']']).to_string()
}

#[test]
fn typing_in_a_cell_writes_to_its_note() {
    let mut d = tab();
    assert_eq!(rows(&mut d), [EDDA, HOB, BESS, TOBIAS, "new"]);
    d.choose_cells("table", (HOB, "job"), (HOB, "job"));
    d.type_over("table", "Ropemaker");
    let (label, after) = change(&mut d);
    assert_eq!((label.as_str(), after.len()), ("Job", 1));
    assert!(after[0].1.contains("job: Ropemaker\n") && after[0].1.ends_with("Words.\n"));
    // On to the cell below, as in a spreadsheet, and a button takes it back.
    assert_eq!(d.node("table").props.texts("selected")[0], format!("{BESS}\tjob"));
    d.click("undo");
    assert!(matches!(d.asked()[..], [Request::Undo { .. }, ..]));
}

#[test]
fn what_a_field_cannot_be_is_said_and_stays_open() {
    let mut d = tab();
    d.choose_cells("table", (HOB, "status"), (HOB, "status"));
    d.type_over("table", "asleep");
    assert!(d.shows("Status is one of: alive, missing, dead"));
    assert!(d.asked().iter().all(|r| !matches!(r, Request::Change { .. })));
    let open = format!("edit\t{HOB}\tstatus");
    d.set(&open, "missing");
    assert!(change(&mut d).1[0].1.contains("status: missing"));
    // Escape leaves it as it was.
    d.choose_cells("table", (HOB, "age"), (HOB, "age"));
    d.typing_over("table", "7");
    d.send(Event::command("cancel", "", ""));
    assert!(d.asked().iter().all(|r| !matches!(r, Request::Change { .. })));
    assert_eq!(field(&d, HOB, "age"), "62");
}

#[test]
fn many_cells_change_together() {
    let mut d = tab();
    d.choose_cells("table", (EDDA, "status"), (BESS, "status"));
    assert!(d.shows("3 cells in Status"));
    d.type_over("table", "missing");
    let (label, after) = change(&mut d);
    assert_eq!((label.as_str(), after.len()), ("Status on 3 notes", 3));
    d.choose_cells("table", (EDDA, "job"), (HOB, "status"));
    d.send(Event::command("clear", "", ""));
    change(&mut d);
    assert!(field(&d, EDDA, "job").is_empty());
    assert_eq!(field(&d, BESS, "status"), "missing");
}

#[test]
fn filling_down_repeats_the_cells() {
    let mut d = tab();
    d.choose_cells("table", (EDDA, "home"), (EDDA, "home"));
    d.fill_to("table", BESS);
    change(&mut d);
    assert_eq!(field(&d, HOB, "home"), "Millford");
    assert_eq!(field(&d, BESS, "home"), "Millford");
    // Two go on by turns, and up as well as down.
    d.choose_cells("table", (HOB, "age"), (BESS, "age"));
    d.fill_to("table", TOBIAS);
    change(&mut d);
    assert_eq!(field(&d, TOBIAS, "age"), "62");
    let tobias = d.vault().index_of(TOBIAS).unwrap();
    let raw = d.vault().notes[tobias].field("age");
    assert_eq!(raw, Some("62"), "a number, not text");
    d.choose_cells("table", (HOB, "age"), (BESS, "age"));
    d.fill_to("table", EDDA);
    change(&mut d);
    assert_eq!(field(&d, EDDA, "age"), "80");
}

#[test]
fn rows_from_a_spreadsheet_go_in_whole_or_not_at_all() {
    let mut d = in_note("from: character\ncolumns: home, job");
    d.choose_cells("table", (EDDA, "home"), (EDDA, "home"));
    d.paste("table", "Saltreach\tMiller\nNowhere\tSmith\n");
    assert!(d.shows("no note called “Nowhere”"));
    assert!(d.asked().iter().all(|r| !matches!(r, Request::Change { .. })));
    d.paste("table", "Saltreach\tMiller\nsaltreach\tSmith\n");
    assert_eq!(change(&mut d).1.len(), 2);
    assert_eq!(field(&d, HOB, "home"), "Saltreach");
    assert_eq!(field(&d, HOB, "job"), "Smith");
    d.paste("table", &"x\n".repeat(9));
    assert!(d.shows("don't fit"));
    let mut d = in_note("from: character\ncolumns: age");
    // On the last row each line is a new note.
    d.choose_cells("table", ("new", "name"), ("new", "name"));
    d.paste("table", "Nan Vey\t70\nWat Vey\t9\n");
    let (label, after) = change(&mut d);
    assert_eq!((label.as_str(), after.len()), ("2 new notes", 2));
}

#[test]
fn a_new_row_is_a_new_note_that_fits_the_table() {
    let mut d = in_house();
    assert!(d.shows("characters whose house is House Vey · 3") && d.shows("+ New member"));
    assert_eq!(rows(&mut d), [EDDA, HOB, BESS, "new"]);
    d.choose_cells("table", ("new", "name"), ("new", "name"));
    d.type_over("table", "Nan Vey");
    let (label, after) = change(&mut d);
    assert_eq!(label, "new member: Nan Vey");
    let [(rel, text)] = &after[..] else {
        panic!("{after:?}")
    };
    assert!(rel.ends_with("Nan Vey.md"));
    assert!(
        text.contains("character") && text.contains("house: \"[[House Vey]]\""),
        "{text}"
    );
    assert!(rows(&mut d).contains(rel));
}

#[test]
fn a_link_to_no_note_yet_can_make_it() {
    let mut d = tab();
    d.choose_cells("table", (EDDA, "home"), (EDDA, "home"));
    d.type_over("table", "+ Low Lantern");
    let (_, after) = change(&mut d);
    assert_eq!(after.len(), 2);
    let made = after
        .iter()
        .find(|(rel, _)| rel.ends_with("Low Lantern.md"))
        .unwrap();
    assert!(made.1.contains("place"));
    assert_eq!(field(&d, EDDA, "home"), "Low Lantern");
}

#[test]
fn the_name_is_the_notes_own() {
    let mut d = tab();
    // Opened by itself, as a click on a name does everywhere; typed over, renamed.
    d.send(Event::opened("table", format!("{HOB}\tname")));
    assert!(matches!(&d.asked()[..], [Request::OpenNote { note, .. }] if note == HOB));
    d.choose_cells("table", (HOB, "name"), (HOB, "name"));
    d.type_over("table", "Hob Marlow");
    let (_, after) = change(&mut d);
    assert!(after.iter().any(|(rel, _)| rel == "People/Hob Marlow.md"));
}

#[test]
fn columns_and_groups_are_kept_in_the_note() {
    let mut d = in_house();
    d.set("columns", "home");
    let (_, after) = change(&mut d);
    let house = &after[0].1;
    assert!(house.contains("columns: job, status, age\n"), "{house}");
    assert!(house.starts_with("---\ncomponents: [house]\n---\nThem.\n") && house.ends_with("\nAfter.\n"));
    // A view the type brings isn't in the note, so nothing is written there.
    let mut d = in_note("from: character");
    d.set("group", "status");
    assert!(d.asked().iter().all(|r| !matches!(r, Request::Change { .. })));
    assert_eq!(rows(&mut d).len(), 4 + 2 + 1);
}

#[test]
fn it_is_narrowed_sorted_and_left_as_it_was() {
    let mut d = tab();
    d.set("narrow", "alive ma");
    assert_eq!(rows(&mut d), [HOB, TOBIAS, "new"]);
    d.set("narrow", "age > 60");
    assert_eq!(rows(&mut d), [HOB, BESS, "new"]);
    d.set("narrow", "");
    d.click("head\tage");
    assert_eq!(rows(&mut d), [EDDA, TOBIAS, HOB, BESS, "new"]);
    d.click("head\tage");
    assert_eq!(rows(&mut d), [BESS, HOB, TOBIAS, EDDA, "new"]);
    let saved = d.panel().save();
    let mut again = open(saved);
    assert_eq!(rows(&mut again), [BESS, HOB, TOBIAS, EDDA, "new"]);
    // From a note's table to the tab, with what it was of.
    let mut d = in_house();
    d.click("tab");
    let asked = d.asked();
    let Some(Request::Hand { query, .. }) = asked.first() else {
        panic!("{asked:?}")
    };
    let mut d = tab();
    d.send(Event::Query(query.clone()));
    assert!(d.shows("House is House Vey"));
    assert_eq!(rows(&mut d), [EDDA, HOB, BESS, "new"]);
    d.click("unfilter");
    assert_eq!(rows(&mut d).len(), 5);
}

#[test]
fn a_saved_view_opens_and_is_saved() {
    let mut d = tab();
    let mut saved = lorewright_core::views::Saved::default();
    saved.list.push(View {
        name: "Old ones".into(),
        query: "traits == character && age > 60".into(),
        state: None,
    });
    d.set_saved_views(saved);
    d.set("views", "Old ones");
    // No kind of note is named, so there is none to make.
    assert_eq!(rows(&mut d), [HOB, BESS]);
    d.set("views", "+");
    d.typing("view-name", "Elders");
    d.click("save");
    let views = d.saved_views();
    let elders = views.list.iter().find(|v| v.name == "Elders").unwrap();
    assert!(elders.query.contains("age > 60"), "{}", elders.query);
}

#[test]
fn copying_gives_a_spreadsheet_its_rows() {
    let mut d = tab();
    d.choose_cells("table", (EDDA, "name"), (HOB, "age"));
    d.send(Event::command("copy", "", ""));
    let asked = d.asked();
    let [Request::Copy(text)] = &asked[..] else {
        panic!("{asked:?}")
    };
    assert_eq!(text, "Edda Vey\t41\nHob Marrow\t62");
    d.click("for-note");
    let copied = d.asked().into_iter().find_map(|r| match r {
        Request::Copy(t) => Some(t),
        _ => None,
    });
    assert_eq!(copied.unwrap(), "```table\nfrom: character\n```\n");
}

#[test]
fn a_block_that_does_not_read_says_why() {
    let d = in_note("frm: character");
    assert!(d.shows("This table can't be shown"));
}
