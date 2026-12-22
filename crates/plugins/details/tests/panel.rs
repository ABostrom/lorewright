//! Every control of the Details panel, driven as a user would.

use std::path::PathBuf;

use lorewright_core::{Schema, Vault};
use lorewright_details::panel::{make, spec};
use lorewright_panel::*;

const EDDA: &str = "People/Edda.md";

/// A vault on disk, taken away when the test ends.
struct World(PathBuf);

impl std::ops::Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open(tag: &str) -> (Driver, World) {
    let root = std::env::temp_dir().join(format!("lw-details-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (rel, text) in [
        (
            EDDA,
            "---\ncomponents: [person]\nrank: minor\nborn: \"2020-01-02\"\nage: 40\nmotto: Stay\nrace: \"[[Human|humankind]]\"\n\
             friends:\n  - \"[[Mira]]\"\n  - \"[[Nobody Yet]]\"\nskills:\n  - Riding\n  - Song\nodd: thing\nguild: \"[[Human]]\"\n---\nEdda left.\n",
        ),
        (
            "People/Mira.md",
            "---\ncomponents: [person]\n---\nMira saw Edda go.\n",
        ),
        ("Human.md", "---\ncomponents: [race]\n---\nLike [[Edda]].\n"),
        ("Bare.md", "Nothing here.\n"),
        ("Old/Twin.md", "---\ncomponents: [race]\n---\n"),
        ("New/Twin.md", "---\ncomponents: [race]\n---\n"),
    ] {
        let path = root.join("docs").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let schema = Schema::from_texts([
        r#"
name = "person"
[fields]
rank = { type = "enum", values = ["minor", "major"] }
born = { type = "date" }
age = { type = "number" }
motto = { type = "text" }
race = { type = "link", to = ["race"] }
friends = { type = "list<link>", to = ["person"] }
skills = { type = "list<text>" }
home = { type = "link", to = ["town", "camp"] }
"#,
        "name = \"race\"\n[fields]\nlifespan = { type = \"number\" }\n",
        "name = \"town\"\n[fields]\nruler = { type = \"link\" }\nsize = { type = \"text\" }\n",
    ])
    .unwrap();
    let mut d = Driver::open(make, Vault::open(&root).unwrap(), Some(schema));
    assert!(d.shows("No note open."));
    d.open_note("Edda");
    (d, World(root))
}

fn k(parts: &[&str]) -> String {
    parts.join("\t")
}

/// The one change asked for: its label, and what it makes of the note at `rel`.
fn change(d: &mut Driver, rel: &str) -> (String, String) {
    let asked = d.asked();
    let [Request::Change { change, .. }] = asked.as_slice() else {
        panic!("not one change: {asked:?}")
    };
    let edit = change.edits.iter().find(|e| e.rel == rel);
    let text = edit.and_then(|e| e.after.clone()).unwrap_or_default();
    (change.label.clone(), text)
}

fn value(d: &Driver, key: &str) -> String {
    d.node(key).props.text("value").unwrap_or_default().to_string()
}

#[test]
fn it_shows_the_note_its_fields_and_its_links() {
    let (mut d, _w) = open("shows");
    for words in [
        "Edda",
        EDDA,
        "person",
        "FIELDS",
        "humankind",
        "Riding",
        "odd",
        "STILL TO FILL",
        "home",
        "LINKED FROM (1)",
        "UNLINKED MENTIONS (1)",
        "Mira saw Edda go.",
    ] {
        assert!(d.shows(words), "{words} in {:#?}", d.words());
    }
    assert!(!d.shows("PROBLEMS") && !d.shows("components"));
    d.set_problems(vec![
        Problem {
            kind: "one-way".into(),
            message: "Mira doesn't list Edda".into(),
            warning: false,
        },
        Problem {
            kind: "unwritten".into(),
            message: "Nobody Yet has no note".into(),
            warning: true,
        },
    ]);
    assert!(d.shows("PROBLEMS") && d.shows("one-way") && d.shows("Mira doesn't list Edda"));
    let colours: Vec<_> = d
        .tree()
        .walk()
        .filter(|n| matches!(n.props.text("text"), Some("one-way" | "unwritten")))
        .map(|n| n.props.text("colour").unwrap().to_string())
        .collect();
    assert_eq!(colours, ["danger", "warning"]);

    // A link to a note not written yet says what it would be made as.
    let link = |name: &str| {
        let mut all = d.tree().walk();
        all.find(|n| n.props.text("note") == Some(name)).unwrap().clone()
    };
    assert_eq!(link("Nobody Yet").props.text("make"), Some("person"));
    assert_eq!(link("Human.md").props.text("text"), Some("humankind"));

    d.open_note("Bare");
    assert!(d.shows("no traits") && d.shows("LINKED FROM (0)"));
}

#[test]
fn traits_are_added_and_dropped() {
    let (mut d, _w) = open("traits");
    let add = k(&["trait", EDDA]);
    let offered: Vec<(String, String)> = d
        .node(&add)
        .children
        .iter()
        .map(|o| {
            let p = |n: &str| o.props.text(n).unwrap().to_string();
            (p("value"), p("about"))
        })
        .collect();
    assert_eq!(
        offered,
        [
            ("race".to_string(), "lifespan".to_string()),
            ("town".into(), "ruler, size".into())
        ]
    );
    d.set(&add, "town");
    let (label, text) = change(&mut d, EDDA);
    assert!(label == "add trait town" && text.contains("town"), "{text}");
    d.click(&k(&["drop", EDDA, "person"]));
    let (label, text) = change(&mut d, EDDA);
    assert!(label == "drop trait person" && !text.contains("person"), "{text}");
}

#[test]
fn a_new_note_starts_like_this_one() {
    let (mut d, _w) = open("new");
    d.click(&k(&["new", EDDA]));
    let [Request::Ask { what, props }] = &d.asked()[..] else {
        panic!()
    };
    assert!(what == "new-note" && props.text("like") == Some(EDDA));
}

#[test]
fn a_choice_is_chosen_or_emptied() {
    let (mut d, _w) = open("choice");
    let rank = k(&["set", EDDA, "rank"]);
    assert_eq!(value(&d, &rank), "minor");
    d.set(&rank, "major");
    // It shows the choice while the change is made, not the old value.
    assert_eq!(value(&d, &rank), "major");
    d.make_changes();
    assert!(value(&d, &rank) == "major" && d.shows("set Edda.rank"));
    d.set(&rank, "");
    d.make_changes();
    // Empty: it asks for one, and there is nothing to take back.
    assert_eq!(value(&d, &rank), "");
    assert!(
        d.node(&rank)
            .children
            .iter()
            .all(|o| o.props.text("value") != Some(""))
    );
}

#[test]
fn links_are_picked_changed_and_taken_off() {
    let (mut d, _w) = open("links");
    let race = k(&["pick", EDDA, "race"]);
    let p = &d.node(&race).props;
    assert!(p.text("text") == Some("change") && p.text("title") == Some("Choose a race for race"));
    assert_eq!(p.texts("traits"), ["race"]);
    d.set(&race, "Human.md");
    assert!(change(&mut d, EDDA).1.contains("race: \"[[Human]]\""));
    d.click(&k(&["clear", EDDA, "race", "0"]));
    let (label, text) = change(&mut d, EDDA);
    assert!(label == "set race" && !text.contains("humankind"), "{text}");

    // Of two notes with one name, the one picked is the one linked.
    for rel in ["New/Twin.md", "Old/Twin.md"] {
        d.set(&race, rel);
        d.make_changes();
        let mut notes = d.tree().walk().filter(|n| n.kind == "note");
        assert!(notes.any(|n| n.props.text("note") == Some(rel)), "{rel}");
    }
    // A field of plain text that holds a link still does after another is picked.
    d.set(&k(&["pick", EDDA, "guild"]), "People/Mira.md");
    assert!(change(&mut d, EDDA).1.contains("guild: \"[[Mira]]\""));

    let friends = k(&["pick", EDDA, "friends"]);
    assert_eq!(d.node(&friends).props.text("text"), Some("+ add"));
    d.set(&friends, "Human.md");
    let (label, text) = change(&mut d, EDDA);
    assert!(label == "add to friends" && text.contains("[[Mira]]") && text.contains("[[Human]]"));
    d.click(&k(&["remove", EDDA, "friends", "0", "[[Mira]]"]));
    let (label, text) = change(&mut d, EDDA);
    assert!(label == "remove from friends" && !text.contains("Mira") && text.contains("Nobody Yet"));

    let home = &d.node(&k(&["pick", EDDA, "home"])).props;
    assert_eq!(home.text("text"), Some("+ choose"));
    assert_eq!(home.text("title"), Some("Choose a town or camp for home"));
}

#[test]
fn words_are_added_to_a_list_and_taken_off() {
    let (mut d, _w) = open("list");
    let add = k(&["add", EDDA, "skills"]);
    assert!(d.node(&add).props.flag("enter"));
    d.set(&add, "  ");
    assert!(d.asked().is_empty());
    d.set(&add, "Chess");
    assert_eq!(value(&d, &add), "Chess");
    d.make_changes();
    // Added, and the box is ready for the next.
    assert!(d.shows("Chess") && value(&d, &add).is_empty());
    d.click(&k(&["remove", EDDA, "skills", "0", "Riding"]));
    d.make_changes();
    assert!(!d.words().iter().any(|w| w == "Riding") && d.shows("Song"));
}

#[test]
fn boxes_save_what_fits_and_say_why_not() {
    let (mut d, _w) = open("boxes");
    let [age, born, motto, odd] = ["age", "born", "motto", "odd"].map(|f| k(&["set", EDDA, f]));
    assert_eq!(d.node(&born).props.text("placeholder"), Some("YYYY-MM-DD"));
    assert_eq!(d.node(&age).props.text("placeholder"), Some("A number"));

    // Leaving a box that wasn't changed does nothing.
    d.set(&motto, "Stay");
    assert!(d.asked().is_empty());
    // Enter, then leaving it: one change. Typing that isn't done yet: none.
    d.send(Event::Changed {
        key: motto.clone(),
        value: "Sta".into(),
        done: false,
    });
    d.set(&motto, "Go");
    d.set(&motto, "Go");
    assert!(value(&d, &motto) == "Go" && change(&mut d, EDDA).1.contains("motto: Go"));
    d.done(&motto, Err("the checker says no"));
    // Refused: what was typed stays, with the reason, and can be tried again.
    assert!(d.shows("the checker says no") && value(&d, &motto) == "Go");
    assert_eq!(d.node(&motto).props.text("error"), Some("the checker says no"));
    d.set(&motto, "Go");
    d.make_changes();
    assert!(d.node(&motto).props.get("error").is_none() && value(&d, &motto) == "Go");

    d.set(&age, "old");
    assert!(d.asked().is_empty() && d.shows("age is a number") && value(&d, &age) == "old");
    d.set(&age, "40");
    assert!(!d.shows("age is a number") && d.asked().is_empty());
    d.set(&born, "2026-02-29");
    assert!(d.asked().is_empty() && d.shows("born is a date: YYYY-MM-DD"));
    d.set(&born, "2024-02-29");
    assert!(change(&mut d, EDDA).1.contains("2024-02-29"));
    // Emptied, in a field no trait has; then a number that comes as one.
    d.set(&odd, "");
    assert!(!change(&mut d, EDDA).1.contains("thing"));
    d.set(&age, 41);
    assert!(change(&mut d, EDDA).1.contains("age: '41'"));
}

#[test]
fn text_left_in_a_box_goes_to_its_own_note() {
    let (mut d, _w) = open("leave");
    let motto = k(&["set", EDDA, "motto"]);
    d.open_note("Mira");
    d.send(Event::Changed {
        key: motto.clone(),
        value: "Go".into(),
        done: true,
    });
    let (_, text) = change(&mut d, EDDA);
    assert!(text.contains("motto: Go"));
    // How it went shows here only if it failed.
    d.done(&motto, Ok("set Edda.motto"));
    assert!(!d.shows("set Edda.motto") && d.asked().is_empty());
    d.done(&motto, Err("no"));
    assert_eq!(
        d.asked(),
        [Request::Say {
            line: "Edda: no".into(),
            error: true
        }]
    );
}

#[test]
fn a_mention_is_made_a_link() {
    let (mut d, _w) = open("mention");
    let link = k(&["link", EDDA, "People/Mira.md", "4", "Edda"]);
    d.click(&link);
    let (label, text) = change(&mut d, "People/Mira.md");
    assert!(
        label == "link Edda" && text.contains("Mira saw [[Edda]] go."),
        "{text}"
    );
    d.done(&link, Ok("linked Edda"));
    assert!(d.shows("linked Edda"));
    // Another note starts with no line about the last edit.
    d.open_note("Mira");
    assert!(!d.shows("linked Edda"));
}

#[test]
fn it_takes_the_old_panels_place() {
    let s = spec();
    assert_eq!((s.role, s.was), ("details", &["Details"][..]));
}
