//! The Code wiki plugin, as its package on a small repository: what it finds, what its commands say
//! and what its panel does. Lorewright's git engine answers what it asks. Needs the `wasm32-wasip2` target; without it these are skipped.

use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;

use lorewright_code_wiki_api::{Everything, STANDING};
use lorewright_core::check::{Cx, Finding};
use lorewright_core::{Schema, Vault};
use lorewright_panel::{Driver, Event, Request};
use lorewright_plugin::contract::{Problem, Seat};
use lorewright_plugin::{CommandCx, Disk, JobCx, Plugin, Plugins, Settings};
use lorewright_plugin_host::{Package, pack};
use lorewright_sync_plugin::REPO;

static PACKAGE: LazyLock<Option<&'static Package>> = LazyLock::new(|| {
    let target = Command::new("rustc")
        .args(["--print", "target-libdir", "--target", "wasm32-wasip2"])
        .output();
    let there = target.is_ok_and(|o| Path::new(String::from_utf8_lossy(&o.stdout).trim()).is_dir());
    if !there && std::env::var_os("CI").is_none() {
        eprintln!("skipped: rustup target add wasm32-wasip2");
        return None;
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let to = repo.join("target/test-packages");
    pack::build(&repo.join("packages/code-wiki"), &to).unwrap();
    Some(Package::load(&to.join("code-wiki"), true).unwrap())
});

fn git(dir: &Path, args: &[&str]) -> String {
    let me = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(me)
        .args(args)
        .output();
    let out = out.unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A game and its wiki, a repository of its own inside it with its pages at the top, as the packaged plugin has them.
struct Desk {
    _tmp: tempfile::TempDir,
    vault: Vault,
    /// The game's two commits, as people write them.
    was: String,
    now: String,
    package: &'static Package,
}

impl Desk {
    fn new() -> Option<Desk> {
        let package = (*PACKAGE)?;
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("game");
        let write = |file: &str, text: &str| {
            let at = game.join(file);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
        };
        for file in [
            "Ball/Ball.cpp",
            "Ball/Ball.h",
            "Turn/Turn.cpp",
            "Loose/Loose.cpp",
            "Loose/a.txt",
        ] {
            write(&format!("Source/{file}"), "a\n");
        }
        write(".gitignore", "wiki/\n");
        let commit = |message: &str| {
            git(&game, &["add", "."]);
            git(&game, &["commit", "-qm", message]);
            git(&game, &["rev-parse", "HEAD"])[..9].to_string()
        };
        git(&game, &["init", "-q", "-b", "main"]);
        let was = commit("One");
        write("Source/Ball/Ball.cpp", "b\n");
        let now = commit("Two");

        let page = |name: &str, covers: &[&str], at: &str| {
            let covers: String = covers.iter().map(|c| format!("  - {c}\n")).collect();
            write(
                &format!("wiki/{name}.md"),
                &format!("---\ncovers:\n{covers}verified_at: {at}\n---\n# {name}\n"),
            );
        };
        page("Ball", &["Source/Ball/**", "Source/Gone/*.cpp  # soon"], &was);
        page("Turn", &["Source/Turn/**"], &now);
        page("Odd", &["\"Source/Turn/*.cpp\""], "deadbeef1");
        write("wiki/.lorewright/repo.toml", "root = \"..\"\n");
        git(&game.join("wiki"), &["init", "-q", "-b", "main"]);
        let vault = Vault::open(&game.join("wiki")).unwrap();
        Some(Desk {
            _tmp: tmp,
            vault,
            was,
            now,
            package,
        })
    }

    /// With Lorewright's reader of repositories to ask, and Git and sync off.
    fn with_sync<T>(&self, f: impl FnOnce() -> T) -> T {
        let plugins = Plugins::new(vec![&REPO]);
        plugins.installed(&Settings::default(), None).with(f)
    }

    fn check(&self) -> Vec<(&'static str, Finding)> {
        let schema = Schema::default();
        let cx = Cx::new(&self.vault, &schema);
        let mut all = Vec::new();
        for rule in self.package.check_rules() {
            let mut found = Vec::new();
            rule.check(&cx, &mut found);
            all.extend(found.into_iter().map(|f| (rule.kind(), f)));
        }
        all
    }

    fn run(&self, command: &str, args: &[&str]) -> Result<String, String> {
        let args: Vec<_> = args.iter().map(|a| a.to_string()).collect();
        let cx = CommandCx::new(&self.vault.root, &self.vault, None, command);
        let all = self.package.commands();
        let command = all.iter().find(|c| c.name == command).unwrap();
        self.with_sync(|| command.call(&cx, &args))
    }

    /// Do the jobs the panel asked for.
    fn work(&self, panel: &mut Driver) {
        for asked in panel.asked() {
            let Request::Start { key, job, json, .. } = asked else {
                panic!("{asked:?}");
            };
            let run = self.package.jobs().into_iter().find(|j| j.name == job);
            let cx = JobCx::new(&self.vault, None, &job, &Disk, &[], &|_, _| true);
            let result = self.with_sync(|| run.unwrap().call(&cx, &json));
            panel.send(Event::done(key, result));
        }
    }
}

#[test]
fn checks_the_wiki_against_its_code() {
    let Some(desk) = Desk::new() else { return };
    let found: Vec<_> = (desk.with_sync(|| desk.check()).into_iter())
        .map(|(kind, f)| format!("{kind}: {}: {}", f.rel, f.message))
        .collect();
    let since = format!("1 covered file changed since {}: Source/Ball/Ball.cpp", desk.was);
    let expected = [
        "covers matches no file: Ball.md: covers `Source/Gone/*.cpp`, which matches no file".to_string(),
        format!("page behind its code: Ball.md: {since}"),
        "verified_at is not a commit: Odd.md: verified_at deadbeef1 is not a commit in the repository".into(),
    ];
    assert_eq!(found, expected);
    // The code moves on while the notes stay as they are.
    let game = desk.vault.root.parent().unwrap();
    std::fs::write(game.join("Source/Turn/Turn.cpp"), "b\n").unwrap();
    git(game, &["commit", "-qam", "Three"]);
    std::fs::create_dir(game.join("Source/Gone")).unwrap();
    std::fs::write(game.join("Source/Gone/Back.cpp"), "a\n").unwrap();
    let kinds: Vec<_> = (desk.with_sync(|| desk.check()).into_iter())
        .map(|(kind, f)| (kind, f.rel))
        .collect();
    let behind = |note: &str| ("page behind its code", note.to_string());
    let odd = ("verified_at is not a commit", "Odd.md".into());
    assert_eq!(kinds, [behind("Ball.md"), behind("Turn.md"), odd]);
    // With nobody to read the repository, or no repository, there is nothing to say.
    assert_eq!(desk.check().len(), 0);
}

#[test]
fn another_plugin_can_ask_how_every_page_stands() {
    let Some(desk) = Desk::new() else { return };
    let mut on = Settings::default();
    on.set(&desk.package.info(), true);
    let plugins = Plugins::new(vec![&REPO, desk.package]);
    plugins.installed(&on, None).with(|| {
        let seat = Seat::new(&desk.vault, None);
        let all = STANDING.ask(&seat, &Everything::default()).unwrap();
        assert!(all.commit.starts_with(&desk.now), "{}", all.commit);
        let said: Vec<_> = (all.pages.iter())
            .map(|p| (p.note.as_str(), p.unknown, p.changed.join(" ")))
            .collect();
        assert_eq!(
            said,
            [
                ("Ball.md", false, "Source/Ball/Ball.cpp".to_string()),
                ("Odd.md", true, String::new()),
                ("Turn.md", false, String::new()),
            ]
        );
    });
    // With nobody to read the repository, it says so.
    let alone = Plugins::new(vec![desk.package as &dyn Plugin]);
    alone.installed(&on, None).with(|| {
        let seat = Seat::new(&desk.vault, None);
        let answer = STANDING.ask(&seat, &Everything::default());
        assert!(matches!(answer, Err(Problem::Failed(_))), "{answer:?}");
    });
}

#[test]
fn answers_on_the_command_line() {
    let Some(desk) = Desk::new() else { return };
    // By its real path, as git gives it: a Mac's folder for passing files is behind a link.
    let game = desk.vault.root.parent().unwrap();
    let game = if cfg!(unix) {
        game.canonicalize().unwrap()
    } else {
        game.to_path_buf()
    };
    let full = format!("{}/Source/Turn/Turn.cpp", game.display());
    assert_eq!(
        desk.run("pages", &["Source\\Ball\\Ball.h", &full, "Source/Loose/Loose.cpp"]),
        Ok("Source/Ball/Ball.h  <- Ball\nSource/Turn/Turn.cpp  <- Odd, Turn\nSource/Loose/Loose.cpp  <- no page".into())
    );
    assert_eq!(
        desk.run("uncovered", &["Source/"]),
        Ok("1 source files no page covers:\nSource/Loose/Loose.cpp".into())
    );
    assert_eq!(
        desk.run("stale", &[]),
        Ok("1 pages behind their code:\nBall (1 files): Source/Ball/Ball.cpp".into())
    );
    let out = desk.run("uncovered", &["../x"]).unwrap_err();
    assert!(out.contains("isn't a folder inside the repository"), "{out}");
}

#[test]
fn a_page_is_marked_as_checked_in_the_panel() {
    let Some(desk) = Desk::new() else { return };
    let mut panel = Driver::open(desk.package.panels()[0].make, desk.vault.clone(), None);
    assert!(panel.shows("Reading the code repository…"));
    desk.work(&mut panel);
    assert!(panel.shows("Outdated (1)") && panel.shows(&format!("1 file changed since {}", desk.was)));
    assert!(panel.shows("Source/Ball/Ball.cpp"));

    panel.set("tab", "uncovered");
    assert!(panel.shows("Not covered (1)"));
    assert_eq!(panel.row_keys("files"), ["file:Source/Loose/Loose.cpp"]);
    panel.set("tab", "behind");

    panel.click("checked:Ball.md");
    let asked = panel.asked();
    let [Request::Change { change, .. }] = &asked[..] else {
        panic!("{asked:?}");
    };
    let after = change.edits[0].after.clone().unwrap();
    // Saved, it is looked at again, and is up to date.
    std::fs::write(desk.vault.root.join("Ball.md"), &after).unwrap();
    let vault = Vault::open(&desk.vault.root).unwrap();
    // The value, not the line: a commit whose short name is all digits is written in quotes.
    let ball = vault.notes.iter().find(|n| n.stem == "Ball").unwrap();
    assert_eq!(ball.value("verified_at"), Some(desk.now.as_str()), "{after}");
    panel.change_vault(vault.clone());
    let desk = Desk { vault, ..desk };
    desk.work(&mut panel);
    assert!(panel.shows("Outdated (0)") && panel.shows("Every page is up to date with its code."));
}

#[test]
fn says_when_there_is_no_repository() {
    let Some(desk) = Desk::new() else { return };
    let alone = tempfile::tempdir().unwrap();
    std::fs::write(alone.path().join("Ball.md"), "---\ncovers: x\n---\n").unwrap();
    let vault = Vault::open(alone.path()).unwrap();
    let desk = Desk { vault, ..desk };
    assert_eq!(desk.with_sync(|| desk.check()).len(), 0);
    let why = desk.run("stale", &[]).unwrap_err();
    assert!(why.contains("isn't in a git repository"), "{why}");
    let mut panel = Driver::open(desk.package.panels()[0].make, desk.vault.clone(), None);
    desk.work(&mut panel);
    assert!(panel.shows(&why));
    panel.click("look");
    assert_eq!(panel.asked().len(), 1);
}

/// A plugin built when `lorewright.repo` was 1.0 asks as it did, and is answered.
#[test]
fn a_plugin_from_before_folders_is_answered() {
    use lorewright_plugin::contract::{Function, Seat};
    use lorewright_sync_api::{CHANGED, Differs, FILES, Files, REPO as CONTRACT, Under};

    #[derive(serde::Serialize)]
    struct Commit {
        commit: String,
    }
    #[derive(serde::Serialize)]
    struct Folder {
        folder: String,
    }
    const OLD_CHANGED: Function<Commit, Files> = Function::new(CONTRACT, "1.0", "changed");
    const OLD_FILES: Function<Folder, Files> = Function::new(CONTRACT, "1.0", "files");

    let Some(desk) = Desk::new() else { return };
    let seat = Seat::new(&desk.vault, None);
    let commit = desk.was.clone();
    desk.with_sync(|| {
        let changed = OLD_CHANGED.ask(
            &seat,
            &Commit {
                commit: commit.clone(),
            },
        );
        assert_eq!(changed.unwrap().files, ["Source/Ball/Ball.cpp"]);
        let folder = "Source/Turn".to_string();
        let files = OLD_FILES.ask(&seat, &Folder { folder }).unwrap().files;
        assert_eq!(files, ["Source/Turn/Turn.cpp"]);

        // Asked as it is now, only in the folders named.
        let changed = |folders: &[&str]| {
            let folders = folders.iter().map(|f| f.to_string()).collect();
            let commit = commit.clone();
            CHANGED.ask(&seat, &Differs { commit, folders }).unwrap().files
        };
        assert_eq!(changed(&["Source/Turn"]), [""; 0]);
        assert_eq!(changed(&["Source/Turn", "Source/Ball"]), ["Source/Ball/Ball.cpp"]);
        let ask = Under {
            folder: "Source/Turn".into(),
            folders: vec!["Source/Loose/a.txt".into()],
        };
        let files = FILES.ask(&seat, &ask).unwrap().files;
        assert_eq!(files, ["Source/Loose/a.txt", "Source/Turn/Turn.cpp"]);
    });
}
