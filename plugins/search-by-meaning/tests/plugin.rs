//! What the plugin finds, tried on a small vault with no sandbox and no window.

use std::time::Duration;

use lorewright_plugin_kit::core::{Note, Vault};
use lorewright_plugin_kit::panel::{Driver, Request, Saved};
use lorewright_plugin_kit::plugin::Plugin;
use search_by_meaning::index::Index;
use search_by_meaning::{SEARCH_BY_MEANING, model};

fn vault() -> Vault {
    let notes = [
        (
            "Aldric Vane.md",
            "# Aldric Vane\nThe regent whose treachery ended the old dynasty. He opened the gates by night.",
        ),
        (
            "Greyvale.md",
            "# Greyvale\nA market town on the river, known for its cheese and its floods.",
        ),
        (
            "The Forgewrights.md",
            "# The Forgewrights\nAn order of smiths who treat the forge as a temple and every blade as a prayer.",
        ),
        (
            "Sister Oona.md",
            "## Work\nShe sets bones and stitches wounds behind the front line.\n\n## Home\nA hut by the marsh.",
        ),
        ("Quillhaven.md", ""),
    ];
    let notes = notes
        .iter()
        .map(|(rel, text)| Note::parse(rel.to_string(), text))
        .collect();
    Vault::assemble("".into(), "".into(), notes, Vec::new())
}

fn first(query: &str) -> (String, String) {
    let vault = vault();
    let mut index = Index::default();
    assert!(index.update(model(), &vault, Duration::MAX));
    let hits = index.search(model(), &vault, query, 3);
    (hits[0].name.clone(), hits[0].heading.clone())
}

#[test]
fn finds_notes_that_use_other_words() {
    assert_eq!(first("the traitor who betrayed the king").0, "Aldric Vane");
    assert_eq!(first("holy blacksmiths").0, "The Forgewrights");
    assert_eq!(first("village that gets flooded").0, "Greyvale");
    assert_eq!(
        first("doctor for hurt soldiers"),
        ("Sister Oona".into(), "Work".into())
    );
}

#[test]
fn finds_made_up_names_no_model_knows() {
    assert_eq!(first("quillhaven").0, "Quillhaven");
    assert_eq!(first("oona").0, "Sister Oona");
}

#[test]
fn keeps_in_step_with_the_notes() {
    let (mut vault, mut index) = (vault(), Index::default());
    assert!(
        !index.update(model(), &vault, Duration::ZERO),
        "no time to read them all"
    );
    while !index.update(model(), &vault, Duration::from_micros(50)) {}
    assert_eq!(index.notes_read(), 5);

    vault.notes.retain(|n| n.stem != "Aldric Vane");
    vault.notes[0] = Note::parse(
        "Greyvale.md".into(),
        "The traitor who betrayed the king hides here.",
    );
    assert!(index.update(model(), &vault, Duration::MAX));
    assert_eq!(index.notes_read(), 4);
    let hits = index.search(model(), &vault, "the traitor who betrayed the king", 9);
    assert_eq!(hits[0].name, "Greyvale");
    assert!(hits.iter().all(|h| h.name != "Aldric Vane"));
}

#[test]
fn the_panel_answers_while_typing_and_opens_notes() {
    let make = SEARCH_BY_MEANING.panels()[0].make;
    let mut d = Driver::open(make, vault(), None);
    assert!(d.shows("Say what a note is about"));

    d.typing("words", "holy blacksmiths");
    assert_eq!(d.row_keys("hits")[0], "The Forgewrights.md");
    d.click("The Forgewrights.md");
    assert!(
        d.asked()
            .iter()
            .any(|r| matches!(r, Request::OpenNote { note, .. } if note == "The Forgewrights.md"))
    );

    // With an empty box: the notes most like the open one, and not that one itself.
    d.typing("words", "");
    d.open_note("Sister Oona");
    assert!(d.shows("Most like Sister Oona"));
    assert!(!d.row_keys("hits").contains(&"Sister Oona.md".to_string()));

    d.open_note("Quillhaven");
    assert!(d.shows("Say what a note is about"), "it has no text to compare");

    let mut d = Driver::reopen(make, Saved::own("holy blacksmiths"), vault(), None);
    assert_eq!(d.row_keys("hits")[0], "The Forgewrights.md", "as it was left");
}
