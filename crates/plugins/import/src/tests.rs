use std::path::{Path, PathBuf};

use lorewright_core::{Schema, Vault};
use lorewright_plugin::{ImportCx, Imported};

use super::*;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests-fixture")
}

/// A fresh temp folder; `files` are (path, text) under it.
pub(crate) fn folder(tag: &str, files: &[(&str, &str)]) -> PathBuf {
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
pub(crate) fn typed_vault(files: &[(&str, &str)]) -> (PathBuf, Vault, Schema) {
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

pub(crate) fn opts(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

pub(crate) fn field<'a>(i: &'a Imported, k: &str) -> &'a [String] {
    &i.fields.iter().find(|(f, _)| f == k).unwrap().1
}

#[test]
fn markdown_reads_a_folder_with_its_frontmatter() {
    let other_app = format!("{}/workspace.md", lorewright_core::vault::OTHER_APP);
    let src = folder(
        "md",
        &[
            (
                "People/Aldric Vey.md",
                "---\ncomponents: [character]\nhouse: \"[[House Orrin]]\"\nfriends:\n  - \"[[Mara]]\"\n  - \"[[Tobin]]\"\nstatus: draft\n---\nA knight.\n",
            ),
            ("Loose thought.md", "No frontmatter at all.\n"),
            (&other_app, "not a note"),
            (".trash/Old.md", "gone"),
        ],
    );
    let (_root, v, s) = typed_vault(&[]);
    let options = opts(&[("trait", "settlement")]);
    let cx = ImportCx::new(&v, Some(&s), &src, &options, "markdown");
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
    assert_eq!(field(a, "house"), ["[[House Orrin]]"]);
    assert_eq!(field(a, "friends"), ["[[Mara]]", "[[Tobin]]"]);
    assert_eq!(field(a, "status"), ["draft"]);
    assert!(a.fields.iter().all(|(k, _)| k != "components"));
    assert_eq!(a.body, "A knight.\n");

    // flat: no folders; one file as the source.
    let options = opts(&[("flat", "yes")]);
    let one = src.join("People/Aldric Vey.md");
    let cx = ImportCx::new(&v, Some(&s), &one, &options, "markdown");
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
            "fields": {"province": "Varne", "leadership": ["Reeve Aldan", "Nobody"], "size": "town", "year": 450, "climate": ""},
            "links": {"province": ["Varne"], "leadership": ["Reeve Aldan"]},
            "text": "A town under [[Reeve Aldan|the reeve]]."
        }]
    });
    let got = json::from_export(&doc, false).unwrap();
    let g = &got[0];
    assert_eq!(g.name, "Greyvale");
    assert_eq!(g.folder, "Places");
    assert_eq!(g.traits, ["settlement"]);
    assert_eq!(field(g, "province"), ["[[Varne]]"]);
    assert_eq!(field(g, "leadership"), ["[[Reeve Aldan]]", "Nobody"]);
    assert_eq!(field(g, "size"), ["town"]);
    assert_eq!(field(g, "year"), ["450"]);
    assert!(field(g, "climate").is_empty());
    assert_eq!(g.body, "A town under [[Reeve Aldan|the reeve]].");
    assert_eq!(json::from_export(&doc, true).unwrap()[0].folder, "");
    assert!(json::from_export(&serde_json::json!({"notes": []}), false).is_err());

    // From a folder holding lore.json.
    let dir = folder("json", &[("lore.json", &doc.to_string())]);
    let (_root, v, s) = typed_vault(&[]);
    let options = BTreeMap::new();
    let cx = ImportCx::new(&v, Some(&s), &dir, &options, "json");
    assert_eq!(import_json(&cx).unwrap(), got);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_links_become_wikilinks_when_asked() {
    let src = folder(
        "links",
        &[
            ("Alpha.md", "[beta](Beta.md), [part](Beta.md#second-part-why)\n"),
            ("Beta.md", "# Beta\n\n## Second part: why?\n"),
        ],
    );
    let read = |o: &[(&str, &str)]| {
        let vault = Vault::empty();
        let options = opts(o);
        import_markdown(&ImportCx::new(&vault, None, &src, &options, "markdown")).unwrap()[0]
            .body
            .clone()
    };
    assert_eq!(read(&[]), "[beta](Beta.md), [part](Beta.md#second-part-why)\n");
    assert_eq!(
        read(&[("wikilinks", "yes")]),
        "[[Beta|beta]], [[Beta#Second part: why?|part]]\n"
    );
}
