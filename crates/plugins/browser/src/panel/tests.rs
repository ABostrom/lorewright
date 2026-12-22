//! The panel, driven: every control the gpui view has, one test for each thing a user does.

use std::path::PathBuf;

use lorewright_core::views::{Saved as Views, View};
use lorewright_core::{Schema, Vault};
use lorewright_panel::*;

/// A vault in a folder of its own, gone when the test ends.
struct Folder(PathBuf);

impl std::ops::Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn folder(name: &str) -> Folder {
    let root = std::env::temp_dir().join(format!("lw-browser-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let person = |house: &str, age: u32, fate: &str, tag: &str, body: &str| {
        format!(
            "---\ncomponents: [character]\nhouse: \"[[{house}]]\"\nage: {age}\nfate: {fate}\n\
             tags: [{tag}]\n---\n{body}\n"
        )
    };
    let notes = [
        (
            "People/Borin",
            person("House Stone", 80, "dead", "dwarf", "A smith."),
        ),
        (
            "People/Edda",
            person(
                "House Vey",
                31,
                "alive",
                "sailor",
                "# Edda\n\nCaptain of the *Gull*, as [[Mira|her sister]] says.\n\n![[edda.png]]",
            ),
        ),
        (
            "People/Mira",
            person("House Vey", 24, "alive", "sailor", "Sister of [[Edda]]."),
        ),
        (
            "People/Tam",
            person("House Vey", 60, "dead", "sailor", "Lost at sea."),
        ),
        (
            "Houses/House Vey",
            "---\ncomponents: [house]\n---\nShipwrights.\n".into(),
        ),
        (
            "Houses/House Stone",
            "---\ncomponents: [house]\n---\nMasons.\n".into(),
        ),
        (
            "Harbour",
            "---\ncomponents: [place]\n---\nWhere [[House Vey]] builds.\n".into(),
        ),
    ];
    for (n, text) in notes {
        let path = root.join(format!("docs/{n}.md"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let put = |rel: &str, text: &str| {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    put("images/edda.png", "");
    put("images/Harbour map.jpg", "");
    put(
        ".lorewright/browse.toml",
        "[trait.character]\ncolumns = [\"house\", \"age\", \"fate\", \"motto\"]\nchips = [\"house\"]\n",
    );
    Folder(root)
}

fn open(name: &str) -> (Folder, Driver) {
    let f = folder(name);
    let d = Driver::open(super::make, Vault::open(&f.0).unwrap(), None);
    (f, d)
}

/// The same, on the characters as a table.
fn people(name: &str) -> (Folder, Driver) {
    let (f, mut d) = open(name);
    d.click("way:character");
    d.click("view-mode");
    d.asked();
    (f, d)
}

/// The results' names, in order.
fn results(d: &mut Driver) -> Vec<String> {
    let keys = d.row_keys("results");
    let name = |k: &String| {
        k.rsplit(['/', ':'])
            .next()
            .unwrap()
            .trim_end_matches(".md")
            .to_string()
    };
    keys.iter().map(name).collect()
}

fn person(name: &str) -> String {
    format!("n:People/{name}.md")
}

fn query(d: &Driver) -> &str {
    d.node("query").props.text("value").unwrap()
}

fn picked(d: &Driver) -> Vec<String> {
    let keys = d.node("results").props.texts("selected").iter();
    keys.map(|k| {
        k.trim_start_matches("n:People/")
            .trim_end_matches(".md")
            .to_string()
    })
    .collect()
}

/// The sentence over the results.
fn sentence(d: &Driver) -> String {
    let words = d.tree().walk().filter(|n| {
        n.key.starts_with("part:") || (n.kind == "text" && n.props.text("text").unwrap().contains('\u{a0}'))
    });
    let words: String = words.map(|n| n.props.text("text").unwrap()).collect();
    words.replace('\u{a0}', " ")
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

fn command(name: &str) -> Event {
    Event::Command {
        name: name.into(),
        key: String::new(),
        shape: String::new(),
    }
}

fn held(ctrl: bool, shift: bool) -> Click {
    Click {
        mods: Mods {
            ctrl,
            shift,
            alt: false,
        },
        ..Default::default()
    }
}

fn read(f: &Folder, rel: &str) -> String {
    std::fs::read_to_string(f.0.join("docs").join(rel)).unwrap_or_default()
}

fn top() -> Request {
    Request::Reveal {
        key: "results".into(),
        row: 0,
    }
}

#[test]
fn traits_are_the_ways_in() {
    let (_f, mut d) = open("ways");
    assert_eq!(results(&mut d).len(), 7);
    assert!(d.shows("7 notes") && d.shows("All notes") && d.shows("Character"));
    d.click("way:character");
    assert_eq!(results(&mut d).len(), 4);
    assert_eq!(query(&d), "Character");
    assert_eq!(sentence(&d), "Showing characters");
    assert!(d.asked().contains(&top()), "new results start at the top");
    d.typing("search", "ta");
    d.click("way:house");
    assert_eq!(results(&mut d), ["House Stone", "House Vey"]);
    assert_eq!(d.node("search").props.text("value"), Some(""), "a fresh start");
    d.click("way-all");
    assert_eq!(results(&mut d).len(), 7);
}

#[test]
fn sections_fold() {
    let (_f, mut d) = open("fold");
    d.click("tag:dwarf");
    assert_eq!(results(&mut d), ["Borin"]);
    d.click("tag:dwarf");
    d.click("tag:sailor");
    assert_eq!(results(&mut d).len(), 3);
    for s in ["TRAITS", "SAVED VIEWS", "TAGS"] {
        d.click(&format!("fold:{s}"));
    }
    assert!(d.find("way-all").is_none() && !d.shows("None yet"));
    assert!(d.find("tag:sailor").is_some(), "a tag in use stays in reach");
    d.click("fold:TRAITS");
    assert!(d.find("way-all").is_some());
}

#[test]
fn search_and_the_count() {
    let (_f, mut d) = open("search");
    d.typing("search", "edd");
    assert_eq!(results(&mut d), ["Edda"]);
    assert!(d.shows("1 note"));
    assert!(sentence(&d).contains("named like “edd”"));
}

#[test]
fn the_query_bar_and_the_controls_are_one() {
    let (_f, mut d) = open("query");
    // What is being typed is left alone, though the state is written another way.
    d.typing("query", "character&&age>30");
    assert_eq!(results(&mut d), ["Borin", "Edda", "Tam"]);
    assert_eq!(query(&d), "character&&age>30");
    assert!(d.find("on:age:>30").is_some());
    d.set("query", "character&&age>30");
    assert_eq!(query(&d), "Character && age > 30", "tidied once they are done");

    // A query that can't run says why; the results stay.
    d.typing("query", "Character && age >");
    assert!(d.shows("Showing the last query that ran."));
    assert!(d.node("query").props.get("error").is_some());
    d.set("query", "Character && age >");
    assert_eq!(query(&d), "Character && age >");
    assert_eq!(results(&mut d).len(), 3);
    // Any control puts it right.
    d.click("on:age:>30");
    assert_eq!(query(&d), "Character");
    assert!(!d.shows("Showing the last query"));

    // Only passing through the box changes nothing.
    d.asked();
    d.set("query", "Character");
    assert_eq!(results(&mut d).len(), 4);
    assert_eq!(query(&d), "Character");
}

#[test]
fn the_sentence_opens_each_fields_options() {
    let (_f, mut d) = people("sentence");
    d.click("add-filter");
    assert!(d.shows("Narrow by"));
    d.click("narrow:fate");
    d.click("opt:dead");
    assert_eq!(results(&mut d), ["Borin", "Tam"]);
    assert!(d.node("opt:dead").props.flag("selected"));
    d.click("opt:alive");
    assert_eq!(results(&mut d).len(), 4);
    d.click("opt:dead");
    d.click("opt-done");
    assert!(d.find("opt:dead").is_none());
    assert_eq!(sentence(&d), "Showing characters with fate alive");
    let part = |d: &Driver, words: &str| {
        let hit = |n: &&Node| n.key.starts_with("part:") && n.props.text("text") == Some(words);
        d.tree().walk().find(hit).unwrap().key.clone()
    };
    let fate = part(&d, "with fate alive");
    d.click(&fate);
    d.click("opt-clear");
    assert_eq!(results(&mut d).len(), 4);
    d.click("opt-done");

    let noun = part(&d, "characters");
    d.click(&noun);
    assert!(d.shows("Showing") && d.find("opt-clear").is_none());
    d.click("opt:house");
    assert!(results(&mut d).is_empty(), "nothing is both");
    d.click("opt:character");
    assert_eq!(results(&mut d).len(), 2);
    // Escape shuts the options; with none open and nothing picked it does nothing.
    d.send(command("let-go"));
    assert!(d.find("opt-done").is_none());
}

#[test]
fn range_and_contains_boxes() {
    let (_f, mut d) = people("boxes");
    d.typing("box:age", "20-");
    assert!(d.node("box:age").props.get("error").is_some());
    assert_eq!(results(&mut d).len(), 4, "the last good filter stays");
    d.typing("box:age", "20-31, ");
    assert_eq!(
        d.node("box:age").props.text("value"),
        Some("20-31, "),
        "typing is left alone"
    );
    d.set("box:age", "20-31");
    assert_eq!(results(&mut d), ["Edda", "Mira"]);
    assert_eq!(d.node("on:age:20-31").props.text("text"), Some("Age: 20-31  ×"));

    // The same field's box among the options is the same box.
    d.click("add-filter");
    d.click("narrow:age");
    assert!(d.shows("commas mean any of"));
    assert_eq!(d.node("openbox:age").props.text("value"), Some("20-31"));
    d.set("openbox:age", ">70");
    assert_eq!(d.node("box:age").props.text("value"), Some(">70"));
    d.click("opt-clear");
    assert_eq!(d.node("box:age").props.text("value"), Some(""));
    assert_eq!(results(&mut d).len(), 4);
    d.set("box:motto", "zzz");
    assert!(results(&mut d).is_empty());
    d.click("on:motto:zzz");
    assert_eq!(results(&mut d).len(), 4);
}

#[test]
fn chips_come_off_and_go_on() {
    let (_f, mut d) = people("chips");
    d.click("try:house:House Vey");
    assert_eq!(results(&mut d), ["Edda", "Mira", "Tam"]);
    d.click("on:house:House Vey");
    assert_eq!(results(&mut d).len(), 4);
}

#[test]
fn the_table_sorts_and_filters_by_its_headings() {
    let (_f, mut d) = people("table");
    assert_eq!(d.node("results").kind, "table");
    assert!(d.shows("House Vey") && d.shows("Age"));
    d.click("sort:age");
    assert_eq!(results(&mut d), ["Mira", "Edda", "Tam", "Borin"]);
    d.click("sort:age");
    assert_eq!(results(&mut d), ["Borin", "Tam", "Edda", "Mira"]);
    let table = d.node("results");
    assert!(table.props.text("sort") == Some("age") && table.props.flag("descending"));
    d.click("sort:name");
    assert_eq!(results(&mut d)[0], "Borin");

    assert_eq!(d.node("filter:fate").props.text("text"), Some("Any ▾"));
    d.click("filter:fate");
    d.click("opt:dead");
    assert_eq!(d.node("filter:fate").props.text("text"), Some("dead ▾"));
    d.click("filter:fate");
    assert!(d.find("opt:dead").is_none());
}

#[test]
fn tiles_show_pictures() {
    let (_f, mut d) = open("tiles");
    assert_eq!(d.node("results").kind, "list");
    let picture = |d: &Driver, key: &str| {
        let n = d.node(key).walk().find(|n| n.kind == "image")?;
        n.props.text("path").map(str::to_string)
    };
    assert_eq!(picture(&d, &person("Edda")).as_deref(), Some("images/edda.png"));
    assert_eq!(
        picture(&d, "n:Harbour.md").as_deref(),
        Some("images/Harbour map.jpg")
    );
    assert_eq!(picture(&d, "n:Houses/House Vey.md"), None);
    assert!(d.shows("HV"), "its initials instead");
    d.open_note("Edda");
    assert!(d.node(&person("Edda")).props.flag("strong"));
    d.click("view-mode");
    assert_eq!(d.node("results").kind, "table");
}

#[test]
fn clicking_picks_and_double_clicking_opens() {
    let (_f, mut d) = people("pick");
    d.click(&person("Edda"));
    assert_eq!((picked(&d), d.asked()), (vec!["Edda".into()], vec![]));
    d.double_click(&person("Edda"));
    d.open_row(&person("Mira"));
    d.click_as(
        &person("Tam"),
        Click {
            middle: true,
            ..Default::default()
        },
    );
    assert_eq!(
        d.asked(),
        [
            opens("People/Edda.md", false, false),
            opens("People/Mira.md", false, false),
            opens("People/Tam.md", true, false),
        ]
    );
    d.click_as(&person("Tam"), held(true, false));
    assert_eq!(picked(&d), ["Edda", "Tam"]);
    assert!(d.shows("2 notes picked"));
    d.click(&person("Borin"));
    d.click_as(&person("Mira"), held(false, true));
    assert_eq!(picked(&d), ["Borin", "Edda", "Mira"]);
    // Escape keeps the one in Details.
    d.send(command("let-go"));
    assert_eq!(picked(&d), ["Mira"]);
    d.choose_all("results");
    assert_eq!(picked(&d).len(), 4);
}

#[test]
fn details_of_the_picked_note() {
    let (_f, mut d) = people("details");
    assert!(d.find("details").is_none());
    d.click(&person("Edda"));
    let details = d.node("details");
    let words: Vec<&str> = details.walk().filter_map(|n| n.props.text("text")).collect();
    assert!(
        words.contains(&"Captain of the Gull, as her sister says."),
        "{words:?}"
    );
    assert!(words.contains(&"Fate:") && words.contains(&"31"));
    assert!(details.walk().any(|n| n.kind == "image"));
    d.click("open-note");
    assert_eq!(d.asked(), [opens("People/Edda.md", false, false)]);
    d.click("value:fate:alive");
    assert_eq!(results(&mut d), ["Edda", "Mira"]);
}

#[test]
fn more_like_this() {
    let (_f, mut d) = people("like");
    d.click(&person("Borin"));
    d.click("like:People/Tam.md");
    assert_eq!(picked(&d), ["Tam"]);
    assert!(d.shows("same fate"));
    d.click_as("like:People/Borin.md", held(true, false));
    assert_eq!(picked(&d), ["Tam", "Borin"]);
    d.click_as("like:People/Tam.md", held(true, false));
    assert_eq!(picked(&d), ["Borin"]);
    d.click(&person("Borin"));
    d.click_as("like:People/Tam.md", held(false, true));
    assert_eq!(picked(&d).len(), 4);
    d.asked();
    d.click(&person("Borin"));
    d.click_as(
        "like:People/Tam.md",
        Click {
            count: 2,
            ..Default::default()
        },
    );
    assert_eq!((picked(&d), d.asked()), (vec!["Borin".into()], vec![]));
    d.click("like:People/Tam.md");

    d.click("narrow-like");
    assert_eq!(
        results(&mut d),
        ["Edda", "Mira", "Tam"],
        "characters of the same house"
    );
}

fn views(d: &mut Driver) -> Vec<String> {
    d.saved_views().list.iter().map(|v| v.name.clone()).collect()
}

#[test]
fn views_are_saved_loaded_changed_and_put_back() {
    let (_f, mut d) = people("views");
    assert!(d.shows("None yet. Narrow, then Save view."));
    d.click("try:house:House Vey");
    d.click("sort:age");
    d.click("save-view");
    assert_eq!(views(&mut d), ["Characters with house House Vey"]);
    assert_eq!(d.node("v-upd:0").props.text("style"), Some("ghost"));

    d.click("on:house:House Vey");
    assert!(d.shows("Characters with house House Vey •"));
    assert_eq!(d.node("v-upd:0").props.text("style"), Some("primary"));
    d.click("view:0");
    assert_eq!(results(&mut d), ["Mira", "Edda", "Tam"], "its order and all");
    d.set("box:age", ">30");
    d.click("v-upd:0");
    assert!(!d.shows("•"));

    d.click("v-ren:0");
    assert!(d.asked().contains(&Request::Focus { key: "name".into() }));
    d.enter("name", "Old sailors");
    assert_eq!(views(&mut d), ["Old sailors"]);
    assert!(d.find("name").is_none());
    d.click("v-ren:0");
    d.set("name", "Nothing");
    d.click("name-cancel");
    assert_eq!(views(&mut d), ["Old sailors"]);

    d.click("v-cln:0");
    assert_eq!(views(&mut d), ["Old sailors", "Old sailors copy"]);
    d.click("v-del:1");
    assert_eq!(views(&mut d), ["Old sailors"]);
    d.click("undo-delete");
    assert_eq!(views(&mut d), ["Old sailors", "Old sailors copy"]);
    assert!(d.find("undo-delete").is_none());

    // A fresh start isn't an edit of the view.
    d.click("view:0");
    d.click("way:house");
    assert_eq!(d.saved_views().loaded, None);
}

#[test]
fn other_panels_hand_over_queries_and_views() {
    let (_f, mut d) = open("handed");
    d.send(Event::Query("Character && fate == dead".into()));
    assert_eq!(results(&mut d), ["Borin", "Tam"]);
    assert!(d.find("on:fate:dead").is_some());

    let view = |name: &str, query: &str| View {
        name: name.into(),
        query: query.into(),
        state: None,
    };
    d.set_saved_views(Views::new(vec![view("Houses", "House")]));
    let shown = |name: &str, query: &str| Event::View {
        name: name.into(),
        query: query.into(),
    };
    d.send(shown("Houses", "House"));
    assert_eq!(results(&mut d), ["House Stone", "House Vey"]);
    assert_eq!(d.saved_views().loaded.as_deref(), Some("Houses"));
    d.send(shown("Gone", "Place"));
    assert_eq!(results(&mut d), ["Harbour"]);
}

fn taker(role: &str, picked: bool) -> Taker {
    Taker {
        role: role.into(),
        takes: Takes {
            place: format!("on {role}"),
            about: "Show them there".into(),
            picked,
        },
    }
}

#[test]
fn results_are_shown_elsewhere() {
    let (_f, mut d) = people("takers");
    d.set_takers(vec![taker("timeline", false), taker("map", true)]);
    assert!(d.shows("Show on timeline"));
    d.click("show-in:timeline");
    d.click(&person("Edda"));
    d.click_as(&person("Mira"), held(true, false));
    assert!(d.shows("Show 2 on map") && !d.shows("Show 2 on timeline"));
    d.right_click(&person("Mira"), "show-in:map");
    let hand = |to: &str, query: &str| Request::Hand {
        to: to.into(),
        query: query.into(),
    };
    assert_eq!(
        d.asked(),
        [
            hand("timeline", "Character"),
            hand("map", "name == \"Edda\" || name == \"Mira\""),
        ]
    );
}

#[test]
fn the_menu_opens_copies_and_narrows() {
    let (_f, mut d) = open("menu");
    let edda = person("Edda");
    d.right_click(&edda, "open");
    d.right_click(&edda, "tab");
    d.right_click(&edda, "copy");
    d.right_click(&edda, "rename");
    let props = Props::new().with("note", "People/Edda.md");
    assert_eq!(
        d.asked(),
        [
            opens("People/Edda.md", false, true),
            opens("People/Edda.md", true, false),
            Request::Copy("[[Edda]]".into()),
            Request::Ask {
                what: "rename".into(),
                props,
            },
        ]
    );
    d.click_as(&person("Borin"), held(true, false));
    assert!(d.shows("Open 2 in tabs") && !d.shows("Rename…"));
    d.right_click(&edda, "copy");
    d.right_click(&edda, "tab");
    assert_eq!(
        d.asked(),
        [
            Request::Copy("[[Borin]]\n[[Edda]]".into()),
            opens("People/Borin.md", true, false),
            opens("People/Edda.md", true, false),
        ],
        "in the order shown"
    );
    // A right click on a note that isn't picked is about that one.
    assert!(!d.shows("Show only House notes"));
    d.right_click("n:Houses/House Vey.md", "only");
    assert_eq!(results(&mut d), ["House Stone", "House Vey"]);
}

#[test]
fn picked_notes_are_moved() {
    let (f, mut d) = people("move");
    d.choose("results", &[&person("Edda"), &person("Mira")]);
    d.right_click(&person("Mira"), "move");
    assert_eq!(d.node("dialog-text").props.text("value"), Some("People"));
    d.click("dialog-ok");
    assert!(
        d.find("dialog").is_none() && d.asked().is_empty(),
        "already there"
    );
    d.right_click(&person("Mira"), "move");
    d.enter("dialog-text", "Crew/Gull/");
    write(&f, &mut d);
    assert!(!read(&f, "Crew/Gull/Edda.md").is_empty() && read(&f, "People/Mira.md").is_empty());
    assert!(d.find("dialog").is_none());
    assert!(matches!(&d.asked()[..], [Request::Say { error: false, .. }]));
}

#[test]
fn a_field_is_set_on_picked_notes() {
    let (f, mut d) = people("set");
    d.choose("results", &[&person("Edda"), &person("Mira")]);
    d.right_click(&person("Mira"), "set");
    d.enter("dialog-text", "fate");
    assert!(d.asked().contains(&Request::Say {
        line: "Write it as field: value, e.g. status: canon".into(),
        error: false,
    }));
    // Leaving the box, on the way to closing the dialog, does nothing.
    d.set("dialog-text", "fate: lost");
    assert!(d.asked().is_empty());
    d.click("dialog-ok");
    let asked = d.asked();
    let [Request::Change { change, .. }] = &asked[..] else {
        panic!("{asked:?}")
    };
    assert_eq!(
        (change.label.as_str(), change.edits.len()),
        ("set fate on 2 notes", 2)
    );
    // Refused, it stays to be put right.
    d.done("set", Err("no"));
    assert!(d.find("dialog").is_some());
    d.click("dialog-ok");
    write(&f, &mut d);
    assert!(read(&f, "People/Edda.md").contains("fate: lost"));
    assert!(read(&f, "People/Mira.md").contains("fate: lost"));
    assert!(d.find("dialog").is_none());

    d.right_click(&person("Tam"), "set");
    d.send(Event::Dismissed { key: "dialog".into() });
    assert!(d.find("dialog").is_none());
}

#[test]
fn a_trait_is_added_to_picked_notes() {
    let f = folder("add");
    std::fs::create_dir_all(f.0.join(".types")).unwrap();
    let kind = "name = \"place\"\n\n[fields]\nclimate = { type = \"text\" }\n";
    std::fs::write(f.0.join(".types/place.toml"), kind).unwrap();
    let schema = Schema::load(&f.0.join(".types")).unwrap();
    let mut d = Driver::open(super::make, Vault::open(&f.0).unwrap(), Some(schema));
    d.right_click(&person("Edda"), "add");
    d.enter("dialog-text", " ");
    assert!(d.find("dialog").is_none(), "nothing typed, nothing done");
    d.right_click(&person("Edda"), "add");
    d.enter("dialog-text", "Place");
    write(&f, &mut d);
    let text = read(&f, "People/Edda.md");
    assert!(
        text.contains("[character, place]") && text.contains("climate:"),
        "{text}"
    );
}

#[test]
fn deleting_asks_first() {
    let (f, mut d) = people("delete");
    d.right_click(&person("Edda"), "delete");
    assert!(d.shows("Delete “Edda”?") && d.shows("1 other note links to them."));
    d.click("dialog-cancel");
    assert!(d.find("dialog").is_none());

    d.choose("results", &[&person("Edda"), &person("Mira")]);
    d.send(command("delete"));
    assert!(d.shows("Delete 2 notes?") && d.shows("Nothing else links to them."));
    d.asked();
    d.click("dialog-ok");
    write(&f, &mut d);
    assert!(read(&f, "People/Edda.md").is_empty() && read(&f, "People/Mira.md").is_empty());
    assert_eq!(results(&mut d), ["Borin", "Tam"]);
    assert!(picked(&d).is_empty() && d.find("details").is_none());
    let asked = d.asked();
    assert!(
        matches!(&asked[..], [Request::Say { line, error: false }] if line.ends_with("brings them back.")),
        "{asked:?}"
    );
}

#[test]
fn a_delete_agreed_to_in_the_dialog_is_not_asked_about_again() {
    let (_f, mut d) = people("delete-once");
    d.right_click(&person("Edda"), "delete");
    d.asked();
    d.click("dialog-ok");
    let asked = d.asked();
    assert!(
        matches!(&asked[..], [Request::Change { warned: true, .. }]),
        "{asked:?}"
    );
}

#[test]
fn it_opens_as_it_was_left() {
    let (f, mut d) = people("kept");
    d.click("filter:fate");
    d.click("opt:dead");
    d.click("fold:TAGS");
    let saved = d.panel().save();
    let vault = || Vault::open(&f.0).unwrap();
    let mut again = Driver::reopen(super::make, saved.clone(), vault(), None);
    assert_eq!(results(&mut again), ["Borin", "Tam"]);
    assert_eq!(again.node("results").kind, "table");
    assert!(again.find("tag:dwarf").is_none());

    // Another plugin's panel had the role before: its query and layout carry over.
    let shared = saved.shared;
    let own = "not ours".into();
    let mut again = Driver::reopen(super::make, Saved { shared, own }, vault(), None);
    assert_eq!(results(&mut again), ["Borin", "Tam"]);
    assert_eq!(again.node("results").kind, "table");
}

#[test]
fn a_change_to_the_vault_keeps_the_place() {
    let (f, mut d) = people("reload");
    d.click(&person("Edda"));
    d.click_as(&person("Mira"), held(true, false));
    std::fs::remove_file(f.0.join("docs/People/Mira.md")).unwrap();
    d.asked();
    d.change_vault(Vault::open(&f.0).unwrap());
    assert_eq!(results(&mut d), ["Borin", "Edda", "Tam"]);
    assert_eq!((picked(&d), d.asked()), (vec!["Edda".into()], vec![]));
}
