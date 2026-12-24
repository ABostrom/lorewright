//! Every control of the Generate panel, driven as the app drives it, with the check it starts.

use lorewright_core::{Schema, Vault};
use lorewright_generate::GENERATE;
use lorewright_panel::{Driver, Event, Request, Saved};
use lorewright_plugin::{JobCx, Plugin, Plugins, Settings, write::Disk};

const FILES: &[(&str, &str)] = &[
    (
        ".types/character.toml",
        "name = \"character\"\n[fields]\nlocation = { type = \"link\", to = [\"settlement\"], place = true }\n\
         mood = { type = \"text\" }\nstatus = { type = \"text\" }\n",
    ),
    (
        ".types/settlement.toml",
        "name = \"settlement\"\nplace = true\n[fields]\nprovince = { type = \"link\", to = [\"region\"], place = true }\n",
    ),
    (
        ".types/region.toml",
        "name = \"region\"\nplace = true\n[fields]\n",
    ),
    ("docs/Greyvale.md", "---\ncomponents: [region]\n---\n"),
    (
        "docs/Cities/Millford.md",
        "---\ncomponents: [settlement]\nprovince: \"[[Greyvale]]\"\n---\n",
    ),
    (
        "docs/People/Odo.md",
        "---\ncomponents: [character]\nlocation: \"[[Millford]]\"\n---\n",
    ),
    (
        ".lorewright/generators/village.toml",
        "makes = [\"settlement\"]\ndescription = \"A village\"\n[from.region]\nprovince = \"it\"\n[fields]\nname = { names = \"places\" }\n",
    ),
    (
        ".lorewright/generators/villager.toml",
        "makes = [\"character\"]\ndescription = \"Somebody\"\n[from.settlement]\nlocation = \"it\"\n[fields]\n\
         mood = { list = \"moods\" }\nname = { names = \"people\" }\n",
    ),
    (
        ".lorewright/pipelines/village.toml",
        "description = \"A village and who lives there\"\n[[stage]]\nid = \"village\"\ngenerator = \"village\"\n\
         [[stage]]\nid = \"folk\"\ngenerator = \"villager\"\nfrom = \"village\"\nn = 2\noptional = true\n",
    ),
    (
        ".lorewright/lists/moods.toml",
        "values = [\"glad\", \"grim\", \"sly\", \"calm\", \"wary\"]\n",
    ),
    (
        ".lorewright/names/places.toml",
        "[parts]\na = [\"Ash\", \"Bram\", \"Cold\", \"Dun\", \"Elm\", \"Fen\"]\nb = [\"wick\", \"ford\", \"holt\", \"mere\"]\n[patterns]\nplace = [\"{a}{b}\"]\nsettlement = [\"{a}{b}\"]\nperson = [\"{a}{b}\"]\n",
    ),
    (
        ".lorewright/names/people.toml",
        "[parts]\na = [\"Ar\", \"Cal\", \"Ves\", \"Mor\", \"Tib\", \"Jos\"]\nb = [\"an\", \"ix\", \"orra\", \"eth\"]\n[patterns]\nperson = [\"{a}{b}\"]\n",
    ),
    (
        "maps/world.json",
        "{\"image\": \"images/world.png\", \"features\": {}}\n",
    ),
];

struct World {
    dir: tempfile::TempDir,
}

impl World {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for (rel, text) in FILES {
            let file = dir.path().join(rel);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        World { dir }
    }

    fn vault(&self) -> Vault {
        Vault::open(self.dir.path()).unwrap()
    }

    fn schema(&self) -> Schema {
        Schema::load(&self.dir.path().join(".types")).unwrap()
    }

    fn reopen(&self, own: &str) -> Driver {
        let saved = Saved::own(own);
        Driver::reopen(
            GENERATE.panels()[0].make,
            saved,
            self.vault(),
            Some(self.schema()),
        )
    }

    /// The panel with a note open, drawing the same every time.
    fn open(&self, note: &str) -> Driver {
        let mut p = self.reopen("{\"next\": 7}");
        p.open_note(note);
        p
    }

    /// Run the check the panel last asked for, as the app would.
    fn check(&self, p: &mut Driver) {
        let (key, json) = (p.asked().into_iter().rev())
            .find_map(|r| match r {
                Request::Start { key, job, json, .. } if job == "check" => Some((key, json)),
                _ => None,
            })
            .expect("the panel asked for a check");
        let (vault, schema) = (self.vault(), self.schema());
        let cx = JobCx::new(&vault, Some(&schema), "check", &Disk, &[], &|_, _| true);
        let result = GENERATE.jobs()[0].call(&cx, &json);
        p.send(Event::done(key, result));
    }
}

/// The drafts' names, in order.
fn names(p: &Driver) -> Vec<String> {
    (p.tree().walk().filter(|n| n.kind == "card"))
        .map(|c| c.walk().find_map(|n| n.props.text("text")).unwrap().to_string())
        .collect()
}

fn label<'a>(p: &'a Driver, key: &str) -> &'a str {
    p.node(key).props.text("text").unwrap()
}

#[test]
fn it_offers_what_the_open_note_can_start() {
    let w = World::new();
    let p = w.reopen("");
    assert!(p.shows("Open a note to start from it"));
    assert!(
        !p.shows("Unavailable for this note"),
        "with none open, all may be tried"
    );

    let p = w.open("Greyvale");
    assert!(p.shows("Starts from the open note: Greyvale."));
    assert!(p.shows("A village and who lives there (makes: village, folk)"));
    assert_eq!(label(&p, "run:village"), "village");
    assert_eq!(label(&p, "run:gen:village"), "village alone");
    assert!(p.shows("Unavailable for this note"));
    assert!(p.shows("Starts from a settlement: open one first. Somebody"));
    assert!(p.node("run:gen:villager").props.flag("disabled"));
    assert!(!p.node("run:village").props.flag("disabled"));

    let p = w.open("Odo");
    assert!(p.shows("Nothing here starts from this note"));
}

#[test]
fn a_vault_without_generators_says_so_and_a_broken_file_says_why() {
    let w = World::new();
    let config = w.dir.path().join(".lorewright");
    std::fs::write(config.join("generators/village.toml"), "makes = [").unwrap();
    let mut p = w.open("Greyvale");
    let red = p.tree().walk().find(|n| n.props.text("colour") == Some("danger"));
    assert!(red.is_some(), "{:?}", p.words());
    std::fs::remove_dir_all(&config).unwrap();
    p.change_vault(w.vault());
    assert!(p.shows("This vault has no generators yet"));
}

#[test]
fn a_draft_can_be_changed_piece_by_piece() {
    let w = World::new();
    let mut p = w.open("Greyvale");
    p.click("run:village");
    assert_eq!(p.node("run:village").props.text("style"), Some("primary"));
    let first = names(&p);
    assert_eq!(first.len(), 3);
    assert!(p.shows("village.0 · settlement · Cities"), "{:?}", p.words());
    assert!(p.shows("mood") && p.shows("[[Greyvale]]"));

    // One piece, and only that one.
    let folk = |k: usize| format!("village.0/folk.{k}");
    p.click(&format!("reroll:{}", folk(0)));
    let second = names(&p);
    assert_eq!((&second[0], &second[2]), (&first[0], &first[2]));

    // A name by hand stays through a reroll of everything.
    p.click(&format!("rename:{}", folk(1)));
    p.enter(&format!("name:{}", folk(1)), "  Tamsin Reed ");
    assert_eq!(names(&p)[2], "Tamsin Reed");
    assert!(p.shows("named by hand"));
    p.click(&format!("use-name:{}", folk(1)));
    assert_eq!(names(&p)[2], "Tamsin Reed", "no name typed changes nothing");
    let before = p.words();
    p.click("reroll-all");
    assert_ne!(p.words(), before);
    assert_eq!(names(&p)[2], "Tamsin Reed");

    // Without the people.
    p.click("stage:folk");
    assert_eq!(label(&p, "stage:folk"), "folk (off)");
    assert_eq!(names(&p).len(), 1);
    p.click("stage:folk");
    assert_eq!(names(&p).len(), 3);
    assert!(
        p.find("stage:village").is_none(),
        "that one can't be switched off"
    );

    p.click("discard");
    assert!(names(&p).is_empty() && p.find("lock").is_none());
}

#[test]
fn a_draft_outlives_the_panel() {
    let w = World::new();
    let mut p = w.open("Greyvale");
    p.click("run:village");
    p.click("rename:village.0");
    p.enter("name:village.0", "Hearthstead");
    let (own, before) = (p.panel().save().own, names(&p));
    let mut p = w.reopen(&own);
    assert_eq!(names(&p), before);
    p.open_note("Odo");
    w.check(&mut p);
    assert!(!p.shows("new error(s)"));
}

#[test]
fn conflicts_have_fixers_and_the_check_counts_errors() {
    let w = World::new();
    let mut p = w.open("Greyvale");
    p.click("run:gen:village");
    p.click("rename:village.0");
    p.enter("name:village.0", "Millforde");
    assert!(p.shows("Conflicts"), "{:?}", p.words());
    let fix = p
        .tree()
        .walk()
        .find(|n| n.key.starts_with("fix:") && n.key.ends_with("=keep"));
    let fix = fix.expect("a name like another can be kept").key.clone();
    p.click(&fix);
    assert!(!p.shows("Conflicts"), "{:?}", p.words());

    // What the check finds counts for the run it looked at, and no other.
    let start = |p: &mut Driver| {
        let last = p.asked().pop();
        let Some(Request::Start { key, .. }) = last else {
            panic!("no check")
        };
        key
    };
    let found = |key: &str, n: usize| {
        Event::done(
            key,
            Ok(lorewright_panel::Answer::new(String::new()).json(format!("{{\"new_errors\": {n}}}"))),
        )
    };
    let old = start(&mut p);
    p.send(found(&old, 2));
    assert!(p.shows("The vault check would find 2 new error(s) once this is written."));
    p.click("reroll-all");
    assert!(!p.shows("new error(s)"));
    p.send(found(&old, 2));
    assert!(!p.shows("new error(s)"), "that was about the run before");
    let now = start(&mut p);
    p.done(&now, Err("it broke"));
    assert!(p.shows("it broke"));
}

#[test]
fn locking_in_writes_it_all_as_one_change() {
    let w = World::new();
    let mut p = w.open("Greyvale");
    p.click("run:village");
    w.check(&mut p);
    let made = names(&p);
    p.click("lock");
    assert!(p.node("lock").props.flag("disabled"));
    p.done("lock", Err("the disk is full"));
    assert!(
        p.shows("the disk is full") && names(&p) == made,
        "nothing is lost"
    );

    p.asked();
    p.click("lock");
    let Some(Request::Change { change, .. }) = p.asked().pop() else {
        panic!("no change")
    };
    assert_eq!(change.label, "Generate village");
    assert_eq!(change.log[0], format!("Made {}", made.join(", ")));
    assert!(change.edits.iter().all(|e| !e.rel.contains("maps/")));
    p.done("lock", Err("again"));
    p.click("lock");
    p.make_changes();
    assert!(p.shows(&format!("Made {}", made.join(", "))) && p.find("lock").is_none());
}

#[test]
fn a_run_can_be_made_at_a_point_on_the_world_map() {
    let mut on = Settings::default();
    on.set(&lorewright_map::MAP.info(), true);
    (Plugins::new(vec![&lorewright_map::MAP]).installed(&on, None)).with(at_a_point);
}

fn at_a_point() {
    let w = World::new();
    let mut p = w.open("Odo");
    assert!(p.find("at-point").is_none());
    let share = |p: &mut Driver, json: &str| p.share("lorewright.places/point", Some(json.into()));
    share(&mut p, "{\"map\": \"Millford.md\", \"at\": [0.1, 0.2]}");
    assert!(p.find("at-point").is_none(), "that is a town's own map");
    share(&mut p, "{\"at\": [0.25, 0.5]}");
    assert!(p.shows("Last clicked on the map: 0.250, 0.500"));
    assert!(p.node("run:village").props.flag("disabled"));
    p.click("at-point");
    assert_eq!(label(&p, "at-point"), "Using the map point");
    p.click("run:gen:village");
    let made = names(&p);
    p.asked();
    p.click("lock");
    let Some(Request::Change { change, .. }) = p.asked().pop() else {
        panic!("no change: {:?}", p.words())
    };
    let map = change.edits.iter().find(|e| e.rel.ends_with("maps/world.json"));
    assert!(map.unwrap().after.as_deref().unwrap().contains(&made[0]));
    p.done("lock", Ok("Written"));
    assert!(p.shows(&format!("Written. On the map: {}", made[0])));

    // Somebody made at the point is written, and gets no pin.
    p.click("run:gen:villager");
    p.asked();
    p.click("lock");
    let Some(Request::Change { change, .. }) = p.asked().pop() else {
        panic!("no change: {:?}", p.words())
    };
    assert!(change.edits.iter().all(|e| !e.rel.contains("maps/")));
    p.done("lock", Ok("Written"));
    assert!(p.shows("Written") && !p.shows("On the map:"));
}

#[test]
fn a_change_to_the_vault_runs_the_draft_again() {
    let w = World::new();
    let mut p = w.open("Greyvale");
    p.click("run:gen:village");
    let taken = names(&p)[0].clone();
    let mut v = w.vault();
    let rel = format!("docs/Cities/{taken}.md");
    v.put_many([(rel.as_str(), Some("---\ncomponents: [settlement]\n---\n"))]);
    p.change_vault(v);
    assert_ne!(names(&p)[0], taken);
}
