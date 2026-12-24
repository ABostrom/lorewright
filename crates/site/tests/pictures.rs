//! Pictures come along to the site, whichever way a note shows them.

use lorewright_core::Vault;
use lorewright_site::{Options, export};

#[test]
fn a_picture_shown_the_markdown_way_is_copied() {
    let dir = tempfile::tempdir().unwrap();
    let put = |rel: &str, text: &str| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    put("images/Old mill.png", "a");
    put("images/Weir.png", "b");
    put("images/Unused.png", "c");
    put(
        "docs/Millford.md",
        "![The mill](../images/Old%20mill.png)\n\n![](/images/Weir.png)\n",
    );
    put("docs/Ashford.md", "![](../images/gone.png)\n");
    let vault = Vault::open(dir.path()).unwrap();
    let out = dir.path().join("site");
    let opts = Options {
        public: true,
        title: "Test".into(),
        repo: None,
        branch: "main".into(),
        thumbnail: None,
        extras: None,
    };
    export(&vault, &out, &opts, Vec::new()).unwrap();
    let mut files: Vec<_> = std::fs::read_dir(out.join("files"))
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(files, ["Old mill.png", "Weir.png"]);
    let site: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("vault.json")).unwrap()).unwrap();
    let mut notes = site["notes"].as_array().unwrap().iter();
    let mill = notes.find(|n| n["n"] == "Millford").unwrap();
    assert_eq!(mill["img"], "files/Old%20mill.png");
    let html = mill["h"].as_str().unwrap();
    assert!(
        html.contains("alt=\"The mill\"") && html.contains("src=\"files/Weir.png\""),
        "{html}"
    );
}
