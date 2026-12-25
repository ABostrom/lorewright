//! What there is and who has it, worked out from the items' own notes: a holder's note says nothing of
//! them, so the two can't disagree.

use std::collections::BTreeMap;

use lorewright_core::note::{links, plain_links};
use lorewright_core::vault::Target;
use lorewright_core::visibility::hidden_fields;
use lorewright_core::{Note, Schema, Vault, query};
use lorewright_plugin::config;

/// Which notes and fields it goes by, as the vault has them set.
pub struct Setup {
    pub items: String,
    /// A query for the notes that say something of an item.
    pub rumours: String,
    /// The fields that say who has an item, and where it lies.
    pub owners: Vec<String>,
    pub places: Vec<String>,
    /// The fields of a holder that list ordinary goods.
    pub goods: Vec<String>,
    pub history: Vec<String>,
    /// Where an item keeps those who had it before.
    pub bearers: Vec<String>,
    pub rarities: Vec<String>,
    /// The traits of a person.
    pub people: Vec<String>,
}

impl Setup {
    pub fn read() -> Setup {
        let of = config::of(crate::ID);
        let list = |key: &str| -> Vec<String> {
            let text = of.text(key).unwrap_or_default();
            let each = text.split(',').map(str::trim).filter(|w| !w.is_empty());
            each.map(String::from).collect()
        };
        Setup {
            items: of.text("items").unwrap_or_default(),
            rumours: of.text("rumours").unwrap_or_default(),
            owners: list("owners"),
            places: list("places"),
            goods: list("goods"),
            history: list("history"),
            bearers: list("bearers"),
            rarities: list("rarities"),
            people: list("people"),
        }
    }

    /// Every field that says who or what holds an item.
    pub fn holding(&self) -> impl Iterator<Item = &String> {
        self.owners.iter().chain(&self.places)
    }

    /// Where a rarity stands, the commonest first, and those the vault doesn't list last.
    pub fn rank(&self, rarity: &str) -> usize {
        let at = self.rarities.iter().position(|r| r.eq_ignore_ascii_case(rarity));
        at.unwrap_or(self.rarities.len())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    People,
    Groups,
    Places,
}

impl Group {
    pub const ALL: [Group; 3] = [Group::People, Group::Groups, Group::Places];

    pub fn title(self) -> &'static str {
        match self {
            Group::People => "People",
            Group::Groups => "Groups",
            Group::Places => "Places",
        }
    }
}

/// Whether a note is a person, a place, or anything else that can own a thing.
pub fn group_of(set: &Setup, schema: Option<&Schema>, note: &Note) -> Group {
    if set.people.iter().any(|p| note.is_a(p)) {
        return Group::People;
    }
    let place = |t: &String| schema.is_some_and(|s| s.traits.get(t).is_some_and(|t| t.place));
    match note.traits.iter().any(place) {
        true => Group::Places,
        false => Group::Groups,
    }
}

/// One item. Its notes are kept as indexes, only good for the vault it was read from.
pub struct Item {
    pub index: usize,
    /// The field that says so, and the note it links to.
    pub held: Vec<(String, usize)>,
    /// What those fields say where it is no note: `somewhere in the north`.
    pub said: Vec<(String, String)>,
    pub rarity: String,
    /// The fields only the vault's keeper may read.
    pub hidden: Vec<String>,
}

impl Item {
    pub fn is_hidden(&self, field: &str) -> bool {
        self.hidden.iter().any(|h| h.eq_ignore_ascii_case(field))
    }

    /// Whether the public may not know that this note holds it.
    pub fn secretly_with(&self, holder: usize) -> bool {
        let mut by = self.held.iter().filter(|(_, n)| *n == holder).peekable();
        by.peek().is_some() && by.all(|(f, _)| self.is_hidden(f))
    }
}

/// A person, group or place, and what it has.
pub struct Holder {
    pub index: usize,
    pub group: Group,
    /// Into [`Inventory::items`].
    pub items: Vec<usize>,
    pub goods: Vec<Good>,
}

/// A line of ordinary goods, and where it is written.
#[derive(Clone)]
pub struct Good {
    pub field: String,
    pub text: String,
}

impl Good {
    /// What it is, and how many or how much: `lamp oil, 3 flasks`, `silver x14`.
    pub fn parts(&self) -> (&str, &str) {
        let whole = self.text.trim();
        if let Some((what, n)) = whole.rsplit_once(" x")
            && !n.is_empty()
            && n.bytes().all(|b| b.is_ascii_digit())
        {
            return (what.trim(), n);
        }
        let much = |s: &str| s.trim().starts_with(|c: char| c.is_ascii_digit());
        for mark in [", ", ": "] {
            if let Some((what, rest)) = whole.rsplit_once(mark)
                && much(rest)
            {
                return (what.trim(), rest.trim());
            }
        }
        (whole, "")
    }
}

pub struct Inventory {
    pub set: Setup,
    /// In order of rarity, the rarest first, then by name.
    pub items: Vec<Item>,
    /// By group, then by name.
    pub holders: Vec<Holder>,
}

/// The notes a field names, by a link or by the bare name of one, and the text that is neither.
pub fn named(vault: &Vault, index: usize, field: &str) -> (Vec<usize>, Vec<String>) {
    let (mut notes, mut said) = (Vec::new(), Vec::new());
    for value in vault.notes[index].values(field) {
        let targets = links(&value);
        let bare = targets.is_empty();
        let targets = if bare { vec![value.clone()] } else { targets };
        let found: Vec<usize> = (targets.iter())
            .filter_map(|t| match vault.resolve_from(index, t) {
                Some(Target::Note(i)) => Some(i),
                _ => None,
            })
            .collect();
        if found.is_empty() && !value.trim().is_empty() {
            said.push(plain_links(&value));
        }
        for i in found {
            if !notes.contains(&i) {
                notes.push(i);
            }
        }
    }
    (notes, said)
}

/// The other note a value is, and nothing besides.
pub fn one_note(vault: &Vault, index: usize, value: &str) -> Option<usize> {
    let value = value.trim();
    let target = match links(value).as_slice() {
        [one] if value.starts_with("[[") && value.ends_with("]]") => one.clone(),
        [] => value.to_string(),
        _ => return None,
    };
    match vault.resolve_from(index, &target) {
        Some(Target::Note(i)) if i != index => Some(i),
        _ => None,
    }
}

impl Inventory {
    /// An error is a query for the items that can't be read.
    pub fn read(vault: &Vault, schema: Option<&Schema>) -> Result<Inventory, String> {
        let set = Setup::read();
        let ask = query::parse(&set.items).map_err(|e| format!("the Items setting: {e}"))?;
        let mut items: Vec<Item> = Vec::new();
        for (index, note) in vault.notes.iter().enumerate() {
            if !query::matches(&ask, note, schema) {
                continue;
            }
            let (mut held, mut said) = (Vec::new(), Vec::new());
            for field in set.holding() {
                let (notes, words) = named(vault, index, field);
                held.extend((notes.into_iter().filter(|n| *n != index)).map(|n| (field.clone(), n)));
                said.extend(words.into_iter().map(|w| (field.clone(), w)));
            }
            items.push(Item {
                index,
                held,
                said,
                rarity: plain_links(note.value("rarity").unwrap_or_default()).to_lowercase(),
                hidden: hidden_fields(note),
            });
        }
        let name = |i: usize| vault.notes[i].stem.to_lowercase();
        // One with no rarity comes last, though it is as unlisted as a rarity nobody wrote down.
        let rare = |i: &Item| std::cmp::Reverse((!i.rarity.is_empty()).then(|| set.rank(&i.rarity)));
        items.sort_by_cached_key(|i| (rare(i), name(i.index)));

        let mut by_note: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (at, item) in items.iter().enumerate() {
            for (_, holder) in &item.held {
                let theirs = by_note.entry(*holder).or_default();
                if !theirs.contains(&at) {
                    theirs.push(at);
                }
            }
        }
        for (i, note) in vault.notes.iter().enumerate() {
            if set
                .goods
                .iter()
                .any(|f| note.values(f).iter().any(|v| !v.is_empty()))
            {
                by_note.entry(i).or_default();
            }
        }
        let mut holders: Vec<Holder> = (by_note.into_iter())
            .map(|(index, items)| Holder {
                index,
                group: group_of(&set, schema, &vault.notes[index]),
                items,
                goods: goods(&set, &vault.notes[index]),
            })
            .collect();
        holders.sort_by_cached_key(|h| (h.group, name(h.index)));
        Ok(Inventory { set, items, holders })
    }

    pub fn item(&self, vault: &Vault, rel: &str) -> Option<&Item> {
        self.items.iter().find(|i| vault.notes[i.index].rel == rel)
    }

    /// Those in nobody's hands, and in no place that has a note.
    pub fn loose(&self) -> Vec<usize> {
        (0..self.items.len())
            .filter(|i| self.items[*i].held.is_empty())
            .collect()
    }

    /// What a note has. Any note may be asked about: most have nothing.
    pub fn holder(&self, vault: &Vault, schema: Option<&Schema>, index: usize) -> Holder {
        let known = self.holders.iter().find(|h| h.index == index);
        Holder {
            index,
            group: group_of(&self.set, schema, &vault.notes[index]),
            items: known.map(|h| h.items.clone()).unwrap_or_default(),
            goods: known.map(|h| h.goods.clone()).unwrap_or_default(),
        }
    }

    /// The rarities in use, the commonest first.
    pub fn rarities(&self) -> Vec<&str> {
        let mut all: Vec<&str> = self.items.iter().map(|i| i.rarity.as_str()).collect();
        all.retain(|r| !r.is_empty());
        all.sort_by_key(|r| (self.set.rank(r), *r));
        all.dedup();
        all
    }
}

fn goods(set: &Setup, note: &Note) -> Vec<Good> {
    let of = |field: &String| {
        let lines = note.values(field).into_iter().filter(|v| !v.trim().is_empty());
        let field = field.clone();
        lines.map(move |text| Good {
            field: field.clone(),
            text,
        })
    };
    set.goods.iter().flat_map(of).collect()
}

/// The field to write a holder's goods in: the one it has, or one its traits have. None when goods are
/// not a thing such a note keeps.
pub fn goods_field<'s>(set: &'s Setup, schema: Option<&Schema>, note: &Note) -> Option<&'s String> {
    let has = |f: &&String| note.field(f).is_some();
    let may = |f: &&String| schema.is_some_and(|s| s.field(&note.traits, f).is_some());
    (set.goods.iter().find(has)).or_else(|| set.goods.iter().find(may))
}

/// What an item is, in a few words: `lantern · worn smooth`.
pub fn about(note: &Note) -> String {
    let words = ["kind", "condition"].map(|f| plain_links(note.value(f).unwrap_or_default()));
    let words: Vec<String> = words.into_iter().filter(|w| !w.is_empty()).collect();
    words.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_goods_says_how_many() {
        let parts = |text: &str| {
            let g = Good {
                field: "carries".into(),
                text: text.into(),
            };
            let (a, b) = g.parts();
            (a.to_string(), b.to_string())
        };
        let is = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(parts("silver x14"), is("silver", "14"));
        assert_eq!(parts("lamp oil, 3 flasks"), is("lamp oil", "3 flasks"));
        assert_eq!(parts("rope: 1 gp"), is("rope", "1 gp"));
        assert_eq!(parts("a red, torn coat"), is("a red, torn coat", ""));
        assert_eq!(parts("a box x-shaped"), is("a box x-shaped", ""));
    }
}
