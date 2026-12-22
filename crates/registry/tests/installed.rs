//! A package from its folder to the list of plugins and off it again. Needs the `wasm32-wasip2`
//! target; without it this is skipped. One test, as it sets the folders the whole program uses.

use std::path::Path;

use lorewright_plugin::Plugin;
use lorewright_plugin_host::Package;
use lorewright_registry::{every, packages};

fn target_installed() -> bool {
    std::process::Command::new("rustc")
        .args(["--print", "target-libdir", "--target", "wasm32-wasip2"])
        .output()
        .is_ok_and(|o| Path::new(String::from_utf8_lossy(&o.stdout).trim()).is_dir())
}

fn count(id: &str) -> usize {
    every().iter().filter(|p| p.info().id == id).count()
}

#[test]
fn a_package_is_installed_and_removed() {
    if !target_installed() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: rustup target add wasm32-wasip2");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    // SAFETY: nothing else runs in this program yet.
    unsafe {
        std::env::set_var("LOREWRIGHT_EXTENSIONS_DIR", dir.path());
        std::env::set_var("LOREWRIGHT_PACKAGES", "");
    }
    let made = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugin-host/test-plugin");
    assert!(packages::is_package(&made));
    assert_eq!(count("test-plugin"), 0);

    // From its code, as someone writing one would.
    let m = packages::install(&made).unwrap();
    assert_eq!(m.id, "test-plugin");
    assert_eq!(count("test-plugin"), 0, "not before a reload");
    packages::reload();
    let first: &Package = packages::installed()[0];
    assert_eq!(first.panels()[0].role, "test-plugin.counter");
    assert_eq!(count("test-plugin"), 1);

    // Looking again leaves one that hasn't changed as it was; installing it again brings a new one.
    packages::reload();
    assert!(std::ptr::eq(first, packages::installed()[0]));
    let built = dir.path().join("built");
    std::fs::create_dir(&built).unwrap();
    std::fs::copy(first.dir.join("plugin.wasm"), built.join("plugin.wasm")).unwrap();
    assert!(packages::is_package(&built));
    packages::install(&built).unwrap();
    packages::reload();
    assert!(!std::ptr::eq(first, packages::installed()[0]));
    assert_eq!(count("test-plugin"), 1);

    // What isn't a plugin is refused, and leaves nothing behind.
    std::fs::write(built.join("plugin.wasm"), "not a plugin").unwrap();
    assert!(packages::install(&built).is_err());
    let kept = std::fs::read_dir(packages::installed_dir()).unwrap().count();
    assert_eq!(kept, 1);

    packages::uninstall("test-plugin").unwrap();
    packages::reload();
    assert_eq!(count("test-plugin"), 0);
    assert!(packages::uninstall("test-plugin").is_err());
}
