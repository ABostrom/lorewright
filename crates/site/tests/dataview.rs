//! A Dataview query on the website: answered when the site is built, from what its readers may see.

use lorewright_core::Vault;
use lorewright_site::{Options, export};

fn page(public: bool) -> String {
    let dir = tempfile::tempdir().unwrap();
    let docs = dir.path().join("docs");
    for (rel, text) in [
        (
            "Index.md",
            "# Index\n```dataview\nTABLE age, meets FROM #person\n```\nThis is `= this.file.name`.\n",
        ),
        (
            "Edda.md",
            "---\ntags: [person]\nage: 16\nmeets: \"[[Vex]]\"\n---\n",
        ),
        ("Story/Vex.md", "---\ntags: [person]\nage: 40\n---\n"),
    ] {
        let p = docs.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let vault = Vault::open(dir.path()).unwrap();
    let out = dir.path().join("site");
    let opts = Options {
        public,
        title: "Test".into(),
        repo: None,
        branch: "main".into(),
        thumbnail: None,
        extras: None,
    };
    export(&vault, &out, &opts, Vec::new()).unwrap();
    let site: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("vault.json")).unwrap()).unwrap();
    let notes = site["notes"].as_array().unwrap();
    let index = notes.iter().find(|n| n["n"] == "Index").unwrap();
    index["h"].as_str().unwrap().to_string()
}

#[test]
fn the_page_holds_the_answer() {
    let h = page(false);
    assert!(h.contains("<table>") && h.contains("#/n/Edda"), "{h}");
    assert!(h.contains(">Vex</a></td><td>40</td>"), "{h}");
    assert!(h.contains("This is Index."), "{h}");
}

#[test]
fn a_public_page_never_names_a_hidden_note() {
    let h = page(true);
    assert!(h.contains(">Edda</a></td><td>16</td><td>-</td>"), "{h}");
    assert!(!h.contains("Vex") && !h.contains("40"), "{h}");
}
