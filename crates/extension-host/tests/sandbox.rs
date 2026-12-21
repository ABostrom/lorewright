//! Loads the in-tree extensions (built for wasm32-wasip2 on the spot) and runs them against a
//! small vault. Skipped, with a note, where the wasm32-wasip2 target isn't installed.

use std::path::{Path, PathBuf};

use lorewright_core::check::{Cx, Level};
use lorewright_core::{Schema, Vault, snapshot};
use lorewright_extension_host::{Extension, ExtensionPlugin, Source, store};
use lorewright_plugin::Plugin;

fn ext_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../extensions")
        .join(name)
}

/// Build an in-tree extension, or None when this machine can't build wasm32-wasip2.
///
/// Each extension is built once per test run, one build at a time: tests run in parallel, and
/// a build rewrites extension.wasm, so a second build could hand another test a half-written
/// file.
fn built(name: &str) -> Option<Extension> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static BUILT: OnceLock<Mutex<HashMap<String, Result<(), String>>>> = OnceLock::new();
    let mut done = BUILT
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let result = done
        .entry(name.to_string())
        .or_insert_with(|| store::build(&ext_dir(name)).map(|_| ()))
        .clone();
    drop(done);
    match result {
        Ok(()) => Some(Extension::load(&ext_dir(name), Source::Dev).unwrap()),
        Err(e) if e.contains("rustup target add") || e.contains("can't run cargo") => {
            eprintln!("skipped: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// Copy a folder and everything in it.
fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

/// Findings as (note, message).
fn pairs(found: Vec<lorewright_extension_host::ExtFinding>) -> Vec<(String, String)> {
    found.into_iter().map(|f| (f.note, f.message)).collect()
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
    let canon = pairs(ext.run_check("empty-canon", &v, None).unwrap());
    assert_eq!(
        canon,
        vec![("Ashford".into(), "marked canon but has no text yet".into())]
    );
    let grown = ext.run_check("grown-stub", &v, None).unwrap();
    assert_eq!(grown.len(), 1);
    assert_eq!(grown[0].note, "Kas");
    assert_eq!(grown[0].actions, vec!["mark-draft".to_string()]);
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
    let missing = pairs(ext.run_check("linked", &v, None).unwrap());
    assert_eq!(
        missing,
        vec![("Kas".into(), "links to Nowhere, which has no note".into())]
    );
    // API 0.1.1: many notes and fields in one call.
    let rows = ext
        .run_command(
            "rows",
            &["".into(), "components".into(), "status".into()],
            false,
            &v,
            None,
        )
        .unwrap();
    // In vault order, which is the folder's: compare as a set.
    let mut rows: Vec<&str> = rows.lines().collect();
    rows.sort();
    assert_eq!(
        rows,
        [
            "Ashford: place | canon",
            "Empire: faction | draft",
            "Kas: character | stub"
        ]
    );
    let rows = ext
        .run_command(
            "rows",
            &["character".into(), "affiliation".into()],
            false,
            &v,
            None,
        )
        .unwrap();
    assert_eq!(rows, "Kas: Empire,Ashford\n");
}

/// A released interface never changes: new things go in a new `since_v` folder.
#[test]
fn released_interfaces_are_frozen() {
    use sha2::{Digest, Sha256};
    let wit = |v: &str| {
        let p = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../extension-api/wit/since_v{v}/extension.wit"));
        // As committed: a Windows checkout may have turned line ends into \r\n.
        let text = std::fs::read_to_string(p).unwrap().replace("\r\n", "\n");
        format!("{:x}", Sha256::digest(text))
    };
    assert_eq!(
        wit("0.1.0"),
        "27a17e383d41b147114ce8f93611cb05eb09ed4e376b7c714b403205a19066c0",
        "since_v0.1.0 is released: put changes in a new version"
    );
}

/// An extension built against an older API keeps working: each frozen version has one built
/// extension under tests/compat/v<version>/, never rebuilt.
#[test]
fn extensions_built_for_older_apis_still_run() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compat");
    let mut versions = 0;
    for v in std::fs::read_dir(&root).unwrap().flatten() {
        let version = v
            .file_name()
            .to_string_lossy()
            .trim_start_matches('v')
            .to_string();
        assert!(
            lorewright_extension_host::API_VERSIONS.contains(&version.as_str()),
            "{version} is tested but no longer listed as supported"
        );
        versions += 1;
        let ext = Extension::load(&v.path().join("status-checks"), Source::Dev).unwrap();
        let (_d, vault) = vault();
        let found = pairs(ext.run_check("grown-stub", &vault, None).unwrap());
        assert_eq!(
            found,
            vec![("Kas".into(), "marked as a stub but has 62 words: draft?".into())],
            "API {version}"
        );
    }
    assert!(versions >= 1);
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

/// A slow check in the background holds nothing up, and running out of time isn't the notes' fault.
#[test]
fn a_slow_check_blocks_nothing_and_counts_for_nothing() {
    let Some(ext) = built("test-extension") else {
        return;
    };
    let p = ExtensionPlugin::new(ext);
    let (_d, v) = vault();
    let schema = Schema::default();
    // Compiled and started, so what is timed below is only the waiting.
    p.ext.run_render("shout", "warm").unwrap();
    let rule = p
        .check_rules()
        .into_iter()
        .find(|r| r.kind() == "takes too long")
        .unwrap();
    let (started, start) = std::sync::mpsc::channel();
    let mut found = Vec::new();
    std::thread::scope(|s| {
        let slow = s.spawn(|| {
            let mut out = Vec::new();
            started.send(()).unwrap();
            rule.check(&Cx::new(&v, &schema), &mut out);
            out
        });
        start.recv().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        for _ in 0..3 {
            assert_eq!(p.ext.run_render("shout", "hi").unwrap(), "**HI**");
            assert_eq!(p.ext.run_complete(None, "@Ka", false, &v, None).unwrap().len(), 1);
            assert!(p.ext.run_panel("links", Some("Kas"), &v, None).is_ok());
        }
        assert!(!slow.is_finished(), "the quick calls waited for the slow one");
        found = slow.join().unwrap();
    });
    assert_eq!(found.len(), 1);
    assert!(found[0].message.contains("took too long"), "{}", found[0].message);
    assert!(found[0].crashed && found[0].timed_out);
    // The same check, fine before and late after: no worse.
    let fine = lorewright_core::Findings::new();
    let late = lorewright_core::Findings::from([(rule.kind(), found)]);
    assert_eq!(lorewright_core::check::error_counts(&fine, &late), (0, 0));

    // Stopped in the middle of nothing: the next call starts it again.
    p.ext.stop();
    assert_eq!(p.ext.run_render("shout", "hi").unwrap(), "**HI**");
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

/// The lists are asked for on every switch and by every page that shows plugins, and their names
/// are leaked, so asking again must hand back the same ones.
#[test]
fn asking_an_extension_what_it_adds_leaks_nothing() {
    // Read from the manifests alone: nothing needs building.
    for name in ["test-extension", "status-checks", "csv-export"] {
        let p = ExtensionPlugin::new(Extension::load(&ext_dir(name), Source::Dev).unwrap());
        let names = || -> Vec<*const u8> {
            let mut out: Vec<&'static str> = p.types();
            out.extend(p.check_rules().iter().map(|r| r.kind()));
            out.extend(p.actions().iter().flat_map(|a| [a.id, a.about]));
            out.extend(p.exporters().iter().flat_map(|e| [e.name, e.about]));
            out.extend(p.importers().iter().flat_map(|i| [i.name, i.about]));
            out.extend(p.renderers().iter().flat_map(|r| [r.lang, r.about]));
            out.extend(p.completions().iter().map(|c| c.name));
            out.extend(p.build_steps().iter().flat_map(|b| [b.name, b.about]));
            out.extend(p.commands().iter().flat_map(|c| [c.name, c.about, c.help]));
            for c in p.callouts() {
                out.extend([c.name, c.label, c.about, c.colour, c.icon]);
            }
            for s in p.settings() {
                out.extend([s.key, s.label, s.help, s.default]);
                if let lorewright_plugin::SettingKind::Choice(list) = s.kind {
                    out.extend(list);
                }
            }
            out.iter().map(|s| s.as_ptr()).collect()
        };
        let first = names();
        assert!(!first.is_empty());
        assert_eq!(first, names(), "{name}");
    }
}

#[test]
fn an_extension_action_mends_its_finding_as_one_change() {
    let Some(ext) = built("status-checks") else {
        return;
    };
    let p = ExtensionPlugin::new(ext);
    let actions = p.actions();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].id, "mark-draft");
    let _pinned = snapshot::pin(
        snapshot::Snapshot {
            actions,
            ..Default::default()
        }
        .settled(),
    );
    let (_d, v) = vault();
    let schema = Schema::default();
    let rule = p
        .check_rules()
        .into_iter()
        .find(|r| r.kind() == "stub with text")
        .unwrap();
    let mut out = Vec::new();
    rule.check(&Cx::new(&v, &schema), &mut out);
    assert_eq!(out[0].actions, vec!["mark-draft"]);
    let offered = lorewright_core::action::for_finding(&out[0]);
    assert_eq!(offered.len(), 1);
    let mut cx = lorewright_core::ActionCx::new(&v, None, None, "");
    cx.finding = Some(&out[0]);
    let mut ops = lorewright_core::ops::Ops::new(&v, None, "t");
    let said = lorewright_core::action::run(&offered[0], &cx, &mut ops).unwrap();
    assert_eq!(said, "Kas is now a draft");
    let diff = ops.plan().diff();
    assert!(diff.contains("+status: draft"), "{diff}");
}

#[test]
fn dev_install_lists_and_uninstalls() {
    if built("status-checks").is_none() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    // SAFETY: the only test that sets this variable. The others only read it, for the cache folder.
    unsafe { std::env::set_var("LOREWRIGHT_EXTENSIONS_DIR", home.path()) };
    let m = store::dev_install(&ext_dir("status-checks")).unwrap();
    assert_eq!(m.id, "status-checks");
    let all = store::installed();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].source, Source::Dev);
    let copy = store::install_built(&ext_dir("test-extension")).unwrap();
    assert!(store::install_dir(&copy.id).join("types/beast.toml").is_file());
    assert_eq!(store::installed().len(), 2);
    // Reloading keeps an unchanged extension as it was, and its lists are worked out once.
    let first = lorewright_extension_host::reload();
    let again = lorewright_extension_host::reload();
    assert_eq!(first.len(), 2);
    for (a, b) in first.iter().zip(&again) {
        assert!(std::ptr::eq(*a, *b), "{} was loaded again", a.ext.manifest.id);
        assert!(std::ptr::eq(a.requires(), a.requires()));
    }
    // Starting one compiles it once, into the cache the next run reads.
    let (_d, v) = vault();
    let t = first
        .iter()
        .find(|p| p.ext.manifest.id == "test-extension")
        .unwrap();
    assert!(t.ext.run_check("linked", &v, None).is_ok());
    // Only its own file: the other tests run at the same time and share the folder.
    let wasm = std::fs::read(t.ext.wasm_path().unwrap()).unwrap();
    let sha = format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&wasm));
    let cached = std::fs::read_dir(home.path().join("compiled"))
        .unwrap()
        .map(|f| f.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|f| f.starts_with(&sha) && f.ends_with(".cwasm"))
        .count();
    assert_eq!(cached, 1);
    // A second folder with the same id (and so the same command names) is left out, and said
    // so: calls find their extension by name, so a name may have one owner only.
    let twin = store::install_dir("twin");
    copy_dir(&store::install_dir(&copy.id), &twin);
    let (list, problems) = lorewright_extension_host::load_all();
    assert_eq!(list.len(), 2);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("another extension is called 'test-extension'")),
        "{problems:?}"
    );
    std::fs::remove_dir_all(&twin).unwrap();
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

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// A code repository with its wiki kept as its own repository inside it (git-ignored), as the
/// wikis this extension is for are.
fn code_and_wiki() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    let w = |rel: &str, text: &str| {
        let p = r.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    git(r, &["init", "-q", "-b", "main"]);
    w("Source/Ball/Ball.cpp", "a\n");
    w("Source/Ball/Ball.h", "a\n");
    w("Source/Turn/Turn.cpp", "a\n");
    w("Source/Loose/Loose.cpp", "a\n");
    w(".gitignore", "docs/\n");
    git(r, &["add", "-A"]);
    git(r, &["commit", "-qm", "one"]);
    let v1 = git(r, &["rev-parse", "HEAD"]);
    w("Source/Ball/Ball.cpp", "b\n");
    git(r, &["commit", "-qam", "two"]);
    let v2 = git(r, &["rev-parse", "HEAD"]);
    let wiki = r.join("docs/wiki");
    w(
        "docs/wiki/ball.md",
        &format!(
            "---\ntitle: Ball\ncovers:\n  - Source/Ball/**\n  - Source/Gone/*.cpp\nverified_at: {v1}\n---\n# Ball\n"
        ),
    );
    w(
        "docs/wiki/turn.md",
        &format!("---\ntitle: Turn\ncovers:\n  - Source/Turn/**\nverified_at: {v2}\n---\n# Turn\n"),
    );
    w(
        "docs/wiki/odd.md",
        "---\ntitle: Odd\ncovers:\n  - Source/Turn/*.cpp\nverified_at: deadbeef1\n---\n",
    );
    w("docs/wiki/.lorewright/repo.toml", "root = \"../..\"\n");
    git(&wiki, &["init", "-q", "-b", "master"]);
    (d, wiki)
}

#[test]
fn code_wiki_reads_the_repository() {
    let Some(ext) = built("code-wiki") else {
        return;
    };
    let (_d, wiki) = code_and_wiki();
    let v = Vault::open(&wiki).unwrap();
    let stale = pairs(ext.run_check("stale-page", &v, None).unwrap());
    assert_eq!(stale.len(), 1, "{stale:?}");
    assert_eq!(stale[0].0, "ball");
    assert!(stale[0].1.contains("Source/Ball/Ball.cpp"), "{}", stale[0].1);
    assert!(!stale[0].1.contains("Ball.h"), "{}", stale[0].1);
    let dead = pairs(ext.run_check("dead-cover", &v, None).unwrap());
    assert_eq!(
        dead,
        vec![(
            "ball".into(),
            "covers `Source/Gone/*.cpp`, which matches no file".into()
        )]
    );
    let unknown = pairs(ext.run_check("unknown-verified", &v, None).unwrap());
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].0, "odd");

    let out = ext
        .run_command(
            "pages",
            &["Source/Ball/Ball.h".into(), "Source/Turn/Turn.cpp".into()],
            false,
            &v,
            None,
        )
        .unwrap();
    assert_eq!(
        out,
        "Source/Ball/Ball.h  <- ball\nSource/Turn/Turn.cpp  <- odd, turn"
    );
    let out = ext
        .run_command("uncovered", &["Source".into()], false, &v, None)
        .unwrap();
    assert_eq!(out, "1 source files no page covers:\nSource/Loose/Loose.cpp");
    // A path that tries to leave the repository is refused by the host.
    let err = ext
        .run_command("uncovered", &["../x".into()], false, &v, None)
        .unwrap_err();
    assert!(err.contains("isn't a folder inside the repository"), "{err}");
}

#[test]
fn repo_needs_the_capability() {
    let Some(ext) = built("test-extension") else {
        return;
    };
    let (_d, wiki) = code_and_wiki();
    let v = Vault::open(&wiki).unwrap();
    let err = ext.run_command("repo-root", &[], false, &v, None).unwrap_err();
    assert!(err.contains("didn't ask for the 'repo' capability"), "{err}");
}

#[test]
fn an_extension_brings_callouts_and_hides_lines() {
    use lorewright_core::visibility::Audience;
    let Some(ext) = built("test-extension") else {
        return;
    };
    let body = "Open text.\n> [!whisper] To Kas\n> The gate is unguarded.\nGM: the gate is a trap.\n## Behind the Screen\nNotes.\n";
    assert_eq!(ext.run_visibility(body).unwrap().len(), 1);
    let p = ExtensionPlugin::new(ext);
    let callouts = p.callouts();
    assert_eq!(callouts.len(), 1);
    assert_eq!(callouts[0].name, "whisper");
    assert_eq!(callouts[0].colour, "#7A5FA8");
    let mut hidden: Vec<_> = p
        .visibility(body)
        .into_iter()
        .map(|h| (h.lines, h.from))
        .collect();
    hidden.sort_by_key(|(l, _)| l.start);
    assert_eq!(
        hidden,
        vec![
            (1..3, Audience::Players),
            (3..4, Audience::Players),
            (4..7, Audience::Public),
        ]
    );
    // An extension that can't say keeps the whole body from the players.
    let failed = p.visibility("FAIL\nmore");
    assert_eq!(failed.len(), 1);
    assert_eq!(
        (failed[0].lines.clone(), failed[0].from),
        (0..2, Audience::Players)
    );
}

#[test]
fn an_extension_importer_reads_the_files_it_asked_for() {
    let Some(ext) = built("test-extension") else {
        return;
    };
    let p = ExtensionPlugin::new(ext);
    let importers = p.importers();
    assert_eq!(importers.len(), 1);
    assert_eq!(importers[0].name, "roster");
    let src = tempfile::tempdir().unwrap();
    std::fs::write(src.path().join("a.txt"), "Mira, Orien\nTal\n").unwrap();
    std::fs::write(src.path().join("skip.md"), "Not, Read\n").unwrap();
    std::fs::create_dir(src.path().join(".hidden")).unwrap();
    std::fs::write(src.path().join(".hidden/b.txt"), "Ghost\n").unwrap();
    let (_d, v) = vault();
    let mut options = std::collections::BTreeMap::new();
    options.insert("status".to_string(), "draft".to_string());
    let cx = lorewright_plugin::ImportCx {
        vault: &v,
        schema: None,
        source: src.path(),
        options: &options,
        importer: "roster",
    };
    let made = (importers[0].run)(&cx).unwrap();
    let names: Vec<_> = made.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["Mira", "Tal"]);
    assert_eq!(made[0].traits, ["character"]);
    assert_eq!(
        made[0].fields,
        vec![
            ("status".to_string(), vec!["draft".to_string()]),
            ("house".to_string(), vec!["[[Orien]]".to_string()]),
        ]
    );
}

#[test]
fn an_extension_adds_a_build_step() {
    let Some(ext) = built("test-extension") else {
        return;
    };
    let p = ExtensionPlugin::new(ext);
    let steps = p.build_steps();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].name, "mark-places");
    let (_d, v) = vault();
    let mut ops = lorewright_core::ops::Ops::new(&v, None, "build");
    let cx = lorewright_plugin::BuildCx {
        step: "mark-places",
        steps: &[],
        notes: &[],
        dry_run: true,
    };
    let lines = (steps[0].run)(&cx, &mut ops).unwrap();
    assert_eq!(lines, ["mark-places: 1 places"]);
    let plan = ops.plan();
    assert_eq!(plan.edits.len(), 1);
    let after = plan.edits[0].after.as_deref().unwrap();
    assert!(after.contains("seen:") && after.contains("yes"), "{after}");
}

const PUBLISH_BEFORE: &str = "publish.before";

#[test]
fn an_extension_answers_at_hook_points() {
    use lorewright_core::hook::{self, HookCx};
    use lorewright_core::{Gate, Tx};
    let Some(ext) = built("test-extension") else {
        return;
    };
    let p = ExtensionPlugin::new(ext);
    // `publish.before` is the Publish plugin's point; this stands in for it.
    struct Publisher;
    impl Plugin for Publisher {
        fn info(&self) -> lorewright_plugin::Info {
            lorewright_plugin::Info {
                id: "publish",
                name: "Publish",
                about: "",
                kind: lorewright_plugin::Kind::Tool,
                on_by_default: true,
                experimental: false,
            }
        }
        fn points(&self) -> Vec<hook::Point> {
            vec![hook::Point::new(PUBLISH_BEFORE, hook::Kind::Gate, "before pushing").refusing()]
        }
    }
    static PUBLISHER: Publisher = Publisher;
    let plugins = lorewright_plugin::Plugins::new(vec![&PUBLISHER, p]);
    let mut switches = lorewright_plugin::Settings::default();
    // With Publish off its point is gone: the hook there is dropped, and that is reported.
    switches.set(&PUBLISHER.info(), false);
    plugins.installed(&switches, None).with(|| {
        assert_eq!(hook::at(PUBLISH_BEFORE).len(), 0);
        assert_eq!(hook::at(hook::NOTE_SAVING).len(), 1);
    });
    assert!(
        hook::troubles().iter().any(|t| t.point == PUBLISH_BEFORE
            && t.plugin == "test-extension"
            && t.what.starts_with("no such point")),
        "{:?}",
        hook::troubles()
    );
    switches.set(&PUBLISHER.info(), true);
    let _pinned = snapshot::pin(plugins.installed(&switches, None).into_snapshot().settled());
    assert_eq!(p.hooks().len(), 3);
    assert_eq!(hook::at(PUBLISH_BEFORE).len(), 1);

    // A gate.
    let secret = ["Secret plans.md".to_string()];
    let cx = HookCx {
        files: &secret,
        ..HookCx::new(PUBLISH_BEFORE)
    };
    let refused = hook::gate(&cx).unwrap_err();
    assert_eq!(refused.reason, "Secret notes stay home");
    assert!(hook::gate(&HookCx::new(PUBLISH_BEFORE)).is_ok());
    // One that breaks can't have looked for secrets, so nothing is published.
    for (file, why) in [
        ("Unsure.md", "can't tell"),
        ("Panic.md", "crashed"),
        // The fuel or the time limit, whichever this machine reaches first.
        ("Forever.md", "too "),
    ] {
        let files = [file.to_string()];
        let cx = HookCx {
            files: &files,
            ..HookCx::new(PUBLISH_BEFORE)
        };
        let r = hook::gate(&cx).unwrap_err();
        assert!(r.reason.contains(why), "{file}: {r}");
    }

    // A pipeline and an event, through an ordinary save.
    let (d, v) = vault();
    let mut tx = Tx::new(&v, "write");
    tx.write("Ping.md", "---\ncomponents: [place]\n---\nteh bell\n");
    let c = tx.plan(None).commit(Gate::Warn, None).unwrap();
    let ping = std::fs::read_to_string(d.path().join("Ping.md")).unwrap();
    assert!(ping.ends_with("the bell\n"), "{ping}");
    assert_eq!(c.followed.len(), 1, "{:?}", hook::troubles());
    assert_eq!(c.followed, ["Ashford.md"]);
}

#[test]
fn an_extension_has_settings() {
    use lorewright_plugin::{SettingKind, config};
    let Some(ext) = built("test-extension") else {
        return;
    };
    let p = ExtensionPlugin::new(ext);
    let s = p.settings();
    assert_eq!(s.len(), 2);
    let strict = s.iter().find(|s| s.key == "strict").unwrap();
    assert_eq!(
        (strict.kind, strict.default, strict.label),
        (SettingKind::Flag, "false", "strict")
    );
    let typo = s.iter().find(|s| s.key == "typo").unwrap();
    assert_eq!(typo.default, "teh");
    let (d, _v) = vault();
    config::set(d.path(), "test-extension", &s, "typo", "hte").unwrap();
    let plugins = lorewright_plugin::Plugins::new(vec![p]);
    let installed = plugins.installed(&lorewright_plugin::Settings::default(), Some(d.path()));
    let _pinned = snapshot::pin(installed.into_snapshot().settled());
    // The extension reads it back from inside the sandbox.
    let cx = lorewright_core::hook::HookCx::new(lorewright_core::hook::NOTE_SAVING);
    let out = p_text(&plugins, &cx, "hte cat");
    assert_eq!(out, "the cat");
    config::reset(d.path(), "test-extension").unwrap();
    assert_eq!(p_text(&plugins, &cx, "teh cat"), "the cat");
}

/// Run the plugin's note.saving hook on `text`.
fn p_text(plugins: &lorewright_plugin::Plugins, cx: &lorewright_core::hook::HookCx, text: &str) -> String {
    let p = plugins.get("test-extension").unwrap();
    let h = p
        .hooks()
        .into_iter()
        .find(|h| h.point == lorewright_core::hook::NOTE_SAVING)
        .unwrap();
    let lorewright_core::hook::Handler::Pipeline(run) = h.run else {
        panic!("not a pipeline")
    };
    let mut t = text.to_string();
    let cx = lorewright_core::hook::HookCx {
        plugin: "test-extension",
        ..*cx
    };
    run(&cx, &mut t).unwrap();
    t
}

#[test]
fn an_extension_draws_blocks_and_completes() {
    use lorewright_core::complete::CompleteCx;
    let Some(ext) = built("test-extension") else {
        return;
    };
    let p = ExtensionPlugin::new(ext);
    let r = p.renderers();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].lang, "shout");
    assert_eq!((r[0].run)("shout", "hi").unwrap(), "**HI**");
    assert!((r[0].run)("shout", "").is_err());
    let c = p.completions();
    assert_eq!(c.len(), 1);
    let (_d, v) = vault();
    let cx = CompleteCx {
        plugin: "test-extension",
        vault: Some(&v),
        schema: None,
        note: None,
        line: "Met @Ka",
        frontmatter: false,
    };
    let got = (c[0].run)(&cx);
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].insert.as_str(), got[0].replace), ("[[Kas]]", 3));
}

#[test]
fn an_extension_draws_a_panel() {
    use lorewright_extension_host::UiKind;
    let Some(ext) = built("test-extension") else {
        return;
    };
    let p = ExtensionPlugin::new(ext);
    let panels = &p.ext.manifest.panels;
    assert_eq!(panels.get("links").map(|d| d.title.as_str()), Some("Links"));
    let (_d, v) = vault();
    let none = p.ext.run_panel("links", None, &v, None).unwrap();
    assert_eq!(none.len(), 1);
    assert_eq!(none[0].kind, UiKind::Muted);
    let lines = p.ext.run_panel("links", Some("Kas"), &v, None).unwrap();
    let kinds: Vec<_> = lines.iter().map(|n| n.kind).collect();
    assert_eq!(kinds[..3], [UiKind::Heading, UiKind::Field, UiKind::Divider]);
    let notes: Vec<_> = lines
        .iter()
        .filter(|n| n.kind == UiKind::Note)
        .map(|n| (n.target.as_str(), n.depth))
        .collect();
    assert!(
        notes.contains(&("Empire", 1)) && notes.contains(&("Ashford", 1)),
        "{notes:?}"
    );
    assert!(p.ext.run_panel("nope", None, &v, None).is_err());
}
