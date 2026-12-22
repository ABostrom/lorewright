use lorewright_core::fm::list_items;
use lorewright_core::{Schema, Vault};

use super::*;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests-fixture")
}

/// A fresh temp folder; `files` are (path, text) under it.
fn folder(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("lw-import-{tag}-{}-{k}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (rel, text) in files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

/// A vault with the fixture's traits and these notes under docs/.
fn typed_vault(files: &[(&str, &str)]) -> (PathBuf, Vault, Schema) {
    let docs: Vec<(String, &str)> = files.iter().map(|(r, t)| (format!("docs/{r}"), *t)).collect();
    let docs: Vec<(&str, &str)> = docs.iter().map(|(r, t)| (r.as_str(), *t)).collect();
    let root = folder("vault", &docs);
    std::fs::create_dir_all(root.join("docs")).unwrap();
    let types = root.join(".types");
    std::fs::create_dir_all(&types).unwrap();
    for e in std::fs::read_dir(fixture().join(".types")).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), types.join(e.file_name())).unwrap();
    }
    let v = Vault::open(&root).unwrap();
    let s = Schema::load(&types).unwrap();
    (root, v, s)
}

fn item(name: &str, traits: &[&str], fields: &[(&str, &[&str])], body: &str) -> Imported {
    let mut note = Imported::new(name);
    note.traits = traits.iter().map(|t| t.to_string()).collect();
    note.fields = fields
        .iter()
        .map(|(k, v)| (k.to_string(), v.iter().map(|x| x.to_string()).collect()))
        .collect();
    note.body = body.into();
    note
}

#[test]
fn stage_creates_skips_and_updates() {
    let (root, v, s) = typed_vault(&[(
        "Places/Oldtown.md",
        "---\ncomponents: [settlement]\nsize: village\nupdated: '2020-01-01'\n---\nOld text.\n",
    )]);
    let items = vec![
        item(
            "Newport",
            &["settlement"],
            &[("size", &["town"]), ("province", &["Vale"])],
            "A port.\n",
        ),
        item("Vale", &["region"], &[("settlements", &["[[Newport]]"])], ""),
        item("Oldtown", &["settlement"], &[("size", &["town"])], "New text.\n"),
        item("Newport", &["settlement"], &[], "again"),
        item("Odd", &["no-such-trait"], &[("colour", &["red"])], "Untyped.\n"),
        item("Bad/Name", &[], &[], ""),
    ];

    let mut ops = Ops::new(&v, Some(&s), "import");
    let r = stage(&mut ops, &items, false);
    assert_eq!(r.created, ["Newport", "Vale", "Odd"]);
    assert!(r.updated.is_empty());
    let skipped: Vec<&str> = r.skipped.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(skipped, ["Oldtown", "Newport", "Bad/Name"]);
    let plan = ops.plan();
    let text = |rel: &str| {
        plan.edits
            .iter()
            .find(|e| e.rel == rel)
            .and_then(|e| e.after.clone())
            .unwrap_or_else(|| panic!("no edit for {rel}"))
    };
    // A new settlement goes where settlements live; fields as given, links made links.
    let n = text("Places/Newport.md");
    assert!(n.contains("components: [settlement]"), "{n}");
    assert!(n.contains("size: town"), "{n}");
    assert!(n.contains("province: \"[[Vale]]\""), "{n}");
    assert!(n.ends_with("---\nA port.\n"), "{n}");
    // The region's list as the source has it, and no second copy from a two-way cascade.
    let vale = text("Vale.md");
    assert_eq!(vale.matches("[[Newport]]").count(), 1, "{vale}");
    assert!(
        vale.contains("## Overview"),
        "an empty body keeps the template: {vale}"
    );
    // A trait the vault doesn't know: written by hand.
    assert_eq!(
        text("Odd.md"),
        "---\ncomponents: [no-such-trait]\ncolour: red\n---\nUntyped.\n"
    );
    assert!(plan.edits.iter().all(|e| e.rel != "Places/Oldtown.md"));

    // --update sets the fields and body over the note the vault has, and dates it today.
    let mut ops = Ops::new(&v, Some(&s), "import");
    let r = stage(&mut ops, &items[2..3], true);
    assert_eq!(r.updated, ["Oldtown"]);
    let plan = ops.plan();
    let after = plan.edits[0].after.clone().unwrap();
    assert!(after.contains("size: town"), "{after}");
    assert!(after.ends_with("---\nNew text.\n"), "{after}");
    assert!(after.contains(&lorewright_core::ops::today()), "{after}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn dry_run_writes_nothing() {
    // On this thread only: other tests have plugins of their own.
    let formats = lorewright_plugin::Plugins::new(vec![&lorewright_import::IMPORT]);
    let on = formats.installed(&Default::default(), None).into_snapshot();
    let _on = lorewright_core::snapshot::pin(on.settled());
    let src = folder(
        "dry",
        &[("Hollow.md", "---\ncomponents: [settlement]\n---\nA hollow.\n")],
    );
    let (root, v, s) = typed_vault(&[]);
    let cx = CommandCx::new(&root, &v, Some(&s), "import").dry_run(true);
    let args = vec!["markdown".to_string(), src.display().to_string()];
    let out = run_import(&cx, &args).unwrap();
    assert!(out.contains("+A hollow."), "{out}");
    assert!(out.contains("dry-run: 1 file(s)"), "{out}");
    assert!(!root.join("docs/Hollow.md").exists());
    assert!(run_import(&cx, &["nope".into(), src.display().to_string()]).is_err());
    assert!(run_import(&cx, &["markdown".into()]).is_err());
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_export_comes_back_with_its_fields() {
    use crate::export::{Selection, Trust, to_json};
    let src = Vault::open(&fixture()).unwrap();
    let sel = Selection::new(&src, None, Trust::Full, None).unwrap();
    let doc = to_json(&sel);

    let (root, v, s) = typed_vault(&[]);
    let items = lorewright_import::from_export(&doc, false).unwrap();
    let mut ops = Ops::new(&v, Some(&s), "import json");
    let r = stage(&mut ops, &items, false);
    assert_eq!(r.created.len(), src.notes.len());
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    ops.plan().commit(lorewright_core::Gate::Warn, None).unwrap();

    let back = Vault::open(&root).unwrap();
    assert_eq!(back.notes.len(), src.notes.len());
    for n in &src.notes {
        let b = back
            .notes
            .iter()
            .find(|b| b.stem == n.stem)
            .unwrap_or_else(|| panic!("{} didn't come back", n.stem));
        assert_eq!(b.rel, n.rel);
        assert_eq!(b.traits, n.traits);
        for (k, raw) in &n.meta {
            let got = b.field(k).unwrap_or_else(|| panic!("{}.{k} is gone", n.stem));
            assert_eq!(list_items(got), list_items(raw), "{}.{k}", n.stem);
        }
    }
    let millford = back.notes.iter().find(|n| n.stem == "Millford").unwrap();
    // The export turned the link to a missing note into its words.
    assert_eq!(millford.body.trim(), "Near [[Greyvale]] and Nowhere.");
    let _ = std::fs::remove_dir_all(&root);
}

/// An importer whose notes show two pictures of the source, both called `Edda.png`.
fn with_pictures(_: &ImportCx) -> Result<Vec<Imported>, String> {
    let mut a = item("Edda", &[], &[("portrait", &["Edda.png"])], "![[Edda.png]] x");
    a.pictures = vec![
        Picture::new("a/1.png", "Edda.png"),
        Picture::new("a/none.png", "None.png"),
        Picture::new("a/1.png", "../../Bad.png"),
        Picture::new("a/1.png", "run.exe"),
    ];
    let mut b = item("Other", &[], &[], "![[Edda.png|200]]");
    b.pictures = vec![Picture::new("b/2.png", "Edda.png")];
    Ok(vec![a, b])
}

struct Pictures;
impl lorewright_plugin::Plugin for Pictures {
    fn info(&self) -> lorewright_plugin::Info {
        lorewright_plugin::Info::new("pics", "Pics", "for a test", lorewright_plugin::Kind::Tool)
    }
    fn importers(&self) -> Vec<Importer> {
        vec![Importer::new("pics", "for a test", &with_pictures)]
    }
}

#[test]
fn pictures_go_to_images_and_never_over_another() {
    let formats = lorewright_plugin::Plugins::new(vec![&Pictures]);
    let on = formats.installed(&Default::default(), None).into_snapshot();
    let _on = lorewright_core::snapshot::pin(on.settled());
    let src = folder("pics", &[("a/1.png", "one"), ("b/2.png", "two")]);
    let root = folder("vault", &[("docs/Here.md", "x\n"), ("images/Edda.png", "mine")]);
    let args = ["pics".to_string(), src.display().to_string()];
    let run = |dry: bool, more: &[&str]| {
        let v = Vault::open(&root).unwrap();
        let args: Vec<String> = args
            .iter()
            .cloned()
            .chain(more.iter().map(|m| m.to_string()))
            .collect();
        run_import(&CommandCx::new(&root, &v, None, "import").dry_run(dry), &args).unwrap()
    };
    let text = |rel: &str| std::fs::read_to_string(root.join(rel)).unwrap();

    run(true, &[]);
    assert!(
        !root.join("images/Edda 2.png").exists(),
        "a dry run copies nothing"
    );
    let out = run(false, &[]);
    assert!(out.contains("2 picture(s)"), "{out}");
    assert!(out.contains("skipped None.png"), "{out}");
    assert!(out.contains("skipped run.exe"), "{out}");
    assert_eq!(text("images/Edda.png"), "mine");
    assert_eq!(text("images/Edda 2.png"), "one");
    assert_eq!(text("images/Edda 3.png"), "two");
    assert!(text("docs/Edda.md").contains("portrait: Edda 2.png"));
    assert!(text("docs/Edda.md").contains("![[Edda 2.png]] x"));
    assert!(text("docs/Other.md").contains("![[Edda 3.png|200]]"));

    // Again: the notes are there, and so are their pictures.
    let out = run(false, &["--update"]);
    assert!(!out.contains("picture(s)"), "{out}");
    assert_eq!(std::fs::read_dir(root.join("images")).unwrap().count(), 3);
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&root);
}

/// A World Anvil export through the whole of it: no finding for the checker, and nothing the author
/// alone saw in what the public reads.
#[test]
fn a_world_anvil_export_comes_in_sound_and_keeps_its_secrets() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let formats = lorewright_plugin::Plugins::new(vec![
        &lorewright_import::IMPORT,
        &lorewright_gm_notes::GM_NOTES,
        &lorewright_vault_rules::VAULT_RULES,
    ]);
    let on = formats.installed(&Default::default(), None).into_snapshot();
    let _on = lorewright_core::snapshot::pin(on.settled());
    let root = folder(
        "anvil",
        &[("docs/Home.md", "---\ncomponents: [essay]\n---\nHome.\n")],
    );
    let v = Vault::open(&root).unwrap();
    let s = Schema::load(&here.join("../plugins/rpg-pack/types")).unwrap();
    let source = here.join("../plugins/import/testdata/worldanvil");
    let read = importers().into_iter().find(|i| i.name == "worldanvil").unwrap();
    let items = super::read(&read, &v, Some(&s), &source, &Default::default()).unwrap();
    let mut ops = Ops::new(&v, Some(&s), "import worldanvil");
    let r = stage(&mut ops, &items, false);
    assert_eq!((r.created.len(), r.skipped.len()), (13, 0), "{:?}", r.skipped);
    ops.plan().commit(lorewright_core::Gate::Warn, None).unwrap();

    let back = Vault::open(&root).unwrap();
    let found = lorewright_core::check::check(&back, &s);
    assert!(found.is_empty(), "{found:?}");
    use crate::export::{Selection, Trust, to_json};
    let public = to_json(&Selection::new(&back, None, Trust::Public, None).unwrap()).to_string();
    assert!(public.contains("sea gate"));
    for secret in [
        "drowned bell",
        "is **false**",
        "rewrite this",
        "They know",
        "Draft two",
        "Maybe it sinks",
        "Drowning",
        "She swore",
        "The sea wins",
        "or so Mara says",
        "Old Voss",
        "Tide Lamp",
    ] {
        assert!(!public.contains(secret), "{secret}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_folder_gives_its_trait_to_the_folders_in_it() {
    let source = folder(
        "folders",
        &[
            ("World/People/Edda.md", "She waits.\n"),
            ("World/People/Old/Brann.md", "He waited.\n"),
            ("World/Oldtown.md", "A town.\n"),
            ("World/Sworn.md", "---\ncomponents: [faction]\n---\nA band.\n"),
        ],
    );
    let (_, v, s) = typed_vault(&[]);
    let on_offer = lorewright_plugin::Plugin::importers(&lorewright_import::IMPORT);
    let ask = Ask {
        importer: on_offer.into_iter().find(|i| i.name == "markdown").unwrap(),
        source,
        options: BTreeMap::new(),
        update: false,
    };
    let mut incoming = Incoming::read(&ask, &v, Some(&s)).unwrap();
    let untyped: Vec<_> = incoming.untyped().into_iter().collect();
    let expected = [("World", 1), ("World/People", 1), ("World/People/Old", 1)];
    assert_eq!(untyped, expected.map(|(f, n)| (f.to_string(), n)));

    let chosen = [("", "settlement"), ("World/People", "character")];
    incoming.give_traits(&chosen.map(|(f, t)| (f.to_string(), t.to_string())).into());
    let mut got: Vec<_> = incoming
        .items
        .iter()
        .map(|i| (i.name.as_str(), i.traits.join(",")))
        .collect();
    got.sort();
    let expected = [
        ("Brann", "character"),
        ("Edda", "character"),
        ("Oldtown", "settlement"),
        ("Sworn", "faction"),
    ];
    assert_eq!(got, expected.map(|(n, t)| (n, t.to_string())));
}
