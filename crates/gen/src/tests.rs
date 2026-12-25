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
