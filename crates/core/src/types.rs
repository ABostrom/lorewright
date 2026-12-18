//! Trait schemas from the vault's `.types/` folder.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Field {
    // `type`: text, link, list<link>, list, enum, number, date...
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub to: Vec<String>,
    #[serde(default)]
    pub values: Vec<String>,
    /// How the field is generated (see `gen`): a picker, e.g. `gen = { table = { minor = 4, notable = 1 } }`.
    #[serde(default)]
    pub r#gen: Option<toml::Value>,
}

#[derive(Debug, Deserialize)]
pub struct Relation {
    /// `component.field` on the other side, e.g. `region.settlements`.
    pub inverse: String,
}

#[derive(Debug, Deserialize)]
pub struct Trait {
    pub name: String,
    /// The Obsidian template the trait came from, relative to the repo root.
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub body: Vec<String>,
    #[serde(default)]
    pub fields: BTreeMap<String, Field>,
    #[serde(default)]
    pub relations: BTreeMap<String, Relation>,
}

/// One relation, child side to parent side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwoWay {
    pub child: String,
    pub child_field: String,
    pub parent: String,
    pub parent_field: String,
}

#[derive(Debug, Default)]
pub struct Schema {
    pub traits: BTreeMap<String, Trait>,
}

impl Schema {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let mut traits = BTreeMap::new();
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .filter(|p| !p.file_name().unwrap().to_string_lossy().starts_with('_'))
            .collect();
        entries.sort();
        for path in entries {
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let t: Trait = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            traits.insert(t.name.clone(), t);
        }
        Ok(Schema { traits })
    }

    /// Schemas from the text of each `.types/*.toml` file (for the browser, which has no folder).
    pub fn from_texts<'a>(texts: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut traits = BTreeMap::new();
        for text in texts {
            let t: Trait = toml::from_str(text).map_err(|e| e.to_string())?;
            traits.insert(t.name.clone(), t);
        }
        Ok(Schema { traits })
    }

    pub fn known(&self) -> BTreeSet<String> {
        let mut k: BTreeSet<String> = self.traits.keys().cloned().collect();
        k.insert("index".into()); // a dashboard convention, not a trait
        k
    }

    /// field name -> components its links may point at, across every trait that has the field.
    pub fn link_targets(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for t in self.traits.values() {
            for (name, f) in &t.fields {
                if !f.to.is_empty() {
                    out.entry(name.clone()).or_default().extend(f.to.iter().cloned());
                }
            }
        }
        out
    }

    /// The definition of `field` on any of these traits.
    pub fn field(&self, traits: &[String], field: &str) -> Option<&Field> {
        traits.iter().find_map(|t| self.traits.get(t)?.fields.get(field))
    }

    pub fn two_way(&self) -> Vec<TwoWay> {
        let mut out = Vec::new();
        for t in self.traits.values() {
            for (field, r) in &t.relations {
                if let Some((parent, parent_field)) = r.inverse.split_once('.') {
                    out.push(TwoWay {
                        child: t.name.clone(),
                        child_field: field.clone(),
                        parent: parent.into(),
                        parent_field: parent_field.into(),
                    });
                }
            }
        }
        out
    }
}
