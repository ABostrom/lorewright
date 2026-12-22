//! Every control of the Family panel, driven as the app drives it.

use std::path::PathBuf;

use lorewright_core::{Schema, Vault};
use lorewright_lineage::LINEAGE;
use lorewright_panel::{Click, Driver, Event, Request, Saved, Shape};
use lorewright_plugin::Plugin as _;

/// Three generations: old Ada, her sons Bram (dead) and Cole, Bram's wife Dova of a rival house,
/// and their child Eve, who is married to Finn. Gil is a friend of Eve's. Ada was reeve, then Eve.
const NOTES: &[(&str, &str)] = &[
    (
        "Ada",
        "components: [character]\nhouse: \"[[House Oak]]\"\nchildren:\n  - \"[[Bram]]\"\n  - \"[[Cole]]\"",
    ),
    (
        "Bram",
        "components: [character]\nhouse: \"[[House Oak]]\"\nliving_status: deceased\nspouse: \"[[Dova]]\"\n\
         parents:\n  - \"[[Ada]]\"\nchildren:\n  - \"[[Eve]]\"",
    ),
    (
        "Cole",
        "components: [character]\nhouse: \"[[House Oak]]\"\nparents:\n  - \"[[Ada]]\"",
    ),
    (
        "Dova",
        "components: [character]\nhouse: \"[[House Elm]]\"\nspouse: \"[[Bram]]\"\nchildren:\n  - \"[[Eve]]\"",
    ),
    (
        "Eve",
        "components: [character]\nhouse: \"[[House Oak]]\"\ntitles:\n  - \"[[Reeve]]\"\nspouse: \"[[Finn]]\"\n\
         parents:\n  - \"[[Bram]]\"\n  - \"[[Dova]]\"",
    ),
    ("Finn", "components: [character]\nspouse: \"[[Eve]]\""),
    ("Gil", "components: [character]\nfriends:\n  - \"[[Eve]]\""),
    (
        "House Oak",
        "components: [house]\nrival_factions:\n  - \"[[House Elm]]\"",
    ),
    ("House Elm", "components: [house]"),
    (
        "Reeve",
        "components: [title]\nholders:\n  - \"[[Ada]]\"\n  - \"[[Gil]]\"\n  - \"[[Eve]]\"\ncurrent_holder: \"[[Eve]]\"",
    ),
];

const TYPE: &str = "name = \"character\"\n[fields]\nspouse = { type = \"link\", to = [\"character\"] }\n\
    parents = { type = \"list<link>\", to = [\"character\"] }\n\
    children = { type = \"list<link>\", to = [\"character\"] }\n\
    friends = { type = \"list<link>\", to = [\"character\"] }\n";

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir(name: &str) -> Dir {
    let root = std::env::temp_dir().join(format!("lw-family-panel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".types")).unwrap();
    std::fs::write(root.join(".types/character.toml"), TYPE).unwrap();
    for (name, fields) in NOTES {
        std::fs::write(root.join(format!("{name}.md")), format!("---\n{fields}\n---\n")).unwrap();
    }
    Dir(root)
}

fn reopen(d: &Dir, saved: Saved, note: &str) -> Driver {
    let make = LINEAGE.panels()[0].make;
    let schema = Schema::load(&d.0.join(".types")).unwrap();
    let mut p = Driver::reopen(make, saved, Vault::open(&d.0).unwrap(), Some(schema));
    assert!(p.shows("Open a character to see their family."));
    p.open_note(note);
    p
}

fn open(d: &Dir, note: &str) -> Driver {
    reopen(d, Saved::default(), note)
}

/// The shapes of one person's card.
fn card<'a>(p: &'a Driver, who: &str) -> Vec<&'a Shape> {
    let key = format!("{who}.md");
    p.shapes("tree").into_iter().filter(|s| s.key == key).collect()
}

/// What a card says under the name.
fn word<'a>(p: &'a Driver, who: &str) -> Option<&'a str> {
    card(p, who)
        .into_iter()
        .filter(|s| s.kind == "label")
        .nth(1)
        .map(|s| s.text.as_str())
}

/// Everyone on the tree, highest first, then left to right.
fn people(p: &Driver) -> Vec<&str> {
    let mut names: Vec<&Shape> = Vec::new();
    for s in p.shapes("tree") {
        if s.kind == "label" && !names.iter().any(|n| n.key == s.key) {
            names.push(s);
        }
    }
    names.sort_by(|a, b| {
        let (a, b) = (card(p, &a.text)[0].points[0], card(p, &b.text)[0].points[0]);
        (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap()
    });
    names.iter().map(|s| s.text.as_str()).collect()
}

#[test]
fn the_tree_shows_who_everyone_is() {
    let d = dir("tree");
    let mut p = open(&d, "Eve");
    assert_eq!(people(&p), ["Ada", "Bram", "Dova", "Eve", "Finn"]);
    assert_eq!(word(&p, "Ada"), Some("grandparent"));
    assert_eq!(word(&p, "Finn"), Some("partner"));
    p.open_note("Finn");
    assert!(word(&p, "Finn").is_none(), "the open person needs no word");
    p.open_note("Eve");

    // Bram is dead, and he and Eve stand on the other side from Dova.
    assert_eq!(word(&p, "Eve"), Some("rival side"));
    assert!(word(&p, "Bram").unwrap().ends_with(" · rival side"));
    assert!(card(&p, "Bram").iter().any(|s| s.colour == "danger"));
    let faded = |p: &Driver, who: &str| {
        let edge = card(p, who)[1].props.number("opacity").unwrap();
        edge < 1. && card(p, who)[0].props.get("opacity").is_none()
    };
    assert!(faded(&p, "Bram") && !faded(&p, "Dova"));
    // Their edges are in the colours of their houses.
    assert_eq!(card(&p, "Dova")[1].props.text("fill"), Some("trait:House Elm"));
    assert_eq!(card(&p, "Finn")[1].props.text("fill"), Some("trait:character"));

    // Ada to Bram, Bram and Dova to Eve; two couples.
    let lines = |p: &Driver| {
        let all = p.shapes("tree").into_iter().filter(|s| s.kind == "line");
        let (elbows, straight): (Vec<_>, Vec<_>) = all.partition(|s| s.props.get("curve").is_some());
        (elbows.len(), straight.len())
    };
    assert_eq!(lines(&p), (3, 2));

    // Fewer generations up, then more again.
    p.click("up-less");
    assert_eq!(people(&p), ["Bram", "Dova", "Eve", "Finn"]);
    p.click("up-less");
    assert_eq!(people(&p), ["Eve", "Finn"]);
    assert!(p.node("up-less").props.flag("disabled"));
    for _ in 0..5 {
        p.click("up-more");
    }
    assert!(p.node("up-more").props.flag("disabled"));

    // And down.
    p.open_note("Ada");
    assert_eq!(people(&p), ["Ada", "Bram", "Dova", "Cole", "Eve", "Finn"]);
    p.click("down-less");
    assert_eq!(people(&p), ["Ada", "Bram", "Dova", "Cole"]);
    p.click("down-less");
    assert_eq!(people(&p), ["Ada"]);
    assert!(p.node("down-less").props.flag("disabled"));
    for _ in 0..5 {
        p.click("down-more");
    }
    assert!(p.node("down-more").props.flag("disabled") && people(&p).len() == 6);
}

#[test]
fn a_card_opens_its_note_and_the_tree_comes_back_into_view() {
    let d = dir("cards");
    let mut p = open(&d, "Eve");
    p.asked();
    p.click_shape("tree", "Bram.md");
    assert!(
        matches!(p.asked().as_slice(), [Request::OpenNote { note, tab: false, .. }] if note == "Bram.md")
    );
    p.open_note("Bram");
    // Every card is inside what the canvas is asked to show.
    let asked = p.asked();
    let [Request::Show { canvas, points, .. }] = asked.as_slice() else {
        panic!("{asked:?}")
    };
    assert_eq!(canvas, "tree");
    for s in p.shapes("tree") {
        for q in &s.points {
            assert!(points[0].x < q.x && q.x < points[1].x && points[0].y < q.y && q.y < points[1].y);
        }
    }

    // Under the pointer a card lights up.
    let props = &card(&p, "Eve")[2].props;
    assert_eq!(props.text("fill"), Some("hover"));
    assert_eq!(props.text("hover-fill"), Some("border"));

    // In a narrow window the cards are narrowed, and the text keeps its size.
    let across = |p: &Driver| {
        let ends = &card(p, "Eve")[0].points;
        ends[1].x - ends[0].x
    };
    let resize = |p: &mut Driver, width: f32| {
        p.send(Event::Camera {
            canvas: "tree".into(),
            camera: Default::default(),
            width,
            height: 500.,
        });
    };
    let full = across(&p);
    resize(&mut p, 300.);
    assert!(across(&p) < full);
    assert!(matches!(p.asked().as_slice(), [Request::Show { points, .. }] if points[1].x <= 150.));
    resize(&mut p, 900.);
    assert_eq!(across(&p), full);
    p.asked();

    // Two clicks on bare canvas bring the whole tree back.
    p.send(Event::Clicked(Click {
        key: "tree".into(),
        count: 2,
        ..Default::default()
    }));
    assert!(matches!(p.asked().as_slice(), [Request::Show { canvas, .. }] if canvas == "tree"));

    p.click("copy-mermaid");
    assert!(
        matches!(p.asked().as_slice(), [Request::Copy(t)] if t.starts_with("```mermaid\nflowchart TD") && t.ends_with("```\n"))
    );
}

#[test]
fn someone_with_no_family_keeps_the_tabs() {
    let d = dir("alone");
    let mut p = open(&d, "House Elm");
    assert!(p.shows("House Elm has no family in the vault yet") && p.find("up-more").is_none());
    p.set("tab", "house");
    assert!(p.shows("1 members") && p.shows("Dova"));
    p.set("tab", "kin");
    assert!(p.shows("No family in the vault: add parents"));
}

#[test]
fn kin_are_listed_and_added() {
    let d = dir("kin");
    let mut p = open(&d, "Eve");
    p.set("tab", "kin");
    assert!(p.shows("PARENTS AND GRANDPARENTS") && p.shows("WIDER FAMILY") && p.shows("uncle"));
    assert!(p.shows("FRIENDS") && p.shows("Gil"), "a friend who names her");
    let bram = p.tree().walk().find(|n| n.props.text("text") == Some("Bram"));
    assert!(
        bram.unwrap().props.number("opacity").unwrap() < 1.,
        "the dead fade"
    );

    // Pick what they'll be, type, pick them. The same button again closes the box.
    p.click("add:child");
    assert!(p.node("add:child").props.flag("selected") && p.find("kin-name").is_some());
    p.click("add:child");
    assert!(p.find("kin-name").is_none());
    p.click("add:child");
    let typed = |p: &mut Driver, text: &str| {
        p.send(Event::Changed {
            key: "kin-name".into(),
            value: text.into(),
            done: false,
        })
    };
    typed(&mut p, "zz");
    assert!(p.shows("No one by that name."));
    typed(&mut p, "bram");
    assert!(p.shows("No one by that name."), "a parent already");
    typed(&mut p, "i");
    assert!(p.shows("Gil as Eve's child"));
    p.asked();
    // Clicking away with a whole name typed adds nobody.
    p.set("kin-name", "Gil");
    assert!(p.asked().is_empty());

    p.set("kin-name", "Gil.md");
    let asked = p.asked();
    let [Request::Change { key, change, .. }] = asked.as_slice() else {
        panic!("{asked:?}")
    };
    assert_eq!(change.label, "family: Gil as Eve's child");
    let after = |rel: &str| {
        let e = change.edits.iter().find(|e| e.rel == rel).unwrap();
        e.after.clone().unwrap()
    };
    assert!(after("Eve.md").contains("children:\n  - \"[[Gil]]\""));
    assert!(after("Gil.md").contains("parents:\n  - \"[[Eve]]\""));
    assert!(p.find("kin-name").is_none());
    let key = key.clone();
    p.done(&key, Ok("2 notes"));
    assert!(p.shows("Added Gil as Eve's child (Undo takes it back)."));

    p.click("add:parent");
    assert!(!p.shows("Added Gil"));
    p.set("kin-name", "Gil.md");
    p.done(&key, Err("the checker found an error"));
    assert!(p.shows("Not added: the checker found an error"));

    // A second spouse is left for a person to settle.
    p.click("add:spouse");
    p.asked();
    p.set("kin-name", "Gil.md");
    assert!(p.shows("Eve already has a spouse or partner") && p.asked().is_empty());
    p.open_note("Cole");
    p.click("add:friend");
    p.click("add:friend");
    p.click("add:friend");
    p.set("kin-name", "Gil.md");
    assert!(matches!(p.asked().last(), Some(Request::Change { change, .. }) if change.edits.len() == 2));
}

#[test]
fn tensions_put_the_nearest_first() {
    let d = dir("tensions");
    let mut p = open(&d, "Bram");
    p.set("tab", "tensions");
    assert!(p.shows("BRAM'S") && p.shows("(spouse)") && p.shows("rival"));
    p.open_note("Cole");
    assert!(p.shows("IN COLE'S FAMILY"));
    p.open_note("Gil");
    assert!(p.shows("ACROSS THE VAULT"));

    std::fs::write(d.0.join("House Oak.md"), "---\ncomponents: [house]\n---\n").unwrap();
    p.change_vault(Vault::open(&d.0).unwrap());
    assert!(p.shows("No tensions:"));
}

#[test]
fn a_house_goes_by_generations() {
    let d = dir("house");
    let mut p = open(&d, "Eve");
    p.set("tab", "house");
    for words in [
        "4 members",
        "GENERATION 1",
        "GENERATION 3",
        "child of Ada",
        "child of Bram",
    ] {
        assert!(p.shows(words), "{words}");
    }
    let bold: Vec<&str> = p
        .tree()
        .walk()
        .filter(|n| n.props.flag("strong"))
        .filter_map(|n| n.props.text("text"))
        .collect();
    assert_eq!(bold, ["Eve"]);
    p.open_note("Gil");
    assert!(p.shows("Not of a house"));
}

#[test]
fn a_title_passes_from_holder_to_holder() {
    let d = dir("titles");
    let mut p = open(&d, "Eve");
    p.set("tab", "succession");
    for words in ["REEVE", "the first", "no known kin of Ada", "holds it now"] {
        assert!(p.shows(words), "{words}");
    }
    p.open_note("Reeve");
    assert!(p.shows("REEVE") && p.shows("Gil"));
    p.open_note("Finn");
    assert!(p.shows("No titles here"));
}

#[test]
fn it_comes_back_as_it_was() {
    let d = dir("saved");
    let mut p = open(&d, "Eve");
    p.click("up-less");
    p.set("tab", "house");
    let mut p = reopen(&d, p.panel().save(), "Eve");
    assert!(p.shows("GENERATION 1"));
    p.set("tab", "tree");
    assert_eq!(people(&p), ["Bram", "Dova", "Eve", "Finn"]);
}
