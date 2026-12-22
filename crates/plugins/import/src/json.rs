//! The `json` importer: `lore.json` as `lorewright export json` writes it (its shape is in
//! docs/Export.md), so an export comes back in. The source is the file or the folder holding it.

use serde_json::Value;

use lorewright_plugin::{ImportCx, Imported};

use crate::yes;

pub fn import_json(cx: &ImportCx) -> Result<Vec<Imported>, String> {
    let path = if cx.source.is_dir() {
        cx.source.join("lore.json")
    } else {
        cx.source.to_path_buf()
    };
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    from_export(&doc, yes(cx.options, "flat")).map_err(|e| format!("{}: {e}", path.display()))
}

/// The notes of an export document. `flat` drops each note's folder, so it goes where its trait
/// usually lives.
pub fn from_export(doc: &Value, flat: bool) -> Result<Vec<Imported>, String> {
    if doc["format"].as_str() != Some("lorewright-export") {
        return Err("not a Lorewright export (no \"format\": \"lorewright-export\")".into());
    }
    let notes = doc["notes"].as_array().ok_or("no \"notes\" list")?;
    let mut out = Vec::new();
    for n in notes {
        let name = n["name"].as_str().ok_or("a note without a \"name\"")?.to_string();
        let traits = strings(&n["traits"]);
        let folder = match n["path"].as_str().and_then(|p| p.rsplit_once('/')) {
            Some((dir, _)) if !flat => dir.to_string(),
            _ => String::new(),
        };
        let mut fields = Vec::new();
        if let Some(map) = n["fields"].as_object() {
            for (k, v) in map {
                // Items the export lists under `links` were links: make them links again.
                let linked = strings(&n["links"][k]);
                let items = strings(v)
                    .into_iter()
                    .map(|item| {
                        if !item.starts_with("[[") && linked.contains(&item) {
                            format!("[[{item}]]")
                        } else {
                            item
                        }
                    })
                    .collect();
                fields.push((k.clone(), items));
            }
        }
        let body = n["text"].as_str().unwrap_or("").to_string();
        let mut note = Imported::new(name);
        note.traits = traits;
        note.folder = folder;
        note.fields = fields;
        note.body = body;
        out.push(note);
    }
    Ok(out)
}

/// A JSON value as items: an array's, one string, or any other value written out.
fn strings(v: &Value) -> Vec<String> {
    match v {
        Value::Null => Vec::new(),
        Value::String(s) if s.trim().is_empty() => Vec::new(),
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().flat_map(strings).collect(),
        other => vec![other.to_string()],
    }
}
