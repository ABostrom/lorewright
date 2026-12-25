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
         mood = { list = \"moods\" }\nmarks = { pick = [\"a scar\", \"a limp\", \"a ring\"], n = [1, 2] }\n\
         debt = { table = { small = 1, large = 3 }, chance = 0.0 }\nname = { names = \"people\" }\n",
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
    p.click("advanced");
    p.set("stage:folk", false);
    assert!(p.shows("1 change"));
    assert_eq!(names(&p).len(), 1);
    p.set("stage:folk", true);
    assert_eq!(names(&p).len(), 3);
    assert!(
        p.find("stage:village").is_none(),
        "that one can't be switched off"
    );

    p.click("discard");
    assert!(names(&p).is_empty() && p.find("lock").is_none());
}

/// The words of a field's row.
fn row(p: &Driver, key: &str) -> String {
    let texts = p.node(key).walk().filter_map(|n| n.props.text("text"));
    texts.collect::<Vec<_>>().join(" ")
}

#[test]
fn a_field_can_be_chosen_typed_rerolled_and_let_go() {
    let w = World::new();
    let mut p = w.open("Greyvale");
    p.click("run:village");
    let field = |f: &str| format!("field:village.0/folk.0={f}");
    let at = |f: &str| format!("village.0/folk.0={f}");
    let (first, mood, marks) = (names(&p), row(&p, &field("mood")), row(&p, &field("marks")));
    let rest = |p: &Driver| {
        (
            names(p),
            row(p, &field("marks")),
            row(p, "field:village.0/folk.1=mood"),
        )
    };
    let before = rest(&p);

    // Its choices, and one of them taken.
    assert!(p.find("choose:0").is_none());
    p.click(&field("mood"));
    let all: Vec<String> = (0..5).map(|i| row(&p, &format!("choose:{i}"))).collect();
    assert_eq!(all, ["glad", "grim", "sly", "calm", "wary"]);
    let other = all.iter().position(|m| !mood.contains(m.as_str())).unwrap();
    p.click(&format!("choose:{other}"));
    assert_eq!(row(&p, &field("mood")), format!("mood {} pinned", all[other]));
    assert!(p.find("own").is_none(), "one is enough");
    assert_eq!(rest(&p), before);

    // It stays through a reroll of the draft, until it is let go.
    p.click("reroll:village.0/folk.0");
    assert!(row(&p, &field("mood")).ends_with("pinned"));
    p.click("reroll-all");
    assert_eq!(row(&p, &field("mood")), format!("mood {} pinned", all[other]));
    p.click(&format!("unpin:{}", at("mood")));
    assert!(!p.shows("pinned"));

    assert!(p.find(&format!("roll:{}", at("location"))).is_none(), "passed on");

    // One field again, and nothing else.
    let before = rest(&p);
    let mood = row(&p, &field("mood"));
    p.click(&format!("roll:{}", at("mood")));
    assert_ne!(row(&p, &field("mood")), mood);
    assert_eq!(rest(&p), before);
    p.click("rename:village.0/folk.0");
    p.click(&format!("roll:{}", at("name")));
    assert_ne!(names(&p)[1], before.0[1]);
    assert_eq!(names(&p)[2], before.0[2]);

    // A value of one's own; what is typed narrows the list too.
    p.click(&field("mood"));
    p.typing("own", "GL");
    assert!(p.find("choose:0").is_some() && p.find("choose:1").is_none());
    assert!(p.node("use-own").props.flag("enter"));
    p.enter("own", " tired ");
    assert_eq!(row(&p, &field("mood")), "mood tired pinned");

    // One that came out empty, with its weights.
    assert_eq!(row(&p, &field("debt")), "debt Empty");
    p.click(&field("debt"));
    assert_eq!(row(&p, "choose:0"), "large weight 3");
    p.click("choose:0");
    assert_eq!(row(&p, &field("debt")), "debt large pinned");
    p.click(&field("debt"));
    p.click(&field("debt"));
    assert!(p.find("own").is_none(), "a second click shuts it");

    // Several, ticked one at a time; with none left its picker decides again.
    p.click(&field("marks"));
    let ticked = |p: &Driver| -> Vec<usize> {
        let on = |i: &usize| p.node(&format!("choose:{i}")).props.flag("on");
        (0..3).filter(on).collect()
    };
    for i in (0..3).filter(|i| !ticked(&p).contains(i)).collect::<Vec<_>>() {
        p.set(&format!("choose:{i}"), true);
    }
    assert_eq!(ticked(&p), [0, 1, 2]);
    p.enter("own", "a tattoo; a limp");
    assert!(
        row(&p, &field("marks")).contains("a tattoo"),
        "{}",
        row(&p, &field("marks"))
    );
    p.set("drop:3", false);
    assert!(!row(&p, &field("marks")).contains("a tattoo"));
    p.enter("own", "a tattoo");
    p.click("shut-field");
    assert!(p.find("own").is_none());
    assert!(!first.is_empty() && !marks.is_empty());

    // What was chosen is what is written.
    p.asked();
    p.click("lock");
    let Some(Request::Change { change, .. }) = p.asked().pop() else {
        panic!("no change")
    };
    let texts: String = change.edits.iter().filter_map(|e| e.after.clone()).collect();
    assert!(texts.contains("mood: tired") && texts.contains("debt: large") && texts.contains("a tattoo"));
}

#[test]
fn a_list_can_be_read_rolled_on_and_copied_from() {
    let w = World::new();
    let mut p = w.reopen("{\"next\": 7}");
    assert_eq!(label(&p, "list:moods"), "moods (5)");
    p.click("list:moods");
    assert!(p.shows("1") && p.shows("glad") && p.shows("5") && p.shows("wary"));
    p.asked();
    p.click("copy:1");
    assert!(
        p.asked()
            .iter()
            .any(|r| matches!(r, Request::Copy(t) if t == "grim"))
    );
    assert!(p.find("copy-rolled").is_none());
    p.click("roll-list");
    p.click("copy-rolled");
    assert!(p.asked().iter().any(|r| matches!(r, Request::Copy(_))));
    std::fs::remove_file(w.dir.path().join(".lorewright/lists/moods.toml")).unwrap();
    p.change_vault(w.vault());
    assert!(p.find("list:moods").is_none() && p.find("roll-list").is_none());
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

    // A note placed at the point can be what it starts from.
    let world = "{\"image\": \"images/world.png\", \"features\": {\"Millford\": {\"kind\": \"point\", \"at\": [0.6, 0.6]}, \
                 \"Greyvale\": {\"kind\": \"area\", \"parts\": [[[0.5, 0.5], [0.9, 0.5], [0.9, 0.9], [0.5, 0.9]]]}}}";
    std::fs::write(w.dir.path().join("maps/world.json"), world).unwrap();
    p.change_vault(w.vault());
    assert!(p.find("near:Millford").is_none(), "that is elsewhere");
    share(&mut p, "{\"at\": [0.603, 0.6]}");
    assert!(p.shows("Starts from the map point."));
    assert!(p.find("near:Greyvale").is_some(), "the area round it");
    p.click("near:Millford");
    assert!(
        p.shows("Starts from Millford, at the map point."),
        "{:?}",
        p.words()
    );
    assert!(p.node("run:gen:village").props.flag("disabled"));
    p.click("run:gen:villager");
    assert!(p.shows("[[Millford]]"));
    p.click("near:Millford");
    share(&mut p, "{\"at\": [0.1, 0.1]}");
    assert!(p.find("near:Greyvale").is_none());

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

#[test]
fn a_place_can_be_filled_by_a_note_there_already() {
    let w = World::new();
    let mut p = w.open("Greyvale");
    p.click("run:village");
    let drafted = names(&p);
    let key = "use:village.0/folk.0";
    let offered = p.node(key).props.get("traits").cloned();
    assert_eq!(offered, Some(vec!["character".to_string()].into()));
    p.send(Event::changed(
        key,
        lorewright_panel::Value::Text("People/Odo.md".into()),
        true,
    ));
    assert!(p.shows("existing note") && p.shows("Nothing in this note changes."));
    assert!(p.shows("location stays Millford"), "{:?}", p.words());
    assert!(
        p.find("reroll:village.0/folk.0").is_none(),
        "there is nothing to roll"
    );
    p.click("fix:elsewhere:village.0/folk.0.location=move");
    assert!(p.shows("Changes to existing notes") && p.shows("removes [[Millford]]"));
    p.click("lock");
    let Some(Request::Change { change, .. }) = p.asked().pop() else {
        panic!("no change")
    };
    assert_eq!(change.log[0], format!("Made {}, {}", drafted[0], drafted[2]));
    p.done("lock", Err("not now"));
    p.click("new:village.0/folk.0");
    assert_eq!(names(&p), drafted);
}

#[test]
fn a_stage_can_be_told_what_to_make() {
    let w = World::new();
    std::fs::write(
        w.dir.path().join(".lorewright/pipelines/village.toml"),
        "[[stage]]\nid = \"village\"\ngenerator = \"village\"\n\
         [[stage]]\nid = \"folk\"\ngenerator = \"villager\"\nfrom = \"village\"\nn = [2, 3]\nchance = 1.0\noptional = true\n\
         [[stage]]\nid = \"quarrel\"\nties = \"rivals\"\namong = \"folk\"\nn = [0, 1]\n",
    )
    .unwrap();
    let mut p = w.open("Greyvale");
    p.click("run:village");
    let first = names(&p);
    assert!(p.find("open-stage:folk").is_none(), "folded to start with");
    p.click("advanced");
    p.click("open-stage:folk");

    // How many: the second follows the first up.
    assert_eq!(p.node("count-low:folk").props.text("value"), Some("2"));
    p.set("count-low:folk", "2");
    assert!(p.find("reset-all").is_none(), "leaving a box changes nothing");
    p.set("count-low:folk", "4");
    assert_eq!(p.node("count-high:folk").props.text("value"), Some("4"));
    assert_eq!(names(&p).len(), 5);
    assert_eq!(names(&p)[..3], first[..3], "the others stay as they were");
    assert!(p.shows("4 new"));

    // What a field may be.
    p.set("add-field:folk", "mood");
    assert!(p.shows("Any value"));
    p.set("allow:folk.mood", "sly");
    p.set("allow:folk.mood", "calm; sly");
    assert!(p.shows("2 of 5 allowed"));
    let moods = |p: &Driver| -> Vec<String> {
        let one = |i| row(p, &format!("field:village.0/folk.{i}=mood"));
        (0..4).map(one).collect()
    };
    assert!(moods(&p).iter().all(|m| m == "mood sly" || m == "mood calm"));
    p.click("disallow:folk.mood=1");
    assert!(moods(&p).iter().all(|m| m == "mood sly"));
    // How often it has one.
    p.set("add-field:folk", "debt");
    assert_eq!(p.node("odds:folk.debt").props.text("value"), Some("sometimes"));
    p.set("odds:folk.debt", "always");
    assert!(!row(&p, "field:village.0/folk.3=debt").contains("Empty"));
    p.click("reset-field:folk.debt");
    assert!(p.find("odds:folk.debt").is_none());

    // A note of the vault's in one of its places, and in a quarrel with another.
    p.set("add-note:folk", "People/Odo.md");
    assert_eq!(names(&p)[1], "Odo");
    p.click("open-stage:quarrel");
    p.set("count-low:quarrel", "1");
    p.set("between:quarrel", "village.0/folk.0");
    assert!(p.shows("Odo with anyone"), "{:?}", p.words());
    assert!(p.shows("Changes to existing notes"));
    p.click("not-between:quarrel=0");
    assert!(!p.shows("Odo with anyone"));

    // Kept by name, taken back, and used again.
    p.click("name-preset");
    p.asked();
    p.enter("preset-name", "a/b");
    assert!(p.shows("can't be the name of a preset"));
    p.enter("preset-name", "Sly folk");
    // The files, as the app writes them.
    let write = |p: &mut Driver| {
        for r in p.asked() {
            let Request::Change { change, .. } = r else {
                continue;
            };
            for e in change.edits {
                let file = w.dir.path().join("docs").join(&e.rel);
                match e.after {
                    Some(text) => {
                        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                        std::fs::write(file, text).unwrap();
                    }
                    None => std::fs::remove_file(file).unwrap(),
                }
            }
            p.done("preset", Ok("done"));
        }
    };
    write(&mut p);
    assert!(p.find("preset-name").is_none() && p.shows("Delete preset"));
    p.click("reset-all");
    assert!(p.find("reset-all").is_none());
    assert!(names(&p).len() < 5);
    p.set("presets", "Sly folk");
    assert_eq!(names(&p).len(), 5);
    assert!(moods(&p).iter().all(|m| m == "mood sly"));
    p.click("delete-preset");
    write(&mut p);
    assert!(p.find("presets").is_none());
}

#[test]
fn somebody_can_move_with_their_household() {
    let w = World::new();
    let write = |rel: &str, text: &str| std::fs::write(w.dir.path().join(rel), text).unwrap();
    write(
        ".types/character.toml",
        "name = \"character\"\n[fields]\nlocation = { type = \"link\", to = [\"settlement\"], place = true }\n\
         spouse = { type = \"link\" }\nparents = { type = \"list<link>\" }\nage = { type = \"number\" }\n",
    );
    write(
        ".types/shop.toml",
        "name = \"shop\"\nplace = true\n[fields]\nin = { type = \"link\", place = true }\nkeeper = { type = \"link\" }\n",
    );
    let person = |name: &str, more: &str| {
        write(
            &format!("docs/People/{name}.md"),
            &format!("---\ncomponents: [character]\nlocation: \"[[Millford]]\"\n{more}---\n"),
        );
    };
    person("Odo", "spouse: \"[[Una]]\"\n");
    person("Una", "spouse: \"[[Odo]]\"\n");
    person("Wat", "parents: [\"[[Odo]]\"]\nage: 24\n");
    write(
        "docs/Mill.md",
        "---\ncomponents: [shop]\nin: \"[[Millford]]\"\nkeeper: \"[[Odo]]\"\n---\n",
    );
    let mut p = w.open("Greyvale");
    p.click("run:village");
    p.set("use:village.0/folk.0", "People/Odo.md");
    p.click("fix:elsewhere:village.0/folk.0.location=move");
    assert!(p.shows("Odo moves from Millford to"), "{:?}", p.words());
    let on = |p: &Driver, who: &str| {
        let key = format!("comes:village.0/folk.0.location={who}");
        p.node(&key).props.flag("on")
    };
    assert!(on(&p, "Una") && !on(&p, "Wat"));
    p.set("comes:village.0/folk.0.location=Wat", true);
    assert!(on(&p, "Una") && on(&p, "Wat"));
    p.set("comes:village.0/folk.0.location=Wat", false);
    let fate = "fate:village.0/folk.0.location=Mill.keeper";
    assert_eq!(p.node(fate).props.text("value"), Some("empty"));
    p.set(fate, "Wat");
    assert_eq!(p.node(fate).props.text("value"), Some("Wat"));
    p.set("give:village.0/folk.0.location=Mill.keeper", "People/Una.md");
    assert_eq!(p.node(fate).props.text("value"), Some("Una"));
    assert!(p.shows("Mill · keeper") && p.shows("Una · location"));
    p.click("stay:village.0/folk.0.location");
    assert!(!p.shows("moves from") && !p.shows("Changes to existing notes"));
}

#[test]
fn a_loose_thread_can_start_a_run() {
    let w = World::new();
    std::fs::create_dir_all(w.dir.path().join(".lorewright/threads")).unwrap();
    std::fs::write(
        w.dir.path().join(".lorewright/threads/moodless.toml"),
        "name = \"No mood\"\nquery = 'character && location == \"{it}\" && mood == \"\"'\nsays = \"{it} has no mood\"\nrun = \"gen:villager\"\n",
    )
    .unwrap();
    let mut p = w.open("Greyvale");
    assert!(p.find("loose-threads").is_none());
    p.open_note("Millford");
    assert!(p.shows("Odo has no mood"));
    // It starts from Odo, who isn't what that one starts from.
    p.click("loose:0");
    assert!(p.shows("'villager' can't start from Odo"), "{:?}", p.words());
}
