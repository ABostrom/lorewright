//! Trait schemas from the vault's `.types/` folder, plus any that switched-on plugins bring.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::RwLock;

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
    /// A note made from another copies this field from it, when both have it (see
    /// [`crate::ops::Ops::context`]): the country a town and its tavern are both in.
    #[serde(default)]
    pub inherit: bool,
    /// The field says where the note is: `location`, `inside`, `province`... A note made from a
    /// place gets that place in it, and the map shows a note that isn't on it at the place it names.
    #[serde(default)]
    pub place: bool,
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
    /// Notes of this kind are places: one made from such a note gets it in its `place` field.
    #[serde(default)]
    pub place: bool,
    /// The colour links to these notes wear, and their dots and bars in the panels.
    #[serde(default)]
    pub colour: Option<Colour>,
    #[serde(default)]
    pub fields: BTreeMap<String, Field>,
    #[serde(default)]
    pub relations: BTreeMap<String, Relation>,
}

/// A trait's colour, as `#rrggbb`: `colour = "#86CF86"`, or one for dark themes and one for light
/// (`colour = { dark = "#86CF86", light = "#2A692A" }`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Colour {
    One(String),
    PerTheme { dark: String, light: String },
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
    /// Fields every note may have, whatever its traits (`_common.toml`: status, tags, aliases...).
    pub common: BTreeMap<String, Field>,
}

#[derive(Deserialize)]
struct Common {
    #[serde(default)]
    fields: BTreeMap<String, Field>,
}

/// Trait schemas the switched-on plugins bring, as `.types` file text. Set by the host (the app,
/// the CLI) from the vault's plugin switches.
static BUNDLED: RwLock<Vec<&'static str>> = RwLock::new(Vec::new());

/// Set the trait schemas plugins bring. A vault's own `.types` file for the same trait wins, so a
/// vault can always reshape a plugin's trait.
pub fn set_bundled(texts: Vec<&'static str>) {
    *BUNDLED.write().unwrap_or_else(|e| e.into_inner()) = texts;
}

/// A world pack is on: its traits type a vault even when the vault has no `.types` folder.
static WORLD_PACK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Say whether a switched-on world pack brings traits (the plugin host does, with `set_bundled`).
pub fn set_world_pack(on: bool) {
    WORLD_PACK.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Is a world pack on, so a vault without `.types` is still typed?
pub fn world_pack() -> bool {
    WORLD_PACK.load(std::sync::atomic::Ordering::Relaxed)
}

/// Add the plugins' traits the vault doesn't define itself.
/// A plugin text named `_common` brings fields every note may have (as a vault's `_common.toml`
/// does); the vault's own win.
fn add_bundled(
    traits: &mut BTreeMap<String, Trait>,
    common: &mut BTreeMap<String, Field>,
) -> Result<(), String> {
    for text in BUNDLED.read().unwrap_or_else(|e| e.into_inner()).iter() {
        let t: Trait = toml::from_str(text).map_err(|e| format!("a plugin's trait: {e}"))?;
        if t.name == COMMON {
            for (k, f) in t.fields {
                common.entry(k).or_insert(f);
            }
            continue;
        }
        traits.entry(t.name.clone()).or_insert(t);
    }
    Ok(())
}

/// The name a plugin gives its common fields.
pub const COMMON: &str = "_common";

impl Schema {
    /// The vault's `.types` folder, and the plugins' traits. A vault with no `.types` folder has
    /// no schema at all (its notes aren't typed), unless a world pack is on: then the pack's
    /// traits are its schema.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let mut traits = BTreeMap::new();
        if !dir.is_dir() && world_pack() {
            let mut common = BTreeMap::new();
            add_bundled(&mut traits, &mut common)?;
            return Ok(Schema { traits, common });
        }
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
        let mut common = std::fs::read_to_string(dir.join("_common.toml"))
            .ok()
            .and_then(|t| toml::from_str::<Common>(&t).ok())
            .map(|c| c.fields)
            .unwrap_or_default();
        add_bundled(&mut traits, &mut common)?;
        Ok(Schema { traits, common })
    }

    /// Schemas from the text of each `.types/*.toml` file (for the browser, which has no folder).
    pub fn from_texts<'a>(texts: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut traits = BTreeMap::new();
        for text in texts {
            let t: Trait = toml::from_str(text).map_err(|e| e.to_string())?;
            traits.insert(t.name.clone(), t);
        }
        Ok(Schema {
            traits,
            common: BTreeMap::new(),
        })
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

    /// Every field some trait marks as saying where its notes are (`place = true` on the field),
    /// by name.
    pub fn place_fields(&self) -> BTreeSet<&str> {
        let own = self.traits.values().flat_map(|t| &t.fields);
        own.chain(&self.common)
            .filter(|(_, f)| f.place)
            .map(|(k, _)| k.as_str())
            .collect()
    }

    /// The field in which notes with these traits say where they are, if one is marked.
    pub fn place_field(&self, traits: &[String]) -> Option<&str> {
        traits
            .iter()
            .filter_map(|t| self.traits.get(t))
            .flat_map(|t| &t.fields)
            .find(|(_, f)| f.place)
            .map(|(k, _)| k.as_str())
    }

    /// Whether any of these traits is a place (`place = true` in its `.types` file).
    pub fn is_place(&self, traits: &[String]) -> bool {
        traits.iter().any(|t| self.traits.get(t).is_some_and(|t| t.place))
    }

    /// The definition of `field` on any of these traits.
    pub fn field(&self, traits: &[String], field: &str) -> Option<&Field> {
        traits.iter().find_map(|t| self.traits.get(t)?.fields.get(field))
    }

    /// `field`, or else a field every note may have (status, tags...). For editors; the checker
    /// and `set` go by the traits alone.
    pub fn field_or_common(&self, traits: &[String], field: &str) -> Option<&Field> {
        self.field(traits, field).or_else(|| self.common.get(field))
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

    /// Two-way links that only one side holds, for each relation in turn: the child sides whose
    /// parent doesn't list them, then the parents' lists naming a child that doesn't link back.
    pub fn one_sided(&self, vault: &crate::Vault) -> Vec<OneSided> {
        let mut out = Vec::new();
        for r in self.two_way() {
            let child = (&r.child, &r.child_field);
            let parent = (&r.parent, &r.parent_field);
            for ((here, field), (there, back), from_child) in [(child, parent, true), (parent, child, false)]
            {
                for (note, n) in vault.notes.iter().enumerate() {
                    if !n.components.contains(here) {
                        continue;
                    }
                    for to in vault.linked(note, field) {
                        if vault.notes[to].components.contains(there)
                            && !vault.linked(to, back).contains(&note)
                        {
                            out.push(OneSided {
                                note,
                                field: field.clone(),
                                to,
                                back: back.clone(),
                                from_child,
                            });
                        }
                    }
                }
            }
        }
        out
    }
}

/// A link that should go both ways and doesn't: `note`'s `field` names `to`, whose `back` field
/// doesn't name `note` (see [`Schema::one_sided`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OneSided {
    /// Indices into the vault's notes, as is `to`.
    pub note: usize,
    pub field: String,
    pub to: usize,
    pub back: String,
    /// `note` is the relation's child side (its field names its parent).
    pub from_child: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trait_has_one_colour_or_one_per_theme() {
        let s = Schema::from_texts([
            "name = \"a\"\ncolour = \"#112233\"\n",
            "name = \"b\"\ncolour = { dark = \"#aabbcc\", light = \"#102030\" }\n",
            "name = \"c\"\n",
        ])
        .unwrap();
        assert_eq!(s.traits["a"].colour, Some(Colour::One("#112233".into())));
        assert_eq!(
            s.traits["b"].colour,
            Some(Colour::PerTheme {
                dark: "#aabbcc".into(),
                light: "#102030".into()
            })
        );
        assert_eq!(s.traits["c"].colour, None);
    }
}
