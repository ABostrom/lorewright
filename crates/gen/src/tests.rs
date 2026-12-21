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
name = { names = "{nothing}|imperial" }
"#,
    );
    w(
        ".lorewright/lists/qualities.toml",
        "[axes]\nheight = [\"tall\", \"short\"]\ntemper = [\"quiet\", \"loud\"]\n",
    );
    w(
        ".lorewright/names/imperial.toml",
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
        "makes = [\"settlement\"]\n[from.region]\nprovince = \"it\"\n[fields]\nname = { names = \"imperial\", kind = \"person\" }\n",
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
