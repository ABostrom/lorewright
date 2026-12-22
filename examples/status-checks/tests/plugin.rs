//! Everything the plugin brings, tried on a small vault with no sandbox and no window.

use lorewright_plugin_kit::core::action::ActionCx;
use lorewright_plugin_kit::core::check::{Cx, Finding};
use lorewright_plugin_kit::core::ops::Ops;
use lorewright_plugin_kit::core::{Schema, Vault};
use lorewright_plugin_kit::panel::{Driver, Request};
use lorewright_plugin_kit::plugin::{Plugin, Plugins, Settings};
use status_checks::STATUS_CHECKS;
use tempfile::TempDir;

/// A vault on disk, where a change reads the notes it edits; the folder goes with the first value.
fn vault() -> (TempDir, Vault) {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
    let long = "word ".repeat(45);
    write(
        "Edda Vey.md",
        &format!("---\nstatus: stub\ncomponents: [character]\n---\n# Edda\n{long}"),
    );
    write(
        "Greyvale.md",
        "---\nstatus: stub\ncomponents: [settlement]\n---\nA town.",
    );
    write("The Flood.md", "---\nstatus: canon\n---\n# The Flood\n");
    write("The Siege.md", "---\nstatus: canon\n---\nIt was long.");
    let vault = Vault::open(dir.path()).unwrap();
    (dir, vault)
}

/// Run something as Lorewright would, with the plugin on.
fn installed<T>(f: impl FnOnce() -> T) -> T {
    Plugins::new(vec![&STATUS_CHECKS])
        .installed(&Settings::default(), None)
        .with(f)
}

fn found(rule: usize) -> Vec<Finding> {
    let ((_dir, vault), schema) = (vault(), Schema::default());
    let mut out = Vec::new();
    installed(|| STATUS_CHECKS.check_rules()[rule].check(&Cx::new(&vault, &schema), &mut out));
    out
}

#[test]
fn the_rules_find_empty_canon_and_grown_stubs() {
    let empty = found(0);
    assert_eq!(empty.len(), 1);
    assert_eq!(empty[0].rel, "The Flood.md");
    let grown = found(1);
    assert_eq!(grown.len(), 1);
    assert_eq!(grown[0].message, "marked as a stub but has 45 words: draft?");
    assert_eq!(grown[0].actions, ["mark-draft"]);
}

#[test]
fn the_action_marks_a_stub_as_a_draft() {
    let (_dir, vault) = vault();
    let action = &STATUS_CHECKS.actions()[0];
    let on = |rel: &str| ActionCx::new(&vault, None, vault.index_of(rel), "mark-draft");
    assert!(!(action.when)(&on("The Siege.md")), "it isn't a stub");
    let edda = on("Edda Vey.md");
    assert!((action.when)(&edda));
    let mut ops = Ops::new(&vault, None, "test");
    assert_eq!((action.run)(&edda, &mut ops).unwrap(), "Edda Vey is now a draft");
    assert!(ops.text("Edda Vey.md").unwrap().contains("status: draft"));
}

#[test]
fn the_panel_lists_stubs_and_marks_them() {
    installed(|| {
        let (_dir, vault) = vault();
        let mut d = Driver::open(STATUS_CHECKS.panels()[0].make, vault, None);
        assert!(d.shows("1 of 2 stubs have 40 words or more"));
        assert_eq!(d.row_keys("stubs"), ["Edda Vey.md", "Greyvale.md"]);
        assert!(d.find("draft:Greyvale.md").is_none(), "it hasn't grown");

        d.click("Greyvale.md");
        assert!(matches!(&d.asked()[..], [Request::OpenNote { note, .. }] if note == "Greyvale.md"));
        d.click("draft:Edda Vey.md");
        d.make_changes();
        assert!(d.shows("0 of 1 stubs"));
    });
}
