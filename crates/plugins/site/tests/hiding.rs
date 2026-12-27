//! What a site shows of other plugins' data: everything on a GM site, nothing secret on a public
//! one, and nothing at all from a plugin that is off or was never installed.

use std::path::Path;

use std::sync::Arc;

use lorewright_core::{Vault, visibility};
use lorewright_plugin::{CommandCx, Plugin, Plugins, Settings};
use serde_json::Value;

/// The site as written: every note's extras by name, the maps, and all of its text.
struct Built {
    notes: Value,
    maps: Value,
    text: String,
    handouts: usize,
}

impl Built {
    fn extra(&self, note: &str) -> Value {
        let all = self.notes.as_array().unwrap();
        let n = all.iter().find(|n| n["n"] == note).unwrap();
        n["x"].clone()
    }

    /// Who `note`'s family list names, as "Name: word".
    fn family(&self, note: &str) -> Vec<String> {
        let kin = self.extra(note)["fam"].as_array().cloned().unwrap_or_default();
        kin.iter()
            .map(|k| {
                let at = k[0].as_u64().unwrap() as usize;
                let name = self.notes[at]["n"].as_str().unwrap();
                format!("{name}: {}", k[1].as_str().unwrap())
            })
            .collect()
    }
}

fn build(root: &Path, public: bool) -> Built {
    let vault = Vault::open(root).unwrap();
    let out = tempfile::tempdir().unwrap();
    let mut args = vec!["--out".to_string(), out.path().display().to_string()];
    if public {
        args.push("--public".into());
    }
    let cx = CommandCx::new(root, &vault, None, "site").quiet(true);
    let site = lorewright_site_plugin::SITE.commands()[0];
    site.call(&cx, &args).unwrap();
    let text = std::fs::read_to_string(out.path().join("vault.json")).unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    Built {
        notes: v["notes"].clone(),
        maps: v["maps"].clone(),
        text,
        handouts: std::fs::read_dir(out.path().join("handouts")).map_or(0, |d| d.count()),
    }
}

/// The site command's answer, written to a folder that is thrown away.
fn try_site(root: &Path, extra: &[&str]) -> Result<String, String> {
    let vault = Vault::open(root).unwrap();
    let out = tempfile::tempdir().unwrap();
    let mut args = vec!["--out".to_string(), out.path().display().to_string()];
    args.extend(extra.iter().map(|s| s.to_string()));
    let cx = CommandCx::new(root, &vault, None, "site").quiet(true);
    lorewright_site_plugin::SITE.commands()[0].call(&cx, &args)
}

/// A switched-off plugin's hider, as the registry records it.
struct Off(&'static dyn Plugin);

impl visibility::Hider for Off {
    fn hidden(&self, body: &str) -> Vec<visibility::Hidden> {
        self.0.hides().map_or_else(Vec::new, |f| f(body))
    }
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

// One test: which plugins are installed is shared by the whole process.
#[test]
fn a_site_shows_each_reader_only_their_part() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let person = |fm: &str, body: &str| format!("---\ncomponents: [character]\n{fm}\n---\n{body}\n");
    let child_of = |p: &str| format!("gender: female\nparents:\n  - \"[[{p}]]\"");
    write(root, "docs/Aldo.md", &person("gender: male", ""));
    write(root, "docs/Dara.md", &person(&child_of("Aldo"), ""));
    // A brother kept off the public site, and his wife, who isn't.
    let esk = "gender: male\npublish: false\nparents:\n  - \"[[Aldo]]\"";
    write(root, "docs/Esk.md", &person(esk, ""));
    write(
        root,
        "docs/Fen.md",
        &person("gender: female\nspouse: \"[[Esk]]\"", ""),
    );
    // Dara's real father, and what is said about her, are the GM's.
    write(root, "docs/Cato.md", &person("gender: male", ""));
    write(
        root,
        "docs/Gil.md",
        &person(
            "gender: male",
            "> [!truth] Of Cato's blood\n> parents:: [[Cato]]\n\nOpen words.",
        ),
    );
    write(
        root,
        "docs/Story/Letter.md",
        "---\ncomponents: [handout]\nformat: letter\n---\n> [!quote] For the players\n> Come soon.\n",
    );
    // Where the lamp is, and what it does to its bearer, are the GM's; that there is a lamp isn't.
    write(
        root,
        "docs/Lamp.md",
        "---\ncomponents: [item]\nkind: lantern\nlocation: \"[[Cato]]\"\ncurse: drowns whoever holds it\nhidden_fields: [location, curse]\n---\n",
    );
    image(root);

    // Nothing installed: nothing extra, on either site.
    for public in [true, false] {
        let s = build(root, public);
        assert_eq!(s.extra("Dara"), Value::Null);
        assert_eq!((s.maps.as_array().unwrap().len(), s.handouts), (0, 0));
    }

    let plugins = Plugins::new(vec![
        &lorewright_ties::TIES,
        &lorewright_lineage::LINEAGE,
        &lorewright_knowledge::KNOWLEDGE,
        &lorewright_handout::HANDOUT,
        &lorewright_map::MAP,
        &lorewright_gm_notes::GM_NOTES,
    ]);
    let mut settings = Settings::default();
    plugins.install(&settings, None);

    let public = build(root, true);
    assert_eq!(public.family("Dara"), ["Aldo: father"]);
    // Aldo is her father-in-law only through Esk, so saying so would give him away.
    assert!(public.family("Fen").is_empty());
    assert_eq!(public.extra("Gil"), Value::Null);
    assert_eq!(public.extra("Cato"), Value::Null);
    assert_eq!(public.handouts, 0);
    assert_eq!(public.maps.as_array().unwrap().len(), 1);
    assert!(public.maps[0]["features"]["Aldo"].is_object());
    assert!(public.maps[0]["features"]["Esk"].is_null());
    // Nor does her own page name her husband.
    assert!(!public.text.contains("Esk"), "{}", public.text);
    for word in ["secret", "Cato's blood", "Come soon", "claims", "handouts/"] {
        assert!(!public.text.contains(word), "{word} is on the public site");
    }

    let lamp = |site: &Built| {
        let all = site.notes.as_array().unwrap();
        let lamp = all.iter().find(|n| n["n"] == "Lamp").unwrap();
        (
            lamp["fm"].as_str().unwrap().to_string(),
            lamp["o"].as_array().unwrap().len(),
        )
    };
    assert_eq!(
        lamp(&public),
        ("components: [item]\nkind: lantern".to_string(), 0)
    );
    for word in ["drowns", "curse", "hidden_fields"] {
        assert!(!public.text.contains(word), "{word} is on the public site");
    }

    let gm = build(root, false);
    assert!(lamp(&gm).0.contains("drowns") && lamp(&gm).1 == 1);
    assert!(gm.family("Dara").contains(&"Esk: brother".to_string()));
    assert_eq!(gm.family("Gil"), ["Cato: father (secret)"]);
    assert_eq!(gm.extra("Gil")["claims"][0]["title"], "Of Cato's blood");
    assert!(gm.extra("Letter")["handout"].is_string());
    assert_eq!(gm.handouts, 1);

    // Each part goes with its plugin.
    for p in ["knowledge", "handout", "map"] {
        settings.plugins.insert(p.into(), false);
    }
    plugins.install(&settings, None);
    // With Knowledge off, Gil's secret would go out: a public site is refused, naming the plugin
    // and the note, unless asked for anyway. A GM site carries everything, so it is never refused.
    visibility::set_idle(vec![visibility::Idle {
        id: "knowledge",
        name: "Knowledge",
        hider: Arc::new(Off(&lorewright_knowledge::KNOWLEDGE)),
    }]);
    let err = try_site(root, &["--public"]).unwrap_err();
    assert!(
        err.contains("Knowledge (knowledge) is off, and 1 note(s) hold what it hides: Gil"),
        "{err}"
    );
    assert!(try_site(root, &["--public", "--allow-unhidden"]).is_ok());
    assert!(try_site(root, &[]).is_ok());
    visibility::set_idle(Vec::new());
    let gm = build(root, false);
    assert_eq!(gm.extra("Gil"), Value::Null);
    assert_eq!(gm.handouts, 0);
    assert!(gm.maps.as_array().unwrap().is_empty());
    assert!(gm.family("Dara").contains(&"Esk: brother".to_string()));
    // Lineage reads the ties itself when Ties is off.
    settings.plugins.insert("ties".into(), false);
    plugins.install(&settings, None);
    assert!(
        build(root, false)
            .family("Dara")
            .contains(&"Esk: brother".to_string())
    );
    settings.plugins.insert("lineage".into(), false);
    plugins.install(&settings, None);
    assert_eq!(build(root, false).extra("Dara"), Value::Null);
}

/// A tiny world map with a public and a hidden note on it.
fn image(root: &Path) {
    write(
        root,
        "maps/world.json",
        r#"{"image": "world.png", "features": {
            "Aldo": {"kind": "point", "at": [0.2, 0.2]}, "Esk": {"kind": "point", "at": [0.8, 0.8]}}}"#,
    );
    let one_pixel: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0,
        58, 126, 155, 85, 0, 0, 0, 10, 73, 68, 65, 84, 120, 156, 99, 96, 0, 0, 0, 2, 0, 1, 72, 175, 164, 113,
        0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    std::fs::write(root.join("maps/world.png"), one_pixel).unwrap();
}
