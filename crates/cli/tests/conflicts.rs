//! `lorewright sync` and `settle` between two computers, with the git of the machine the test runs on.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WEIR: &str = "---\ncomponents: [place]\n---\nAn old weir.\n";
const NOTE: &str = "---\ncomponents: [place]\n---\n# Millford\n\nThe mill stands by the ford.\n";

struct Two {
    tmp: tempfile::TempDir,
}

impl Two {
    /// Both changed the same words of Millford; one deleted the Weir, which the other changed.
    fn new() -> Two {
        let two = Two {
            tmp: tempfile::tempdir().unwrap(),
        };
        let top = two.tmp.path();
        git(top, &["init", "-q", "--bare", "-b", "main", "hub.git"]);
        two.clone("here");
        two.write("here", "Millford", NOTE);
        two.write("here", "Weir", WEIR);
        std::fs::create_dir(two.at("here").join(".types")).unwrap();
        std::fs::write(two.at("here").join(".types/place.toml"), "name = \"place\"\n").unwrap();
        git(&two.at("here"), &["checkout", "-qb", "main"]);
        two.commit("here");
        git(&two.at("here"), &["push", "-qu", "origin", "main"]);
        two.clone("there");
        two.write("there", "Millford", &NOTE.replace("by the ford", "on the hill"));
        std::fs::remove_file(two.at("there").join("docs/Weir.md")).unwrap();
        two.commit("there");
        git(&two.at("there"), &["push", "-q", "origin", "main"]);
        two.write("here", "Millford", &NOTE.replace("by the ford", "in the wood"));
        two.write("here", "Weir", &WEIR.replace("weir.", "weir, mended."));
        two.commit("here");
        two
    }

    fn at(&self, side: &str) -> PathBuf {
        self.tmp.path().join(side)
    }

    fn clone(&self, side: &str) {
        git(self.tmp.path(), &["clone", "-q", "hub.git", side]);
        for (k, v) in [("user.name", side), ("user.email", "t@example.com")] {
            git(&self.at(side), &["config", k, v]);
        }
    }

    fn write(&self, side: &str, note: &str, text: &str) {
        let docs = self.at(side).join("docs");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join(format!("{note}.md")), text).unwrap();
    }

    fn read(&self, side: &str, note: &str) -> String {
        std::fs::read_to_string(self.at(side).join(format!("docs/{note}.md"))).unwrap()
    }

    fn commit(&self, side: &str) {
        git(&self.at(side), &["add", "-A"]);
        git(&self.at(side), &["commit", "-qm", "Edits"]);
    }

    /// Run it on `side`: what it printed and its exit code.
    fn run(&self, side: &str, args: &[&str]) -> (String, i32) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lorewright"));
        let o = c.arg("--root").arg(self.at(side)).args(args).output().unwrap();
        (said(&o), o.status.code().unwrap())
    }
}

fn said(o: &Output) -> String {
    [&o.stdout, &o.stderr]
        .map(|s| String::from_utf8_lossy(s))
        .concat()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?}: {}", said(&o));
    said(&o)
}

#[test]
fn a_conflict_waits_then_is_settled_and_reaches_the_other_computer() {
    let two = Two::new();
    let (told, code) = two.run("here", &["sync"]);
    assert!(
        told.contains("Millford.md") && told.contains("lorewright settle"),
        "{told}"
    );
    assert_eq!(code, 1, "{told}");
    assert!(two.read("here", "Millford").contains("in the wood"));

    let (told, code) = two.run("here", &["settle"]);
    assert!(
        told.contains("in the wood") && told.contains("on the hill"),
        "{told}"
    );
    assert_eq!(code, 0, "{told}");

    let (told, code) = two.run("here", &["settle", "Millford=both", "Weir=mine"]);
    assert_eq!(code, 0, "{told}");
    let (told, code) = two.run("there", &["sync"]);
    assert_eq!(code, 0, "{told}");
    for side in ["here", "there"] {
        let text = two.read(side, "Millford");
        assert!(
            text.contains("in the wood") && text.contains("on the hill"),
            "{text}"
        );
        assert!(two.read(side, "Weir").contains("weir, mended."));
        assert_eq!(git(&two.at(side), &["status", "--porcelain"]), "");
    }
}

#[test]
fn a_whole_side_can_be_taken() {
    let two = Two::new();
    // Nothing was fetched before: settle asks the remote itself.
    let (told, code) = two.run("here", &["settle", "--theirs"]);
    assert_eq!(code, 0, "{told}");
    assert!(two.read("here", "Millford").contains("on the hill"));
    assert!(!two.at("here").join("docs/Weir.md").exists());
}

#[test]
fn a_field_cant_be_both_and_the_message_says_what_could() {
    let two = Two::new();
    for (side, owner) in [("here", "Ana"), ("there", "Ben")] {
        let text = two.read(side, "Millford");
        two.write(
            side,
            "Millford",
            &text.replacen("---\n# ", &format!("owner: {owner}\n---\n# "), 1),
        );
        two.commit(side);
    }
    git(&two.at("there"), &["push", "-q", "origin", "main"]);
    let (listed, code) = two.run("here", &["settle"]);
    assert!(listed.contains("1. field owner (mine or theirs)"), "{listed}");
    assert_eq!(code, 0, "{listed}");

    let (told, code) = two.run("here", &["settle", "Millford=both", "--mine"]);
    assert_eq!(code, 2, "{told}");
    assert!(told.contains("spot 1 (field owner) holds one value"), "{told}");
    assert!(told.contains("\"Millford=mine,both\""), "{told}");
    let (told, _) = two.run("here", &["settle", "Millford=mine,both,mine", "--mine"]);
    assert!(told.contains("2 spot(s) and got 3 picks"), "{told}");
    let (told, _) = two.run("here", &["settle", "Weir=both", "--mine"]);
    assert!(told.contains("can only be mine or theirs"), "{told}");

    let (told, code) = two.run("here", &["settle", "Millford=mine,both", "--mine"]);
    assert_eq!(code, 0, "{told}");
    let text = two.read("here", "Millford");
    assert!(text.contains("owner: Ana") && !text.contains("Ben"), "{text}");
    assert!(
        text.contains("in the wood") && text.contains("on the hill"),
        "{text}"
    );
}
