//! The systems a vault's notes describe: which notes they are, what each belongs to, what it uses, and
//! which other pages are about it. Nothing here draws.

use std::collections::{BTreeMap, BTreeSet};

use lorewright_core::note::{links, scalar};
use lorewright_core::query;
use lorewright_core::vault::Target;
use lorewright_core::{Schema, Vault};
use lorewright_plugin::config;

pub const SYSTEM: &str = "system";
pub const PART_OF: &str = "part_of";
pub const DEPENDS_ON: &str = "depends_on";
const COVERS: &str = "covers";

/// How the vault says what is what, from the plugin's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Fields {
    /// A query for the notes that are systems. Empty: see [`Systems::read`].
    pub which: String,
    pub part_of: String,
    pub depends_on: Vec<String>,
}

impl Default for Fields {
    fn default() -> Self {
        Fields {
            which: String::new(),
            part_of: PART_OF.into(),
            depends_on: vec![DEPENDS_ON.into()],
        }
    }
}

impl Fields {
    pub fn set() -> Fields {
        let set = config::of(crate::ID);
        let words = |key: &str| set.text(key).unwrap_or_default().trim().to_string();
        let usual = Fields::default();
        let depends_on: Vec<String> = (words("depends-on").split(','))
            .map(|f| f.trim().to_string())
            .filter(|f| !f.is_empty())
            .collect();
        Fields {
            which: words("systems"),
            part_of: Some(words("part-of"))
                .filter(|f| !f.is_empty())
                .unwrap_or(usual.part_of),
            depends_on: if depends_on.is_empty() {
                usual.depends_on
            } else {
                depends_on
            },
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct System {
    /// Its place in the vault, only good for the vault it was read from.
    pub index: usize,
    pub note: String,
    /// Its `title`, or else the note's name.
    pub name: String,
    /// The group it is in.
    pub inside: Option<usize>,
    /// The group of its own parts, when it has any.
    pub holds: Option<usize>,
    /// Other systems, as their places in [`Systems::all`]: those it says it uses, those that say they use
    /// it, and those it is only linked to in some other way.
    pub uses: Vec<usize>,
    pub used_by: Vec<usize>,
    pub mentions: Vec<usize>,
    /// Pages that belong to it and aren't systems, as places in the vault.
    pub pages: Vec<usize>,
}

/// What some systems belong to: another system, a note that isn't one, or only a word.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub name: String,
    pub system: Option<usize>,
    /// The group it is in, always one before it.
    pub parent: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Systems {
    /// By name.
    pub all: Vec<System>,
    pub groups: Vec<Group>,
    /// Notes that belong to themselves by way of others. They are drawn as belonging to nothing.
    pub circles: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Home {
    Note(usize),
    Word(String),
}

/// The notes that are systems: those the setting's query matches. Without one, those with the trait
/// `system`, or in a vault that has none, every page that says which code it covers, so that a code wiki
/// has a map before anyone has done anything for it.
fn which(vault: &Vault, schema: Option<&Schema>, query: &str) -> Result<Vec<usize>, String> {
    let all = 0..vault.notes.len();
    if !query.is_empty() {
        let q = query::parse(query).map_err(|e| format!("The setting \"Which notes are systems\": {e}"))?;
        return Ok(all
            .filter(|&i| query::matches(&q, &vault.notes[i], schema))
            .collect());
    }
    let typed: Vec<usize> = all.clone().filter(|&i| vault.notes[i].is_a(SYSTEM)).collect();
    if !typed.is_empty() {
        return Ok(typed);
    }
    let covers = |i: &usize| {
        vault.notes[*i]
            .values(COVERS)
            .iter()
            .any(|c| !c.trim().is_empty())
    };
    Ok(all.filter(covers).collect())
}

/// What a note says it belongs to.
fn home(vault: &Vault, note: usize, field: &str) -> Option<Home> {
    if let Some(&to) = vault.linked(note, field).first() {
        return Some(Home::Note(to));
    }
    let raw = vault.notes[note].value(field)?;
    // A link to a page not written yet is still a name to go under.
    let word = links(raw).into_iter().next();
    let word = word.unwrap_or_else(|| scalar(raw.trim()).to_string());
    (!word.trim().is_empty()).then(|| Home::Word(word.trim().to_string()))
}

/// A note's title, for people.
pub fn title(vault: &Vault, note: usize) -> String {
    let n = &vault.notes[note];
    let title = n.value("title").map(str::trim).filter(|t| !t.is_empty());
    title.unwrap_or(&n.stem).to_string()
}

impl Systems {
    pub fn read(vault: &Vault, schema: Option<&Schema>, fields: &Fields) -> Result<Systems, String> {
        let mut chosen = which(vault, schema, &fields.which)?;
        chosen.sort_by_cached_key(|&i| (title(vault, i).to_lowercase(), i));
        let place: BTreeMap<usize, usize> = chosen.iter().enumerate().map(|(at, &i)| (i, at)).collect();

        let mut homes: Vec<Option<Home>> = (0..vault.notes.len())
            .map(|i| home(vault, i, &fields.part_of))
            .collect();
        let circles: Vec<usize> = (0..homes.len()).filter(|&i| leads_back(&homes, i)).collect();
        for &i in &circles {
            homes[i] = None;
        }

        let mut out = Systems {
            circles: circles.into_iter().filter(|i| place.contains_key(i)).collect(),
            ..Default::default()
        };
        let mut known: BTreeMap<Home, usize> = BTreeMap::new();
        for &index in &chosen {
            // The groups it is in, the outermost first so that a parent comes before its children.
            let mut chain = Vec::new();
            let mut at = homes[index].clone();
            while let Some(h) = at {
                at = match &h {
                    Home::Note(i) => homes[*i].clone(),
                    Home::Word(_) => None,
                };
                chain.push(h);
            }
            let mut inside = None;
            for h in chain.into_iter().rev() {
                let key = match &h {
                    Home::Word(w) => Home::Word(w.to_lowercase()),
                    note => note.clone(),
                };
                let new = out.groups.len();
                let g = *known.entry(key).or_insert(new);
                if g == new {
                    out.groups.push(match h {
                        Home::Note(i) => Group {
                            name: title(vault, i),
                            system: place.get(&i).copied(),
                            parent: inside,
                        },
                        Home::Word(name) => Group {
                            name,
                            system: None,
                            parent: inside,
                        },
                    });
                }
                inside = Some(g);
            }
            out.all.push(System {
                index,
                note: vault.notes[index].rel.clone(),
                name: title(vault, index),
                inside,
                ..Default::default()
            });
        }
        for (g, group) in out.groups.iter().enumerate() {
            if let Some(s) = group.system {
                out.all[s].holds = Some(g);
            }
        }
        out.tie(vault, fields, &place);
        out.gather(vault, &homes, &place);
        Ok(out)
    }

    /// What each uses and mentions.
    fn tie(&mut self, vault: &Vault, fields: &Fields, place: &BTreeMap<usize, usize>) {
        for s in 0..self.all.len() {
            let index = self.all[s].index;
            let mut uses: BTreeSet<usize> = BTreeSet::new();
            for field in &fields.depends_on {
                let to = vault.linked(index, field).into_iter();
                uses.extend(to.filter_map(|i| place.get(&i).copied()).filter(|&t| t != s));
            }
            let note = &vault.notes[index];
            let named = |f: &str| f != fields.part_of && !fields.depends_on.iter().any(|d| d == f);
            let elsewhere = note
                .meta
                .iter()
                .filter(|(f, _)| named(f))
                .map(|(_, v)| v.as_str());
            let mut mentions = BTreeSet::new();
            for link in elsewhere.chain([note.body.as_str()]).flat_map(links) {
                if let Some(Target::Note(i)) = vault.resolve(&link)
                    && let Some(&t) = place.get(&i)
                    && t != s
                    && !uses.contains(&t)
                {
                    mentions.insert(t);
                }
            }
            for &t in &uses {
                self.all[t].used_by.push(s);
            }
            self.all[s].uses = uses.into_iter().collect();
            self.all[s].mentions = mentions.into_iter().collect();
        }
    }

    /// The other pages, each with the nearest system it belongs to.
    fn gather(&mut self, vault: &Vault, homes: &[Option<Home>], place: &BTreeMap<usize, usize>) {
        for page in (0..vault.notes.len()).filter(|i| !place.contains_key(i)) {
            let mut at = &homes[page];
            while let Some(Home::Note(i)) = at {
                if let Some(&s) = place.get(i) {
                    self.all[s].pages.push(page);
                    break;
                }
                at = &homes[*i];
            }
        }
        for s in &mut self.all {
            s.pages.sort_by_cached_key(|&i| title(vault, i).to_lowercase());
        }
    }

    pub fn named(&self, note: &str) -> Option<usize> {
        self.all.iter().position(|s| s.note == note)
    }

    /// The groups round something in group `g`, that one first.
    pub fn around(&self, g: Option<usize>) -> impl Iterator<Item = usize> {
        std::iter::successors(g, |&g| self.groups[g].parent)
    }

    /// Whether any system says what it uses.
    pub fn says_uses(&self) -> bool {
        self.all.iter().any(|s| !s.uses.is_empty())
    }
}

/// Whether what a note belongs to belongs, in the end, to that note.
fn leads_back(homes: &[Option<Home>], note: usize) -> bool {
    let mut at = note;
    let mut seen = BTreeSet::new();
    while let Some(Home::Note(next)) = &homes[at] {
        if *next == note {
            return true;
        }
        if !seen.insert(*next) {
            return false;
        }
        at = *next;
    }
    false
}
