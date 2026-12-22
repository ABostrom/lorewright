//! What the Family panel shows, without the drawing: who stands where in the tree, a house's
//! generations, and adding someone to a family.

use std::collections::{BTreeMap, BTreeSet};

use lorewright_core::note::scalar;
use lorewright_core::ops::Ops;
use lorewright_core::vault::Vault;

use crate::kin::Family;

/// How far out a copied Mermaid chart reaches: parents, partners and children, three links deep.
pub const MERMAID_STEPS: usize = 3;
/// The most generations shown up or down.
pub const MAX_STEPS: usize = 5;
/// How far the Kin list reaches, in parent, child and partner steps.
pub const KIN_STEPS: usize = 5;

/// The people on screen, row by row (generation offset from the person in the middle).
pub struct Layout {
    pub rows: BTreeMap<i32, Vec<usize>>,
}

/// Mean position of some people in a row already laid out, for ordering the next row.
fn mean_pos(row: &[usize], people: impl Iterator<Item = usize>) -> f32 {
    let (mut sum, mut n) = (0., 0.);
    for p in people {
        if let Some(x) = row.iter().position(|&q| q == p) {
            sum += x as f32;
            n += 1.;
        }
    }
    if n > 0. { sum / n } else { f32::MAX }
}

pub fn lay_out(f: &Family, v: &Vault, focus: usize, up: usize, down: usize) -> Layout {
    let name = |i: usize| v.notes[i].stem.to_lowercase();
    let mut placed: BTreeSet<usize> = BTreeSet::new();
    let mut rows: BTreeMap<i32, Vec<usize>> = BTreeMap::new();

    // The middle: siblings, then the person, then their partners.
    let (full, half) = f.siblings(focus);
    let mut sibs: Vec<usize> = full.into_iter().chain(half).collect();
    sibs.sort_by_key(|&i| name(i));
    let mut partners: Vec<usize> = f.partners(focus).iter().copied().collect();
    partners.sort_by_key(|&i| name(i));
    let middle: Vec<usize> = sibs.into_iter().chain([focus]).chain(partners).collect();
    placed.extend(&middle);
    rows.insert(0, middle);

    // Up: the parents of the blood relatives in the row below, ordered over their children.
    for g in 1..=up as i32 {
        let below = &rows[&(1 - g)];
        // Partners' parents come too: in-laws sit above the partner they belong to.
        let mut row: Vec<usize> = below
            .iter()
            .flat_map(|&i| f.parents(i).iter().copied())
            .filter(|p| placed.insert(*p))
            .collect();
        if row.is_empty() {
            break;
        }
        row.sort_by(|&a, &b| {
            let pa = mean_pos(below, f.children(a).iter().copied());
            let pb = mean_pos(below, f.children(b).iter().copied());
            pa.total_cmp(&pb).then(name(a).cmp(&name(b)))
        });
        rows.insert(-g, row);
    }

    // Down: the children of the row above (the person and their partners first), each followed
    // by their own partners.
    for g in 1..=down as i32 {
        let above = rows[&(g - 1)].clone();
        let parents: Vec<usize> = if g == 1 {
            above
                .iter()
                .copied()
                .filter(|&i| i == focus || f.partners(focus).contains(&i))
                .collect()
        } else {
            above.clone()
        };
        let mut kids: Vec<usize> = parents
            .iter()
            .flat_map(|&i| f.children(i).iter().copied())
            .filter(|c| placed.insert(*c))
            .collect();
        if kids.is_empty() {
            break;
        }
        kids.sort_by(|&a, &b| {
            let pa = mean_pos(&above, f.parents(a).iter().copied());
            let pb = mean_pos(&above, f.parents(b).iter().copied());
            pa.total_cmp(&pb).then(name(a).cmp(&name(b)))
        });
        let mut row = Vec::new();
        for k in kids {
            row.push(k);
            let mut ps: Vec<usize> = f
                .partners(k)
                .iter()
                .copied()
                .filter(|p| placed.insert(*p))
                .collect();
            ps.sort_by_key(|&i| name(i));
            row.extend(ps);
        }
        rows.insert(g, row);
    }
    Layout { rows }
}

/// Dead by `living_status`, or because a death date is written.
pub fn dead(v: &Vault, i: usize) -> bool {
    let n = &v.notes[i];
    n.field("living_status")
        .is_some_and(|s| matches!(scalar(s).trim(), "deceased" | "dead"))
        || ["died", "death"]
            .iter()
            .any(|f| n.field(f).is_some_and(|s| !matches!(scalar(s).trim(), "" | "''")))
}

/// The colour a person's card is edged with: their house, else the first side in their
/// `affiliation`, so marriages across houses and factions stand out.
pub fn house_key(v: &Vault, i: usize) -> String {
    let n = &v.notes[i];
    n.field("house")
        .map(|h| {
            scalar(h)
                .trim()
                .trim_start_matches("[[")
                .trim_end_matches("]]")
                .to_string()
        })
        .filter(|h| !h.is_empty() && h != "''")
        .or_else(|| {
            v.linked(i, "affiliation")
                .first()
                .map(|&a| v.notes[a].stem.clone())
        })
        .unwrap_or_else(|| "character".into())
}

/// The house a note is about: itself when it is a house, else its `house`, else the first
/// house among its affiliations.
pub fn house_of(v: &Vault, c: usize) -> Option<usize> {
    let is_house = |i: usize| v.notes[i].components.iter().any(|t| t == "house");
    if is_house(c) {
        return Some(c);
    }
    v.linked(c, "house")
        .into_iter()
        .chain(v.linked(c, "affiliation"))
        .find(|&h| is_house(h))
}

/// A house's members by generation, each by name: founders (no parent in the house) first, each
/// child below its lowest parent, and those who married in beside their partner.
pub fn generations(f: &Family, v: &Vault, inside: &BTreeSet<usize>) -> BTreeMap<usize, Vec<usize>> {
    // Generation numbers, worked out by passes (a house is a few dozen people, not thousands).
    let mut generation: BTreeMap<usize, usize> = BTreeMap::new();
    for _ in 0..inside.len().max(1) {
        let mut changed = false;
        for &i in inside {
            let from_parents = f
                .parents(i)
                .iter()
                .filter(|p| inside.contains(p))
                .filter_map(|p| generation.get(p).map(|g| g + 1))
                .max();
            let from_partner = f
                .partners(i)
                .iter()
                .filter_map(|p| generation.get(p).copied())
                .min();
            let has_parent_inside = f.parents(i).iter().any(|p| inside.contains(p));
            let g = match (from_parents, has_parent_inside) {
                (Some(g), _) => g,
                (None, true) => continue,
                (None, false) => from_partner.unwrap_or(0),
            };
            if generation.insert(i, g) != Some(g) {
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut rows: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, g) in generation {
        rows.entry(g).or_default().push(i);
    }
    for list in rows.values_mut() {
        list.sort_by_key(|&i| v.notes[i].stem.to_lowercase());
    }
    rows
}

/// How someone belongs to a house: "child of Aldo and Bea", "married to Cy", or nothing for a
/// founder.
pub fn born_or_wed(f: &Family, v: &Vault, i: usize, inside: &BTreeSet<usize>) -> String {
    let named = |of: &BTreeSet<usize>| -> Vec<&str> {
        let of = of.iter().filter(|p| inside.contains(p));
        of.map(|&p| v.notes[p].stem.as_str()).collect()
    };
    let parents = named(f.parents(i));
    if !parents.is_empty() {
        return format!("child of {}", parents.join(" and "));
    }
    match named(f.partners(i)).first() {
        Some(p) => format!("married to {p}"),
        None => String::new(),
    }
}

/// The notes a link field joins to `c`, whichever side it is written on, by name.
pub fn either_way(v: &Vault, c: usize, field: &str) -> Vec<usize> {
    let mut people = v.linked(c, field);
    for i in 0..v.notes.len() {
        if i != c && !people.contains(&i) && v.linked(i, field).contains(&c) {
            people.push(i);
        }
    }
    people.sort_by_key(|&i| v.notes[i].stem.to_lowercase());
    people
}

/// What the person picked will be to the open one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AddKin {
    Parent,
    Child,
    Spouse,
    Friend,
}

impl AddKin {
    pub const ALL: [AddKin; 4] = [AddKin::Parent, AddKin::Child, AddKin::Spouse, AddKin::Friend];

    pub fn word(self) -> &'static str {
        match self {
            AddKin::Parent => "parent",
            AddKin::Child => "child",
            AddKin::Spouse => "spouse",
            AddKin::Friend => "friend",
        }
    }

    /// Why `other` can't be this to `c`: either is married already (by their own field or the
    /// other's), which is left for a person to settle.
    pub fn refused(self, f: &Family, v: &Vault, c: usize, other: usize) -> Option<String> {
        let taken = |i: usize| {
            !f.partners(i).is_empty()
                || v.notes[i]
                    .field("spouse")
                    .is_some_and(|s| !matches!(scalar(s.trim()), "" | "''" | "[]"))
        };
        let i = [c, other]
            .into_iter()
            .find(|&i| self == AddKin::Spouse && taken(i))?;
        Some(format!(
            "{} already has a spouse or partner: change it in their fields if it's meant to change.",
            v.notes[i].stem
        ))
    }

    /// Write it on both notes, so the link goes both ways.
    pub fn write(self, ops: &mut Ops, me: &str, them: &str) -> Result<(), String> {
        let link = |s: &str| [format!("[[{s}]]")];
        let (mine, theirs) = match self {
            AddKin::Parent => ("parents", "children"),
            AddKin::Child => ("children", "parents"),
            AddKin::Spouse => {
                ops.set(me, "spouse", &link(them))?;
                return ops.set(them, "spouse", &link(me));
            }
            AddKin::Friend => ("friends", "friends"),
        };
        ops.add(me, mine, &link(them))?;
        ops.add(them, theirs, &link(me))
    }
}

/// Who could be added to `c`'s family by a name with `typed` in it: people only, where the vault
/// says who is a person, and nobody who is close family already.
pub fn candidates(f: &Family, v: &Vault, c: usize, typed: &str) -> Vec<usize> {
    let q = typed.trim().to_lowercase();
    let person = |i: usize| v.notes[i].components.iter().any(|t| t == "character");
    let any = (0..v.notes.len()).any(person);
    let close = |i: usize| {
        [f.parents(c), f.children(c), f.partners(c)]
            .iter()
            .any(|s| s.contains(&i))
    };
    (0..v.notes.len())
        .filter(|&i| i != c && !close(i) && (!any || person(i)))
        .filter(|&i| v.notes[i].stem.to_lowercase().contains(&q))
        .take(8)
        .collect()
}
