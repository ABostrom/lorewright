//! What the sandbox lets a plugin do and what it doesn't, tried with `test-plugin`. Needs
//! the `wasm32-wasip2` target; without it these are skipped.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use lorewright_core::render::Card;
use lorewright_core::{Vault, visibility};
use lorewright_panel::{Driver, Request};
use lorewright_plugin::contract::{Contract, Function, Problem, Seat};
use lorewright_plugin::{
    Callout, CommandCx, Disk, Hidden, Hides, ImportCx, Info, JobCx, Kind, Picture, Plugin, Plugins, Settings,
    Trust,
};
use lorewright_plugin_host::{Package, pack};

static PACKAGE: LazyLock<Option<&'static Package>> = LazyLock::new(|| {
    if !target_installed() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: rustup target add wasm32-wasip2");
        return None;
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let to = here.join("../../target/test-packages");
    pack::build(&here.join("test-plugin"), &to).unwrap();
    Some(Package::load(&to.join("test-plugin"), true).unwrap())
});

/// Only a missing target skips: a test plugin that doesn't compile is a failure.
fn target_installed() -> bool {
    std::process::Command::new("rustc")
        .args(["--print", "target-libdir", "--target", "wasm32-wasip2"])
        .output()
        .is_ok_and(|o| Path::new(String::from_utf8_lossy(&o.stdout).trim()).is_dir())
}

/// The package, or leave the test.
macro_rules! package {
    () => {
        match *PACKAGE {
            Some(p) => p,
            None => return,
        }
    };
}

const FAR: Function<String, String> = Function::new("native.far", "1.0", "say");
const ECHO: Function<String, String> = Function::new("test-plugin.echo", "1.0", "say");

/// A plugin of Lorewright's own, for the package to talk to.
struct Native;
impl Plugin for Native {
    fn info(&self) -> Info {
        Info::new("native", "Native", "", Kind::Tool)
    }
    fn hides(&self) -> Option<Hides> {
        Some(&|body| {
            let lines = body.split('\n').enumerate();
            let mine = lines.filter(|(_, l)| l.starts_with("GM"));
            mine.map(|(i, _)| Hidden::new(i..i + 1, Trust::Shared)).collect()
        })
    }
    fn callouts(&self) -> Vec<Callout> {
        vec![Callout::new("debt", "Debt", "").card(Card::new("owed", &[]))]
    }
    fn contracts(&self) -> Vec<Contract> {
        vec![Contract::new("native.far", "1.2", "").answer(&FAR, |seat, s| {
            if s == "slowly" {
                std::thread::sleep(Duration::from_secs(1));
            }
            Ok(format!(
                "{s} away{}",
                if seat.dry_run { ", if it did" } else { "" }
            ))
        })]
    }
}
static NATIVE: Native = Native;

fn vault() -> (tempfile::TempDir, Vault) {
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, text: &str| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    write("docs/Edda.md", "Open.\nSECRET she is the heir.");
    write(
        "docs/Hid.md",
        "---\npublish: false\n---\nUnpublished ![[plan.png]].",
    );
    write(
        "docs/Map.md",
        "---\nimage: images/port.png\n---\nOf ![[World.jpg]].",
    );
    for f in ["images/World.jpg", "images/plan.png", "images/port.png"] {
        write(f, "");
    }
    write("maps/world.json", "{}");
    write(".git/config", "password");
    write("private/diary.txt", "mine");
    write(".lorewright/lists/a.toml", "x = 1");
    let v = Vault::open(dir.path()).unwrap();
    (dir, v)
}

fn run_with(p: &Package, v: &Vault, force: bool, words: &[&str]) -> Result<String, String> {
    let words: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    let cx = CommandCx::new(&v.root, v, None, "misbehave").force(force);
    p.commands()[0].call(&cx, &words)
}

fn run(p: &Package, v: &Vault, words: &[&str]) -> Result<String, String> {
    run_with(p, v, false, words)
}

/// With no folder for the notes, those at the top are beside `.git` and the like, which no plugin sees.
#[test]
fn it_changes_a_note_at_the_top_of_a_vault_without_a_docs_folder() {
    let p = package!();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Edda.md"), "---\n# why\nrole: heir\n---\nOpen.").unwrap();
    let v = Vault::open(dir.path()).unwrap();
    assert_eq!(run(p, &v, &["ops"]).unwrap(), "written");
    let now = std::fs::read_to_string(dir.path().join("Edda.md")).unwrap();
    assert!(
        now.starts_with("---\n# why\nrole: heir\n---\n") && now.contains("Hello."),
        "{now}"
    );
}

/// From 2.0.0 on, a package built for one version runs on every later 2.x. So the test plugin as it was
/// built for each release is kept in `kept/<version>/`, and has to go on working.
#[test]
fn packages_built_for_older_versions_still_run() {
    use lorewright_plugin::manifest::API;
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kept");
    for e in std::fs::read_dir(&kept).into_iter().flatten().flatten() {
        println!("{}", e.path().display());
        let p = Package::load(&e.path(), true).unwrap();
        works(p);
        if p.manifest.api != "2.0.0" {
            works_since_2_1(p);
        }
    }
    assert!(
        API.contains('-') || kept.join(API).join("plugin.wasm").is_file(),
        "{API} is a release: keep target/test-packages/test-plugin as {}",
        kept.join(API).display()
    );
    works(package!());
    works_since_2_1(package!());
}

/// What 2.1 added, which a package built for it has to go on finding.
fn works_since_2_1(p: &'static Package) {
    let (dir, v) = vault();
    let all = Plugins::new(vec![p, &NATIVE]);
    let installed = all.installed(&Settings::default(), None);
    installed.with(|| {
        assert_eq!(run(p, &v, &["card", "oath"]).unwrap(), "sworn", "its own callout");
        assert_eq!(
            run(p, &v, &["card", "debt"]).unwrap(),
            "owed",
            "another plugin's callout"
        );
        assert_eq!(run(p, &v, &["card", "note"]).unwrap(), "plain");
        assert_eq!(p.panels()[0].block, "counter");
        let source = dir.path().join("export.txt");
        std::fs::write(&source, "A door.").unwrap();
        let options = Default::default();
        let cx = ImportCx::new(&v, None, &source, &options, "one-note");
        assert_eq!(p.importers()[0].call(&cx).unwrap()[0].pictures.len(), 2);
    });
}

/// Something of each kind of work, both ways across the boundary.
fn works(p: &'static Package) {
    let (dir, v) = vault();
    let all = Plugins::new(vec![p, &NATIVE]);
    all.installed(&Settings::default(), None).with(|| {
        assert!(
            run(p, &v, &["read", "/vault/docs/Edda.md"])
                .unwrap()
                .contains("heir")
        );
        assert_eq!(run(p, &v, &["write", "New.md"]).unwrap().trim(), "written");
        assert!(dir.path().join("docs/New.md").is_file());
        assert_eq!(run(p, &v, &["ask", "far"]).unwrap(), "far away");
        let seat = Seat::new(&v, None);
        assert_eq!(ECHO.ask(&seat, &"hello".into()).unwrap(), "hello");
        assert_eq!(p.hides().unwrap()("open\nSECRET").len(), 1);
        let file = dir.path().join("letter.txt");
        std::fs::write(&file, "come soon").unwrap();
        let picked = std::slice::from_ref(&file);
        let cx = JobCx::new(&v, None, "shout", &Disk, picked, &|_, _| true);
        p.jobs()[0].call(&cx, "{}").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "COME SOON");
        let mut d = Driver::open(p.panels()[0].make, v.clone(), None);
        d.click("add");
        d.open_note("Edda");
        assert!(d.shows("1 so far, Edda open, 0 views"));
        d.asked();
        d.click("note");
        assert!(matches!(d.asked()[..], [Request::Change { .. }]));
    });
}

#[test]
fn a_crash_is_an_error_that_says_why_and_the_next_call_works() {
    let p = package!();
    let (_dir, v) = vault();
    let why = run(p, &v, &["panic"]).unwrap_err();
    assert!(
        why.contains("'test-plugin'") && why.contains("on purpose"),
        "{why}"
    );
    let why = run(p, &v, &["eat"]).unwrap_err();
    assert!(why.contains("crashed"), "{why}");
    assert_eq!(run(p, &v, &["print"]).unwrap(), "done");
    let log = lorewright_plugin_host::take_log();
    assert!(log.contains(&("test-plugin", "said aloud".into())), "{log:?}");
}

#[test]
fn a_check_runs_only_the_rules_it_asks_for() {
    use lorewright_core::check::{self, Level};
    let p = package!();
    let (_dir, v) = vault();
    let found = |fatal: Level| {
        let levels = [("fatal-test".to_string(), fatal)].into();
        check::run(&p.check_rules(), &levels, &v, &Default::default())
    };
    let of = found(Level::Off);
    assert_eq!(of.keys().collect::<Vec<_>>(), [&"quick test"]);
    assert_eq!(of["quick test"].len(), v.notes.len());
    // Asked for, the other one breaks the check of them all.
    let of = found(Level::Error);
    assert_ne!(of["quick test"].len(), v.notes.len(), "{of:?}");
}

#[test]
fn it_sees_the_notes_and_nothing_else() {
    let p = package!();
    let (dir, v) = vault();
    assert!(run(p, &v, &["read", "/vault/docs/Edda.md"]).is_ok());
    assert!(run(p, &v, &["read", "/vault/maps/world.json"]).is_ok());
    let real = dir.path().join("private/diary.txt");
    assert!(run(p, &v, &["read", "/vault/.lorewright/lists/a.toml"]).is_ok());
    for path in [
        "/vault/.git/config",
        "/vault/private/diary.txt",
        "/vault/docs/../.git/config",
        "/etc/passwd",
        "../../etc/passwd",
        real.to_str().unwrap(),
    ] {
        assert!(run(p, &v, &["read", path]).is_err(), "{path}");
    }
    assert!(run(p, &v, &["save", "/vault/docs/Edda.md"]).is_err());
    assert_eq!(run(p, &v, &["save", "/vault/maps/new.json"]).unwrap(), "saved");
    assert!(run(p, &v, &["connect"]).is_err());
    assert_eq!(run(p, &v, &["env"]).unwrap(), "");
}

#[test]
fn its_changes_stay_where_it_may_write() {
    let p = package!();
    let (dir, v) = vault();
    assert!(run(p, &v, &["write", "New.md"]).unwrap().starts_with("written"));
    assert!(
        run(p, &v, &["write", "../maps/a.json"])
            .unwrap()
            .starts_with("written")
    );
    for path in [
        "../.git/hooks/pre-commit",
        "../private/x.txt",
        "../../x.md",
        "run.sh",
    ] {
        let why = run(p, &v, &["write", path]).unwrap_err();
        assert!(why.contains("may not write"), "{why}");
    }
    assert!(!dir.path().join(".git/hooks").exists());
    assert_eq!(run(p, &v, &["ops"]).unwrap(), "written");
    let text = std::fs::read_to_string(dir.path().join("docs/Edda.md")).unwrap();
    assert!(text.contains("Hello."), "{text}");
}

#[test]
fn a_dry_run_leaves_its_folders_alone_too() {
    let p = package!();
    let (dir, v) = vault();
    let cx = CommandCx::new(&v.root, &v, None, "misbehave").dry_run(true);
    let words = ["save", "/vault/maps/world.json"].map(String::from);
    assert!(p.commands()[0].call(&cx, &words).is_err());
    let world = dir.path().join("maps/world.json");
    assert_eq!(std::fs::read_to_string(world).unwrap(), "{}");
}

#[test]
fn it_cannot_invent_history() {
    let p = package!();
    let (_dir, v) = vault();
    for (from, to) in [("Edda.md", "../../../etc/x.md"), ("Nobody.md", "Moved.md")] {
        let why = run(p, &v, &["move", from, to]).unwrap_err();
        assert!(why.contains("its edits don't"), "{why}");
    }
}

#[test]
fn contracts_go_in_out_and_never_round() {
    let p = package!();
    let (_dir, v) = vault();
    let all = Plugins::new(vec![p, &NATIVE]);
    all.installed(&Settings::default(), None).with(|| {
        let seat = |reader| Seat::new(&v, None).reader(reader);
        let say = |reader, what: &str| ECHO.ask(&seat(reader), &what.to_string());
        assert_eq!(say(Trust::Full, "hello").unwrap(), "hello");
        assert_eq!(say(Trust::Full, "far").unwrap(), "far away");
        assert!(matches!(say(Trust::Full, "loop"), Err(Problem::Failed(_))));
        let unsaid = say(Trust::Full, "unsaid").unwrap_err().to_string();
        assert!(
            unsaid.contains("doesn't say that it uses 'native.near'"),
            "{unsaid}"
        );
        // Less trusted readers' vault is cut before it goes in, and there are no files beside it.
        assert!(say(Trust::Full, "notes").unwrap().contains("heir"));
        assert!(say(Trust::Full, "notes").unwrap().contains("Unpublished"));
        assert!(say(Trust::Full, "files").unwrap().contains("private/diary.txt"));
        for reader in [Trust::Shared, Trust::Public] {
            let notes = say(reader, "notes").unwrap();
            assert!(notes.contains("Open.") && notes.contains("World"), "{notes}");
            assert!(
                !notes.contains("heir") && !notes.contains("Unpublished"),
                "{notes}"
            );
            assert_eq!(say(reader, "files").unwrap(), "images/World.jpg images/port.png");
        }
        assert!(say(Trust::Full, "disk").unwrap().starts_with("Ok"));
        assert!(say(Trust::Public, "disk").unwrap().starts_with("Err"));
        assert_eq!(visibility::cut("a\nSECRET b", Trust::Full), "a\nSECRET b");
        assert_eq!(visibility::cut("a\nSECRET b", Trust::Shared), "a");
        assert_eq!(visibility::cut("a\nbreak the hider", Trust::Public), "");
    });
}

#[test]
fn a_job_gets_the_files_picked_for_it() {
    let p = package!();
    let (_dir, v) = vault();
    let outside = tempfile::tempdir().unwrap();
    let file = outside.path().join("letter.txt");
    std::fs::write(&file, "come soon").unwrap();
    std::fs::write(outside.path().join("beside.txt"), "not yours").unwrap();
    let heard = std::cell::Cell::new(0);
    let go = |on: bool| {
        let picked = [PathBuf::from(&file)];
        let tell = |_: &str, _| {
            heard.set(heard.get() + 1);
            on
        };
        let cx = JobCx::new(&v, None, "shout", &Disk, &picked, &tell);
        p.jobs()[0].call(&cx, "{}")
    };
    let done = go(true).unwrap();
    assert_eq!(done.line, format!("{} beside 1", file.display()));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "COME SOON");
    assert_eq!(heard.get(), 3);
    assert_eq!(go(false).unwrap_err(), "cancelled");
    assert_eq!(heard.get(), 4, "it stopped the first time it was told to");
}

#[test]
fn a_panel_keeps_its_state_and_asks_only_for_what_it_may() {
    let p = package!();
    let (_dir, v) = vault();
    let make = p.panels()[0].make;
    let mut d = Driver::open(make, v.clone(), None);
    assert!(d.shows("0 so far, nothing open, 0 views"));
    assert!(matches!(&d.asked()[..], [Request::Say { line, .. }] if line == "started"));
    d.click("add");
    d.open_note("Edda");
    assert!(d.shows("1 so far, Edda open, 0 views"));
    for key in ["page", "program", "hook"] {
        d.click(key);
        let asked = d.asked();
        assert!(
            matches!(asked[..], [Request::Say { error: true, .. }]),
            "{key}: {asked:?}"
        );
    }
    d.click("note");
    assert!(matches!(d.asked()[..], [Request::Change { .. }]));
    let saved = d.panel().save();
    let mut again = Driver::reopen(make, saved, v.clone(), None);
    assert!(again.shows("1 so far"));
    // The two are apart, and one that breaks says why.
    let broke = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| again.click("panic")));
    let why = *broke.unwrap_err().downcast::<String>().unwrap();
    assert!(why.contains("on purpose"), "{why}");
    d.click("add");
    assert!(d.shows("2 so far"));
}

#[test]
fn a_plugin_that_never_ends_is_stopped() {
    let p = package!();
    let (_dir, v) = vault();
    let start = std::time::Instant::now();
    let why =
        lorewright_plugin_host::with_limit(Duration::from_millis(300), || run(p, &v, &["spin"]).unwrap_err());
    assert!(why.contains("stopped"), "{why}");
    assert!(start.elapsed() < Duration::from_secs(30));
}

/// A push that takes a minute mustn't get the panel that asked for it stopped, after the push.
#[test]
fn what_it_asks_of_others_is_not_its_own_time() {
    let p = package!();
    let (_dir, v) = vault();
    let all = Plugins::new(vec![p, &NATIVE]);
    all.installed(&Settings::default(), None).with(|| {
        let ask = |words: &[&str]| {
            lorewright_plugin_host::with_limit(Duration::from_millis(300), || run(p, &v, words))
        };
        assert_eq!(ask(&["ask", "slowly"]).unwrap(), "slowly away");
        assert!(ask(&["ask", "slowly", "spin"]).unwrap_err().contains("stopped"));
    });
}

/// A plugin that cuts a text for readers itself, as handouts do, cuts what every plugin hides.
#[test]
fn it_cuts_what_other_plugins_hide_too() {
    struct Off;
    impl visibility::Hider for Off {
        fn hidden(&self, body: &str) -> Vec<Hidden> {
            NATIVE.hides().unwrap()(&body.replace("OFF", "GM"))
        }
    }
    let p = package!();
    let (_dir, v) = vault();
    let all = Plugins::new(vec![p, &NATIVE]);
    all.installed(&Settings::default(), None).with(|| {
        let cut = |body| run(p, &v, &["cut", body]).unwrap();
        assert_eq!(cut("Open.\nSECRET mine\nGM another's\nOpen."), "Open.\nOpen.|");
        visibility::set_idle(vec![visibility::Idle {
            id: "off",
            name: "Off",
            hider: std::sync::Arc::new(Off),
        }]);
        let said = cut("Open.\nOFF nobody cuts this");
        visibility::set_idle(Vec::new());
        assert_eq!(said, "Open.\nOFF nobody cuts this|off");
    });
}

#[test]
fn a_folder_it_writes_is_made_and_named_as_it_is() {
    let p = package!();
    let (dir, v) = vault();
    let made = dir.path().join("exports");
    // An instance from before the folder was there isn't used again after.
    run(p, &v, &["print"]).unwrap();
    std::fs::remove_dir(&made).unwrap();
    let words = ["export".to_string()];
    let cx = CommandCx::new(&v.root, &v, None, "misbehave").dry_run(true);
    assert!(p.commands()[0].call(&cx, &words).is_err());
    assert!(!made.exists());
    let said = run(p, &v, &["export"]).unwrap();
    assert_eq!(said, format!("wrote {}", made.join("a.txt").display()));
    assert_eq!(std::fs::read_to_string(made.join("a.txt")).unwrap(), "x");
}

#[test]
fn a_dry_run_is_one_for_whoever_it_asks_too() {
    let p = package!();
    let (_dir, v) = vault();
    let all = Plugins::new(vec![p, &NATIVE]);
    all.installed(&Settings::default(), None).with(|| {
        let words = ["ask".to_string(), "far".into()];
        let cx = CommandCx::new(&v.root, &v, None, "misbehave").dry_run(true);
        assert_eq!(p.commands()[0].call(&cx, &words).unwrap(), "far away, if it did");
        // And for a package that is asked.
        let seat = Seat::new(&v, None).dry_run(true);
        assert_eq!(ECHO.ask(&seat, &"far".into()).unwrap(), "far away, if it did");
    });
}

#[test]
fn a_release_comes_compiled_and_says_when_that_code_is_no_use() {
    let p = package!();
    let to = tempfile::tempdir().unwrap();
    for f in ["plugin.toml", "plugin.wasm"] {
        std::fs::copy(p.dir.join(f), to.path().join(f)).unwrap();
    }
    let load = || Package::load(to.path(), true).unwrap();
    load().try_out().unwrap();

    let arch = std::env::consts::ARCH;
    let (here, elsewhere) = match std::env::consts::OS {
        "windows" => ("pc-windows-msvc", "unknown-linux-gnu"),
        "macos" => ("apple-darwin", "pc-windows-msvc"),
        _ => ("unknown-linux-gnu", "pc-windows-msvc"),
    };
    let compile = |system| pack::compile([to.path().into()], &format!("{arch}-{system}")).unwrap();
    compile(here);
    load().try_out().unwrap();

    // Another system's: it runs all the same, from its plugin.wasm.
    compile(elsewhere);
    let p = load();
    assert!(p.try_out().unwrap_err().contains("plugin.cwasm"));
    let (_dir, v) = vault();
    run(p, &v, &["print"]).unwrap();

    // A release's code all in one file, unpacked at the first call.
    compile(here);
    let apart = to.path().parent().unwrap();
    let release = tempfile::tempdir_in(apart).unwrap();
    let one = release.path().join("one");
    std::fs::create_dir(&one).unwrap();
    for f in ["plugin.toml", "plugin.wasm", "plugin.cwasm"] {
        std::fs::copy(to.path().join(f), one.join(f)).unwrap();
    }
    let all = lorewright_plugin_host::put_together(release.path()).unwrap();
    assert!(all.is_file() && !one.join("plugin.wasm").exists() && !one.join("plugin.cwasm").exists());
    let p = Package::load(&one, true).unwrap();
    p.try_out().unwrap();
    run(p, &v, &["print"]).unwrap();
    assert!(Package::load(&one, false).is_err(), "only a release has it so");

    // A plugin.toml that isn't its own.
    std::fs::remove_file(to.path().join("plugin.cwasm")).unwrap();
    let toml = std::fs::read_to_string(to.path().join("plugin.toml")).unwrap();
    let toml = toml.replacen("version = \"", "version = \"9", 1);
    std::fs::write(to.path().join("plugin.toml"), toml).unwrap();
    assert!(load().try_out().unwrap_err().contains("plugin.toml"));
}

#[test]
fn an_imported_note_brings_its_pictures_names() {
    let p = package!();
    let (dir, v) = vault();
    let source = dir.path().join("export.txt");
    std::fs::write(&source, "A door.").unwrap();
    let importers = p.importers();
    let options = Default::default();
    let cx = ImportCx::new(&v, None, &source, &options, "one-note");
    let notes = importers[0].call(&cx).unwrap();
    assert_eq!(notes[0].body, "A door.");
    let want = [
        Picture::new("a/1.png", "Edda.png"),
        Picture::new("b.png", "Door.png"),
    ];
    assert_eq!(notes[0].pictures, want);
}
