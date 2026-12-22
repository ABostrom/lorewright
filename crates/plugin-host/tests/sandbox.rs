//! What the sandbox lets a plugin do and what it doesn't, tried with `test-plugin`. Needs
//! the `wasm32-wasip2` target; without it these are skipped.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use lorewright_core::{Vault, visibility};
use lorewright_panel::{Driver, Request};
use lorewright_plugin::contract::{Contract, Function, Problem, Seat};
use lorewright_plugin::{CommandCx, Disk, Info, JobCx, Kind, Plugin, Plugins, Settings, Trust};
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
        Info {
            id: "native",
            name: "Native",
            about: "",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }
    fn contracts(&self) -> Vec<Contract> {
        vec![Contract::new("native.far", "1.2", "").answer(&FAR, |_, s| Ok(format!("{s} away")))]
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
    let cx = CommandCx {
        force,
        ..CommandCx::new(&v.root, v, None, "misbehave")
    };
    p.commands()[0].call(&cx, &words)
}

fn run(p: &Package, v: &Vault, words: &[&str]) -> Result<String, String> {
    run_with(p, v, false, words)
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
    let cx = CommandCx {
        dry_run: true,
        ..CommandCx::new(&v.root, &v, None, "misbehave")
    };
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
        let seat = |reader| Seat {
            vault: &v,
            schema: None,
            reader,
        };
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
        let cx = JobCx {
            vault: &v,
            schema: None,
            job: "shout",
            writer: &Disk,
            picked: &[PathBuf::from(&file)],
            tell: &|_, _| {
                heard.set(heard.get() + 1);
                on
            },
        };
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
