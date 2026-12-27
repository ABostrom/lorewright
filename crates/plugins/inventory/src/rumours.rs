//! What people say of an item, and how it stands to the item's own note. A rumour is a note that is
//! `about` the item and gives the holder or the place its teller does. Whether that is so is worked out
//! afresh each time, so a true one turns out of date by itself when the item moves on.

use lorewright_core::{Schema, Vault, query};

use crate::read::{Inventory, Item, Setup, named};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    True,
    /// It was so once: the item's own history says so.
    OutOfDate,
    Mistaken,
    /// It isn't so, and whoever tells it knows.
    Lie,
    /// Nothing says whether it is so.
    Unsettled,
}

impl Case {
    pub fn word(self) -> &'static str {
        match self {
            Case::True => "True",
            Case::OutOfDate => "Out of date",
            Case::Mistaken => "Mistaken",
            Case::Lie => "Lie",
            Case::Unsettled => "Unsettled",
        }
    }
}

pub struct Rumour {
    /// Its note.
    pub index: usize,
    /// The item, into [`Inventory::items`].
    pub item: usize,
    pub tellers: Vec<usize>,
    pub case: Case,
}

/// The words after a teller's name that say they know better, as the knowledge plugin has them.
fn knows_better(told: &str) -> bool {
    let words = told.rsplit_once('(').map(|(_, w)| w.trim_end_matches([')', ' ']));
    words.is_some_and(|w| {
        w.split(',')
            .any(|w| ["lie", "lies", "lying"].contains(&w.trim().to_lowercase().as_str()))
    })
}

/// Somebody or somewhere a field gives: a note, or plain words where there is none.
#[derive(Clone, PartialEq)]
enum Named {
    Note(usize),
    Words(String),
}

/// How what a rumour says compares with the item.
fn case(vault: &Vault, set: &Setup, item: &Item, rumour: usize) -> Case {
    let note = &vault.notes[rumour];
    let lie = note.values("told_by").iter().any(|t| knows_better(t));
    let not_so = if lie { Case::Lie } else { Case::Mistaken };
    let all = |of: usize, fields: &[String]| -> Vec<Named> {
        let each = fields.iter().map(|f| named(vault, of, f));
        each.flat_map(|(notes, words)| {
            let words = words.into_iter().map(|w| Named::Words(w.to_lowercase()));
            notes.into_iter().map(Named::Note).chain(words)
        })
        .collect()
    };
    let (owners, places) = (all(rumour, &set.owners), all(rumour, &set.places));
    if owners.is_empty() && places.is_empty() {
        // It says something else, and only its own note can tell.
        return match note.value("truth").unwrap_or_default().to_lowercase().as_str() {
            "true" => Case::True,
            "false" => not_so,
            _ => Case::Unsettled,
        };
    }
    let now: Vec<Named> = set
        .holding()
        .flat_map(|f| all(item.index, std::slice::from_ref(f)))
        .collect();
    // What somebody has is where they are, too.
    let mut here = now.clone();
    here.extend(item.held.iter().flat_map(|(_, n)| all(*n, &set.places)));
    if owners.iter().all(|o| now.contains(o)) && places.iter().all(|p| here.contains(p)) {
        return Case::True;
    }
    let past = all(item.index, &set.history);
    let was = |n: &Named| past.contains(n) || here.contains(n);
    if owners.iter().chain(&places).all(was) && !lie {
        return Case::OutOfDate;
    }
    match now.is_empty() && !lie {
        true => Case::Unsettled,
        false => not_so,
    }
}

/// Every rumour of an item, in the items' order and then by name. An error is a query that can't be read.
pub fn rumours(vault: &Vault, schema: Option<&Schema>, inv: &Inventory) -> Result<Vec<Rumour>, String> {
    let ask = query::parse(&inv.set.rumours).map_err(|e| format!("the Rumours setting: {e}"))?;
    let mut all = Vec::new();
    for (index, note) in vault.notes.iter().enumerate() {
        if !query::matches(&ask, note, schema) {
            continue;
        }
        for of in named(vault, index, "about").0 {
            let Some(item) = inv.items.iter().position(|i| i.index == of) else {
                continue;
            };
            all.push(Rumour {
                index,
                item,
                tellers: named(vault, index, "told_by").0,
                case: case(vault, &inv.set, &inv.items[item], index),
            });
        }
    }
    all.sort_by_cached_key(|r| (r.item, vault.notes[r.index].stem.to_lowercase()));
    Ok(all)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_liar_is_marked_after_the_name() {
        assert!(super::knows_better("[[Tobias Quill]] (lie)"));
        assert!(super::knows_better("[[Tobias Quill]] (Lies, loudly)"));
        assert!(!super::knows_better("[[Tobias Quill]]"));
        assert!(!super::knows_better("[[Ring (lie)|Tobias]] (believes)"));
    }
}
