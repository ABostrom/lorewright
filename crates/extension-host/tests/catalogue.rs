//! Packing, publishing and installing through a catalogue index, with a data-only extension so
//! no wasm build is needed. Only one test here sets the extensions folder (it is process-wide).

use std::path::Path;

use lorewright_extension_host::catalogue::{self, Status};
use lorewright_extension_host::{all, reload, store};

fn write(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn manifest(version: &str) -> String {
    format!(
        "id = \"beasts\"\nname = \"Beasts\"\nversion = \"{version}\"\nschema_version = 1\nkind = \"world\"\ndescription = \"A beast type\"\n"
    )
}

#[test]
fn pack_publish_install_update_remove() {
    let home = tempfile::tempdir().unwrap();
    // SAFETY: this test binary has one test, so nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("LOREWRIGHT_EXTENSIONS_DIR", home.path().join("ext")) };

    let src = tempfile::tempdir().unwrap();
    write(src.path(), "extension.toml", &manifest("1.0.0"));
    write(src.path(), "types/beast.toml", "name = \"beast\"\n");
    let cat = tempfile::tempdir().unwrap();
    let e = catalogue::pack(src.path(), cat.path()).unwrap();
    assert_eq!(e.archive, "beasts-1.0.0.tar.gz");
    assert_eq!(e.provides, vec!["1 type"]);
    // Packing again gives the same bytes.
    assert_eq!(catalogue::pack(src.path(), cat.path()).unwrap().sha256, e.sha256);

    let index_src = cat.path().join("index.json").to_string_lossy().into_owned();
    let index = catalogue::fetch(&index_src).unwrap();
    assert_eq!(index.extensions, vec![e.clone()]);
    assert_eq!(catalogue::status(&e), Status::NotInstalled);
    assert!(all().is_empty());

    catalogue::install(&e, &index_src).unwrap();
    assert_eq!(catalogue::status(&e), Status::Installed);
    assert!(store::install_dir("beasts").join("types/beast.toml").is_file());
    // Installing doesn't change the loaded list until asked to look again.
    assert!(all().is_empty());
    assert_eq!(reload().len(), 1);
    assert_eq!(all()[0].ext.manifest.id, "beasts");

    // A newer version shows as an update and replaces the old one.
    write(src.path(), "extension.toml", &manifest("1.1.0"));
    let e2 = catalogue::pack(src.path(), cat.path()).unwrap();
    let index = catalogue::fetch(&index_src).unwrap();
    assert_eq!(
        index.extensions.len(),
        1,
        "the new version replaces the old in the index"
    );
    assert_eq!(
        catalogue::status(&e2),
        Status::UpdateAvailable {
            installed: "1.0.0".into()
        }
    );
    catalogue::install(&e2, &index_src).unwrap();
    assert_eq!(catalogue::status(&e2), Status::Installed);

    // A download that doesn't match its checksum is refused.
    let mut bad = e2.clone();
    bad.sha256 = "00".repeat(32);
    let err = catalogue::install(&bad, &index_src).unwrap_err();
    assert!(err.contains("doesn't match"), "{err}");
    // So is one built for an API this host doesn't run.
    let mut future = e2.clone();
    future.api_version = "9.0.0".into();
    assert!(
        catalogue::install(&future, &index_src)
            .unwrap_err()
            .contains("Update the app")
    );
    // And an archive whose manifest isn't the entry's.
    let mut other = e2.clone();
    other.version = "2.0.0".into();
    assert!(
        catalogue::install(&other, &index_src)
            .unwrap_err()
            .contains("holds beasts 1.1.0")
    );

    store::uninstall("beasts").unwrap();
    assert_eq!(catalogue::status(&e2), Status::NotInstalled);
    assert!(reload().is_empty());
}

#[test]
fn versions_compare() {
    assert!(catalogue::newer("1.10.0", "1.9.0"));
    assert!(!catalogue::newer("1.0.0", "1.0.0"));
    assert!(!catalogue::newer("0.9.0", "1.0.0"));
}
