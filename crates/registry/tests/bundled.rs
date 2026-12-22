//! Packages that came with Lorewright: one runs instead of the built-in plugin of its name, and one
//! that isn't built in joins the list. Their manifests are enough: nothing here runs their code.

use lorewright_plugin_host::Manifest;
use lorewright_registry::{built_in, every, packages};

#[test]
fn packages_join_the_built_in_plugins() {
    let dir = tempfile::tempdir().unwrap();
    let ties = built_in().into_iter().find(|p| p.info().id == "ties").unwrap();
    for (id, version) in [("ties", "9.9.9"), ("ties-of-my-own", "1.0.0")] {
        let mut m = Manifest::of(ties, version);
        m.id = id.into();
        let at = dir.path().join(id);
        std::fs::create_dir(&at).unwrap();
        std::fs::write(at.join("plugin.toml"), m.to_toml()).unwrap();
        std::fs::write(at.join("plugin.wasm"), "").unwrap();
    }
    // SAFETY: nothing else runs in this program yet.
    unsafe {
        std::env::set_var("LOREWRIGHT_PACKAGES", dir.path());
        std::env::set_var("LOREWRIGHT_EXTENSIONS_DIR", dir.path().join("none"));
    }
    let ids: Vec<_> = every().iter().map(|p| p.info().id).collect();
    let own: Vec<_> = built_in().iter().map(|p| p.info().id).collect();
    assert_eq!(ids[..own.len()], own);
    assert_eq!(ids[own.len()..], ["ties-of-my-own"]);
    let runs = every().into_iter().find(|p| p.info().id == "ties").unwrap();
    assert!(
        !std::ptr::addr_eq(runs, ties),
        "the package, not the one built in"
    );
    assert!(packages::installed().is_empty());
}
