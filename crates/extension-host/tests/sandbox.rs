//! Loads the in-tree extensions (built for wasm32-wasip2 on the spot) and runs them against a
//! small vault. Skipped, with a note, where the wasm32-wasip2 target isn't installed.

use std::path::{Path, PathBuf};

use lorewright_core::check::{Cx, Level};
use lorewright_core::{Schema, Vault};
use lorewright_extension_host::{Extension, ExtensionPlugin, Source, store};
use lorewright_plugin::Plugin;

fn ext_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../extensions")
        .join(name)
}

/// Build an in-tree extension, or None when this machine can't build wasm32-wasip2.
fn built(name: &str) -> Option<Extension> {
    match store::build(&ext_dir(name)) {
        Ok(_) => Some(Extension::load(&ext_dir(name), Source::Dev).unwrap()),
        Err(e) if e.contains("rustup target add") || e.contains("can't run cargo") => {
            eprintln!("skipped: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

fn vault() -> (tempfile::TempDir, Vault) {
    let d = tempfile::tempdir().unwrap();
    let w = |rel: &str, text: &str| {
        let p = d.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w(
        "Ashford.md",
        "---\ncomponents: [place]\nstatus: canon\n---\n# Ashford\n",
    );
    w(
        "Kas.md",
        &format!(
            "---\ncomponents: [character]\nstatus: stub\naffiliation:\n  - \"[[Empire]]\"\n  - \"[[Ashford|the town]]\"\n---\n{}\nSee [[Nowhere]].\n",
            "word ".repeat(60)
        ),
    );
    w(
        "Empire.md",
        "---\ncomponents: [faction]\nstatus: draft\n---\nA short note.\n",
    );
    let v = Vault::open(d.path()).unwrap();
    (d, v)
}

#[test]
fn status_checks_finds_and_lists() {
    let Some(ext) = built("status-checks") else {
        return;
    };
    let (_d, v) = vault();
    let canon = ext.run_check("empty-canon", &v, None).unwrap();
    assert_eq!(
        canon,
        vec![("Ashford".into(), "marked canon but has no text yet".into())]
    );
    let grown = ext.run_check("grown-stub", &v, None).unwrap();
    assert_eq!(grown.len(), 1);
    assert_eq!(grown[0].0, "Kas");
    let out = ext.run_command("stubs", &[], false, &v, None).unwrap();
    assert_eq!(out, "1 stubs\nKas");
    let out = ext
        .run_command("stubs", &["faction".into()], true, &v, None)
        .unwrap();
    assert_eq!(out, "{\"stubs\":[]}");
    assert_eq!(
        ext.take_log(),
        vec!["status-checks: 1 stubs", "status-checks: 0 stubs"]
    );
}

#[test]
fn reads_fields_links_and_queries() {
    let Some(ext) = built("test-extension") else {
        return;
    };
    let (_d, v) = vault();
    let out = ext
        .run_command("echo", &["Kas".into(), "affiliation".into()], false, &v, None)
        .unwrap();
    assert_eq!(out, "Empire,Ashford | Empire,Ashford,Nowhere | places: Ashford");
    let missing = ext.run_check("linked", &v, None).unwrap();
    assert_eq!(
        missing,
        vec![("Kas".into(), "links to Nowhere, which has no note".into())]
    );
}

#[test]
fn a_runaway_or_crashing_extension_stops_with_an_error() {
    let Some(ext) = built("test-extension") else {
        return;
    };
    let (_d, v) = vault();
    let e = ext.run_check("forever", &v, None).unwrap_err();
    assert!(e.contains("ran out of fuel"), "{e}");
    let e = ext.run_check("panics", &v, None).unwrap_err();
    assert!(e.contains("crashed"), "{e}");
    // It starts afresh after a trap.
    assert!(ext.run_check("linked", &v, None).is_ok());
}

#[test]
fn an_extension_is_a_plugin() {
    let Some(ext) = built("test-extension") else {
        return;
    };
    let p = ExtensionPlugin::new(ext);
    let info = p.info();
    assert_eq!(info.id, "test-extension");
    assert_eq!(p.types().len(), 1);
    assert_eq!(p.commands()[0].name, "echo");
    let rule = p
        .check_rules()
        .into_iter()
        .find(|r| r.kind() == "links to a missing note")
        .unwrap();
    assert_eq!(rule.default_level(), Level::Error);
    let (_d, v) = vault();
    let schema = Schema::default();
    let mut out = Vec::new();
    rule.check(&Cx::new(&v, &schema), &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].rel, "Kas.md");
}

#[test]
fn dev_install_lists_and_uninstalls() {
    if built("status-checks").is_none() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    // SAFETY: the only test that reads or sets this variable.
    unsafe { std::env::set_var("LOREWRIGHT_EXTENSIONS_DIR", home.path()) };
    let m = store::dev_install(&ext_dir("status-checks")).unwrap();
    assert_eq!(m.id, "status-checks");
    let all = store::installed();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].source, Source::Dev);
    let copy = store::install_built(&ext_dir("test-extension")).unwrap();
    assert!(store::install_dir(&copy.id).join("types/beast.toml").is_file());
    assert_eq!(store::installed().len(), 2);
    assert_eq!(store::uninstall("status-checks").unwrap(), Source::Dev);
    assert_eq!(store::uninstall("test-extension").unwrap(), Source::Installed);
    assert!(store::installed().is_empty());
}

#[test]
fn csv_export_writes_a_file_per_trait() {
    let Some(ext) = built("csv-export") else {
        return;
    };
    let (_d, v) = vault();
    let bundle = r#"{
        "format": "lorewright-export", "version": 1, "audience": "public",
        "traits": ["character", "place"],
        "notes": [
            {"name": "Ashford", "path": "Ashford.md", "traits": ["place"],
             "fields": {"status": "canon"}, "links": {}, "text": "", "html": ""},
            {"name": "Kas", "path": "Kas.md", "traits": ["character"],
             "fields": {"status": "stub", "affiliation": ["Empire", "Ashford"]},
             "links": {"affiliation": ["Ashford"]}, "text": "Says \"hi\", often.", "html": ""}
        ]
    }"#;
    let files = ext
        .run_export("csv", bundle, &[("text".into(), "yes".into())], &v, None)
        .unwrap();
    let files: Vec<(String, String)> = files
        .into_iter()
        .map(|(p, c)| (p, String::from_utf8(c).unwrap()))
        .collect();
    assert_eq!(
        files,
        vec![
            (
                "character.csv".into(),
                "name,path,affiliation,status,text\r\nKas,Kas.md,\"Empire, Ashford\",stub,\"Says \"\"hi\"\", often.\"\r\n".into()
            ),
            (
                "place.csv".into(),
                "name,path,status,text\r\nAshford,Ashford.md,canon,\r\n".into()
            ),
        ]
    );
    assert_eq!(ext.take_log(), vec!["2 notes into 2 CSV files (public audience)"]);
    let err = ext.run_export("xlsx", bundle, &[], &v, None).unwrap_err();
    assert!(err.contains("no exporter called 'xlsx'"), "{err}");
    let err = ext.run_export("csv", "not json", &[], &v, None).unwrap_err();
    assert!(err.contains("export bundle"), "{err}");
}

#[test]
fn exporters_join_the_registry() {
    let Some(ext) = built("csv-export") else {
        return;
    };
    let p = ExtensionPlugin::new(ext);
    let names: Vec<_> = p.exporters().iter().map(|e| e.name).collect();
    assert_eq!(names, vec!["csv"]);
    assert_eq!(p.info().kind.name(), "tool");
}
