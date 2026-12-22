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

    let version = |id| packages::running(id).map(|p| p.manifest.version.as_str());
    assert_eq!(version("ties"), Some("9.9.9"));
    assert_eq!(version("graph"), None, "it has no package here");
    let missing = packages::missing();
    assert!(missing.contains(&"graph") && !missing.contains(&"ties") && !missing.contains(&"sync"));

    // With the built-in ones preferred, only a plugin that isn't built in runs as a package.
    packages::run_instead(false);
    let runs = every().into_iter().find(|p| p.info().id == "ties").unwrap();
    assert!(std::ptr::addr_eq(runs, ties));
    assert_eq!(version("ties"), None);
    assert_eq!(version("ties-of-my-own"), Some("1.0.0"));
    assert!(every().iter().any(|p| p.info().id == "ties-of-my-own"));
    packages::run_instead(true);
}

/// Each built-in plugin that a release has as a package has a crate for it.
#[test]
fn every_packed_plugin_has_its_crate() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    for id in packages::packed() {
        assert!(dir.join(id).join("Cargo.toml").is_file(), "packages/{id}");
    }
}
