//! A whiteboard a published note links to: its cards may be about notes the public can't see.

use lorewright_core::Vault;
use lorewright_site::{Options, export};

/// Whether the site has the board, and the picture linked beside it.
fn has(public: bool) -> (bool, bool) {
    let dir = tempfile::tempdir().unwrap();
    let docs = dir.path().join("docs");
    std::fs::create_dir_all(docs.join("Boards")).unwrap();
    std::fs::write(docs.join("Index.md"), "# Index\n[[Plan.canvas]] ![[Coast.png]]\n").unwrap();
    std::fs::write(docs.join("Boards/Plan.canvas"), "{\"nodes\":[],\"edges\":[]}").unwrap();
    std::fs::write(docs.join("Coast.png"), "a picture").unwrap();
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
    let there = |name: &str| out.join("files").join(name).exists();
    (there("Plan.canvas"), there("Coast.png"))
}

#[test]
fn a_site_leaves_whiteboards_out() {
    assert_eq!(has(true), (false, true));
    assert_eq!(has(false), (false, true));
}
