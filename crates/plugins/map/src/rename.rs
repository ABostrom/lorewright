//! Renaming a note: its places on the vault's maps follow, in the same undoable change.

use lorewright_core::hook::HookCx;
use lorewright_core::ops::Ops;

use crate::atlas::file_name;

/// At `note.renamed`: carry the note's places on the maps (`maps/*.json`, keyed by note name) over to
/// the new name, and a map of its own (`maps/<Old>.json`, `"of": "Old"`) with it. The files are
/// edited as text so their layout, and so their diffs, stay as they were.
pub fn follow(cx: &HookCx, ops: &mut Ops) -> Result<(), String> {
    let Some((old, new)) = cx.renamed() else {
        return Ok(());
    };
    let vault = ops.vault();
    let dir = vault.root.join("maps");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(());
    };
    // Paths in the transaction are relative to docs/; the maps sit beside it.
    let up = if vault.docs == vault.root { "" } else { "../" };
    let q = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let (qo, qn) = (q(old), q(new));
    let mut files: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|f| f.ends_with(".json"))
        .collect();
    files.sort();
    let own = file_name(old);
    let mut changed = 0;
    for f in files {
        let rel = format!("{up}maps/{f}");
        let Some(text) = ops.tx_mut().read(&rel) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(feats) = v.get("features").and_then(|f| f.as_object()) else {
            continue;
        };
        let mut out = text.clone();
        if feats.contains_key(old) && !feats.contains_key(new) {
            // The place's key: the only `"Old": {` or `"Old":{` that opens an object.
            let re = regex::Regex::new(&format!(r#"(?m)^(\s*){}(\s*:\s*\{{)"#, regex::escape(&qo)))
                .expect("escaped");
            out = re
                .replace(&out, |c: &regex::Captures| format!("{}{qn}{}", &c[1], &c[2]))
                .into_owned();
        }
        if v.get("of").and_then(|s| s.as_str()) == Some(old) {
            let re = regex::Regex::new(&format!(r#""of"(\s*:\s*){}"#, regex::escape(&qo))).expect("escaped");
            out = re
                .replace(&out, |c: &regex::Captures| format!("\"of\"{}{qn}", &c[1]))
                .into_owned();
        }
        if f == own && !dir.join(file_name(new)).exists() {
            ops.tx_mut().delete(&rel);
            ops.tx_mut().write(&format!("{up}maps/{}", file_name(new)), out);
            changed += 1;
        } else if out != text {
            ops.tx_mut().write(&rel, out);
            changed += 1;
        }
    }
    if changed > 0 {
        ops.log.push(format!("moved {old} to {new} on {changed} map(s)"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_core::hook::{self, Handler, Hook, Installed};
    use lorewright_core::{Gate, Journal, Vault};
    use lorewright_plugin::Plugin as _;

    #[test]
    fn a_rename_carries_map_places_while_map_is_on() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        for dir in ["docs", "maps"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("docs/Greyvale.md"), "# Greyvale\n").unwrap();
        std::fs::write(root.join("docs/Millford.md"), "Near [[Greyvale]].\n").unwrap();
        let world = "{\n  \"features\": {\n    \"Greyvale\": {\n      \"kind\": \"point\",\n      \"at\": [0.1, 0.2]\n    },\n    \"Millford\": {\n      \"kind\": \"point\",\n      \"at\": [0.3, 0.4]\n    }\n  }\n}\n";
        std::fs::write(root.join("maps/world.json"), world).unwrap();
        let own = "{\n  \"of\": \"Greyvale\",\n  \"features\": {}\n}\n";
        std::fs::write(root.join("maps/Greyvale.json"), own).unwrap();
        let read = |f: &str| std::fs::read_to_string(root.join("maps").join(f)).unwrap();
        let journal = Journal::open(root.join("journal")).unwrap();
        let rename = || {
            let vault = Vault::open(root).unwrap();
            let mut ops = Ops::new(&vault, None, "rename");
            ops.rename("Greyvale", "Grey Vale", false).unwrap();
            ops.plan().commit(Gate::Block, Some(&journal)).unwrap();
        };
        let undo = || journal.undo(&Vault::open(root).unwrap()).unwrap();

        // Map off: nothing listens, so the core leaves the map files alone.
        hook::set_hooks(Vec::new());
        rename();
        assert_eq!(read("world.json"), world);
        assert_eq!(read("Greyvale.json"), own);
        undo();

        // Map on, with the hooks the plugin itself lists.
        let hooks: Vec<Hook> = crate::MAP.hooks();
        assert!(matches!(hooks[0].run, Handler::Event(_)));
        hook::set_hooks(
            hooks
                .into_iter()
                .map(|hook| Installed { plugin: "map", hook })
                .collect(),
        );
        rename();
        assert_eq!(read("world.json"), world.replace("\"Greyvale\"", "\"Grey Vale\""));
        assert!(!root.join("maps/Greyvale.json").exists());
        assert!(read("Grey Vale.json").contains("\"of\": \"Grey Vale\""));

        // One undo takes back the note and the maps.
        undo();
        assert!(root.join("docs/Greyvale.md").exists());
        assert_eq!(read("world.json"), world);
        assert_eq!(read("Greyvale.json"), own);
        assert!(!root.join("maps/Grey Vale.json").exists());
        hook::set_hooks(Vec::new());
    }
}
