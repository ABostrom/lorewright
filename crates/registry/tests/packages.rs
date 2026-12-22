//! A plugin from `lorewright package new` to an update out of a catalogue. One test: the folder
//! plugins are installed in is the process's. Needs the `wasm32-wasip2` target, and is skipped
//! without it.

use std::path::Path;
use std::process::Command;

use lorewright_plugin::Plugin;
use lorewright_plugin_host::catalogue::{self, Status};
use lorewright_plugin_host::{new, pack};
use lorewright_registry::packages;

fn edit(file: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(file).unwrap();
    assert!(text.contains(from), "{from} isn't in {}", file.display());
    std::fs::write(file, text.replacen(from, to, 1)).unwrap();
}

#[test]
fn made_shared_installed_updated_and_removed() {
    let libs = Command::new("rustc")
        .args(["--print", "target-libdir", "--target", "wasm32-wasip2"])
        .output();
    let have = libs.is_ok_and(|o| Path::new(String::from_utf8_lossy(&o.stdout).trim()).is_dir());
    if !have && std::env::var_os("CI").is_none() {
        eprintln!("skipped: rustup target add wasm32-wasip2");
        return;
    }
    let home = tempfile::tempdir().unwrap();
    // SAFETY: this test binary has one test, so nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("LOREWRIGHT_EXTENSIONS_DIR", home.path().join("ext")) };

    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = home.path().join("word-count");
    assert_eq!(new::create(&dir, Some(&repo)).unwrap(), "word-count");
    let toml = dir.join("Cargo.toml");
    edit(&toml, "authors = []", "authors = [\"Edda\"]");

    // Packing the same plugin twice gives the same archive.
    let cat = home.path().join("catalogue");
    let mut packed = pack::pack(&dir, &cat).unwrap();
    let e = packed.remove(0);
    assert_eq!(e.archive, "word-count-0.1.0.tar.gz");
    assert_eq!(e.authors, ["Edda"]);
    assert_eq!(e.provides, ["1 command"]);
    assert!(e.runs_here());
    assert_eq!(pack::pack(&dir, &cat).unwrap()[0].sha256, e.sha256);

    let src = cat.join("index.json").to_string_lossy().into_owned();
    assert_eq!(catalogue::fetch(&src).unwrap().packages, std::slice::from_ref(&e));
    assert_eq!(packages::status(&e), Status::NotInstalled);
    packages::get(&e, &src).unwrap();
    packages::reload();
    assert_eq!(packages::status(&e), Status::Installed);
    assert!(packages::installed_dir().join("word-count/README.md").is_file());
    assert_eq!(packages::installed()[0].commands()[0].name, "word-count");

    // A newer one is an update, and takes the place of the old one here and in the index.
    edit(&toml, "0.1.0", "0.2.0");
    let e2 = pack::pack(&dir, &cat).unwrap().remove(0);
    let index = catalogue::fetch(&src).unwrap();
    assert_eq!(index.packages.len(), 1);
    assert_eq!(packages::updates(&index), [&e2]);
    packages::get(&e2, &src).unwrap();
    packages::reload();
    assert_eq!(packages::installed().len(), 1);
    assert_eq!(packages::installed()[0].manifest.version, "0.2.0");
    assert!(packages::updates(&index).is_empty());

    // Refused: a damaged download, one for another interface, and one that isn't what it says.
    let refused = |change: fn(&mut catalogue::Entry)| {
        let mut e = e2.clone();
        change(&mut e);
        packages::get(&e, &src).unwrap_err()
    };
    assert!(refused(|e| e.sha256 = "00".repeat(32)).contains("doesn't match"));
    assert!(refused(|e| e.api_version = "9.0.0".into()).contains("9.0.0"));
    assert!(refused(|e| e.version = "3.0.0".into()).contains("holds word-count 0.2.0"));
    assert_eq!(packages::status(&e2), Status::Installed);

    // One for another version of the interface is still there to be seen, updated and removed.
    let here = packages::installed_dir().join("word-count/plugin.toml");
    edit(&here, "api = \"", "api = \"9.");
    packages::reload();
    assert!(packages::installed().is_empty());
    assert_eq!(packages::ids(), ["word-count"]);
    assert_eq!(packages::updates(&index), [&e2]);
    packages::uninstall("word-count").unwrap();
    assert!(packages::uninstall("word-count").is_err());
    assert_eq!(packages::status(&e2), Status::NotInstalled);
}
