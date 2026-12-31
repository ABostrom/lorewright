use super::*;
use lorewright_core::ops::Ops;
use lorewright_core::types::Schema;

fn vault(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("lw-gen-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let w = |rel: &str, text: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w(
        ".types/character.toml",
        r#"name = "character"
[fields]
race = { type = "link", to = ["race"] }
location = { type = "text", place = true }
province = { type = "link", to = ["region"], inherit = true }
affiliation = { type = "list<link>", to = ["faction"] }
importance = { type = "enum", values = ["minor", "notable"], gen = { table = { minor = 1, notable = 0 } } }
qualities = { type = "list<text>" }
status = { type = "text" }
"#,
    );
    w(
        ".types/settlement.toml",
        "name = \"settlement\"\nplace = true\n[fields]\nprovince = { type = \"link\", to = [\"region\"], inherit = true }\ncontrolled_by = { type = \"link\", to = [\"faction\"] }\n",
    );
    w(
        ".types/region.toml",
        "name = \"region\"\nplace = true\n[fields]\n",
    );
    w(".types/race.toml", "name = \"race\"\n[fields]\n");
    w(".types/faction.toml", "name = \"faction\"\n[fields]\n");
    w("docs/Greyvale.md", "---\ncomponents: [region]\n---\n");
    w("docs/Empire.md", "---\ncomponents: [faction]\n---\n");
    w("docs/Races/Human.md", "---\ncomponents: [race]\n---\n");
    w("docs/Races/Dwarf.md", "---\ncomponents: [race]\n---\n");
    w(
        "docs/Cities/Millford.md",
        "---\ncomponents: [settlement]\nprovince: \"[[Greyvale]]\"\ncontrolled_by: \"[[Empire]]\"\n---\n",
    );
    w(
        "docs/People/Odo Vane.md",
        "---\ncomponents: [character]\nrace: \"[[Dwarf]]\"\nlocation: \"[[Millford]]\"\n---\n",
    );
    w(
        ".lorewright/generators/npc.toml",
        r#"makes = ["character"]
[from.settlement]
province = "its.province"
affiliation = "its.controlled_by"
[fields]
race = { query = 'character && location == "{location}"', field = "race" }
qualities = { list = "qualities", n = 2 }
name = { names = "{nothing}|lowland" }
"#,
    );
    w(
        ".lorewright/lists/qualities.toml",
        "[axes]\nheight = [\"tall\", \"short\"]\ntemper = [\"quiet\", \"loud\"]\n",
    );
    w(
        ".lorewright/names/lowland.toml",
        "[parts]\nstart = [\"Ar\", \"Cal\", \"Ves\"]\nend = [\"an\", \"ix\", \"orra\"]\n[patterns]\nperson = [\"{start}{end}\"]\n[rules]\nforbid = [\"^Calan$\"]\n",
    );
    root
}

#[test]
fn npc_from_a_city() {
    let root = vault("npc");
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Gens::load(&root).unwrap();
    assert!(
        g.check("npc", Some(&s)).is_empty(),
        "{:?}",
        g.check("npc", Some(&s))
    );
    let ops = Ops::new(&v, Some(&s), "t");
    let mut gen_ = Generator::new(&g, &ops, Rng::new(7));
    let req = Request {
        generator: "npc",
        from: Some("Millford"),
        set: vec![],
        name: None,
        folder: None,
        at: None,
        rolls: Default::default(),
        limits: Default::default(),
        surnames: Default::default(),
        adds: false,
    };
    let d = gen_.draft(&req).unwrap();
    assert_eq!(d.get("location").unwrap(), &vec!["[[Millford]]".to_string()]);
    assert_eq!(d.get("province").unwrap(), &vec!["[[Greyvale]]".to_string()]);
    assert_eq!(d.get("affiliation").unwrap(), &vec!["[[Empire]]".to_string()]);
    assert_eq!(d.get("race").unwrap(), &vec!["[[Dwarf]]".to_string()]);
    assert_eq!(d.get("importance").unwrap(), &vec!["minor".to_string()]);
    assert_eq!(d.get("status").unwrap(), &vec!["draft".to_string()]);
    let q = d.get("qualities").unwrap();
    assert_eq!(q.len(), 2);
    assert!(!(q.contains(&"tall".into()) && q.contains(&"short".into())));
    assert!(!d.name.is_empty() && d.name != "Calan");
    assert_eq!(d.folder, "People");
    // The same seed gives the same note.
    let mut again = Generator::new(&g, &ops, Rng::new(7));
    assert_eq!(again.draft(&req).unwrap().name, d.name);
    drop(gen_);
    drop(again);
    let mut ops = ops;
    let rel = pipeline::Stager::stage(&mut ops, &d, &d.name.clone()).unwrap();
    assert!(rel.starts_with("People/"));
    assert!(ops.plan().errors_after == 0);
}

#[test]
fn pickers_depend_on_each_other() {
    let root = vault("deps");
    let w = |rel: &str, text: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    // Fields are read in dependency order, whatever order they're written in.
    w(
        ".lorewright/generators/elder.toml",
        r#"makes = ["character"]
context = false
[fields]
status = { on = "{_band}", cases = { old = { value = "elder" }, young = { value = "child" } } }
_band = { on = "{_age}", cases = { ">59" = { value = "old" }, "<16" = { value = "young" } }, else = { value = "adult" } }
_age = { range = [60, 80] }
qualities = { list = "qualities", n = 1, chance = 0.0, gap = "no qualities for {_band} folk" }
name = { value = "Old Ves" }
"#,
    );
    w(
        ".lorewright/pipelines/kin.toml",
        "[[stage]]\nid = \"head\"\ngenerator = \"elder\"\n[[stage]]\nid = \"heir\"\ngenerator = \"elder\"\nfrom = \"head\"\nchance = 0.0\n",
    );
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Gens::load(&root).unwrap();
    let ops = Ops::new(&v, Some(&s), "t");
    let mut gen_ = Generator::new(&g, &ops, Rng::new(5));
    let req = Request {
        generator: "elder",
        from: None,
        set: vec![],
        name: None,
        folder: None,
        at: None,
        rolls: Default::default(),
        limits: Default::default(),
        surnames: Default::default(),
        adds: false,
    };
    let d = gen_.draft(&req).unwrap();
    assert_eq!(d.get("status").unwrap(), &vec!["elder".to_string()]);
    assert!(d.get("qualities").is_none_or(|q| q.is_empty()));
    assert!(
        d.gaps.iter().any(|x| x.contains("no qualities for old folk")),
        "{:?}",
        d.gaps
    );
    drop(gen_);
    // `_` fields steer the draft but are never written.
    let mut ops = ops;
    let rel = pipeline::Stager::stage(&mut ops, &d, "Old Ves").unwrap();
    let plan = ops.plan();
    let text = plan
        .edits
        .iter()
        .find(|c| c.rel == rel)
        .and_then(|c| c.after.clone())
        .unwrap_or_default();
    assert!(!text.contains("_age") && !text.contains("_band"), "{text}");
    // A stage whose chance fails is skipped.
    let reg = rules::Registry::new(Gens::load(&root).unwrap());
    let mut ops = Ops::new(&v, Some(&s), "t");
    let out = pipeline::run(
        &reg,
        &mut ops,
        &pipeline::Request {
            run: "kin".into(),
            seed: 1,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(out.drafts.len(), 1);
}

#[test]
fn names_never_echo() {
    // Two names that share a first word aren't alike for that.
    let shops = ["the grey stone".to_string()];
    assert!(!names::echoes_with("The Quiet Stone", &shops, false));
    assert!(names::echoes_with("The Gray Stone", &shops, false));
    // Nor is a place whose name starts with "the" an echo of everything that happened there.
    let places = ["theravia".to_string()];
    assert!(!names::echoes_with("The Siege of Theravia", &places, false));
    assert!(names::echoes_with("Theravja", &places, false));
    let existing = vec!["calix".to_string(), "aldric vane".to_string()];
    assert!(echoes("Calix", &existing));
    assert!(echoes("Calex", &existing));
    assert!(echoes("Aldrik Moor", &existing));
    assert!(!echoes("Vesorra", &existing));
}

#[test]
fn rejects_starts_it_cant_use() {
    let root = vault("starts");
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Gens::load(&root).unwrap();
    let ops = Ops::new(&v, Some(&s), "t");
    let mut gen_ = Generator::new(&g, &ops, Rng::new(1));
    let req = Request {
        generator: "npc",
        from: Some("Empire"),
        set: vec![],
        name: None,
        folder: None,
        at: None,
        rolls: Default::default(),
        limits: Default::default(),
        surnames: Default::default(),
        adds: false,
    };
    assert!(gen_.draft(&req).is_err());
    // A bare trait works with no preset, and only fills what has a rule.
    let req = Request {
        generator: "character",
        from: None,
        set: vec![],
        name: Some("Ada".into()),
        folder: None,
        at: None,
        rolls: Default::default(),
        limits: Default::default(),
        surnames: Default::default(),
        adds: false,
    };
    let d = gen_.draft(&req).unwrap();
    assert_eq!(d.get("importance").unwrap(), &vec!["minor".to_string()]);
    assert!(d.get("race").is_none());
}

#[test]
fn a_village_pipeline_pins_rerolls_and_fixes() {
    let root = vault("pipe");
    let w = |rel: &str, text: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w(
        ".lorewright/generators/village.toml",
        "makes = [\"settlement\"]\n[from.region]\nprovince = \"it\"\n[fields]\nname = { names = \"lowland\", kind = \"person\" }\n",
    );
    w(
        ".lorewright/pipelines/hamlet.toml",
        "[[stage]]\nid = \"village\"\ngenerator = \"village\"\n[[stage]]\nid = \"folk\"\ngenerator = \"npc\"\nfrom = \"village\"\nn = 2\noptional = true\n[[stage]]\nid = \"feud\"\nties = \"rivals\"\namong = \"folk\"\nn = 1\n",
    );
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let reg = rules::Registry::new(Gens::load(&root).unwrap());
    let req = pipeline::Request {
        run: "hamlet".into(),
        from: Some("Greyvale".into()),
        seed: 3,
        ..Default::default()
    };
    let go = |r: &pipeline::Request| {
        let mut ops = Ops::new(&v, Some(&s), "t");
        pipeline::run(&reg, &mut ops, r).unwrap()
    };
    let a = go(&req);
    assert_eq!(a.drafts.len(), 3);
    let village = a.drafts[0].draft.name.clone();
    assert_eq!(
        a.drafts[0].draft.get("province").unwrap(),
        &vec!["[[Greyvale]]".to_string()]
    );
    // The folk live in the new village.
    for m in &a.drafts[1..] {
        assert_eq!(m.draft.get("location").unwrap(), &vec![format!("[[{village}]]")]);
    }
    assert_eq!(go(&req), a, "same request, same drafts");
    // The ties stage made the two folk rivals, both ways.
    let (f0, f1) = (&a.drafts[1], &a.drafts[2]);
    assert_eq!(
        f0.draft.get("rivals"),
        Some(&vec![format!("[[{}]]", f1.staged_as)])
    );
    assert_eq!(
        f1.draft.get("rivals"),
        Some(&vec![format!("[[{}]]", f0.staged_as)])
    );
    // Reroll one person: the rest stay.
    let mut r = req.clone();
    let mut changed = false;
    for _ in 0..5 {
        r = pipeline::reroll(&r, "village.0/folk.1");
        let b = go(&r);
        assert_eq!(b.drafts[0], a.drafts[0]);
        // folk.0 stays itself; only its tie to the rerolled folk.1 follows the new name.
        let same = |m: &pipeline::Made| {
            let mut d = m.draft.clone();
            d.fields.retain(|(k, _)| k != "rivals");
            d
        };
        assert_eq!(same(&b.drafts[1]), same(&a.drafts[1]));
        changed |= b.drafts[2] != a.drafts[2];
    }
    assert!(changed, "a reroll changes the draft");
    // Off switches a stage off.
    let mut off = req.clone();
    off.off.push("folk".into());
    assert_eq!(go(&off).drafts.len(), 1);
    // A hand-given name that echoes the vault is a conflict; keep and reroll fix it.
    let pinned = pipeline::pin(&req, "village.0/folk.0", "name", vec!["Odo Vale".into()]);
    let c = go(&pinned);
    assert_eq!(c.drafts[1].draft.name, "Odo Vale");
    assert!(
        c.conflicts.iter().any(|x| x.id == "name-echo:village.0/folk.0"),
        "{:?}",
        c.conflicts
    );
    let kept = go(&reg.fix(&pinned, "name-echo:village.0/folk.0", "keep").unwrap());
    assert!(!kept.conflicts.iter().any(|x| x.rule == "name-echo"));
    let rerolled = go(&reg.fix(&pinned, "name-echo:village.0/folk.0", "reroll").unwrap());
    assert_ne!(rerolled.drafts[1].draft.name, "Odo Vale");
}

#[test]
fn a_field_can_be_chosen_or_rerolled_and_the_rest_stays() {
    let root = vault("choose");
    let w = |rel: &str, text: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w(
        ".lorewright/lists/moods.toml",
        "values = [\"glad\", \"grim\", \"sly\", \"calm\", \"never\"]\n[weights]\ngrim = 3\nnever = 0\n",
    );
    w(
        ".lorewright/lists/moods-old.toml",
        "values = [\"weary\", \"like {its.controlled_by}\"]\n",
    );
    w(
        ".lorewright/generators/smith.toml",
        r#"makes = ["character"]
[from.settlement]
location = "it"
[fields]
mood = { list = "moods+moods-{band}" }
band = { on = "{age}", cases = { ">=60" = "old", _ = "young" } }
age = { range = [16, 80] }
height = { range = [150, 160] }
trade = { table = { smith = 3, miller = 1 } }
ally = { query = "character" }
people = { query = "character", field = "race" }
marks = { pick = ["a scar", "a limp", "a ring"], n = [1, 2] }
luck = { table = ["good", "bad"], chance = 0.0, else = { value = "none" } }
debt = { list = "moods", chance = 0.0 }
home = { copy = "its.province" }
name = { names = "lowland" }
"#,
    );
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    let run = |r: &pipeline::Request| {
        g.run(&mut Ops::new(&v, Some(&s), "t"), r)
            .unwrap()
            .drafts
            .remove(0)
            .draft
    };
    let ask = |r: &pipeline::Request, field: &str| {
        g.choices(&mut Ops::new(&v, Some(&s), "t"), r, "smith.0", field)
            .unwrap()
    };
    let values = |c: &Choices| c.choices.iter().map(|c| c.value.clone()).collect::<Vec<_>>();
    let start = |seed: u64| pipeline::Request {
        run: "smith".into(),
        from: Some("Millford".into()),
        seed,
        ..Default::default()
    };
    let req = pipeline::pin(&start(4), "smith.0", "age", vec!["70".into()]);
    let first = run(&req);
    assert_eq!(first.blank, ["debt"]);
    for not_rolled in ["location", "nothing"] {
        let e = g.reroll_field(&v, Some(&s), &req, "smith.0", not_rolled);
        assert!(e.unwrap_err().contains("no picker fills"));
    }

    // Joined lists with their weights, placeholders filled, and nothing that is never rolled.
    let moods = ask(&req, "mood");
    assert_eq!(
        values(&moods),
        ["glad", "grim", "sly", "calm", "weary", "like [[Empire]]"]
    );
    assert_eq!(moods.choices[1].weight, 3.0);
    assert!(!moods.several && !moods.links);
    assert_eq!(values(&ask(&req, "trade")), ["miller", "smith"]);
    assert_eq!(values(&ask(&req, "band")), ["old"], "the case that fits decides");
    assert_eq!(ask(&req, "age").range, Some([16, 80]));
    assert_eq!(ask(&req, "height").choices.len(), 11);
    assert_eq!(values(&ask(&req, "ally")), ["[[Odo Vane]]"]);
    assert_eq!(values(&ask(&req, "people")), ["[[Dwarf]]"]);
    assert!(ask(&req, "marks").several);
    assert_eq!(values(&ask(&req, "luck")), ["good", "bad", "none"]);
    assert_eq!(
        values(&ask(&req, "debt")),
        ["glad", "grim", "sly", "calm"],
        "one that came out empty"
    );
    assert_eq!(values(&ask(&req, "home")), ["[[Greyvale]]"]);
    assert!(ask(&req, "name").choices.is_empty());
    // With no picker its type says: the notes it links to, or its values.
    let race = ask(&req, "race");
    assert_eq!(values(&race), ["[[Dwarf]]", "[[Human]]"]);
    assert_eq!(race.typed("Human; [[Elf]]"), ["[[Human]]", "[[Elf]]"]);
    assert!(
        g.choices(&mut Ops::new(&v, Some(&s), "t"), &req, "smith.9", "mood")
            .is_err()
    );

    // Whatever is rolled is among the choices.
    for seed in 0..12 {
        let r = start(seed);
        let d = run(&r);
        for f in [
            "mood", "band", "height", "trade", "ally", "people", "marks", "luck", "home",
        ] {
            let all = values(&ask(&r, f));
            for got in d.get(f).unwrap_or_else(|| panic!("{f} is empty")) {
                assert!(all.contains(got), "{f}: {got} is not in {all:?}");
            }
        }
    }

    // Everything but the field itself, and what is picked by it, stays as it was.
    let but = |d: &Draft, gone: &[&str]| {
        let mut d = d.clone();
        d.fields.retain(|(k, _)| !gone.contains(&k.as_str()));
        d
    };
    for field in ["mood", "height", "marks", "luck", "ally"] {
        let chosen = run(&pipeline::pin(&req, "smith.0", field, vec!["x".into()]));
        assert_eq!(chosen.get(field).unwrap(), &["x"]);
        assert_eq!(but(&chosen, &[field]), but(&first, &[field]), "choosing {field}");
        let order = |d: &Draft| d.fields.iter().map(|(f, _)| f.clone()).collect::<Vec<_>>();
        assert_eq!(order(&chosen), order(&first), "it keeps its place");
        let next = g.reroll_field(&v, Some(&s), &req, "smith.0", field).unwrap();
        assert_eq!(
            but(&run(&next), &[field]),
            but(&first, &[field]),
            "rerolling {field}"
        );
    }
    let mood = |r: &pipeline::Request| run(r).get("mood").unwrap()[0].clone();
    let next = g.reroll_field(&v, Some(&s), &req, "smith.0", "mood").unwrap();
    assert_ne!(mood(&next), mood(&req));
    let name = g.reroll_field(&v, Some(&s), &req, "smith.0", "name").unwrap();
    assert_ne!(run(&name).name, first.name);
    assert_eq!(but(&run(&name), &[]).fields, first.fields);

    // Letting it go gives back what the draft had; a reroll of the draft forgets a field's own reroll.
    let pinned = pipeline::pin(&next, "smith.0", "mood", vec!["sly".into()]);
    assert_eq!(pipeline::unpin(&pinned, "smith.0", "mood"), req);
    let whole = pipeline::reroll(&next, "smith.0");
    assert!(whole.rolls.is_empty() && whole.pins.contains_key("smith.0"));
    // A request saved before fields had seeds of their own still reads, and one without any looks the same.
    let json = serde_json::to_string(&req).unwrap();
    assert!(!json.contains("rolls"));
    assert_eq!(serde_json::from_str::<pipeline::Request>(&json).unwrap(), req);

    // A list on its own.
    let moods = g.list("Moods").unwrap();
    assert_eq!(moods.choices().len(), 5);
    let mut rolled = moods.roll(&mut Rng::new(2), 9);
    rolled.sort();
    assert_eq!(rolled, ["calm", "glad", "grim", "sly"]);
    assert_eq!(
        g.list("qualities").unwrap().roll(&mut Rng::new(2), 9).len(),
        2,
        "one of each axis"
    );
    assert!(
        g.list("tunes")
            .unwrap_err()
            .contains("moods, moods-old, qualities")
    );
}

#[test]
fn a_shop_isnt_repeated_and_prices_its_stock() {
    let root = vault("shop");
    let w = |rel: &str, text: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w(
        ".types/shop.toml",
        "name = \"shop\"\n[fields]\nlocation = { type = \"link\", to = [\"settlement\"] }\nkind = { type = \"text\" }\nstock = { type = \"list<text>\" }\nkeeper = { type = \"link\", to = [\"character\"] }\n",
    );
    w(
        "docs/Shops/The Old Forge.md",
        "---\ncomponents: [shop]\nkind: smithy\nlocation: \"[[Millford]]\"\n---\n",
    );
    w(
        ".lorewright/lists/stock.toml",
        "values = [\"nails, {10-20*} cp\", \"rope, {50} feet, {4*} sp\"]\n",
    );
    w(
        ".lorewright/generators/shop.toml",
        r#"makes = ["shop"]
name = { value = "The New Shop" }
[from.settlement]
location = "it"
[fields]
_have = { query = 'shop && location == "{location}"', field = "kind", n = 9 }
_dear = { value = "3" }
kind = { table = { smithy = 50, bakery = 1 }, not = ["{_have}"] }
stock = { list = "stock", n = 2, times = "{_dear}" }
keeper = { query = "character", not = "[[Odo Vane]]" }
"#,
    );
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Gens::load(&root).unwrap();
    let ops = Ops::new(&v, Some(&s), "t");
    let mut prices = std::collections::BTreeSet::new();
    for seed in 0..30 {
        let req = Request {
            generator: "shop",
            from: Some("Millford"),
            set: vec![],
            name: None,
            folder: None,
            at: None,
            rolls: Default::default(),
            limits: Default::default(),
            surnames: Default::default(),
            adds: false,
        };
        let mut gen_ = Generator::new(&g, &ops, Rng::new(seed));
        let d = gen_.draft(&req).unwrap();
        assert_eq!(d.get("kind").unwrap(), &vec!["bakery".to_string()], "seed {seed}");
        assert!(
            d.get("keeper").is_none_or(|k| k.is_empty()),
            "a note named in `not` is left out"
        );
        let stock = d.get("stock").unwrap();
        assert!(stock.contains(&"rope, 50 feet, 12 sp".to_string()), "{stock:?}");
        let nails = stock.iter().find_map(|x| x.strip_prefix("nails, ")).unwrap();
        let price: u32 = nails.trim_end_matches(" cp").parse().unwrap();
        assert!((30..=60).contains(&price) && price.is_multiple_of(3), "{nails}");
        prices.insert(price);
    }
    assert!(prices.len() > 3, "the dice are rolled each time");
}

#[test]
fn entries_by_group_and_price() {
    let root = vault("costs");
    let w = |rel: &str, text: &str| std::fs::write(root.join(rel), text).unwrap();
    w(
        ".types/shop.toml",
        "name = \"shop\"\n[fields]\nbest = { type = \"text\" }\nstock = { type = \"list<text>\" }\n",
    );
    w(
        ".lorewright/lists/goods.toml",
        r#"values = ["lamp", "rope", "saddle", "bridle", "cart"]
[groups]
dear = ["saddle", "cart"]
cheap = ["rope", "lamp", "bridle"]
riding = ["saddle", "bridle"]
[costs]
dear = 50
cheap = 4
cart = 90
"#,
    );
    w(
        ".lorewright/generators/shop.toml",
        r#"makes = ["shop"]
context = false
name = { value = "The New Shop" }
[fields]
_purse = "70"
best = { list = "goods", within = ["{nothing}", "riding|carting"], costs = ["{_purse} / 2", "{_purse}"] }
_paid = { cost = "goods", of = "{best}" }
_spare = { list = "goods", within = "cheap", costs = [1, "{_purse} - {_paid}"], not = "bridle" }
_each = { cost = "goods", of = "{_spare}" }
_left = { range = ["{_purse} - {_paid}", "{_purse} - {_paid}"] }
_n = { range = ["{_left} / {_each}", "{_left} / {_each}"] }
_none = { list = "goods", costs = ["{nothing}", 50] }
stock = { value = ["{_n} {_spare}", "{_none}"] }
"#,
    );
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Gens::load(&root).unwrap();
    assert_eq!(g.check("shop", Some(&s)), Vec::<String>::new());
    let ops = Ops::new(&v, Some(&s), "t");
    for seed in 0..20 {
        let req = Request {
            generator: "shop",
            from: None,
            set: vec![],
            name: None,
            folder: None,
            at: None,
            rolls: Default::default(),
            limits: Default::default(),
            surnames: Default::default(),
            adds: false,
        };
        let mut gen_ = Generator::new(&g, &ops, Rng::new(seed));
        let d = gen_.draft(&req).unwrap();
        assert_eq!(
            d.get("best").unwrap(),
            &["saddle"],
            "the only riding goods at 35 to 70"
        );
        assert_eq!(
            d.get("_paid").unwrap(),
            &["50"],
            "a group's price is its members'"
        );
        let stock = &d.get("stock").unwrap()[0];
        assert!(["5 rope", "5 lamp"].contains(&stock.as_str()), "{stock}");
        assert!(d.get("_none").is_none(), "a price left blank finds nothing");
        let offered = gen_.choices(&req, &d, "_spare").unwrap().choices;
        assert_eq!(offered.len(), 2, "choosing by hand offers the same: {offered:?}");
    }
    let goods = &g.lists["goods"];
    assert_eq!(goods.cost("cart"), Some(90), "its own price comes first");
}

#[test]
fn a_draft_never_takes_a_place_unasked() {
    let root = vault("replaces");
    let w = |rel: &str, text: &str| {
        std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
        std::fs::write(root.join(rel), text).unwrap();
    };
    w(
        ".types/character.toml",
        "name = \"character\"\n[fields]\nspouse = { type = \"link\", to = [\"character\"] }\nfriends = { type = \"list<link>\", to = [\"character\"] }\n[relations]\nspouse = { inverse = \"character.spouse\" }\nfriends = { inverse = \"character.friends\" }\n",
    );
    w(
        ".lorewright/generators/partner.toml",
        "makes = [\"character\"]\ncontext = false\n[from.character]\nspouse = \"it\"\nfriends = \"it\"\n[fields]\nname = { value = \"Zuri\" }\n",
    );
    let who = |name: &str, spouse: &str| {
        let text = format!("---\ncomponents: [character]\nspouse: {spouse}\nfriends: [\"[[Una]]\"]\n---\n");
        w(&format!("docs/People/{name}.md"), &text);
    };
    who("Bram", "\"[[Una]]\"");
    who("Una", "\"[[Bram]]\"");
    who("Odo Vane", "''");
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    let run = |r: &pipeline::Request| g.run(&mut Ops::new(&v, Some(&s), "t"), r).unwrap().conflicts;
    let start = |from: &str| pipeline::Request {
        run: "partner".into(),
        from: Some(from.into()),
        ..Default::default()
    };
    // Odo has room for a spouse, and a list always has room for one more.
    assert_eq!(run(&start("Odo Vane")), []);
    let found = run(&start("Bram"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].id, "replaces:partner.0.spouse.Bram");
    assert_eq!(found[0].message, "Zuri would replace Una as spouse of Bram");
    assert!(found[0].refusal().is_some(), "it can't be written like this");
    // Allowed for Bram, it is allowed for nobody else.
    let mut allowed = g.fix(&start("Bram"), &found[0].id, "replace").unwrap();
    assert_eq!(run(&allowed), []);
    allowed.from = Some("Una".into());
    assert_eq!(run(&allowed).len(), 1);
}

/// A village of three: Bram and Una, married, with Bram its reeve; and Odo, who lives elsewhere.
fn peopled(name: &str) -> std::path::PathBuf {
    let root = vault(name);
    std::fs::remove_file(root.join(".lorewright/generators/npc.toml")).unwrap();
    let w = |rel: &str, text: &str| {
        std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
        std::fs::write(root.join(rel), text).unwrap();
    };
    w(
        ".types/character.toml",
        r#"name = "character"
[fields]
location = { type = "link", to = ["settlement"] }
spouse = { type = "link", to = ["character"] }
parents = { type = "list<link>", to = ["character"] }
children = { type = "list<link>", to = ["character"] }
rivals = { type = "list<link>", to = ["character"] }
role = { type = "text" }
mood = { type = "text" }
age = { type = "number" }
[relations]
spouse = { inverse = "character.spouse" }
parents = { inverse = "character.children" }
rivals = { inverse = "character.rivals" }
"#,
    );
    let who = |name: &str, more: &str| {
        w(
            &format!("docs/People/{name}.md"),
            &format!("---\ncomponents: [character]\n{more}---\n"),
        );
    };
    who(
        "Bram",
        "location: \"[[Millford]]\"\nspouse: \"[[Una]]\"\nrole: head\nage: 30\n",
    );
    who(
        "Una",
        "location: \"[[Millford]]\"\nspouse: \"[[Bram]]\"\nage: 31\n",
    );
    who("Odo Vane", "location: \"[[Farhold]]\"\nmood: grim\nage: 12\n");
    w("docs/Cities/Farhold.md", "---\ncomponents: [settlement]\n---\n");
    w(
        ".lorewright/generators/village.toml",
        "makes = [\"settlement\"]\n[from.region]\nprovince = \"it\"\n[fields]\nname = { names = \"lowland\", kind = \"person\" }\n",
    );
    w(
        ".lorewright/generators/person.toml",
        "makes = [\"character\"]\ncontext = false\n[from.settlement]\nlocation = \"it\"\n[fields]\nmood = { value = \"glad\" }\nname = { names = \"lowland\", kind = \"person\" }\n",
    );
    for (kind, field) in [("partner", "spouse"), ("child", "parents")] {
        w(
            &format!(".lorewright/generators/{kind}.toml"),
            &format!(
                "makes = [\"character\"]\ncontext = false\n[from.character]\n{field} = \"it\"\nlocation = \"its.location\"\n[fields]\nname = {{ names = \"lowland\", kind = \"person\" }}\n"
            ),
        );
    }
    w(
        ".lorewright/pipelines/village.toml",
        r#"[[stage]]
id = "village"
generator = "village"
[[stage]]
id = "reeve"
generator = "person"
from = "village"
existing = 'character && role == head && location == "{it}"'
[[stage]]
id = "folk"
generator = "person"
from = "village"
n = 3
existing = 'character && location == "{it}"'
"#,
    );
    w(
        ".lorewright/pipelines/family.toml",
        "[[stage]]\nid = \"head\"\ngenerator = \"person\"\n[[stage]]\nid = \"partner\"\ngenerator = \"partner\"\nfrom = \"head\"\n[[stage]]\nid = \"children\"\ngenerator = \"child\"\nfrom = \"head\"\nn = 2\n",
    );
    root
}

#[test]
fn a_run_adds_to_what_is_there() {
    let root = peopled("there");
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    assert_eq!(g.check(Some(&s)).unwrap(), Vec::<String>::new());
    let run = |r: &pipeline::Request| g.run(&mut Ops::new(&v, Some(&s), "t"), r).unwrap();
    let keys = |o: &pipeline::Outcome| o.drafts.iter().map(|m| m.key.clone()).collect::<Vec<_>>();
    let start = |run: &str, from: &str| pipeline::Request {
        run: run.into(),
        from: Some(from.into()),
        seed: 2,
        ..Default::default()
    };
    let village = g.catalog().unwrap().into_iter().find(|e| e.id == "village");
    assert_eq!(village.unwrap().starts_from, ["region", "settlement"]);

    // A new village has nobody, though its reeve is made before its folk are counted.
    let new = run(&start("village", "Greyvale"));
    assert_eq!(new.drafts.len(), 5);
    assert!(new.found.is_empty() && new.changes.is_empty());

    // Millford has its reeve, and two of its three folk.
    let again = run(&start("village", "Millford"));
    assert_eq!(keys(&again), ["village.0", "village.0/folk.0"]);
    assert!(again.drafts[0].existing && again.drafts[0].draft.fields.is_empty());
    assert_eq!(again.drafts[1].draft.get("location").unwrap(), &["[[Millford]]"]);
    let found: Vec<_> = again
        .found
        .iter()
        .map(|f| (f.stage.as_str(), f.notes.join(", ")))
        .collect();
    assert_eq!(
        found,
        [("reeve", "Bram".to_string()), ("folk", "Bram, Una".to_string())]
    );
    // Those joined by a field are counted as one.
    let file = root.join(".lorewright/pipelines/village.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("{text}together = [\"spouse\"]\n")).unwrap();
    let pairs = run(&start("village", "Millford"));
    assert_eq!((pairs.drafts.len(), pairs.found[1].notes.len()), (3, 1));
    std::fs::write(&file, text).unwrap();
    // Asked for more, it makes them.
    let mut more = start("village", "Millford");
    more = options::set(&more, "folk", |o| o.count = Some([2, 2]));
    assert_eq!(run(&more).drafts.len(), 3);
    more = options::set(&more, "reeve", |o| o.count = Some([1, 1]));
    assert_eq!(run(&more).drafts.len(), 4);

    // Somebody's family is made round them, and round the spouse they have.
    let family = run(&start("family", "Bram"));
    assert_eq!(
        keys(&family),
        ["head.0", "head.0/children.0", "head.0/children.1"]
    );
    assert_eq!(family.found[0].notes, ["Una"]);
    assert_eq!(family.changes.len(), 1);
    assert_eq!(
        (family.changes[0].note.as_str(), family.changes[0].field.as_str()),
        ("Bram", "children")
    );
    assert_eq!(family.changes[0].now.len(), 2);
    assert_eq!(family.conflicts, []);
    // One run alone was asked for another, and says whose place that takes.
    let second = run(&start("gen:partner", "Bram"));
    assert_eq!(second.drafts.len(), 1);
    assert_eq!(second.conflicts[0].rule, "replaces");
}

#[test]
fn a_stage_that_adds_to_somebody_never_picks_them() {
    let root = peopled("itself");
    let w = |rel: &str, text: &str| std::fs::write(root.join(".lorewright").join(rel), text).unwrap();
    w(
        "generators/feud.toml",
        "makes = [\"character\"]\n[from.character]\nlocation = \"its.location\"\n[fields]\nrivals = { query = 'character && location == \"{location}\"' }\n",
    );
    w(
        "pipelines/folk.toml",
        "[[stage]]\nid = \"folk\"\ngenerator = \"person\"\nn = 2\n[[stage]]\nid = \"feuds\"\ngenerator = \"feud\"\nto = \"folk\"\n",
    );
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    for seed in 0..20 {
        let req = pipeline::Request {
            run: "folk".into(),
            from: Some("Farhold".into()),
            seed,
            ..Default::default()
        };
        let out = Generators::new(&root)
            .run(&mut Ops::new(&v, Some(&s), "t"), &req)
            .unwrap();
        for m in &out.drafts {
            let rival = &m.draft.get("rivals").unwrap()[0];
            assert_ne!(rival, &format!("[[{}]]", m.draft.name), "seed {seed}");
        }
    }
}

#[test]
fn a_note_of_the_vaults_can_fill_a_place() {
    let root = peopled("fill");
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    let run = |r: &pipeline::Request| g.run(&mut Ops::new(&v, Some(&s), "t"), r);
    let req = pipeline::Request {
        run: "village".into(),
        from: Some("Greyvale".into()),
        seed: 2,
        ..Default::default()
    };
    let before = run(&req).unwrap();
    // What was chosen for the draft doesn't follow it into the note.
    let req = pipeline::pin(&req, "village.0/folk.1", "mood", vec!["sly".into()]);
    let used = existing::use_note(&req, "village.0/folk.1", "People/Odo Vane.md");
    let out = run(&used).unwrap();
    let odo = out.drafts.iter().find(|m| m.existing).unwrap();
    assert_eq!(
        (odo.key.as_str(), odo.draft.name.as_str()),
        ("village.0/folk.1", "Odo Vane")
    );
    // He stays where he lives until told to move, and everybody else is as they were.
    assert!(odo.draft.fields.is_empty() && out.changes.is_empty());
    let others = |o: &pipeline::Outcome| {
        let all = o.drafts.iter().filter(|m| m.key != "village.0/folk.1");
        all.cloned().collect::<Vec<_>>()
    };
    assert_eq!(others(&out), others(&before));
    let c = &out.conflicts[0];
    assert_eq!(c.id, "elsewhere:village.0/folk.1.location");
    assert!(c.refusal().is_none() && c.message.starts_with("Odo Vane: location stays Farhold, not "));
    let kept = run(&g.fix(&used, &c.id, "keep").unwrap()).unwrap();
    assert!(kept.conflicts.is_empty() && kept.changes.is_empty());
    // Moved, he goes wherever the village is, whatever a reroll calls it.
    let moved = g.fix(&used, &c.id, "change").unwrap();
    let moved = pipeline::reroll(&moved, "village.0");
    let out = run(&moved).unwrap();
    assert_eq!(out.conflicts, []);
    let home = format!("[[{}]]", out.drafts[0].draft.name);
    let change = &out.changes[0];
    assert_eq!(
        (change.note.as_str(), change.field.as_str()),
        ("Odo Vane", "location")
    );
    assert_eq!(
        (&change.was, &change.now),
        (&vec!["[[Farhold]]".to_string()], &vec![home])
    );

    // Past the end there is room for one more; the wrong kind of note, and the same one twice, are refused.
    let far = existing::use_note(&req, "village.0/folk.5", "Una");
    assert_eq!(run(&far).unwrap().drafts.len(), 8);
    let wrong = existing::use_note(&req, "village.0/folk.0", "Empire");
    assert!(run(&wrong).unwrap_err().contains("has no character trait"));
    let twice = existing::use_note(&used, "village.0/folk.0", "Odo Vane");
    assert!(
        run(&twice)
            .unwrap_err()
            .contains("already used at village.0/folk.0")
    );
    // Taking him out drafts who was there before.
    assert_eq!(
        others(&run(&existing::make_new(&used, "village.0/folk.1")).unwrap()),
        others(&before)
    );

    // A child given to somebody younger is a conflict, as it is between two drafts.
    let mut family = pipeline::Request {
        run: "family".into(),
        from: Some("Odo Vane".into()),
        ..Default::default()
    };
    family = existing::use_note(&family, "head.0/children.0", "Una");
    let out = run(&family).unwrap();
    assert!(
        out.conflicts.iter().any(|c| c.rule == "age-order"),
        "{:?}",
        out.conflicts
    );
}

#[test]
fn a_stage_is_told_what_to_make() {
    let root = peopled("options");
    std::fs::write(
        root.join(".lorewright/generators/person.toml"),
        "makes = [\"character\"]\ncontext = false\n[from.settlement]\nlocation = \"it\"\n[fields]\n\
         age = { range = [10, 80] }\nmood = { table = [\"glad\", \"grim\", \"sly\"], chance = 0.5 }\n\
         role = { on = \"{age}\", cases = { \"<18\" = \"child\", _ = \"farmer\" } }\n\
         name = { names = \"lowland\", kind = \"person\" }\n",
    )
    .unwrap();
    std::fs::write(
        root.join(".lorewright/pipelines/hamlet.toml"),
        "[[stage]]\nid = \"folk\"\ngenerator = \"person\"\nn = 6\nexisting = 'character && location == \"{it}\"'\n\
         [[stage]]\nid = \"feud\"\nties = \"rivals\"\namong = \"folk\"\nn = 1\n",
    )
    .unwrap();
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    let run = |r: &pipeline::Request| g.run(&mut Ops::new(&v, Some(&s), "t"), r).unwrap();
    let get = |o: &pipeline::Outcome, f: &str| -> Vec<String> {
        let made = o.drafts.iter().filter(|m| m.stage == "folk");
        made.map(|m| m.draft.get(f).map(|v| v.join("; ")).unwrap_or_default())
            .collect()
    };
    for seed in 0..8 {
        let req = pipeline::Request {
            run: "hamlet".into(),
            from: Some("Greyvale".into()),
            seed,
            ..Default::default()
        };
        // Greyvale is a region: start from the town that has nobody of its own but Odo.
        let req = pipeline::Request {
            from: Some("Farhold".into()),
            ..req
        };
        let plain = run(&req);
        assert_eq!(get(&plain, "age").len(), 5);

        // A narrower number changes only those outside it, and what follows from them.
        let old = options::limit(&req, "folk", "age", |l| l.range = Some([40, 60]));
        let old = run(&old);
        for (was, now) in get(&plain, "age").iter().zip(get(&old, "age")) {
            let (was, now): (i64, i64) = (was.parse().unwrap(), now.parse().unwrap());
            assert!((40..=60).contains(&now));
            assert!(was == now || !(40..=60).contains(&was));
        }
        assert!(get(&old, "role").iter().all(|r| r == "farmer"));
        assert_eq!(get(&old, "mood"), get(&plain, "mood"));

        // Always, and one of two.
        let glum = options::limit(&req, "folk", "mood", |l| {
            l.chance = Some(1.0);
            l.only = vec!["grim".into(), "sly".into()];
        });
        assert!(get(&run(&glum), "mood").iter().all(|m| m == "grim" || m == "sly"));
        let never = options::limit(&req, "folk", "mood", |l| l.chance = Some(0.0));
        assert!(get(&run(&never), "mood").iter().all(String::is_empty));
        // A value its picker would never give is taken as it is.
        let odd = options::limit(&req, "folk", "role", |l| l.only = vec!["baker".into()]);
        assert!(get(&run(&odd), "role").iter().all(|r| r == "baker"));

        // Who a tie is between: Odo, who lives there, with one of the new ones.
        let feud = options::set(&req, "feud", |o| o.between = vec!["Odo Vane".into()]);
        let out = run(&feud);
        assert_eq!(out.changes.len(), 1);
        assert_eq!(
            (out.changes[0].note.as_str(), out.changes[0].field.as_str()),
            ("Odo Vane", "rivals")
        );
        let both = options::set(&req, "feud", |o| {
            o.between = vec!["folk.0".into(), "folk.1".into()]
        });
        let out = run(&both);
        assert_eq!(
            out.drafts[0].draft.get("rivals").unwrap(),
            &[format!("[[{}]]", out.drafts[1].staged_as)]
        );
        let none = options::set(&req, "folk", |o| o.chance = Some(0.0));
        assert!(get(&run(&none), "age").is_empty());
    }
    // Taking a change back leaves the request as it was.
    let req = pipeline::Request {
        run: "hamlet".into(),
        from: Some("Farhold".into()),
        ..Default::default()
    };
    let there = options::limit(&req, "folk", "age", |l| l.range = Some([40, 60]));
    assert_eq!(options::limit(&there, "folk", "age", |l| l.range = None), req);
    // What can be limited.
    let could = g
        .fields(&mut Ops::new(&v, Some(&s), "t"), &there, "folk")
        .unwrap();
    let said: Vec<_> = (could.iter())
        .map(|c| (c.field.as_str(), c.numbers(), c.chance))
        .collect();
    assert_eq!(
        said,
        [
            ("age", Some([10, 80]), None),
            ("mood", None, Some(0.5)),
            ("role", None, None)
        ]
    );
    let kinds = g.kinds("hamlet", Some(&s)).unwrap();
    let said: Vec<_> = (kinds.iter())
        .map(|k| (k.stage.id.as_str(), k.makes.join(" "), k.people))
        .collect();
    assert_eq!(
        said,
        [("folk", "character".into(), true), ("feud", String::new(), false)]
    );
}

#[test]
fn a_preset_keeps_what_was_told() {
    let root = peopled("presets");
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    let req = pipeline::Request {
        run: "village".into(),
        from: Some("Greyvale".into()),
        seed: 9,
        ..Default::default()
    };
    let told = options::set(&req, "folk", |o| {
        o.count = Some([4, 5]);
        o.between = vec!["village.0/folk.1".into(), "Odo Vane".into()];
    });
    let told = options::limit(&told, "folk", "mood", |l| l.only = vec!["sly".into()]);
    let mut ops = Ops::new(&v, Some(&s), "t");
    for wrong in ["", "a/b", "..", "what?"] {
        assert!(g.save_preset(&mut ops, wrong, &told).is_err(), "{wrong}");
    }
    g.save_preset(&mut ops, "Sly folk", &told).unwrap();
    ops.plan().commit(lorewright_core::tx::Gate::Block, None).unwrap();
    let kept = g.presets().unwrap().remove("Sly folk").unwrap();
    let again = kept.onto(&req);
    let folk = &again.options["folk"];
    assert_eq!((folk.count, folk.changes()), (Some([4, 5]), 3));
    // A key is a place in one draft: another run has others there.
    assert_eq!(folk.between, ["Odo Vane"]);
    assert_eq!((again.seed, again.from), (req.seed, req.from.clone()));
    assert_eq!(g.check(Some(&s)).unwrap(), Vec::<String>::new());
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let mut ops = Ops::new(&v, Some(&s), "t");
    g.delete_preset(&mut ops, "Sly folk").unwrap();
    ops.plan().commit(lorewright_core::tx::Gate::Block, None).unwrap();
    assert!(g.presets().unwrap().is_empty());
}

#[test]
fn strangers_have_surnames_of_their_own() {
    let root = peopled("surnames");
    std::fs::write(
        root.join(".lorewright/names/folk.toml"),
        "[parts]\na = [\"Ada\", \"Ben\", \"Cass\", \"Dov\", \"Elin\", \"Finn\", \"Gwen\", \"Hob\"]\n\
         family = [\"Vane\", \"Reed\", \"Marsh\", \"Coombe\", \"Ferrow\"]\n[patterns]\nperson = [\"{a} {family}\"]\n",
    )
    .unwrap();
    let file = root.join(".lorewright/generators/person.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("lowland", "folk")).unwrap();
    std::fs::write(
        root.join(".lorewright/pipelines/hamlet.toml"),
        "[[stage]]\nid = \"folk\"\ngenerator = \"person\"\nn = 5\nexisting = 'character && location == \"{it}\"'\n",
    )
    .unwrap();
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    let mut shared = 0;
    for seed in 0..10 {
        let req = pipeline::Request {
            run: "hamlet".into(),
            from: Some("Farhold".into()),
            seed,
            ..Default::default()
        };
        let names = |r: &pipeline::Request| -> Vec<String> {
            let out = g.run(&mut Ops::new(&v, Some(&s), "t"), r).unwrap();
            let last = |m: &pipeline::Made| m.staged_as.rsplit(' ').next().unwrap().to_string();
            let mut all: Vec<String> = out.drafts.iter().map(last).collect();
            all.push("Vane".into());
            all.sort();
            all.dedup();
            all
        };
        // Odo Vane and four new people have the five there are between them.
        assert_eq!(names(&req).len(), 5);
        shared += usize::from(names(&options::set(&req, "folk", |o| o.same_surnames = true)).len() < 5);
    }
    assert!(shared > 0);
}

#[test]
fn a_household_moves_together() {
    let root = peopled("moving");
    let w = |rel: &str, text: &str| {
        std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
        std::fs::write(root.join(rel), text).unwrap();
    };
    let types = root.join(".types/character.toml");
    let text = std::fs::read_to_string(&types).unwrap();
    let text = text.replace(
        "location = { type = \"link\", to = [\"settlement\"] }",
        "location = { type = \"link\", to = [\"settlement\"], place = true }\nregion = { type = \"link\" }\nborn_in = { type = \"link\" }",
    );
    std::fs::write(types, text).unwrap();
    w(
        ".types/landmark.toml",
        "name = \"landmark\"\nplace = true\n[fields]\ninside = { type = \"link\", place = true }\nkeeper = { type = \"link\" }\n",
    );
    w(
        ".types/settlement.toml",
        "name = \"settlement\"\nplace = true\n[fields]\nprovince = { type = \"link\", place = true }\nleaders = { type = \"list<link>\" }\n",
    );
    w(
        ".lorewright/generators/person.toml",
        "makes = [\"character\"]\ncontext = false\n[from.settlement]\nlocation = \"it\"\nregion = \"its.province\"\n[fields]\nname = { names = \"lowland\", kind = \"person\" }\n",
    );
    w("docs/Moor.md", "---\ncomponents: [region]\n---\n");
    w(
        "docs/Cities/Farhold.md",
        "---\ncomponents: [settlement]\nprovince: \"[[Moor]]\"\n---\n",
    );
    w(
        "docs/Cities/Millford.md",
        "---\ncomponents: [settlement]\nprovince: \"[[Greyvale]]\"\nleaders: [\"[[Bram]]\", \"[[Old Joss]]\", \"[[Una]]\"]\n---\n",
    );
    let who = |name: &str, more: &str| {
        w(
            &format!("docs/People/{name}.md"),
            &format!(
                "---\ncomponents: [character]\nlocation: \"[[Millford]]\"\nregion: \"[[Greyvale]]\"\n{more}---\n"
            ),
        );
    };
    who(
        "Bram",
        "spouse: \"[[Una]]\"\nborn_in: \"[[Millford]]\"\nchildren: [\"[[Nell]]\", \"[[Wat]]\"]\nparents: [\"[[Hazel]]\"]\nrivals: [\"[[Old Joss]]\"]\nage: 45\n",
    );
    who("Una", "spouse: \"[[Bram]]\"\nage: 44\n");
    who("Nell", "parents: [\"[[Bram]]\"]\nage: 8\n");
    who("Wat", "parents: [\"[[Bram]]\"]\nage: 24\n");
    who("Hazel", "children: [\"[[Bram]]\"]\nage: 70\n");
    who("Old Joss", "rivals: [\"[[Bram]]\"]\nage: 60\n");
    w(
        "docs/Smithy.md",
        "---\ncomponents: [landmark]\ninside: \"[[Millford]]\"\nkeeper: \"[[Bram]]\"\n---\n",
    );
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    let run = |r: &pipeline::Request| g.run(&mut Ops::new(&v, Some(&s), "t"), r).unwrap();
    let req = pipeline::Request {
        run: "village".into(),
        from: Some("Farhold".into()),
        ..Default::default()
    };
    let req = existing::use_note(&req, "village.0/folk.0", "Bram");
    let stays = run(&req);
    assert!(stays.moves.is_empty() && stays.changes.is_empty());
    let c = &stays.conflicts[0];
    assert_eq!(c.fixers, ["move", "keep"]);

    let moved = g.fix(&req, &c.id, "move").unwrap();
    let out = run(&moved);
    let m = &out.moves[0];
    assert_eq!((m.from.as_str(), m.to.as_str()), ("Millford", "Farhold"));
    let said = |all: &[moving::Relative]| -> Vec<(String, bool)> {
        all.iter().map(|r| (r.note.clone(), r.moves)).collect()
    };
    let yes = |n: &str| (n.to_string(), true);
    assert_eq!(said(&m.household), [yes("Una"), yes("Nell"), yes("Hazel")]);
    assert_eq!(said(&m.family), [("Wat".to_string(), false)]);
    let left: Vec<_> = m.left.iter().map(|l| (l.id.as_str(), l.fate.clone())).collect();
    assert_eq!(
        left,
        [
            ("Millford.leaders", moving::Fate::Empty),
            ("Bram.born_in", moving::Fate::Keep),
            ("Smithy.keeper", moving::Fate::Empty)
        ]
    );
    let now = |out: &pipeline::Outcome, note: &str, field: &str| -> Option<Vec<String>> {
        let c = out.changes.iter().find(|c| c.note == note && c.field == field);
        c.map(|c| c.now.clone())
    };
    let one = |n: &str| Some(vec![format!("[[{n}]]")]);
    for n in ["Bram", "Una", "Nell", "Hazel"] {
        assert_eq!(now(&out, n, "location"), one("Farhold"), "{n}");
        assert_eq!(now(&out, n, "region"), one("Moor"), "{n}");
    }
    assert_eq!(now(&out, "Wat", "location"), None);
    assert_eq!(now(&out, "Millford", "leaders"), one("Old Joss"));
    assert_eq!(now(&out, "Smithy", "keeper"), Some(vec![]));
    assert_eq!(now(&out, "Bram", "rivals"), None, "ties are kept");

    // Some of them, with the smithy for the son who stays.
    let id = &m.id;
    assert_eq!(m.left[2].heirs, ["Wat"]);
    let some = moving::with(&moved, id, vec!["Nell".into()]);
    let some = moving::leave(&some, id, "Smithy.keeper", moving::Fate::Give("Wat".into()));
    let some = moving::leave(&some, id, "Millford.leaders", moving::Fate::Keep);
    let out = run(&some);
    assert_eq!(now(&out, "Una", "location"), None);
    assert_eq!(now(&out, "Nell", "location"), one("Farhold"));
    assert_eq!(now(&out, "Smithy", "keeper"), one("Wat"));
    assert_eq!(now(&out, "Millford", "leaders"), None);
    assert_eq!(moving::stay(&some, id), req);
}

#[test]
fn a_stage_can_add_to_what_was_made() {
    let root = peopled("adds");
    let w = |rel: &str, text: &str| std::fs::write(root.join(rel), text).unwrap();
    let types = std::fs::read_to_string(root.join(".types/character.toml")).unwrap();
    let types = types
        .replace(
            "mood = { type = \"text\" }",
            "mood = { type = \"text\" }\naim = { type = \"text\" }\nagainst = { type = \"list<link>\" }\nopposes = { type = \"list<link>\" }",
        )
        .replace("[relations]", "[relations]\nagainst = { inverse = \"character.opposes\" }");
    w(".types/character.toml", &types);
    w(
        ".lorewright/generators/aim.toml",
        "makes = [\"character\"]\ncontext = false\n[from.character]\nmood = \"cross\"\n[fields]\n\
         against = { query = 'character && location == \"{its.location}\"', n = 1 }\n\
         aim = \"to be rid of {against}\"\n",
    );
    w(
        ".lorewright/pipelines/hamlet.toml",
        "[[stage]]\nid = \"folk\"\ngenerator = \"person\"\nn = 3\n[[stage]]\nid = \"aims\"\ngenerator = \"aim\"\nto = \"folk\"\n",
    );
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    assert_eq!(g.check(Some(&s)).unwrap(), Vec::<String>::new());
    let run = |r: &pipeline::Request| g.run(&mut Ops::new(&v, Some(&s), "t"), r).unwrap();
    let req = pipeline::Request {
        run: "hamlet".into(),
        from: Some("Farhold".into()),
        seed: 5,
        ..Default::default()
    };
    let out = run(&req);
    let field = |o: &pipeline::Outcome, i: usize, f: &str| o.drafts[i].draft.get(f).cloned().unwrap();
    assert_eq!(out.drafts.len(), 3);
    for i in 0..3 {
        // One who lives there, new or not, and never themselves.
        let against = &field(&out, i, "against")[0];
        assert!(!against.contains(&out.drafts[i].staged_as));
        assert_eq!(field(&out, i, "aim"), [format!("to be rid of {against}")]);
        // What the note had already is its own.
        assert_eq!(field(&out, i, "mood"), ["glad"]);
    }
    // Chosen, limited, rerolled and left out like the draft's own.
    let could = |f: &str| {
        let mut ops = Ops::new(&v, Some(&s), "t");
        g.choices(&mut ops, &req, "folk.0", f).unwrap().choices.len()
    };
    assert_eq!((could("against"), could("mood")), (3, 1));
    let odo = pipeline::pin(&req, "folk.0", "against", vec!["[[Odo Vane]]".into()]);
    let out = run(&odo);
    assert_eq!(field(&out, 0, "aim"), ["to be rid of [[Odo Vane]]"]);
    assert!(
        out.changes
            .iter()
            .any(|c| c.note == "Odo Vane" && c.field == "opposes")
    );
    let only = options::limit(&req, "aims", "against", |l| l.only = vec!["Odo Vane".into()]);
    let out = run(&only);
    assert!((0..3).all(|i| field(&out, i, "against") == ["[[Odo Vane]]"]));
    let none = options::set(&req, "aims", |o| o.chance = Some(0.0));
    assert!(run(&none).drafts.iter().all(|m| m.draft.get("aim").is_none()));
    let again = g.reroll_field(&v, Some(&s), &req, "folk.1", "against").unwrap();
    assert_ne!(field(&run(&again), 1, "against"), field(&run(&req), 1, "against"));
}

#[test]
fn a_stage_can_fill_what_a_note_leaves_blank() {
    let root = peopled("blanks");
    let w = |rel: &str, text: &str| std::fs::write(root.join(rel), text).unwrap();
    // Una has no mood; Odo is grim, and stays so. A switch reads the two together, blank or not.
    w(
        ".lorewright/generators/mood.toml",
        "makes = [\"character\"]\ncontext = false\n[from.character]\n[fields]\nmood = \"{role}\"\n\
         role = { on = \"{its.mood}/{it}\", cases = { \"/Una\" = \"weaver\" }, else = \"stranger\" }\nage = \"99\"\n",
    );
    let stages = |fill: &str| {
        let text = format!(
            "[[stage]]\nid = \"who\"\ngenerator = \"person\"\n[[stage]]\nid = \"blanks\"\ngenerator = \"mood\"\nto = \"who\"\n{fill}optional = true\n"
        );
        w(".lorewright/pipelines/who.toml", &text);
    };
    stages("fill = true\n");
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    assert_eq!(g.check(Some(&s)).unwrap(), Vec::<String>::new());
    let run = |r: &pipeline::Request| g.run(&mut Ops::new(&v, Some(&s), "t"), r).unwrap();
    let from = |who: &str| pipeline::Request {
        run: "who".into(),
        from: Some(who.into()),
        ..Default::default()
    };
    let changed = |r: &pipeline::Request| -> Vec<String> {
        let all = run(r).changes;
        all.iter()
            .map(|c| format!("{} {}: {:?} to {:?}", c.note, c.field, c.was, c.now))
            .collect()
    };
    assert_eq!(
        changed(&from("Una")),
        [r#"Una mood: [] to ["weaver"]"#, r#"Una role: [] to ["weaver"]"#]
    );
    assert_eq!(
        changed(&from("Odo Vane")),
        [r#"Odo Vane role: [] to ["stranger"]"#]
    );
    // The draft shows what is filled in, not what the note had.
    let odo = run(&from("Odo Vane")).drafts.remove(0);
    assert!(odo.existing);
    assert_eq!(odo.draft.picked, ["role"]);
    assert!(odo.draft.get("mood").is_none() && odo.draft.get("age").is_none());
    // One given by hand is used, and the stage can be left out.
    let pinned = pipeline::pin(&from("Una"), "who.0", "role", vec!["dyer".into()]);
    assert!(changed(&pinned).contains(&r#"Una mood: [] to ["dyer"]"#.to_string()));
    let mut off = from("Una");
    off.off = vec!["blanks".into()];
    assert!(changed(&off).is_empty());
    // Only a stage that says so touches a note that is there.
    stages("");
    assert!(changed(&from("Una")).is_empty());
}

#[test]
fn a_stage_can_go_by_a_drafts_own_working() {
    let root = vault("working");
    let w = |rel: &str, text: &str| {
        std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
        std::fs::write(root.join(rel), text).unwrap();
    };
    for (one, rich) in [("lord", "yes"), ("beggar", "no")] {
        let text = format!(
            "makes = [\"character\"]\ncontext = false\nname = {{ value = \"The {one}\" }}\n[fields]\n_rich = \"{rich}\"\n"
        );
        w(&format!(".lorewright/generators/{one}.toml"), &text);
        let text = format!(
            "[[stage]]\nid = \"one\"\ngenerator = \"{one}\"\n[[stage]]\nid = \"servant\"\ngenerator = \"servant\"\n\
             from = \"one\"\nwhen = {{ field = \"_rich\", is = \"yes\" }}\n"
        );
        w(&format!(".lorewright/pipelines/{one}s-house.toml"), &text);
    }
    w(
        ".lorewright/generators/servant.toml",
        "makes = [\"character\"]\ncontext = false\nname = { value = \"Servant\" }\n",
    );
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    let made = |run: &str| {
        let req = pipeline::Request {
            run: run.into(),
            ..Default::default()
        };
        g.run(&mut Ops::new(&v, Some(&s), "t"), &req)
            .unwrap()
            .drafts
            .len()
    };
    assert_eq!((made("lords-house"), made("beggars-house")), (2, 1));
}

#[test]
fn what_is_unsettled_can_start_something() {
    let root = peopled("threads");
    let w = |rel: &str, text: &str| {
        std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
        std::fs::write(root.join(rel), text).unwrap();
    };
    w(
        "docs/People/Bram.md",
        "---\ncomponents: [character]\nlocation: \"[[Millford]]\"\nrivals: [\"[[Una]]\", \"[[Odo Vane]]\"]\nmood: sour\n---\n",
    );
    w(
        "docs/People/Una.md",
        "---\ncomponents: [character]\nlocation: \"[[Millford]]\"\nrivals: [\"[[Bram]]\"]\n---\n",
    );
    w(
        ".lorewright/threads/rivals.toml",
        "name = \"Rivals\"\nfrom = [\"settlement\"]\nquery = 'character && location == \"{it}\"'\neach = \"rivals\"\n\
         says = \"{it} and {other} are rivals\"\nrun = \"gen:person\"\nstart_from = \"{its.location}\"\nset = { mood = \"{its.mood}\", rivals = [\"{it}\", \"{other}\"] }\n",
    );
    w(
        ".lorewright/threads/nobody.toml",
        "name = \"No head\"\nfrom = [\"settlement\"]\nquery = 'character && location == \"{it}\" && mood == \"\"'\nsays = \"{it} is out of sorts\"\n",
    );
    let v = lorewright_core::vault::Vault::open(&root).unwrap();
    let s = Schema::load(&root.join(".types")).unwrap();
    let g = Generators::new(&root);
    assert_eq!(g.check(Some(&s)).unwrap(), Vec::<String>::new());
    let ops = Ops::new(&v, Some(&s), "t");
    let found = g.loose(&ops, "Millford").unwrap();
    let says: Vec<&str> = found.iter().map(|l| l.says.as_str()).collect();
    assert_eq!(
        says,
        [
            "Una is out of sorts",
            "Bram and Una are rivals",
            "Bram and Odo Vane are rivals"
        ]
    );
    assert!(found[0].start.is_none());
    let start = found[2].start.as_ref().unwrap();
    assert_eq!(start.from.as_deref(), Some("Millford"));
    let out = g.run(&mut Ops::new(&v, Some(&s), "t"), start).unwrap();
    let d = &out.drafts[0].draft;
    assert_eq!(d.get("location").unwrap(), &["[[Millford]]"]);
    assert_eq!(d.get("rivals").unwrap(), &["[[Bram]]", "[[Odo Vane]]"]);
    assert_eq!(d.get("mood").unwrap(), &["sour"]);
    assert!(g.loose(&ops, "Greyvale").unwrap().is_empty());
}
