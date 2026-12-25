//! A Lorewright plugin: `lorewright export lore` writes a world as one `.lore` file, for a game or any
//! other program that wants all of it: what each link means, and what each field may hold.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use lorewright_plugin_kit::core::fm::{is_list, list_items};
use lorewright_plugin_kit::core::note::{folded, scalar};
use lorewright_plugin_kit::core::types::Field as FieldType;
use lorewright_plugin_kit::core::vault::Target;
use lorewright_plugin_kit::core::{Schema, Vault};
use lorewright_plugin_kit::plugin::{ExportCx, Exporter, Info, Kind, OutFile, Plugin, Trust};
use serde::{Deserialize, Serialize};

lorewright_plugin_kit::export!(LORE_FILE);

/// The plugin, as Lorewright finds it.
pub static LORE_FILE: LoreFile = LoreFile;

/// Brings the `lore` export format.
pub struct LoreFile;

impl Plugin for LoreFile {
    fn info(&self) -> Info {
        Info::new(
            "lore-file",
            "Lore file",
            "Exports the world as one .lore file, for games and other programs",
            Kind::Tool,
        )
    }

    fn exporters(&self) -> Vec<Exporter> {
        vec![Exporter::new(
            "lore",
            "one .lore file for games and other programs (--opt name=<file name>, or world)",
            &export,
        )]
    }
}

/// What Lorewright hands an exporter, already cut for the audience.
#[derive(Deserialize)]
struct Bundle {
    audience: String,
    traits: BTreeSet<String>,
    notes: Vec<BundledNote>,
}

#[derive(Deserialize)]
struct BundledNote {
    name: String,
    path: String,
    traits: Vec<String>,
    fields: BTreeMap<String, OneOrMore>,
    text: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMore {
    One(String),
    More(Vec<String>),
}

impl OneOrMore {
    fn into_items(self) -> VecDeque<String> {
        match self {
            OneOrMore::One(item) => VecDeque::from([item]),
            OneOrMore::More(items) => items.into(),
        }
    }
}

/// The `.lore` file.
#[derive(Serialize)]
struct Lore {
    format: &'static str,
    version: u32,
    audience: String,
    schema: LoreSchema,
    notes: Vec<LoreNote>,
}

#[derive(Default, Serialize)]
struct LoreSchema {
    common: BTreeMap<String, LoreField>,
    traits: BTreeMap<String, BTreeMap<String, LoreField>>,
}

#[derive(Serialize)]
struct LoreField {
    r#type: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    values: Vec<String>,
}

#[derive(Serialize)]
struct LoreNote {
    name: String,
    path: String,
    traits: Vec<String>,
    tags: Vec<String>,
    fields: BTreeMap<String, Vec<LoreValue>>,
    text_links: Vec<String>,
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum LoreValue {
    Text(String),
    Link(String),
}

fn export(cx: &ExportCx) -> Result<Vec<OutFile>, String> {
    let bundle: Bundle = serde_json::from_str(cx.bundle).map_err(|e| e.to_string())?;
    let exported: BTreeSet<usize> = cx.notes.iter().copied().collect();
    let notes = Notes {
        vault: cx.vault,
        exported: &exported,
        comments: cx.reader == Trust::Full,
    };
    let mut lore = Lore {
        format: "lorewright-lore",
        version: 1,
        audience: bundle.audience,
        schema: cx
            .schema
            .map(|s| LoreSchema::new(s, &bundle.traits))
            .unwrap_or_default(),
        notes: (bundle.notes.into_iter())
            .map(|note| notes.lore(note))
            .collect::<Result<_, _>>()?,
    };
    lore.notes.sort_by(|a, b| a.path.cmp(&b.path));
    let mut text = serde_json::to_string_pretty(&lore).map_err(|e| e.to_string())?;
    text.push('\n');
    let name = cx.options.get("name").map_or("world", String::as_str);
    Ok(vec![OutFile::new(format!("{name}.lore"), text)])
}

impl LoreSchema {
    fn new(schema: &Schema, used: &BTreeSet<String>) -> LoreSchema {
        let fields = |all: &BTreeMap<String, FieldType>| {
            all.iter()
                .map(|(name, field)| (name.clone(), LoreField::new(field)))
                .collect()
        };
        LoreSchema {
            common: fields(&schema.common),
            traits: (schema.traits.iter())
                .filter(|(name, _)| used.contains(*name))
                .map(|(name, kind)| (name.clone(), fields(&kind.fields)))
                .collect(),
        }
    }
}

impl LoreField {
    fn new(field: &FieldType) -> LoreField {
        LoreField {
            r#type: field.kind.clone(),
            values: field.values.clone(),
        }
    }
}

/// The notes being exported, for finding what a link leads to.
struct Notes<'a> {
    vault: &'a Vault,
    exported: &'a BTreeSet<usize>,
    /// Whether links in `%% comments %%` count, as they do in the writer's own queries.
    comments: bool,
}

impl Notes<'_> {
    fn lore(&self, bundled: BundledNote) -> Result<LoreNote, String> {
        let i = (self.vault.index_of(&bundled.path))
            .ok_or_else(|| format!("{} is exported but not in the vault", bundled.path))?;
        let note = &self.vault.notes[i];
        let fields = (bundled.fields.into_iter())
            .map(|(name, kept)| {
                let raw = note.field(&name).unwrap_or("");
                let values = self.values(i, raw, kept.into_items());
                (name, values)
            })
            .collect();
        let body = match self.comments {
            true => note.body.clone(),
            false => without_comments(&note.body),
        };
        let mut text_links = Vec::new();
        self.vault.each_linked_in(i, &body, |to| {
            let path = &self.vault.notes[to].rel;
            if self.exported.contains(&to) && !text_links.contains(path) {
                text_links.push(path.clone());
            }
        });
        Ok(LoreNote {
            name: bundled.name,
            path: bundled.path,
            traits: bundled.traits,
            tags: note.tags(),
            fields,
            text_links,
            text: bundled.text,
        })
    }

    /// A field's values: those the bundle `kept`, which says what the audience may see, each link with
    /// the path that only the field as written, `raw`, can tell.
    fn values(&self, i: usize, raw: &str, mut kept: VecDeque<String>) -> Vec<LoreValue> {
        let raw = raw.trim();
        let items = match is_list(raw) {
            true => list_items(raw),
            false => vec![scalar(raw).to_string()],
        };
        let mut values = Vec::new();
        for item in items {
            let Some(next) = kept.front() else { break };
            let to = link_target(&item).map(|name| (name, self.vault.resolve_from(i, name)));
            let (shown, link) = match to {
                None => (item.as_str(), None),
                Some((_, Some(Target::Note(to)))) => {
                    let note = &self.vault.notes[to];
                    let path = self.exported.contains(&to).then(|| note.rel.clone());
                    (note.stem.as_str(), path)
                }
                Some((name, _)) => (name, None),
            };
            if folded(next) != folded(shown) {
                continue;
            }
            let text = kept.pop_front().unwrap_or_default();
            values.push(link.map_or(LoreValue::Text(text), LoreValue::Link));
        }
        values.extend(kept.into_iter().map(LoreValue::Text));
        values.retain(|v| !matches!(v, LoreValue::Text(text) if text.trim().is_empty()));
        values
    }
}

/// The note named by the first `[[link]]` in a value, without its heading and display text.
fn link_target(item: &str) -> Option<&str> {
    let (_, rest) = item.split_once("[[")?;
    let (inner, _) = rest.split_once("]]")?;
    let target = inner.split(['|', '#']).next().unwrap_or(inner);
    Some(target.trim_end_matches('\\').trim())
}

/// A note's text without its `%% comments %%`.
fn without_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("%%") {
        out.push_str(before);
        let Some((_, after)) = after.split_once("%%") else {
            out.push_str("%%");
            rest = after;
            break;
        };
        rest = after;
    }
    out + rest
}
