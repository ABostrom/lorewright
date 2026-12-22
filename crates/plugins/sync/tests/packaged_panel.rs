//! Publish as a package, syncing when a round can't go through: a conflict, and no network. Nothing
//! is lost, the panel says why it waits, and the next round finishes the job. Needs the
//! `wasm32-wasip2` target; without it these are skipped.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::LazyLock;

use lorewright_core::Vault;
use lorewright_panel::{Driver, Event, Request};
use lorewright_plugin::{Disk, JobCx, Plugin, Plugins, Settings};
use lorewright_plugin_host::{Package, pack};
use lorewright_sync::live;
use lorewright_sync_api::STATE;
use lorewright_sync_plugin::SYNC;

static PACKAGE: LazyLock<Option<&'static Package>> = LazyLock::new(|| {
    if !target_installed() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: rustup target add wasm32-wasip2");
        return None;
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let to = repo.join("target/test-packages");
    pack::build(&repo.join("packages/publish"), &to).unwrap();
    Some(Package::load(&to.join("publish"), true).unwrap())
});

/// Only a missing target skips: a package that doesn't compile is a failure.
fn target_installed() -> bool {
    Command::new("rustc")
        .args(["--print", "target-libdir", "--target", "wasm32-wasip2"])
        .output()
        .is_ok_and(|o| Path::new(String::from_utf8_lossy(&o.stdout).trim()).is_dir())
}

fn try_git(dir: &Path, args: &[&str]) -> Output {
    let me = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(me)
        .args(args)
        .output()
        .unwrap()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = try_git(dir, args);
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A vault with one note, its remote, somebody else's clone, and the packaged panel open on it.
struct Desk {
    tmp: tempfile::TempDir,
    root: PathBuf,
    panel: Driver,
    package: &'static Package,
}

impl Desk {
    fn new() -> Option<Desk> {
        let package = (*PACKAGE)?;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("vault");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/Kell.md"), "A river.\n").unwrap();
        git(tmp.path(), &["init", "-q", "--bare", "-b", "main", "hub.git"]);
        git(&root, &["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "t"), ("user.email", "t@example.com")] {
            git(&root, &["config", k, v]);
        }
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", "Start"]);
        git(&root, &["remote", "add", "origin", "../hub.git"]);
        git(&root, &["push", "-qu", "origin", "main"]);
        git(tmp.path(), &["clone", "-q", "hub.git", "other"]);
        let vault = Vault::open(&root).unwrap();
        let root = vault.root.clone();
        live::opened(&root);
        live::look(&root, false).unwrap();
        let panel = Driver::open(package.panels()[0].make, vault, None);
        let mut desk = Desk {
            tmp,
            root,
            panel,
            package,
        };
        desk.told();
        desk.panel.asked();
        Some(desk)
    }

    /// The panel hears how things stand, as the app tells it.
    fn told(&mut self) {
        let state = serde_json::to_string(&live::state(&self.root)).unwrap();
        self.panel.share(STATE, Some(state));
    }

    /// Lorewright writes a note.
    fn write(&self, note: &str, text: &str) {
        let file = format!("docs/{note}");
        std::fs::write(self.root.join(&file), text).unwrap();
        live::wrote(&self.root, [file]);
    }

    /// Click Sync now, and give what the panel says of it.
    fn sync(&mut self) -> String {
        self.panel.click("sync");
        assert!(self.panel.shows("Syncing…"));
        let vault = Vault::open(&self.root).unwrap();
        for asked in self.panel.asked() {
            let Request::Start { key, job, json, .. } = asked else {
                continue;
            };
            let run = self.package.jobs().into_iter().find(|j| j.name == job);
            let cx = JobCx {
                vault: &vault,
                schema: None,
                job: &job,
                writer: &Disk,
                picked: &[],
                tell: &|_, _| true,
            };
            let installed = Plugins::new(vec![&SYNC]).installed(&Settings::default(), None);
            let result = installed.with(|| run.unwrap().call(&cx, &json));
            self.told();
            self.panel.send(Event::Done { key, result });
        }
        assert!(!self.panel.shows("Syncing…"));
        let said = self.panel.words().into_iter();
        said.filter(|w| w.starts_with("Last sync")).collect()
    }

    fn commits(&self) -> Vec<String> {
        let log = git(&self.root, &["log", "--format=%s"]);
        log.lines().map(str::to_string).collect()
    }

    fn published(&self) -> String {
        git(&self.tmp.path().join("hub.git"), &["rev-list", "--count", "main"])
    }

    /// Everything is committed, and no merge is half done.
    fn is_tidy(&self) -> bool {
        git(&self.root, &["status", "--porcelain"]).is_empty() && !self.root.join(".git/MERGE_HEAD").exists()
    }
}

#[test]
fn a_conflict_waits_and_loses_nothing() {
    let Some(mut desk) = Desk::new() else { return };
    let other = desk.tmp.path().join("other");
    std::fs::write(other.join("docs/Kell.md"), "A lake.\n").unwrap();
    git(&other, &["commit", "-qam", "Theirs"]);
    git(&other, &["push", "-q"]);

    desk.write("Kell.md", "A brook.\n");
    let said = desk.sync();
    assert!(
        said.contains("docs/Kell.md changed both here and on origin"),
        "{said}"
    );
    assert!(said.contains("not published"), "{said}");
    assert_eq!(desk.commits(), ["Edit Kell", "Start"]);
    assert_eq!(desk.published(), "2", "only theirs");
    let kell = desk.root.join("docs/Kell.md");
    assert_eq!(std::fs::read_to_string(&kell).unwrap(), "A brook.\n");
    assert!(desk.is_tidy());

    // What is written while it waits is kept too.
    desk.write("New.md", "Meanwhile.\n");
    let said = desk.sync();
    assert!(
        said.contains("saved 1 file(s)") && said.contains("not published"),
        "{said}"
    );
    assert_eq!(desk.commits(), ["Edit New", "Edit Kell", "Start"]);
    assert!(desk.is_tidy());

    // Settled by hand, it all goes.
    assert!(
        !try_git(&desk.root, &["merge", "-q", "origin/main"])
            .status
            .success()
    );
    std::fs::write(&kell, "A brook and a lake.\n").unwrap();
    git(&desk.root, &["commit", "-qam", "Settled"]);
    assert_eq!(desk.sync(), "Last sync: published 3.");
    assert_eq!(desk.published(), "5");
}

#[test]
fn with_no_network_it_saves_and_sends_later() {
    let Some(mut desk) = Desk::new() else { return };
    let (hub, away) = (desk.tmp.path().join("hub.git"), desk.tmp.path().join("away.git"));
    std::fs::rename(&hub, &away).unwrap();
    desk.write("Kell.md", "A brook.\n");
    assert_eq!(
        desk.sync(),
        "Last sync: offline: will try again; saved 1 file(s)."
    );
    assert_eq!(desk.commits(), ["Edit Kell", "Start"]);
    assert_eq!(desk.sync(), "Last sync: offline: will try again.");
    assert!(desk.is_tidy());

    std::fs::rename(&away, &hub).unwrap();
    assert_eq!(desk.sync(), "Last sync: published 1.");
    assert_eq!(desk.published(), "2");
}
