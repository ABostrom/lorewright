use super::*;

fn vault(files: &[(&str, &str)]) -> (std::path::PathBuf, Vault) {
    // The hiders a vault has by default: GM notes and knowledge.
    lorewright_plugin::Plugins::new(vec![
        &lorewright_gm_notes::GM_NOTES,
        &lorewright_knowledge::KNOWLEDGE,
    ])
    .install_visibility(&Default::default());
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
        "---\ncomponents: [settlement]\nprovince: \"[[Vasir]]\"\nleadership:\n  - \"[[Reeve Ammon]]\"\n  - \"[[The Hidden Hand]]\"\nsecret_ally: \"[[The Hidden Hand]]\"\n---\nA town under [[Reeve Ammon|the reeve]]. %% note to self %%\nRumour: [[The Hidden Hand]].\n\n> [!warning] Behind the screen\n> The reeve is a traitor.\n\n> [!truth]\n> The well is poisoned.\n\n> [!truth]\n> secret:: false\n> The river floods each spring.\n\n![[greyvale.jpg]]\n",
    ),
    (
        "People/Reeve Ammon.md",
        "---\ncomponents: [character]\n---\nKeeps [[Greyvale]].\n",
    ),
    (
        "Places/Vasir.md",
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
    let sel = Selection::new(&v, None, Audience::Public, None).unwrap();
    let j = to_json(&sel);
    let names: Vec<&str> = j["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Greyvale", "Reeve Ammon"]);
    let g = &j["notes"][0];
    // Hidden notes vanish from fields, single links too.
    assert_eq!(g["fields"]["leadership"], json!(["Reeve Ammon"]));
    assert!(g["fields"].get("province").is_none(), "{g}");
    assert!(g["fields"].get("secret_ally").is_none());
    assert_eq!(g["links"]["leadership"], json!(["Reeve Ammon"]));
    let text = g["text"].as_str().unwrap();
    assert!(text.contains("[[Reeve Ammon|the reeve]]"), "{text}");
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

#[test]
fn gm_keeps_everything_but_comments() {
    let (dir, v) = vault(FILES);
    let sel = Selection::new(&v, None, Audience::Gm, Some("settlement || faction")).unwrap();
    let j = to_json(&sel);
    assert_eq!(j["notes"].as_array().unwrap().len(), 2);
    let g = &j["notes"][0];
    assert_eq!(
        g["fields"]["province"],
        json!("Vasir"),
        "outside the set: a plain name"
    );
    assert_eq!(g["links"]["secret_ally"], json!(["The Hidden Hand"]));
    let text = g["text"].as_str().unwrap();
    assert!(text.contains("traitor") && text.contains("poisoned") && !text.contains("note to self"));
    // Reeve Ammon is outside the set now: plain words.
    assert!(text.contains("under the reeve."), "{text}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn foundry_entries_link_by_fixed_ids() {
    let (dir, v) = vault(FILES);
    let sel = Selection::new(&v, None, Audience::Public, None).unwrap();
    let docs = to_foundry(&sel);
    assert_eq!(docs.len(), 2);
    let (name, g) = &docs[0];
    assert_eq!(name, "Greyvale");
    let id = foundry_id("Greyvale");
    assert_eq!(id.len(), 16);
    assert!(id.chars().all(|c| c.is_ascii_alphanumeric()));
    assert_eq!(g["_id"], json!(id));
    assert_ne!(g["pages"][0]["_id"], g["_id"]);
    let html = g["pages"][0]["text"]["content"].as_str().unwrap();
    let link = format!("@UUID[JournalEntry.{}]{{the reeve}}", foundry_id("Reeve Ammon"));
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
    assert!(html.contains("<strong>Leadership</strong>: Reeve Ammon"));
    assert_eq!(g["flags"]["lorewright"]["folder"], json!("Settlement"));

    let out = dir.join("out");
    assert_eq!(write(&sel, Format::Foundry, &out).unwrap(), 2);
    assert!(out.join("import.js").is_file() && out.join("foundry/Greyvale.json").is_file());
    let index: Vec<String> =
        serde_json::from_str(&std::fs::read_to_string(out.join("foundry/index.json")).unwrap()).unwrap();
    assert_eq!(index, ["Greyvale.json", "Reeve Ammon.json"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn exporters_get_a_bundle_and_cannot_write_outside() {
    let (dir, v) = vault(FILES);
    let sel = Selection::new(&v, None, Audience::Public, None).unwrap();
    let b = bundle(&sel);
    assert_eq!(b["audience"], json!("public"));
    let g = b["notes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == json!("Greyvale"))
        .unwrap();
    let html = g["html"].as_str().unwrap();
    assert!(html.contains("href=\"#/n/Reeve%20Ammon\""), "{html}");
    assert!(!html.contains("traitor"), "{html}");

    let out = dir.join("out");
    for bad in ["../escape.txt", "/etc/escape.txt", "a/../../b", ""] {
        let f = OutFile {
            path: bad.into(),
            contents: vec![],
        };
        assert!(save(&[f], &out).is_err(), "{bad} was allowed");
    }
    let f = OutFile {
        path: "deep/ok.txt".into(),
        contents: b"fine".to_vec(),
    };
    save(&[f], &out).unwrap();
    assert_eq!(std::fs::read_to_string(out.join("deep/ok.txt")).unwrap(), "fine");
    let _ = std::fs::remove_dir_all(dir);
}
