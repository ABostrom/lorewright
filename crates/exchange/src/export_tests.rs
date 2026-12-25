use lorewright_export::foundry_id;

use super::*;

fn vault(files: &[(&str, &str)]) -> (std::path::PathBuf, Vault) {
    // The hiders a vault has by default (GM notes and knowledge), and the formats.
    lorewright_plugin::Plugins::new(vec![
        &lorewright_export::EXPORT,
        &lorewright_gm_notes::GM_NOTES,
        &lorewright_knowledge::KNOWLEDGE,
    ])
    .install(&Default::default(), None);
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("lw-export-{}-{k}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (rel, text) in files {
        let p = dir.join("docs").join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let v = Vault::open(&dir).unwrap();
    (dir, v)
}

const FILES: &[(&str, &str)] = &[
    (
        "Places/Greyvale.md",
        "---\ncomponents: [settlement]\nprovince: \"[[Varne]]\"\nleadership:\n  - \"[[Reeve Aldan]]\"\n  - \"[[The Hidden Hand]]\"\nsecret_ally: \"[[The Hidden Hand]]\"\n---\nA town under [[Reeve Aldan|the reeve]]. %% note to self %%\nRumour: [[The Hidden Hand]].\n\n> [!warning] Behind the screen\n> The reeve is a traitor.\n\n> [!truth]\n> The well is poisoned.\n\n> [!truth]\n> secret:: false\n> The river floods each spring.\n\n![[greyvale.jpg]]\n",
    ),
    (
        "People/Reeve Aldan.md",
        "---\ncomponents: [character]\n---\nKeeps [[Greyvale]].\n",
    ),
    (
        "Places/Varne.md",
        "---\ncomponents: [region]\npublish: false\n---\nHidden region.\n",
    ),
    (
        "Story/The Hidden Hand.md",
        "---\ncomponents: [faction]\n---\nA cabal.\n",
    ),
];

#[test]
fn public_json_hides_what_the_wiki_hides() {
    let (dir, v) = vault(FILES);
    let sel = Selection::new(&v, None, Trust::Public, None).unwrap();
    let j = to_json(&sel);
    let names: Vec<&str> = j["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Greyvale", "Reeve Aldan"]);
    let g = &j["notes"][0];
    // Hidden notes vanish from fields, single links too.
    assert_eq!(g["fields"]["leadership"], json!(["Reeve Aldan"]));
    assert!(g["fields"].get("province").is_none(), "{g}");
    assert!(g["fields"].get("secret_ally").is_none());
    assert_eq!(g["links"]["leadership"], json!(["Reeve Aldan"]));
    let text = g["text"].as_str().unwrap();
    assert!(text.contains("[[Reeve Aldan|the reeve]]"), "{text}");
    for gone in [
        "note to self",
        "traitor",
        "poisoned",
        "greyvale.jpg",
        "[[The Hidden Hand]]",
    ] {
        assert!(!text.contains(gone), "{gone} leaked: {text}");
    }
    assert!(text.contains("floods each spring"));
    let _ = std::fs::remove_dir_all(dir);
}

/// A Markdown link says a note's name by its path, so one to a hidden note goes too, however it is written.
#[test]
fn a_markdown_link_never_names_a_hidden_note() {
    let (dir, v) = vault(&[
        (
            "Mill.md",
            "---\nowner: \"[him](Sub/Hidden.md)\"\nseen_by: [\"[him](Sub/Hidden.md)\", \"[Bram](Bram.md)\"]\n\
             met: \"[[Bram]] and [[Hidden]]\"\nties:\n  - \"[[Hidden]]\"\n---\n\
             See [the stranger](Sub/Hidden.md), [him](Elsewhere/Hidden.md \"a title\"), [the smith](Bram.md) and \
             [![a](a.png)](Sub/Hidden.md). A [man][r], [r][], [ok][b].<!-- his debt -->\n\n[r]: Sub/Hidden.md\n[b]: https://example.org\n\n\
             ```mermaid\ngraph TD\n%% his lair\nA-->B\n%% his plan\n```\n",
        ),
        ("Bram.md", "A smith.\n"),
        ("Sub/Hidden.md", "---\npublish: false\n---\nHim.\n"),
    ]);
    let sel = Selection::new(&v, None, Trust::Public, None).unwrap();
    let whole = bundle(&sel);
    let all = whole.to_string();
    for gone in ["Hidden", "his lair", "his plan", "his debt"] {
        assert!(!all.contains(gone), "{gone} leaked: {all}");
    }
    let mill = &whole["notes"][1];
    assert_eq!(
        mill["fields"],
        json!({"seen_by": ["Bram"], "ties": []}),
        "a field that points at one goes"
    );
    assert_eq!(mill["links"], json!({"seen_by": ["Bram"]}));
    let text = mill["text"].as_str().unwrap();
    assert!(
        text.contains("See the stranger, him, [[Bram|the smith]] and "),
        "{text}"
    );
    assert!(text.contains("A man, r, [ok][b]."), "{text}");
    assert!(
        text.contains("[b]: https://example.org") && text.contains("A-->B"),
        "{text}"
    );
    let html = mill["html"].as_str().unwrap();
    assert!(html.contains("href=\"#/n/Bram\""), "{html}");

    // Its keeper has it all.
    let j = to_json(&Selection::new(&v, None, Trust::Full, None).unwrap());
    let mill = &j["notes"][2];
    assert_eq!(mill["fields"]["owner"], json!("Hidden"));
    assert!(
        ["[[Hidden|the stranger]]", "<!-- his debt -->"]
            .iter()
            .all(|t| mill["text"].as_str().unwrap().contains(t)),
        "{mill}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn gm_keeps_everything_but_comments() {
    let (dir, v) = vault(FILES);
    let sel = Selection::new(&v, None, Trust::Full, Some("settlement || faction")).unwrap();
    let j = to_json(&sel);
    assert_eq!(j["notes"].as_array().unwrap().len(), 2);
    let g = &j["notes"][0];
    assert_eq!(
        g["fields"]["province"],
        json!("Varne"),
        "outside the set: a plain name"
    );
    assert_eq!(g["links"]["secret_ally"], json!(["The Hidden Hand"]));
    let text = g["text"].as_str().unwrap();
    assert!(text.contains("traitor") && text.contains("poisoned") && !text.contains("note to self"));
    // Reeve Aldan is outside the set now: plain words.
    assert!(text.contains("under the reeve."), "{text}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn foundry_entries_link_by_fixed_ids() {
    let (dir, v) = vault(FILES);
    let sel = Selection::new(&v, None, Trust::Public, None).unwrap();
    let out = dir.join("out");
    assert_eq!(write(&sel, "foundry", &out), 4);
    let g: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("foundry/Greyvale.json")).unwrap()).unwrap();
    assert_eq!(g["name"], json!("Greyvale"));
    let id = foundry_id("Greyvale");
    assert_eq!(id.len(), 16);
    assert!(id.chars().all(|c| c.is_ascii_alphanumeric()));
    assert_eq!(g["_id"], json!(id));
    assert_ne!(g["pages"][0]["_id"], g["_id"]);
    let html = g["pages"][0]["text"]["content"].as_str().unwrap();
    let link = format!("@UUID[JournalEntry.{}]{{the reeve}}", foundry_id("Reeve Aldan"));
    assert!(html.contains(&link), "{html}");
    // A body link to a hidden note is plain words, as on the public site; never a journal link.
    assert!(
        !html.contains("traitor") && html.contains("Rumour: The Hidden Hand."),
        "{html}"
    );
    assert!(
        !html.contains("secret::") && html.contains("floods each spring"),
        "{html}"
    );
    assert!(html.contains("<strong>Leadership</strong>: Reeve Aldan"));
    assert_eq!(g["flags"]["lorewright"]["folder"], json!("Settlement"));

    assert!(out.join("import.js").is_file());
    let index: Vec<String> =
        serde_json::from_str(&std::fs::read_to_string(out.join("foundry/index.json")).unwrap()).unwrap();
    assert_eq!(index, ["Greyvale.json", "Reeve Aldan.json"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// Run one of the installed exporters; how many files it wrote.
fn write(sel: &Selection, format: &str, out: &Path) -> usize {
    let e = exporters().into_iter().find(|e| e.name == format).unwrap();
    run(&e, sel, None, &Default::default(), out).unwrap()
}

#[test]
fn json_is_the_bundle_without_its_html() {
    let (dir, v) = vault(FILES);
    let sel = Selection::new(&v, None, Trust::Public, None).unwrap();
    let out = dir.join("out");
    assert_eq!(write(&sel, "json", &out), 1);
    let lore: Value = serde_json::from_str(&std::fs::read_to_string(out.join("lore.json")).unwrap()).unwrap();
    assert_eq!(lore, to_json(&sel));
    let _ = std::fs::remove_dir_all(dir);
}

/// Links go by the note's own name in Foundry, however the text names it.
#[test]
fn foundry_follows_a_link_by_path() {
    let (dir, v) = vault(&[
        ("Gods/Velda.md", "A lich.\n"),
        ("Cult.md", "Serves [[Gods/velda|the Quiet One]].\n"),
    ]);
    let sel = Selection::new(&v, None, Trust::Public, None).unwrap();
    let out = dir.join("out");
    write(&sel, "foundry", &out);
    let cult = std::fs::read_to_string(out.join("foundry/Cult.json")).unwrap();
    let link = format!("@UUID[JournalEntry.{}]{{the Quiet One}}", foundry_id("Velda"));
    assert!(cult.contains(&link), "{cult}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The command is Lorewright's: with the formats' plugin off it is still there, and says so.
#[test]
fn without_formats_the_command_says_where_they_are() {
    let none = lorewright_plugin::Plugins::new(vec![]);
    none.installed(&Default::default(), None).with(|| {
        let v = Vault::empty();
        let cx = CommandCx::new(Path::new("."), &v, None, "export");
        let why = run_export(&cx, &[]).unwrap_err();
        assert!(why.contains("plugins --on export"), "{why}");
    });
}

#[test]
fn exporters_get_a_bundle_and_cannot_write_outside() {
    let (dir, v) = vault(FILES);
    let sel = Selection::new(&v, None, Trust::Public, None).unwrap();
    let b = bundle(&sel);
    assert_eq!(b["audience"], json!("public"));
    let g = b["notes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == json!("Greyvale"))
        .unwrap();
    let html = g["html"].as_str().unwrap();
    assert!(html.contains("href=\"#/n/Reeve%20Aldan\""), "{html}");
    assert!(!html.contains("traitor"), "{html}");

    let out = dir.join("out");
    for bad in ["../escape.txt", "/etc/escape.txt", "a/../../b", ""] {
        let f = OutFile::new(bad, vec![]);
        assert!(save(&[f], &out).is_err(), "{bad} was allowed");
    }
    let f = OutFile::new("deep/ok.txt", b"fine".to_vec());
    save(&[f], &out).unwrap();
    assert_eq!(std::fs::read_to_string(out.join("deep/ok.txt")).unwrap(), "fine");
    let _ = std::fs::remove_dir_all(dir);
}
