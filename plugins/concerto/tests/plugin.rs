//! The exporter over a small world on disk, handed what Lorewright hands it.

use std::collections::BTreeMap;

use concerto::CONCERTO;
use lorewright_exchange::export::{Selection, bundle};
use lorewright_plugin_kit::core::{Schema, Vault, visibility};
use lorewright_plugin_kit::plugin::{ExportCx, Plugin, Trust};
use serde_json::{Value, json};

const WORLD: [(&str, &str); 8] = [
    (
        ".types/_common.toml",
        "[fields]\nstatus = { type = \"enum\", values = [\"stub\", \"canon\"] }\ntags = { type = \"list<text>\" }\n",
    ),
    (
        ".types/character.toml",
        "name = \"character\"\n[fields]\nfriends = { type = \"list<link>\", to = [\"character\"] }\n",
    ),
    (
        ".types/faction.toml",
        "name = \"faction\"\n[fields]\nmotto = { type = \"text\" }\n",
    ),
    (
        ".types/settlement.toml",
        "name = \"settlement\"\n[fields]\nsize = { type = \"enum\", values = [\"hamlet\", \"town\"] }\n",
    ),
    (
        "Old/Vel.md",
        "---\ncomponents: [settlement]\nsize: town\n---\n# Vel\n\nAbove the flood line.\n",
    ),
    (
        "People/Oda Fenn.md",
        "---\ncomponents: [character]\nstatus: canon\nfriends:\n  - \"[[Places/Vel]]\"\n  - \"[[Vel]]\"\n  \
         - \"[[The Heir]]\"\n  - \"[[Nobody Yet]]\"\n  - Wren\n---\n# Oda Fenn\n\nBorn in [[Old/Vel|the \
         old village]].\n\n%% Writes to [[Places/Vel]]. %%\n",
    ),
    (
        "Places/Vel.md",
        "---\ncomponents: [settlement]\nsize: hamlet\ntags: [trade/salt]\n---\n# Vel\n\nHuts. #marsh\n",
    ),
    (
        "Story/The Heir.md",
        "---\ncomponents: [character]\npublish: false\n---\n# The Heir\n",
    ),
];

fn export(audience: Trust, options: &[(&str, &str)]) -> (String, String) {
    let folder = tempfile::tempdir().unwrap();
    for (path, text) in WORLD {
        let path = folder.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let vault = Vault::open(folder.path()).unwrap();
    let schema = Schema::load(&folder.path().join(".types")).unwrap();
    let whole = Selection::new(&vault, Some(&schema), audience, None).unwrap();
    let bundle = bundle(&whole).to_string();
    let seen = visibility::for_reader(&vault, audience);
    let notes: Vec<usize> = (whole.notes.iter())
        .map(|&i| seen.index_of(&vault.notes[i].rel).unwrap())
        .collect();
    let options: BTreeMap<String, String> = (options.iter())
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let cx = ExportCx::new(
        &seen,
        Some(&schema),
        &notes,
        audience,
        &bundle,
        "concerto",
        &options,
    );
    let mut files = CONCERTO.exporters()[0].call(&cx).unwrap();
    assert_eq!(files.len(), 1);
    let file = files.remove(0);
    (file.path, String::from_utf8(file.contents).unwrap())
}

fn note<'a>(file: &'a Value, path: &str) -> &'a Value {
    let mut notes = file["notes"].as_array().unwrap().iter();
    notes.find(|n| n["path"] == path).unwrap()
}

#[test]
fn a_world_is_one_file_whose_links_say_which_note_they_mean() {
    let (path, text) = export(Trust::Full, &[("name", "saltreach")]);
    assert_eq!(path, "saltreach.lore");
    let file: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(file["format"], "concerto-lore");
    assert_eq!(file["version"], 1);
    assert_eq!(file["audience"], "gm");
    assert_eq!(
        file["schema"],
        json!({
            "common": {
                "status": {"type": "enum", "values": ["stub", "canon"]},
                "tags": {"type": "list<text>"},
            },
            "traits": {
                "character": {"friends": {"type": "list<link>"}},
                "settlement": {"size": {"type": "enum", "values": ["hamlet", "town"]}},
            },
        }),
        "only traits in use"
    );
    let paths: Vec<&Value> = (file["notes"].as_array().unwrap().iter())
        .map(|n| &n["path"])
        .collect();
    assert_eq!(
        paths,
        [
            "Old/Vel.md",
            "People/Oda Fenn.md",
            "Places/Vel.md",
            "Story/The Heir.md"
        ]
    );
    let oda = note(&file, "People/Oda Fenn.md");
    assert_eq!(oda["name"], "Oda Fenn");
    assert_eq!(oda["traits"], json!(["character"]));
    assert_eq!(
        oda["fields"],
        json!({
            "friends": [
                {"link": "Places/Vel.md"},
                {"link": "Old/Vel.md"},
                {"link": "Story/The Heir.md"},
                {"text": "Nobody Yet"},
                {"text": "Wren"},
            ],
            "status": [{"text": "canon"}],
        })
    );
    assert_eq!(oda["text_links"], json!(["Old/Vel.md", "Places/Vel.md"]));
    let vel = note(&file, "Places/Vel.md");
    assert_eq!(vel["tags"], json!(["trade/salt", "marsh"]));
}

#[test]
fn a_public_file_names_no_hidden_note() {
    let (path, text) = export(Trust::Public, &[]);
    assert_eq!(path, "world.lore");
    assert!(!text.contains("The Heir"), "{text}");
    let file: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(file["audience"], "public");
    let oda = note(&file, "People/Oda Fenn.md");
    assert_eq!(
        oda["fields"]["friends"],
        json!([
            {"link": "Places/Vel.md"},
            {"link": "Old/Vel.md"},
            {"text": "Nobody Yet"},
            {"text": "Wren"},
        ])
    );
    assert_eq!(oda["text_links"], json!(["Old/Vel.md"]), "none of a comment's");
}
