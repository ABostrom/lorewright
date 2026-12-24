//! Trait schemas from the vault's `.types/` folder, plus any that switched-on plugins bring.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct Field {
    // `type`: text, link, list<link>, list, enum, number, date...
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub to: Vec<String>,
    #[serde(default)]
    pub values: Vec<String>,
    /// A plugin's setting that names the values, with commas between, as `<plugin>.<key>`: the columns
    /// of a board are the statuses of its cards. `values` are for when that plugin is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values_from: Option<String>,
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

/// `{ inverse = "region.settlements" }`, or a list where the field links to notes of several kinds:
/// `{ inverse = ["region.rulings", "town.rulings"] }`.
#[derive(Debug, Deserialize, Serialize)]
#[serde(from = "RelationText")]
pub struct Relation {
    /// `component.field` on the other side, e.g. `region.settlements`.
    pub inverse: String,
    /// The rest of a list of them. Apart from the first, as plugins built before there were lists are
    /// sent the schema too and expect one name there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
}

impl Relation {
    /// The trait and the field of each other side.
    pub fn inverses(&self) -> impl Iterator<Item = (&str, &str)> {
        let all = std::iter::once(&self.inverse).chain(&self.also);
        all.filter_map(|i| i.split_once('.'))
    }
}

/// A relation as it may be written, in a `.types` file or in what [`Relation`] is sent as.
#[derive(Deserialize)]
struct RelationText {
    inverse: OneOrMore,
    #[serde(default)]
    also: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMore {
    One(String),
    More(Vec<String>),
}

impl From<RelationText> for Relation {
    fn from(text: RelationText) -> Self {
        let mut all = match text.inverse {
            OneOrMore::One(one) => vec![one],
            OneOrMore::More(more) => more,
        }
        .into_iter();
        Relation {
            inverse: all.next().unwrap_or_default(),
            also: all.chain(text.also).collect(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Trait {
    pub name: String,
    /// The template note the trait came from, relative to the repo root.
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
    /// What every note of this kind shows under its own text, in this order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<TypeView>,
}

/// A live view a kind of note carries: a house its members, a town who lives there. It is shown
/// under the note and never written in it.
///
/// ```toml
/// [[views]]
/// title = "Members"
/// table = """
/// from: character
/// via: house
/// """
/// ```
///
/// The key beside `title` is the language of a code block, and its value what is in the block:
/// `dataview`, or one a plugin draws (`table`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct TypeView {
    pub title: String,
    /// Don't show it. How a vault switches off one that came with a plugin.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    #[serde(flatten)]
    pub blocks: BTreeMap<String, String>,
}

impl TypeView {
    /// What it shows, as the code blocks one would write in a note.
    pub fn markdown(&self) -> String {
        let block = |(lang, text): (&String, &String)| {
            // Longer than any fence the text has itself.
            let mut fence = String::from("```");
            while text.contains(&fence) {
                fence.push('`');
            }
            format!("{fence}{lang}\n{}\n{fence}\n", text.trim_matches('\n'))
        };
        self.blocks.iter().map(block).collect::<Vec<_>>().join("\n")
    }
}

/// A trait's colour, as `#rrggbb`: `colour = "#86CF86"`, or one for dark themes and one for light
/// (`colour = { dark = "#86CF86", light = "#2A692A" }`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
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

#[derive(Debug, Default, Deserialize, Serialize)]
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

/// Is a world pack on, so a vault without `.types` is still typed?
pub fn world_pack() -> bool {
    crate::snapshot::current().world_pack
}

/// A `.types` file, whose line ends may be Windows' own: a view in one goes among a note's text, which
/// has them as `\n`, and is looked for there.
fn read<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, toml::de::Error> {
    toml::from_str(&text.replace("\r\n", "\n"))
}

/// Add the plugins' traits the vault doesn't define itself.
/// A plugin text named `_common` brings fields every note may have (as a vault's `_common.toml`
/// does); the vault's own win.
fn add_bundled(
    traits: &mut BTreeMap<String, Trait>,
    common: &mut BTreeMap<String, Field>,
) -> Result<(), String> {
    for text in &crate::snapshot::current().types {
        let t: Trait = read(text).map_err(|e| format!("a plugin's trait: {e}"))?;
        if t.name == COMMON {
            for (k, f) in t.fields {
                common.entry(k).or_insert(f);
            }
            continue;
        }
        match traits.entry(t.name.clone()) {
            Entry::Vacant(e) => {
                e.insert(t);
            }
            // The vault's own trait wins, but for views it says nothing of: one of the same title
            // stands in for the plugin's, or switches it off.
            Entry::Occupied(mut e) => {
                let own = &mut e.get_mut().views;
                let same = |a: &TypeView, b: &TypeView| a.title.eq_ignore_ascii_case(&b.title);
                let new: Vec<_> = (t.views.into_iter())
                    .filter(|v| !own.iter().any(|o| same(o, v)))
                    .collect();
                own.extend(new);
            }
        }
    }
    Ok(())
}

/// Give the fields that take their values from a setting ([`Field::values_from`]) the ones it names.
fn name_values(traits: &mut BTreeMap<String, Trait>) {
    let Some(setting) = crate::snapshot::current().setting else {
        return;
    };
    for f in traits.values_mut().flat_map(|t| t.fields.values_mut()) {
        let from = f.values_from.as_deref().and_then(|s| s.split_once('.'));
        let named = from
            .and_then(|(plugin, key)| setting(plugin, key))
            .unwrap_or_default();
        let mut values: Vec<String> = Vec::new();
        for v in named.split(',').map(str::trim).filter(|v| !v.is_empty()) {
            if !values.iter().any(|x| x.eq_ignore_ascii_case(v)) {
                values.push(v.into());
            }
        }
        if !values.is_empty() {
            f.values = values;
        }
    }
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
            name_values(&mut traits);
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
            let t: Trait = read(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            traits.insert(t.name.clone(), t);
        }
        let mut common = std::fs::read_to_string(dir.join("_common.toml"))
            .ok()
            .and_then(|t| read::<Common>(&t).ok())
            .map(|c| c.fields)
            .unwrap_or_default();
        add_bundled(&mut traits, &mut common)?;
        name_values(&mut traits);
        Ok(Schema { traits, common })
    }

    /// Schemas from the text of each `.types/*.toml` file (for the browser, which has no folder).
    pub fn from_texts<'a>(texts: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut traits = BTreeMap::new();
        for text in texts {
            let t: Trait = read(text).map_err(|e| e.to_string())?;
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

    /// The views a note with these traits carries, each with the trait it comes from. Two traits
    /// with a view of the same title show it once.
    pub fn views<'a>(&'a self, traits: &'a [String]) -> Vec<(&'a str, &'a TypeView)> {
        let mut out: Vec<(&str, &TypeView)> = Vec::new();
        for t in traits.iter().filter_map(|t| self.traits.get(t)) {
            for v in t.views.iter().filter(|v| !v.off && !v.blocks.is_empty()) {
                if !out.iter().any(|(_, o)| o.title.eq_ignore_ascii_case(&v.title)) {
                    out.push((&t.name, v));
                }
            }
        }
        out
    }

    pub fn two_way(&self) -> Vec<TwoWay> {
        let mut out = Vec::new();
        for t in self.traits.values() {
            for (field, r) in &t.relations {
                for (parent, parent_field) in r.inverses() {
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
        // A note of two kinds can be reached by two relations over the same fields.
        let mut seen = BTreeSet::new();
        for r in self.two_way() {
            let child = (&r.child, &r.child_field);
            let parent = (&r.parent, &r.parent_field);
            for ((here, field), (there, back), from_child) in [(child, parent, true), (parent, child, false)]
            {
                for (note, n) in vault.notes.iter().enumerate() {
                    if !n.traits.contains(here) {
                        continue;
                    }
                    for to in vault.linked(note, field) {
                        if vault.notes[to].traits.contains(there)
                            && !vault.linked(to, back).contains(&note)
                            && seen.insert((note, field.clone(), to, back.clone()))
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

    #[test]
    fn a_relation_may_have_several_inverses() {
        let s = Schema::from_texts([
            "name = \"ruling\"\n[relations]\naffects = { inverse = [\"town.rulings\", \"region.laws\"] }\nby = { inverse = \"person.made\" }\n",
        ])
        .unwrap();
        let sides = |s: &Schema| -> Vec<String> {
            let all = s.two_way().into_iter();
            all.map(|r| format!("{}={}.{}", r.child_field, r.parent, r.parent_field))
                .collect()
        };
        assert_eq!(
            sides(&s),
            ["affects=town.rulings", "affects=region.laws", "by=person.made"]
        );
        // As plugins are sent it: one name where there always was one.
        let sent = serde_json::to_value(&s).unwrap();
        let relations = &sent["traits"]["ruling"]["relations"];
        assert_eq!(relations["affects"]["inverse"], "town.rulings");
        assert_eq!(relations["by"], serde_json::json!({ "inverse": "person.made" }));
        assert_eq!(sides(&serde_json::from_value(sent).unwrap()), sides(&s));
    }

    #[test]
    fn a_view_is_the_same_whatever_line_ends_its_file_has() {
        let text = "name = \"town\"\n[[views]]\ntitle = \"Who\"\ntable = \"\"\"\nfrom: character\nvia: home\n\"\"\"\n";
        let shown = |text: &str| Schema::from_texts([text]).unwrap().traits["town"].views[0].markdown();
        assert_eq!(shown(&text.replace('\n', "\r\n")), shown(text));
    }

    #[test]
    fn a_vault_changes_or_switches_off_the_views_a_plugin_brings() {
        let shipped = "name = \"house\"\n\
            [[views]]\ntitle = \"Members\"\ntable = \"from: character\"\n\
            [[views]]\ntitle = \"Seats\"\ntable = \"from: place\"\n\
            [[views]]\ntitle = \"Deeds\"\ndataview = \"LIST\"\n";
        let own = "name = \"house\"\n\
            [[views]]\ntitle = \"Allies\"\ndataview = \"LIST\"\n\
            [[views]]\ntitle = \"members\"\ntable = \"from: person\"\n\
            [[views]]\ntitle = \"Seats\"\noff = true\n";
        let snapshot = crate::snapshot::Snapshot {
            types: vec![shipped],
            ..Default::default()
        };
        let dir = std::env::temp_dir().join(format!("lorewright-views-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("house.toml"), own).unwrap();
        let s = crate::snapshot::with(snapshot.settled(), || Schema::load(&dir)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let house = ["house".to_string()];
        let shown = s.views(&house);
        let titles: Vec<&str> = shown.iter().map(|(_, v)| v.title.as_str()).collect();
        assert_eq!(titles, ["Allies", "members", "Deeds"]);
        assert_eq!(shown[1].1.markdown(), "```table\nfrom: person\n```\n");
    }

    #[test]
    fn values_that_a_setting_names() {
        let load = || {
            let task = "name = \"card\"\n[fields]\nstatus = { type = \"enum\", values = [\"Open\"], values_from = \"cards.columns\" }\n";
            let mut s = Schema::from_texts([task]).unwrap();
            name_values(&mut s.traits);
            s.traits["card"].fields["status"].values.clone()
        };
        assert_eq!(load(), ["Open"], "nobody has such a setting");
        let known = crate::snapshot::Snapshot {
            setting: Some(|plugin, key| {
                (plugin == "cards" && key == "columns").then(|| "Now, Later,, now".into())
            }),
            ..Default::default()
        };
        crate::snapshot::with(std::sync::Arc::new(known), || {
            assert_eq!(load(), ["Now", "Later"]);
        });
    }
}
