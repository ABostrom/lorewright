//! Notes that share a name: each has a page of its own, and a link opens the one it means.

use lorewright_core::Vault;
use lorewright_site::{Options, export};
use serde_json::Value;

fn site(files: &[(&str, &str)], public: bool) -> Value {
    let dir = tempfile::tempdir().unwrap();
    for (rel, text) in files {
        let p = dir.path().join("docs").join(rel);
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
    serde_json::from_str(&std::fs::read_to_string(out.join("vault.json")).unwrap()).unwrap()
}

fn note<'s>(site: &'s Value, path: &str) -> &'s Value {
    let mut notes = site["notes"].as_array().unwrap().iter();
    notes.find(|n| n["p"] == path).unwrap()
}

/// Where the links on a page lead.
fn hrefs(site: &Value, path: &str) -> Vec<String> {
    let html = note(site, path)["h"].as_str().unwrap();
    let after = html.split("href=\"#/n/").skip(1);
    after.map(|s| s.split('"').next().unwrap().to_string()).collect()
}

#[test]
fn each_note_of_a_name_has_its_own_address() {
    let site = site(
        &[
            (
                "README.md",
                "[mill](Mill/README.md) [hill](Hill/README.md#Top) [oak](Hill/Oak.md)",
            ),
            (
                "Hill/README.md",
                "[up](../README.md) [[Mill/README|the mill]] [[Oak]]",
            ),
            ("Hill/Oak.md", "[[README]] `[a](README.md)`"),
            ("Mill/README.md", "[](../Hill/README.md)"),
        ],
        false,
    );
    assert_eq!(note(&site, "README.md")["a"], Value::Null);
    assert_eq!(note(&site, "Hill/Oak.md")["a"], Value::Null);
    assert_eq!(note(&site, "Mill/README.md")["a"], "Mill/README");
    assert_eq!(
        hrefs(&site, "README.md"),
        ["Mill%2FREADME", "Hill%2FREADME", "Oak"]
    );
    assert_eq!(hrefs(&site, "Hill/README.md"), ["README", "Mill%2FREADME", "Oak"]);
    assert_eq!(hrefs(&site, "Hill/Oak.md"), ["README"]);
    assert_eq!(hrefs(&site, "Mill/README.md"), ["Hill%2FREADME"]);
    assert_eq!(site["folder"], "docs/");
}

/// A note the public can't read takes no address from one it can, and isn't given away by one.
#[test]
fn a_hidden_note_takes_no_name() {
    let files = [
        ("Keep.md", "---\npublish: false\n---\n"),
        ("Hill/Keep.md", ""),
        ("Index.md", "[[Hill/Keep]] [k](Keep.md)"),
    ];
    let site = site(&files, true);
    assert_eq!(note(&site, "Hill/Keep.md")["a"], Value::Null);
    assert_eq!(hrefs(&site, "Index.md"), ["Keep"]);
}

/// A page's fields and links go out as data too, so a hidden note's name is left out of them.
#[test]
fn a_public_page_never_names_a_hidden_note() {
    let files = [
        (
            "Mill.md",
            "---\nowner: \"[[Hidden]]\"\nseen_by: [\"[[Hidden]]\", \"[[Oak]]\"]\n---\n\
             [him](Hidden.md) [there](Wrong/Hidden.md) [he][r] %% [[Oak]] %% <!-- Hidden --> `<!-- shown -->`\n\n[r]: Hidden.md\n",
        ),
        ("Ash.md", "%% [[Oak]] %%"),
        ("Oak.md", ""),
        ("Hidden.md", "---\npublish: false\n---\n"),
    ];
    let public = site(&files, true);
    assert!(!public.to_string().contains("Hidden"), "{public}");
    assert_eq!(note(&public, "Mill.md")["fm"], "seen_by: [\"[[Oak]]\"]");
    let page = note(&public, "Mill.md")["h"].as_str().unwrap();
    assert!(page.contains("&lt;!-- shown --&gt;"), "{page}");
    assert_eq!(note(&public, "Ash.md")["o"], serde_json::json!([]));
    let whole = site(&files, false);
    assert!(
        note(&whole, "Mill.md")["fm"]
            .as_str()
            .unwrap()
            .contains("owner: \"[[Hidden]]\"")
    );
}
