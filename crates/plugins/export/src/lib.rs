//! The formats Lorewright brings to `lorewright export`: a game engine or script (`json`) and a
//! virtual tabletop (`foundry`). Both only turn the export's bundle into files; picking the notes and
//! keeping secrets back is Lorewright's own (`crates/exchange`). Design: `docs/Export.md`.

use std::sync::LazyLock;

use lorewright_core::vault::Target;
use lorewright_plugin::{ExportCx, Exporter, Info, Kind, OutFile, Plugin};
use lorewright_site::render;
use regex::Regex;
use serde_json::{Value, json};

pub struct Export;
pub static EXPORT: Export = Export;

impl Plugin for Export {
    fn info(&self) -> Info {
        Info {
            id: "export",
            name: "Export formats",
            about: "Formats for `lorewright export`: JSON for game engines and scripts, and Foundry VTT journals",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }

    fn exporters(&self) -> Vec<Exporter> {
        vec![
            Exporter {
                name: "json",
                about: "lore.json: every note with its fields, links and text, for game engines and scripts",
                run: &export_json,
            },
            Exporter {
                name: "foundry",
                about: "Foundry VTT journal entries, one per note, and an import.js macro",
                run: &export_foundry,
            },
        ]
    }
}

/// The bundle is `lore.json`, but for each note's text as HTML.
fn export_json(cx: &ExportCx) -> Result<Vec<OutFile>, String> {
    let mut lore = bundle(cx)?;
    for note in lore["notes"].as_array_mut().into_iter().flatten() {
        if let Some(note) = note.as_object_mut() {
            note.remove("html");
        }
    }
    let text = serde_json::to_string_pretty(&lore).map_err(|e| e.to_string())?;
    Ok(vec![OutFile {
        path: "lore.json".into(),
        contents: (text + "\n").into_bytes(),
    }])
}

fn bundle(cx: &ExportCx) -> Result<Value, String> {
    serde_json::from_str(cx.bundle).map_err(|e| e.to_string())
}

fn export_foundry(cx: &ExportCx) -> Result<Vec<OutFile>, String> {
    let bundle = bundle(cx)?;
    let mut files = Vec::new();
    let mut index = Vec::new();
    for note in bundle["notes"].as_array().into_iter().flatten() {
        let doc = journal_entry(cx, note);
        let f = format!("{}.json", file_name(note["name"].as_str().unwrap_or_default()));
        let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
        files.push(OutFile {
            path: format!("foundry/{f}"),
            contents: text.into_bytes(),
        });
        index.push(f);
    }
    files.push(OutFile {
        path: "foundry/index.json".into(),
        contents: serde_json::to_string_pretty(&index)
            .map_err(|e| e.to_string())?
            .into_bytes(),
    });
    files.push(OutFile {
        path: "import.js".into(),
        contents: FOUNDRY_IMPORT.as_bytes().to_vec(),
    });
    Ok(files)
}

/// A Foundry document id: 16 letters and digits, fixed for a name so re-imports replace.
pub fn foundry_id(name: &str) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut out = String::with_capacity(16);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.to_lowercase().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    for _ in 0..16 {
        // splitmix64 step, so each character draws on the whole hash.
        h = h.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = h;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        out.push(ABC[(z % ABC.len() as u64) as usize] as char);
    }
    out
}

/// Fields about the file rather than the world, left off a journal page.
const HOUSEKEEPING: &[&str] = &[
    "created",
    "updated",
    "status",
    "aliases",
    "tags",
    "timelines",
    "publish",
];

struct NoLinks;
impl render::Resolver for NoLinks {
    fn note(&self, _: &str) -> Option<String> {
        None
    }
    fn file(&self, _: &str) -> Option<String> {
        None
    }
}

/// A link in a bundle's text. All of them are to exported notes.
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\[\]|]+)(?:\|([^\[\]]*))?\]\]").unwrap());

/// One note of the bundle as a JournalEntry, as Foundry's own JSON.
fn journal_entry(cx: &ExportCx, note: &Value) -> Value {
    let name = note["name"].as_str().unwrap_or_default();
    let md = LINK.replace_all(
        note["text"].as_str().unwrap_or_default(),
        |c: &regex::Captures| {
            // The link may be by a path or in other capitals; entries go by the note's own name.
            let stem = match cx.vault.resolve(&c[1]) {
                Some(Target::Note(i)) => cx.vault.notes[i].stem.as_str(),
                _ => &c[1],
            };
            let shown = c.get(2).map_or(&c[1], |m| m.as_str());
            format!("@UUID[JournalEntry.{}]{{{shown}}}", foundry_id(stem))
        },
    );
    let mut facts = String::new();
    for (k, v) in note["fields"].as_object().into_iter().flatten() {
        let shown = match v {
            Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "),
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        if shown.trim().is_empty() || HOUSEKEEPING.contains(&k.as_str()) || k.starts_with("aat-") {
            continue;
        }
        facts.push_str(&format!(
            "<li><strong>{}</strong>: {}</li>",
            render::escape(&lorewright_core::browse::label(k)),
            render::escape(&shown)
        ));
    }
    let mut html = String::new();
    if !facts.is_empty() {
        html.push_str(&format!("<ul class=\"lore-facts\">{facts}</ul>"));
    }
    html.push_str(&render::to_html(&md, &NoLinks));
    let folder = note["traits"][0]
        .as_str()
        .map(lorewright_core::browse::label)
        .unwrap_or_else(|| "Other".into());
    json!({
        "_id": foundry_id(name),
        "name": name,
        "pages": [{
            "_id": foundry_id(&format!("{name}#page")),
            "name": name,
            "type": "text",
            "text": { "content": html, "format": 1 },
        }],
        "flags": { "lorewright": { "path": note["path"], "traits": note["traits"], "folder": folder } },
    })
}

/// The macro that brings a `foundry` export into a world.
pub const FOUNDRY_IMPORT: &str = include_str!("import.js");

/// A safe file name for a note.
fn file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect()
}
