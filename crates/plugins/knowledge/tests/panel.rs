//! Every control of the Claims panel, driven as a user would.

use std::path::PathBuf;

use lorewright_core::Vault;
use lorewright_knowledge::panel::make;
use lorewright_panel::*;

/// A vault on disk, taken away when the test ends.
struct World(PathBuf);

impl std::ops::Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const KAS: &str = "---\ncomponents: [character]\nliving_status: alive\n---\n\
    # Kas\n\nKas was a general.\n\n\
    > [!truth] The blade corrupted him ^kas-turned\n\
    > It turned him.\n\n\
    > [!claim] Kas chose betrayal freely ^kas-chose\n\
    > truth:: false\n\
    > told_by:: [[Council]] (lie), [[Mira]], [[The Beggar]]\n\
    > believed_by:: [[Scholars]]\n\
    > The court says Kas sought the throne.\n";

fn open(tag: &str) -> (Driver, World) {
    let root = std::env::temp_dir().join(format!("lw-claims-panel-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("docs")).unwrap();
    let mira = "---\ncomponents: [character]\nknows_false:\n  - \"[[Kas#^kas-chose]]\"\n---\n";
    let ovid = "---\ncomponents: [character]\naffiliation:\n  - \"[[Scholars]]\"\n---\n";
    for (name, text) in [
        ("Kas", KAS),
        ("Council", ""),
        ("Scholars", ""),
        ("Mira", mira),
        ("Ovid", ovid),
        ("Tib", ""),
    ] {
        std::fs::write(root.join(format!("docs/{name}.md")), text).unwrap();
    }
    let d = Driver::open(make, Vault::open(&root).unwrap(), None);
    (d, World(root))
}

/// The marks on show and their colours, in order.
fn marks(d: &Driver) -> Vec<(String, String)> {
    d.tree()
        .walk()
        .filter(|n| n.kind == "badge")
        .map(|n| {
            let p = |name: &str| n.props.text(name).unwrap().to_string();
            (p("text"), p("colour"))
        })
        .collect()
}

fn has(d: &Driver, word: &str, colour: &str) -> bool {
    marks(d).contains(&(word.into(), colour.into()))
}

/// The key of the clickable card that says `words`.
fn card_saying(d: &Driver, words: &str) -> String {
    let says = |n: &Node| n.walk().any(|x| x.props.text("text") == Some(words));
    let mut cards = d.tree().walk().filter(|n| n.kind == "card" && !n.key.is_empty());
    cards.find(|n| says(n)).unwrap().key.clone()
}

#[test]
fn a_note_shows_its_claims_and_who_holds_them() {
    let (mut d, _w) = open("note");
    assert!(d.shows("Open a note to see its claims.") && d.find("draft").is_none());
    d.open_note("Kas");
    for words in [
        "SEE AS",
        "CLAIMS HERE",
        "Kas chose betrayal freely",
        "The court says Kas sought the throne.",
        "tells to deceive, knows false",
        "The Beggar",
    ] {
        assert!(d.shows(words), "{words} in {:#?}", d.words());
    }
    assert!(has(&d, "secret", "muted") && has(&d, "true", "success") && has(&d, "false", "danger"));
    assert!(has(&d, "lie", "danger") && has(&d, "false belief", "warning"));
    // Mira tells it on Kas's note and knows it false on their own.
    assert!(has(&d, "mixed", "danger"));
    let link = d.tree().walk().find(|n| n.kind == "note").unwrap();
    assert!(link.props.text("note").is_some());

    // What a note holds elsewhere, by itself or as its group teaches.
    d.open_note("Ovid");
    assert!(d.shows("OVID HOLDS") && d.shows("as Scholars teaches"));
    let held = card_saying(&d, "Kas chose betrayal freely");
    d.click(&held);
    assert_eq!(
        d.asked(),
        [Request::OpenNote {
            note: "Kas.md".into(),
            tab: false,
            front: false
        }]
    );
    d.open_note("Tib");
    assert!(d.shows("Tib has no claims."));
}

#[test]
fn a_note_is_seen_as_a_holder_tells_it() {
    let (mut d, _w) = open("see");
    d.open_note("Kas");
    d.click("see\tKas.md\tnote:Scholars.md");
    assert!(d.shows("KAS AS SCHOLARS TELLS IT") && d.shows("living_status: alive"));
    assert!(d.shows("The court says Kas sought the throne.") && !d.shows("It turned him."));
    assert!(!d.shows("components:") && !d.shows("---") && d.find("draft").is_none());
    let heading = d.tree().walk().find(|n| n.props.text("text") == Some("# Kas"));
    assert_eq!(heading.unwrap().props.text("style"), Some("strong"));
    // It is this note's view only, and still there on coming back.
    d.open_note("Ovid");
    assert!(d.shows("OVID HOLDS"));
    d.open_note("Kas");
    assert!(d.shows("KAS AS SCHOLARS TELLS IT"));
    d.click("back");
    assert!(d.shows("CLAIMS HERE"));
    // A holder with no note of its own can be seen as, too.
    d.click("see\tKas.md\tname:The Beggar");
    assert!(d.shows("KAS AS THE BEGGAR TELLS IT"));
}

#[test]
fn every_claim_is_listed_by_note() {
    let (mut d, _w) = open("every");
    d.open_note("Tib");
    d.set("show", "all");
    assert!(d.shows("KAS") && d.shows("The blade corrupted him") && d.find("draft").is_none());
    assert!(d.shows("1 lie"), "{:#?}", d.words());
    let card = card_saying(&d, "Kas chose betrayal freely");
    d.click(&card);
    // Its note opens, and the panel turns to it.
    assert_eq!(d.asked().len(), 1);
    assert_eq!(d.node("show").props.text("value"), Some("note"));
    d.set("show", "all");
    d.set("show", "note");
    assert!(d.shows("Tib has no claims."));

    let mut empty = Driver::open(make, Vault::empty(), None);
    empty.set("show", "all");
    assert!(empty.shows("No claims in this vault yet."));
}

#[test]
fn a_claim_is_added_to_the_open_note() {
    let (mut d, _w) = open("add");
    d.open_note("Tib");
    d.click("add-false\tTib.md");
    assert!(d.shows("Type what is claimed first") && d.asked().is_empty());
    for (key, title, wrote) in [
        (
            "add-false",
            "Tib drowned",
            "> [!claim] Tib drowned ^tib-drowned\n> truth:: false",
        ),
        ("add-secret", "Tib lives", "> [!truth] Tib lives ^tib-lives"),
        (
            "add-open",
            "Tib sings",
            "> [!claim] Tib sings ^tib-sings\n> truth:: open",
        ),
    ] {
        let key = format!("{key}\tTib.md");
        // Typed, and the button clicked straight from the box.
        d.send(Event::Changed {
            key: "draft".into(),
            value: title.into(),
            done: false,
        });
        d.click(&key);
        assert!(d.node(&key).props.flag("disabled"), "one at a time");
        let asked = d.asked();
        let [Request::Change { change, .. }] = asked.as_slice() else {
            panic!("{asked:?}")
        };
        assert_eq!(change.label, format!("claims: add \"{title}\" to Tib"));
        assert!(change.edits[0].after.as_ref().unwrap().contains(wrote));
        d.done("add", Ok("done"));
        assert!(d.shows("Added at the end of the note."));
        assert_eq!(d.node("draft").props.text("value"), Some(""));
    }

    // Refused: the words stay, to try again, and are kept if the panel is shut.
    d.set("draft", "Tib is back");
    d.click("add-open\tTib.md");
    d.done("add", Err("no room"));
    assert!(d.shows("Not added: no room"));
    assert_eq!(d.node("draft").props.text("value"), Some("Tib is back"));
    assert_eq!(d.panel().save().own, "Tib is back");
    d.click("add-open\tTib.md");
    d.make_changes();
    assert!(d.shows("CLAIMS HERE") && d.shows("Tib is back"));
    d.open_note("Kas");
    assert!(!d.shows("Added at the end"));
}
