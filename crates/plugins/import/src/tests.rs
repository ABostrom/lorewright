use super::*;
use lorewright_core::fm::list_items;
use lorewright_core::{Schema, Vault};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests-fixture")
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

fn opts(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn field<'a>(i: &'a Imported, k: &str) -> &'a [String] {
    &i.fields.iter().find(|(f, _)| f == k).unwrap().1
}

#[test]
fn markdown_reads_a_folder_with_its_frontmatter() {
    let src = folder(
        "md",
        &[
            (
                "People/Aldric Vey.md",
                "---\ncomponents: [character]\nhouse: \"[[House Orien]]\"\nfriends:\n  - \"[[Mara]]\"\n  - \"[[Tobin]]\"\nstatus: draft\n---\nA knight.\n",
            ),
            ("Loose thought.md", "No frontmatter at all.\n"),
            (".obsidian/workspace.md", "not a note"),
            (".trash/Old.md", "gone"),
        ],
    );
    let (_root, v, s) = typed_vault(&[]);
    let options = opts(&[("trait", "settlement")]);
    let cx = ImportCx {
        vault: &v,
        schema: Some(&s),
        source: &src,
        options: &options,
        importer: "markdown",
    };
    let got = import_markdown(&cx).unwrap();
    let names: Vec<&str> = got.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["Loose thought", "Aldric Vey"]);
    let loose = &got[0];
    assert_eq!(loose.traits, ["settlement"], "--opt trait fills in");
    assert_eq!(loose.folder, "");
    assert!(loose.fields.is_empty());
    assert_eq!(loose.body, "No frontmatter at all.\n");
    let a = &got[1];
    assert_eq!(a.traits, ["character"], "its own components win");
    assert_eq!(a.folder, "People");
    assert_eq!(field(a, "house"), ["[[House Orien]]"]);
    assert_eq!(field(a, "friends"), ["[[Mara]]", "[[Tobin]]"]);
    assert_eq!(field(a, "status"), ["draft"]);
    assert!(a.fields.iter().all(|(k, _)| k != "components"));
    assert_eq!(a.body, "A knight.\n");

    // flat: no folders; one file as the source.
    let options = opts(&[("flat", "yes")]);
    let one = src.join("People/Aldric Vey.md");
    let cx = ImportCx {
        vault: &v,
        schema: Some(&s),
        source: &one,
        options: &options,
        importer: "markdown",
    };
    let got = import_markdown(&cx).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].folder, "");
    let _ = std::fs::remove_dir_all(&src);
}

#[test]
fn json_reads_an_export_and_makes_links_again() {
    let doc = serde_json::json!({
        "format": "lorewright-export", "version": 1, "audience": "gm",
        "traits": ["settlement"],
        "notes": [{
            "name": "Greyvale", "path": "Places/Greyvale.md", "traits": ["settlement"],
            "fields": {"province": "Vasir", "leadership": ["Reeve Ammon", "Nobody"], "size": "town", "year": 450, "climate": ""},
            "links": {"province": ["Vasir"], "leadership": ["Reeve Ammon"]},
            "text": "A town under [[Reeve Ammon|the reeve]]."
        }]
    });
    let got = json::from_export(&doc, false).unwrap();
    let g = &got[0];
    assert_eq!(g.name, "Greyvale");
    assert_eq!(g.folder, "Places");
    assert_eq!(g.traits, ["settlement"]);
    assert_eq!(field(g, "province"), ["[[Vasir]]"]);
    assert_eq!(field(g, "leadership"), ["[[Reeve Ammon]]", "Nobody"]);
    assert_eq!(field(g, "size"), ["town"]);
    assert_eq!(field(g, "year"), ["450"]);
    assert!(field(g, "climate").is_empty());
    assert_eq!(g.body, "A town under [[Reeve Ammon|the reeve]].");
    assert_eq!(json::from_export(&doc, true).unwrap()[0].folder, "");
    assert!(json::from_export(&serde_json::json!({"notes": []}), false).is_err());

    // From a folder holding lore.json.
    let dir = folder("json", &[("lore.json", &doc.to_string())]);
    let (_root, v, s) = typed_vault(&[]);
    let options = BTreeMap::new();
    let cx = ImportCx {
        vault: &v,
        schema: Some(&s),
        source: &dir,
        options: &options,
        importer: "json",
    };
    assert_eq!(import_json(&cx).unwrap(), got);
    let _ = std::fs::remove_dir_all(&dir);
}

fn item(name: &str, traits: &[&str], fields: &[(&str, &[&str])], body: &str) -> Imported {
    Imported {
        name: name.into(),
        traits: traits.iter().map(|t| t.to_string()).collect(),
        folder: String::new(),
        fields: fields
            .iter()
            .map(|(k, v)| (k.to_string(), v.iter().map(|x| x.to_string()).collect()))
            .collect(),
        body: body.into(),
    }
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
    let src = folder(
        "dry",
        &[("Hollow.md", "---\ncomponents: [settlement]\n---\nA hollow.\n")],
    );
    let (root, v, s) = typed_vault(&[]);
    let cx = CommandCx {
        root: &root,
        vault: &v,
        schema: Some(&s),
        json: false,
        dry_run: true,
        force: false,
        quiet: false,
        command: "import",
        exit: Default::default(),
    };
    let args = vec!["markdown".to_string(), src.display().to_string()];
    let out = cmd_import(&cx, &args).unwrap();
    assert!(out.contains("+A hollow."), "{out}");
    assert!(out.contains("dry-run: 1 file(s)"), "{out}");
    assert!(!root.join("docs/Hollow.md").exists());
    assert!(cmd_import(&cx, &["nope".into(), src.display().to_string()]).is_err());
    assert!(cmd_import(&cx, &["markdown".into()]).is_err());
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_export_comes_back_with_its_fields() {
    use lorewright_export::{Audience, Selection, to_json};
    let src = Vault::open(&fixture()).unwrap();
    let sel = Selection::new(&src, None, Audience::Gm, None).unwrap();
    let doc = to_json(&sel);

    let (root, v, s) = typed_vault(&[]);
    let items = json::from_export(&doc, false).unwrap();
    let mut ops = Ops::new(&v, Some(&s), "import json");
    let r = stage(&mut ops, &items, false);
    assert_eq!(r.created.len(), src.notes.len());
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    ops.plan().commit(Gate::Warn, None).unwrap();

    let back = Vault::open(&root).unwrap();
    assert_eq!(back.notes.len(), src.notes.len());
    for n in &src.notes {
        let b = back
            .notes
            .iter()
            .find(|b| b.stem == n.stem)
            .unwrap_or_else(|| panic!("{} didn't come back", n.stem));
        assert_eq!(b.rel, n.rel);
        assert_eq!(b.components, n.components);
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
