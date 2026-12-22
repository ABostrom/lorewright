//! Every control of the Graph panel, driven as the app drives it.

use std::path::PathBuf;

use lorewright_core::Vault;
use lorewright_graph::GRAPH;
use lorewright_panel::{Click, Driver, Event, Mods, Request, Saved, Shape, at};
use lorewright_plugin::Plugin as _;

/// Town is in Vale, which has a lord; Hill is only mentioned. Hermit knows nobody but Hill.
const NOTES: &[(&str, &str, &str)] = &[
    (
        "Town",
        "settlement",
        "province: \"[[Vale]]\"\n---\nIt lies near [[Hill]].",
    ),
    (
        "Vale",
        "region",
        "settlements:\n  - \"[[Town]]\"\nruler: \"[[Lord Ash]]\"\n---\n",
    ),
    ("Lord Ash", "character", "home: \"[[Vale]]\"\n---\n"),
    ("Hill", "range", "---\nA bare place."),
    (
        "Hermit",
        "character",
        "---\nNobody visits him. He lives alone on [[Hill]].",
    ),
    ("Far Isle", "region", "---\n"),
];

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir(name: &str) -> Dir {
    let root = std::env::temp_dir().join(format!("lw-graph-panel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".lorewright")).unwrap();
    for (name, kind, rest) in NOTES {
        let text = format!("---\ncomponents: [{kind}]\n{rest}\n");
        std::fs::write(root.join(format!("{name}.md")), text).unwrap();
    }
    Dir(root)
}

fn open(d: &Dir, saved: Saved) -> Driver {
    let make = GRAPH.panels()[0].make;
    Driver::reopen(make, saved, Vault::open(&d.0).unwrap(), None)
}

/// The panel with Town open.
fn at_town(d: &Dir) -> Driver {
    let mut p = open(d, Saved::default());
    assert!(p.shows("Open a note to see what it connects to."));
    p.open_note("Town");
    p.asked();
    p
}

/// The notes in the picture, the middle one first.
fn dots(p: &Driver) -> Vec<&str> {
    let circles = p.shapes("graph").into_iter().filter(|s| s.kind == "circle");
    circles
        .map(|s| s.key.trim_end_matches(".md"))
        .filter(|k| !k.is_empty())
        .collect()
}

fn lines(p: &Driver) -> Vec<&Shape> {
    p.shapes("graph")
        .into_iter()
        .filter(|s| s.kind == "line")
        .collect()
}

fn labels(p: &Driver) -> Vec<&str> {
    let labels = p.shapes("graph").into_iter().filter(|s| s.kind == "label");
    labels.map(|s| s.text.as_str()).collect()
}

/// Whether pointing at a note lights a shape, as the canvas has it.
fn lights(p: &Driver, note: &str, shape: &Shape) -> bool {
    let key = format!("{note}.md");
    let names = |s: &Shape, k: &str| s.props.texts("near").iter().any(|n| n == k);
    let mut pointed = p.shapes("graph").into_iter().filter(|s| s.key == key);
    shape.key == key || names(shape, &key) || !shape.key.is_empty() && pointed.any(|s| names(s, &shape.key))
}

#[test]
fn around_shows_the_notes_linked_to_the_open_one() {
    let d = dir("around");
    let mut p = at_town(&d);
    assert_eq!(dots(&p), ["Town", "Hill", "Vale"]);
    assert!(p.shows("2 linked"));
    // Vale and Town name each other: one solid line. Town mentions Hill: dashed, with a head.
    let l = lines(&p);
    assert_eq!(l.len(), 3);
    assert!(l[0].props.flag("dash") && l[0].props.text("arrow") == Some("end"));
    assert!(l[1].props.flag("dash") && l[1].props.get("arrow").is_none());
    assert!(l[2].props.get("dash").is_none() && l[2].props.get("arrow").is_none());
    assert_eq!(l[0].points[0], at(0., 0.), "from Town, which links to Hill");
    assert!(labels(&p).contains(&"province, settlements"));

    // Two steps out, and back.
    p.click("depth");
    assert_eq!(dots(&p), ["Town", "Hill", "Vale", "Hermit", "Lord Ash"]);
    assert!(p.shows("One step out"));
    p.click("depth");
    assert_eq!(dots(&p).len(), 3);

    // The legend hides a trait and brings it back; it still counts it.
    p.click("legend:range");
    assert_eq!(dots(&p), ["Town", "Vale"]);
    assert!(p.node("legend:range").props.number("opacity").unwrap() < 0.5);
    p.click("legend:range");
    assert_eq!(dots(&p).len(), 3);
}

#[test]
fn a_note_lights_up_its_links_and_opens() {
    let d = dir("hover");
    let mut p = at_town(&d);
    p.click("depth");
    assert!(p.node("graph").props.flag("focus-hover"));
    let lit = |note: &str| -> Vec<&Shape> {
        let all = p.shapes("graph").into_iter();
        all.filter(|s| lights(&p, note, s)).collect()
    };
    let notes = |note: &str| -> Vec<String> {
        let dots = lit(note).into_iter().filter(|s| s.kind == "circle");
        dots.map(|s| s.key.trim_end_matches(".md").to_string())
            .filter(|k| !k.is_empty())
            .collect()
    };
    assert_eq!(notes("Vale"), ["Town", "Vale", "Lord Ash"], "not Hill");
    let of = |note: &str, kind: &str| lit(note).into_iter().filter(|s| s.kind == kind).count();
    assert_eq!(of("Vale", "line"), 2, "Vale to Town and to Lord Ash");
    let home = |s: &&Shape| s.text == "home, ruler";
    assert!(
        lit("Vale")
            .into_iter()
            .any(|s| home(&s) && s.props.flag("only-near"))
    );
    assert!(!lit("Hill").iter().any(home));
    // Only the note pointed at gets a ring, not those linked to it.
    let rings = |note: &str| {
        lit(note)
            .into_iter()
            .filter(|s| s.props.flag("only-near") && s.kind == "circle")
            .count()
    };
    assert_eq!((rings("Vale"), rings("Town")), (1, 0));

    p.asked();
    // A click opens the note, the picture turns round it and comes back into view.
    p.click_shape("graph", "Vale.md");
    let asked = p.asked();
    assert!(
        matches!(asked.as_slice(), [Request::OpenNote { note, tab: false, .. }] if note == "Vale.md"),
        "{asked:?}"
    );
    p.open_note("Vale");
    assert_eq!(dots(&p)[0], "Vale");
    assert!(matches!(p.asked().as_slice(), [Request::Show { canvas, .. }] if canvas == "graph"));

    // With Ctrl it opens in a tab; the second click of two, a right one and bare canvas do nothing.
    let click = |shape: &str| Click {
        key: "graph".into(),
        shape: shape.into(),
        count: 1,
        ..Default::default()
    };
    let ctrl = Mods {
        ctrl: true,
        ..Default::default()
    };
    p.send(Event::Clicked(Click {
        mods: ctrl,
        ..click("Town.md")
    }));
    assert!(matches!(
        p.asked().as_slice(),
        [Request::OpenNote { tab: true, .. }]
    ));
    p.send(Event::Clicked(Click {
        count: 2,
        ..click("Town.md")
    }));
    p.send(Event::Clicked(Click {
        right: true,
        ..click("Town.md")
    }));
    p.send(Event::Clicked(click("")));
    assert!(p.asked().is_empty());

    // Two clicks on bare canvas bring the whole picture back.
    p.send(Event::Clicked(Click {
        count: 2,
        ..click("")
    }));
    assert!(matches!(p.asked().as_slice(), [Request::Show { canvas, .. }] if canvas == "graph"));
}

#[test]
fn a_full_inner_ring_shows_its_names_when_pointed_at_or_zoomed_in() {
    let d = dir("full");
    let many: String = (0..60).map(|i| format!("[[Spoke {i}]] ")).collect();
    std::fs::write(
        d.0.join("Hub.md"),
        format!("---\ncomponents: [region]\n---\n{many}"),
    )
    .unwrap();
    for i in 0..60 {
        std::fs::write(
            d.0.join(format!("Spoke {i}.md")),
            "---\ncomponents: [character]\n---\n",
        )
        .unwrap();
    }
    let mut p = open(&d, Saved::default());
    p.open_note("Hub");
    let names = |p: &Driver| -> Vec<Shape> {
        let all = p.shapes("graph").into_iter();
        all.filter(|s| s.text == "Spoke 7").cloned().collect()
    };
    assert!(matches!(names(&p).as_slice(), [n] if !n.props.flag("only-near")));
    p.click("depth");
    let [far, close] = &names(&p)[..] else {
        panic!("one for far off and one for close by")
    };
    assert!(far.props.flag("only-near") && !close.props.flag("only-near"));
    assert_eq!(far.props.number("max-zoom"), close.props.number("min-zoom"));
    // In a big window they have room as it is.
    p.send(Event::Camera {
        canvas: "graph".into(),
        camera: Default::default(),
        width: 1400.,
        height: 1000.,
    });
    assert!(matches!(names(&p).as_slice(), [n] if !n.props.flag("only-near")));
}

#[test]
fn narrowing_hides_what_does_not_match() {
    let d = dir("narrow");
    std::fs::write(
        d.0.join(".lorewright/queries.toml"),
        "[[query]]\nname = \"Regions\"\nquery = \"region\"\n",
    )
    .unwrap();
    let mut p = at_town(&d);
    p.set("narrow", "region");
    assert_eq!(dots(&p), ["Town", "Vale"]);
    assert!(p.shows("1 of 2 linked match"));

    // Not a query yet: the box says so and nothing is hidden.
    p.send(Event::Changed {
        key: "narrow".into(),
        value: "region &&".into(),
        done: false,
    });
    assert!(p.node("narrow").props.text("error").is_some());
    assert_eq!(dots(&p).len(), 3);

    // The menu fills the box with a saved view's query, or empties it.
    p.set("views", "region");
    assert_eq!(p.node("narrow").props.text("value"), Some("region"));
    assert!(p.shows("Regions") && p.node("narrow").props.get("error").is_none());
    p.set("views", "");
    assert_eq!(dots(&p).len(), 3);

    // As does a query handed over by another panel. It holds for the other tabs too.
    p.send(Event::Query("range".into()));
    assert_eq!(p.node("narrow").props.text("value"), Some("range"));
    p.set("tab", "references");
    p.set("direction", "out");
    assert!(p.shows("Town links to 1 of 2 notes matching the narrowing."));
}

#[test]
fn no_saved_views_says_so() {
    let d = dir("views");
    let p = at_town(&d);
    let entries = &p.node("views").children;
    assert!(entries.len() == 1 && entries[0].props.flag("disabled"));
    assert!(p.shows("No saved views yet"));
}

#[test]
fn references_quote_the_sentence_and_follow_links_back() {
    let d = dir("refs");
    let mut p = at_town(&d);
    p.open_note("Hill");
    p.set("tab", "references");
    assert!(p.shows("Hill is linked from 2 notes."));
    assert!(p.shows("What they say about it") && p.shows("He lives alone on"));
    assert!(!p.shows("links back"));

    p.set("steps", "2");
    assert!(p.shows("2 links back (1)") && p.shows("Vale"));
    p.set("steps", "3");
    assert!(p.shows("3 links back (1)") && p.shows("Lord Ash"));

    // Field links are listed by field, and "Links to" has no steps back.
    p.open_note("Town");
    p.set("direction", "out");
    assert!(p.shows("Town links to 2 notes.") && p.shows("province"));
    assert!(p.shows("What it says about them") && p.find("steps").is_none());
    p.set("direction", "in");
    assert!(p.shows("Town is linked from 1 note.") && p.shows("settlements"));
}

#[test]
fn chains_link_two_notes() {
    let d = dir("chains");
    let mut p = at_town(&d);
    p.set("tab", "chains");
    assert!(p.shows("Choose another note"));

    // Typing suggests names, those that start with it first, never the open note.
    let typed = |p: &mut Driver, text: &str| {
        p.send(Event::Changed {
            key: "target".into(),
            value: text.into(),
            done: false,
        })
    };
    let suggested = |p: &Driver| -> Vec<String> {
        let of = &p.node("target").children;
        of.iter()
            .filter_map(|o| o.props.text("text").map(str::to_string))
            .collect()
    };
    typed(&mut p, "h");
    assert_eq!(suggested(&p), ["Hill", "Hermit", "Lord Ash"]);
    typed(&mut p, "town");
    assert!(suggested(&p).is_empty());
    // Clicking away with half a name picks nobody.
    p.set("target", "her");
    assert!(p.shows("Choose another note"));

    p.set("target", "Hermit.md");
    assert_eq!(p.node("target").props.text("value"), Some("Hermit"));
    assert!(suggested(&p).is_empty());
    assert!(p.shows("1 way to, shortest 2 steps:"));
    assert!(p.shows("Town on Hill: It lies near") && p.shows("Hermit on Hill: "));

    // By fields alone there is no way; nor when the note between them is narrowed out.
    p.click("fields-only");
    assert!(p.node("fields-only").props.flag("selected"));
    assert!(p.shows("No chain to") && p.shows("try Through hubs"));
    p.click("fields-only");
    p.set("narrow", "settlement");
    assert!(p.shows("No chain to"));
    p.set("narrow", "");
    p.click("through-hubs");
    assert!(p.node("through-hubs").props.flag("selected") && p.shows("shortest 2 steps"));

    // Walking along keeps the other end.
    p.open_note("Hill");
    assert!(p.shows("shortest 1 step:"));
    p.open_note("Hermit");
    assert!(p.shows("You're at Hermit, the end of the chain."));
    p.open_note("Town");
    p.click("clear-target");
    assert!(p.shows("Choose another note"));
    assert_eq!(p.node("target").props.text("value"), Some(""));
}

#[test]
fn it_follows_the_vault_and_comes_back_as_it_was() {
    let d = dir("saved");
    let mut p = at_town(&d);
    p.click("depth");
    p.click("legend:range");
    std::fs::write(
        d.0.join("Ford.md"),
        "---\ncomponents: [landmark]\n---\nBy [[Town]].\n",
    )
    .unwrap();
    p.change_vault(Vault::open(&d.0).unwrap());
    assert_eq!(dots(&p), ["Town", "Ford", "Vale", "Lord Ash"]);

    p.set("narrow", "landmark");
    p.set("tab", "references");
    let mut p = open(&d, p.panel().save());
    p.open_note("Town");
    assert!(p.shows("Town is linked from 1 of 2 notes matching the narrowing."));
    p.set("tab", "around");
    assert_eq!(dots(&p), ["Town", "Ford"]);
    assert!(p.shows("One step out"), "still two steps deep");
}
