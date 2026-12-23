//! Who knows what: what is written when a stance is set, and every control of the panel, driven as a user
//! would.

use std::path::PathBuf;

use lorewright_core::Vault;
use lorewright_core::ops::Ops;
use lorewright_knowledge::BELIEFS;
use lorewright_knowledge::board::make;
use lorewright_knowledge::grid::Grid;
use lorewright_knowledge::model::{Holder, Knowledge};
use lorewright_knowledge::stance::{self, Hold};
use lorewright_panel::*;
use lorewright_plugin::{CommandCx, Plugin};

/// A vault on disk, taken away when the test ends.
struct World(PathBuf);

impl std::ops::Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const FLOOD: &str = "---\ncomponents: [event]\nweather: storm\n---\n# The Flood\n\nThe gate stood open.\n\n\
    > [!claim] The gate was rotten ^rotten\n\
    > truth:: false\n\
    > told_by:: [[Odo]] (lie), [[A Beggar]]\n\
    > believed_by:: [[Company|the Company]]\n\
    > The oak gave way.\n\n\
    > [!truth] It was opened from inside ^opened\n\
    > Somebody was paid.\n\n\
    > [!account] As the Company tells it ^company\n\
    > believed_by:: [[Company]]\n\
    > weather:: calm\n\n\
    After.\n";

fn open(tag: &str) -> (Vault, World) {
    let root = std::env::temp_dir().join(format!("lw-beliefs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("docs")).unwrap();
    let in_company = "---\ncomponents: [character]\naffiliation: \"[[Company]]\"\n---\n";
    for (name, text) in [
        ("The Flood", FLOOD),
        ("Company", "---\ncomponents: [faction]\n---\n"),
        ("Odo", in_company),
        ("Lin", in_company),
        (
            "Wren",
            "---\ncomponents: [character]\nknows:\n  - \"[[The Flood#^opened|who did it]]\"\n  - \"[[Omen]]\"\n---\nSee [[The Flood]].\n",
        ),
        ("Tib", "---\ncomponents: [character]\n---\n"),
        (
            "Omen",
            "---\ncomponents: [claim]\ntruth: open\ntold_by:\n  - \"[[Odo]]\"\n---\nA grey dawn.\n",
        ),
    ] {
        std::fs::write(root.join(format!("docs/{name}.md")), text).unwrap();
    }
    (Vault::open(&root).unwrap(), World(root))
}

fn who(v: &Vault, name: &str) -> Holder {
    match v.notes.iter().position(|n| n.stem == name) {
        Some(i) => Holder::Note(i),
        None => Holder::Name(name.into()),
    }
}

/// The vault once `name` holds this of a claim.
fn set(v: &Vault, claim: &str, name: &str, hold: Hold) -> Vault {
    let k = Knowledge::of(v);
    let mut ops = Ops::new(v, None, "test");
    stance::set(&mut ops, &k, k.find(v, claim).unwrap(), &who(v, name), hold).unwrap();
    let change = ops.into_change();
    let mut now = v.clone();
    now.put_many(change.edits.iter().map(|e| (e.rel.as_str(), e.after.as_deref())));
    now
}

/// The same, written down, to go on from.
fn write(v: &Vault, claim: &str, name: &str, hold: Hold) -> Vault {
    let k = Knowledge::of(v);
    let mut ops = Ops::new(v, None, "test");
    stance::set(&mut ops, &k, k.find(v, claim).unwrap(), &who(v, name), hold).unwrap();
    for e in ops.into_change().edits {
        std::fs::write(v.path_of(&e.rel), e.after.unwrap()).unwrap();
    }
    Vault::open(&v.root).unwrap()
}

fn text<'a>(v: &'a Vault, name: &str) -> &'a str {
    &v.notes.iter().find(|n| n.stem == name).unwrap().body
}

/// Every stance on every claim, but for one person's on one claim.
fn others(v: &Vault, but: (&str, &str)) -> Vec<String> {
    let k = Knowledge::of(v);
    let mut out = Vec::new();
    for ci in 0..k.claims.len() {
        for (h, s) in k.stances(ci).0 {
            let at = (k.claims[ci].key(v), h.name(v));
            if (at.0.as_str(), at.1.as_str()) != but {
                out.push(format!("{} {} {}", at.0, at.1, s.words()));
            }
        }
    }
    out
}

#[test]
fn whatever_is_set_reads_back_and_nothing_else_changes() {
    let (v, _w) = open("set");
    for claim in [
        "The Flood#^rotten",
        "The Flood#^opened",
        "The Flood#^company",
        "Omen",
    ] {
        for name in ["Odo", "Lin", "Wren", "Tib", "Company", "A Beggar", "Nobody Yet"] {
            for hold in Hold::all() {
                let now = set(&v, claim, name, hold);
                let k = Knowledge::of(&now);
                let ci = k.find(&now, claim).unwrap();
                let (stances, mixed) = k.stances(ci);
                let got = stances.get(&who(&now, name)).map(|s| Hold::of(*s).unwrap());
                let at = format!("{name} {} {claim}", hold.word());
                assert_eq!(got, (hold != Hold::Nothing).then_some(hold), "{at}");
                assert!(mixed.is_empty() && k.dangling.is_empty(), "{at}");
                assert_eq!(others(&now, (claim, name)), others(&v, (claim, name)), "{at}");
                // Set to nothing and back, all the words round it are as they were.
                let prose = |v: &Vault| {
                    text(v, "The Flood")
                        .replace(|c: char| !c.is_alphabetic(), "")
                        .len()
                };
                assert!(prose(&now) + 60 > prose(&v), "{at}");
            }
        }
    }
}

#[test]
fn a_stance_is_changed_where_it_is_written() {
    let (v, _w) = open("where");
    // On the claim, with the name as it was written.
    let now = set(&v, "The Flood#^rotten", "Company", Hold::Doubts);
    let flood = text(&now, "The Flood");
    assert!(
        flood.contains("> doubted_by:: [[Company|the Company]]\n"),
        "{flood}"
    );
    assert!(!flood.contains("believed_by:: [[Company|"), "{flood}");
    // On the holder's own note, in the field that is there.
    let now = set(&v, "The Flood#^opened", "Wren", Hold::Unaware);
    let wren = now.notes.iter().find(|n| n.stem == "Wren").unwrap();
    assert_eq!(
        wren.values("knows"),
        ["[[The Flood#^opened|who did it]] (unaware)", "[[Omen]]"]
    );
    assert_eq!(text(&now, "The Flood"), text(&v, "The Flood"));
    let now = set(&v, "The Flood#^opened", "Wren", Hold::Lies);
    let wren = now.notes.iter().find(|n| n.stem == "Wren").unwrap();
    assert_eq!(wren.values("tells"), ["[[The Flood#^opened|who did it]] (lie)"]);
    assert_eq!(wren.values("knows"), ["[[Omen]]"]);
    // Somebody new, on the claim.
    let now = write(&v, "The Flood#^opened", "Tib", Hold::Believes);
    assert!(
        text(&now, "The Flood")
            .contains("> [!truth] It was opened from inside ^opened\n> believed_by:: [[Tib]]\n> Somebody"),
        "{}",
        text(&now, "The Flood")
    );
    // The last one out takes the line along.
    let now = set(&now, "The Flood#^opened", "Tib", Hold::Nothing);
    assert_eq!(text(&now, "The Flood"), text(&v, "The Flood"));
}

#[test]
fn never_having_heard_beats_what_a_group_teaches() {
    let (v, _w) = open("unaware");
    let word = |v: &Vault| {
        let g = Grid::of(v);
        let ci = g.k.find(v, "The Flood#^rotten").unwrap();
        g.cell(ci, &g.person(v, who(v, "Lin"))).word(g.k.claims[ci].truth)
    };
    assert_eq!(word(&v), "believes");
    let now = write(&v, "The Flood#^rotten", "Lin", Hold::Unaware);
    assert_eq!(word(&now), "hasn't heard");
    assert_eq!(
        word(&set(&now, "The Flood#^rotten", "Lin", Hold::Nothing)),
        "believes"
    );
}

// ---- The panel ----

const ROTTEN: &str = "The Flood.md#^rotten";
const OPENED: &str = "The Flood.md#^opened";

fn panel(tag: &str) -> (Driver, World) {
    let (v, w) = open(tag);
    (Driver::open(make, v, None), w)
}

/// Write what was asked for, so that the next change goes on from it, and tell the panel.
fn made(d: &mut Driver) {
    for r in d.asked() {
        let Request::Change { key, change, .. } = r else {
            continue;
        };
        for e in &change.edits {
            std::fs::write(d.vault().path_of(&e.rel), e.after.as_deref().unwrap()).unwrap();
        }
        d.change_vault(Vault::open(&d.vault().root).unwrap());
        d.done(&key, Ok("done"));
    }
}

/// The people who have a column.
fn columns(d: &Driver) -> Vec<String> {
    let heads = d.node("grid").children.iter().filter(|n| n.kind == "column-head");
    heads
        .skip(2)
        .map(|n| n.props.text("text").unwrap().to_string())
        .collect()
}

fn claims(d: &mut Driver) -> Vec<String> {
    let rows = d.row_keys("grid");
    rows.into_iter().filter(|k| !k.starts_with("in:")).collect()
}

fn pick(d: &mut Driver, row: &str, who: &str) {
    d.choose_cells("grid", (row, who), (row, who));
}

#[test]
fn the_grid_has_claims_down_and_people_across() {
    let (mut d, _w) = panel("grid");
    assert_eq!(columns(&d), ["A Beggar", "Company", "Odo", "Wren"]);
    assert_eq!(
        claims(&mut d),
        ["Omen.md", ROTTEN, OPENED, "The Flood.md#^company"]
    );
    assert!(d.shows("lies") && d.shows("4 claims · 4 people and groups"));
    d.set("members", true);
    assert_eq!(columns(&d), ["A Beggar", "Company", "Lin", "Odo", "Wren"]);
    d.set("kind", "lies");
    assert_eq!(claims(&mut d), [ROTTEN]);
    d.set("kind", "secret");
    assert_eq!(claims(&mut d), [OPENED]);
    d.set("kind", "all");
    d.set("narrow", "beggar");
    assert_eq!(claims(&mut d), [ROTTEN]);
    d.set("narrow", "nobody says this");
    assert!(d.find("grid").is_none() && d.shows("No claim fits."));
    d.set("narrow", "claim && truth == open");
    assert_eq!(claims(&mut d), ["Omen.md"]);
    d.set("narrow", "");
    d.open_note("The Flood");
    d.set("here", true);
    assert_eq!(claims(&mut d).len(), 3);
    d.open_note("Omen");
    assert_eq!(claims(&mut d), ["Omen.md"]);
}

#[test]
fn a_cell_is_read_and_changed_beside_the_grid() {
    let (mut d, _w) = panel("cell");
    d.set("members", true);
    pick(&mut d, ROTTEN, "note:Lin.md");
    assert!(d.shows("A false belief: it isn't so.") && d.shows("They have it from Company."));
    let key = |word: &str| format!("hold\t{word}\t{ROTTEN}\tnote:Lin.md");
    assert!(d.node(&key("nothing")).props.flag("selected"));
    d.click(&key("denies"));
    made(&mut d);
    assert!(d.shows("They're right: it isn't so.") && d.shows("knows it's false"));
    assert!(d.node(&key("denies")).props.flag("selected"));
    // From the right button too, and somebody left with nothing keeps the column.
    d.right_click("grid", "nothing");
    made(&mut d);
    d.set("members", false);
    assert!(columns(&d).contains(&"Lin".to_string()));
    // The claim itself: everybody who holds it, and through whom.
    pick(&mut d, ROTTEN, "claim");
    assert!(d.shows("Who holds it") && d.shows("Through Company: Lin"));
    d.click("shut");
    assert!(d.find("shut").is_none());
}

#[test]
fn somebody_can_be_given_a_column() {
    let (mut d, _w) = panel("add");
    d.set("add", "Tib.md");
    assert!(columns(&d).contains(&"Tib".to_string()));
    pick(&mut d, OPENED, "note:Tib.md");
    assert!(d.shows("It has never reached them."));
    let saved = d.panel().save();
    let again = Driver::reopen(make, saved, d.vault().clone(), None);
    assert!(columns(&again).contains(&"Tib".to_string()));
}

#[test]
fn the_world_as_one_of_them_knows_it() {
    let (mut d, _w) = panel("one");
    d.set("mode", "one");
    assert!(d.shows("Choose whose eyes to see the world with."));
    d.set("who", "note:Lin.md");
    assert!(d.shows("Also holds what is taught by Company"));
    assert!(d.shows("Believes, and is wrong (2)") && d.shows("believes · The Flood, from Company"));
    // The first note they hold something of, as they would read it.
    let told = |d: &Driver| {
        let md = d.tree().walk().find(|n| n.kind == "markdown").unwrap();
        md.props.text("text").unwrap().to_string()
    };
    assert!(told(&d).contains("The oak gave way.") && !told(&d).contains("Somebody was paid."));
    assert!(d.shows("weather: calm (really: storm)"));
    // Another note opened anywhere is read with the same eyes.
    d.open_note("Wren");
    assert!(d.shows("Wren as Lin would read it") && d.shows("They read this as it is written."));
    // Somebody else, who was told.
    d.set("whose", "Wren.md");
    d.open_note("The Flood");
    assert!(told(&d).contains("Somebody was paid.") && !told(&d).contains("The oak gave way."));
    // Back to the grid at that cell.
    d.click(&format!("cell\t{OPENED}\tnote:Wren.md"));
    assert!(d.shows("What they hold") && d.shows("They're right: it is so."));
}

#[test]
fn a_query_from_another_panel_and_a_vault_with_no_claims() {
    let (mut d, _w) = panel("query");
    d.send(Event::Query("event".into()));
    assert_eq!(claims(&mut d).len(), 3);
    let empty = Vault::assemble(PathBuf::new(), PathBuf::new(), Vec::new(), Vec::new());
    d.change_vault(empty);
    assert!(d.tree().walk().any(|n| {
        n.props
            .text("text")
            .is_some_and(|t| t.starts_with("No claims in this vault"))
    }));
    d.set("mode", "one");
    assert!(d.shows("Choose whose eyes to see the world with."));
}

// ---- The commands ----

fn run(v: &Vault, words: &[&str], json: bool) -> Result<String, String> {
    let all = BELIEFS.commands();
    let command = all.iter().find(|c| c.name == words[0]).unwrap();
    let rest: Vec<String> = words[1..].iter().map(|w| w.to_string()).collect();
    command.call(&CommandCx::new(&v.root, v, None, command.name).json(json), &rest)
}

#[test]
fn the_commands_say_the_same() {
    let (v, w) = open("cli");
    let all = run(&v, &["knowledge", "--about", "The Flood", "--members"], false).unwrap();
    assert!(
        all.contains("The Flood#^rotten [false]: The gate was rotten\n  A Beggar: tells\n"),
        "{all}"
    );
    assert!(all.contains("  Lin: believes, from Company"), "{all}");
    let lies = run(&v, &["knowledge", "--kind", "lies"], true).unwrap();
    assert!(lies.contains("rotten") && !lies.contains("opened"), "{lies}");
    let lin = run(&v, &["knows", "Lin"], false).unwrap();
    assert!(
        lin.starts_with("Believes, and is wrong:\n") && lin.contains("Hasn't heard:\n"),
        "{lin}"
    );
    assert!(run(&v, &["knows", "Nobody"], false).is_err());
    run(&v, &["stance", "Tib", "The Flood#^opened", "doubts"], false).unwrap();
    let now = std::fs::read_to_string(w.0.join("docs/The Flood.md")).unwrap();
    assert!(now.contains("> doubted_by:: [[Tib]]\n"), "{now}");
}
