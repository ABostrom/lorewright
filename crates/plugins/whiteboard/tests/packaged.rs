//! Whiteboard as a package, in a vault whose notes have no folder of their own: there a sandbox has no
//! folder that holds every board. Needs the `wasm32-wasip2` target; without it this is skipped.

use std::path::Path;
use std::process::Command;

use lorewright_core::Vault;
use lorewright_core::ops::Ops;
use lorewright_core::tx::Gate;
use lorewright_plugin::{CommandCx, Plugin, Plugins, Settings};
use lorewright_plugin_host::{Package, pack};

/// Only a missing target skips: a package that doesn't compile is a failure.
fn target_installed() -> bool {
    Command::new("rustc")
        .args(["--print", "target-libdir", "--target", "wasm32-wasip2"])
        .output()
        .is_ok_and(|o| Path::new(String::from_utf8_lossy(&o.stdout).trim()).is_dir())
}

#[test]
fn a_package_finds_and_changes_every_board() {
    if !target_installed() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: rustup target add wasm32-wasip2");
        return;
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let to = repo.join("target/test-packages");
    pack::build(&repo.join("packages/whiteboard"), &to).unwrap();
    let package = Package::load(&to.join("whiteboard"), true).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, text: &str| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    const EMPTY: &str = "{\"nodes\":[],\"edges\":[]}";
    write("People/Edda.md", "Keeps the gate.\n");
    write("Untitled.canvas", EMPTY);
    write("Boards/Act two.canvas", EMPTY);
    // Two of one name, of which the vault's list of files has only one.
    write("Old/Act two.canvas", EMPTY);
    let run = |words: &[&str]| {
        let v = Vault::open(dir.path()).unwrap();
        let all = package.commands();
        let command = all.iter().find(|c| c.name == words[0]).unwrap();
        let words_after: Vec<String> = words[1..].iter().map(|w| w.to_string()).collect();
        let cx = CommandCx::new(&v.root, &v, None, command.name);
        command.call(&cx, &words_after).unwrap()
    };
    let listed = run(&["whiteboards"]);
    assert_eq!(listed.matches("Act two").count(), 2, "{listed}");
    assert!(listed.contains("Untitled"), "{listed}");
    run(&["whiteboard", "add", "Untitled", "--note", "Edda"]);
    run(&["whiteboard", "new", "Act three"]);
    let now = std::fs::read_to_string(dir.path().join("Untitled.canvas")).unwrap();
    assert!(now.contains("People/Edda.md"), "{now}");
    assert!(run(&["whiteboards"]).contains("Act three"));

    // A package is told of a move with the vault as it leaves it, where the old path is gone.
    let mut settings = Settings::default();
    settings.set(&package.info(), true);
    let on = Plugins::new(vec![package as &'static dyn Plugin]).installed(&settings, Some(dir.path()));
    let change = |f: &dyn Fn(&mut Ops)| {
        let v = Vault::open(dir.path()).unwrap();
        let mut ops = Ops::new(&v, None, "test");
        f(&mut ops);
        ops.plan().commit(Gate::Warn, None).unwrap();
        std::fs::read_to_string(dir.path().join("Untitled.canvas")).unwrap()
    };
    on.with(|| {
        let now = change(&|ops| ops.rename("Edda", "Edda Vey", false).unwrap());
        assert!(now.contains("\"People/Edda Vey.md\""), "{now}");
        let now = change(&|ops| ops.move_to("Edda Vey", "Company").unwrap());
        assert!(now.contains("\"Company/Edda Vey.md\""), "{now}");
    });
}
