//! `lorewright fix`: what the checker offers, picked by an agent or a script.

use std::process::{Command, Output};

struct Vault(tempfile::TempDir);

impl Vault {
    fn new() -> Self {
        let v = Vault(tempfile::tempdir().unwrap());
        let town = "name = \"town\"\n[fields.region]\ntype = \"link\"\nto = [\"region\"]\n[relations]\nregion = { inverse = \"region.towns\" }\n";
        let region = "name = \"region\"\n[fields.towns]\ntype = \"list<link>\"\nto = [\"town\"]\n";
        for (rel, text) in [
            (".types/town.toml", town),
            (".types/region.toml", region),
            ("docs/Greyvale.md", "---\ncomponents: [region]\ntowns: []\n---\n"),
            (
                "docs/Millford.md",
                "---\ncomponents: [town]\nregion: \"[[Greyvale]]\"\n---\nBelow [[Ashfrod]].\n",
            ),
            (
                "docs/Ashford.md",
                "---\ncomponents: [town]\n---\nNear [[The Old Weir]].\n",
            ),
        ] {
            let p = v.0.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        v
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lorewright"));
        c.arg("--root").arg(self.0.path()).args(args).output().unwrap()
    }

    fn says(&self, args: &[&str]) -> String {
        let o = self.run(args);
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8(o.stdout).unwrap()
    }

    fn note(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.path().join(format!("docs/{name}.md"))).unwrap_or_default()
    }

    /// The finding of a kind on a note, as `check --json` gives it.
    fn found(&self, kind: &str, note: &str) -> serde_json::Value {
        let o = self.run(&["check", "--json"]);
        let all: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        let list = all["findings"][kind].as_array().cloned().unwrap_or_default();
        let path = format!("{note}.md");
        list.into_iter().find(|f| f["path"] == path.as_str()).unwrap()
    }
}

#[test]
fn the_check_says_what_each_fix_does() {
    let v = Vault::new();
    let f = v.found("broken link (body)", "Millford");
    assert_eq!(f["guess"], true);
    assert_eq!(f["fixers"][0], "link-to");
    assert_eq!(f["fixes"][0]["id"], "link-to");
    assert_eq!(f["fixes"][0]["does"], "Link to Ashford instead");
}

#[test]
fn all_leaves_guesses_alone() {
    let v = Vault::new();
    v.says(&["fix", "--all", "--dry-run"]);
    assert!(
        !v.note("Greyvale").contains("Millford"),
        "a dry run writes nothing"
    );
    v.says(&["fix", "--all"]);
    assert!(v.note("Greyvale").contains("- \"[[Millford]]\""));
    assert!(v.note("Millford").contains("[[Ashfrod]]"), "that one is a guess");
    v.says(&["undo"]);
    assert!(!v.note("Greyvale").contains("Millford"));
}

#[test]
fn a_fix_is_picked_by_name() {
    let v = Vault::new();
    let id = |kind, note| v.found(kind, note)["id"].as_str().unwrap().to_string();
    let typo = id("broken link (body)", "Millford");
    let weir = id("broken link (body)", "Ashford");
    // What kind of note it is, nobody said.
    let o = v.run(&["fix", &format!("{weir}=write-it")]);
    assert!(!o.status.success());
    let why = String::from_utf8_lossy(&o.stderr).to_string();
    assert!(why.contains("write-it:"), "{why}");
    v.says(&[
        "fix",
        &format!("{typo}=link-to"),
        &format!("{weir}=write-it:town"),
    ]);
    assert!(v.note("Millford").contains("Below [[Ashford]]."));
    assert!(v.note("The Old Weir").contains("town"));
    let o = v.run(&["fix", &format!("{typo}=link-to")]);
    assert!(!o.status.success(), "it is mended already");
}
