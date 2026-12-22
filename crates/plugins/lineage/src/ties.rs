//! The vault's ties, asked of whichever plugin provides `lorewright.ties`. With none on, or when it
//! fails, they are read here from the same fields the Ties plugin reads, so a family tree never goes
//! missing for want of another plugin.

use std::collections::BTreeSet;

use lorewright_core::Vault;
use lorewright_plugin::contract::{Function, Problem, Seat, Use};
use lorewright_ties_api::{Everything, KIN, MEMBERS, NAME, Of, TENSIONS};
use lorewright_ties_graph::Graph;
use lorewright_ties_graph::kin::Family;
use serde::{Serialize, de::DeserializeOwned};

/// What the plugin asks other plugins for.
pub fn uses() -> Vec<Use> {
    vec![KIN.used("The parents, children, partners, houses and rival sides its trees are drawn from")]
}

/// Two people whose tie pulls against the sides they stand on.
pub struct Tension {
    pub a: usize,
    pub b: usize,
    pub tie: String,
    pub why: String,
}

/// The parents, children and partners of everyone in the vault.
pub fn family(seat: &Seat) -> Family {
    let v = seat.vault;
    let Some(kin) = ask(&KIN, seat, &Everything {}) else {
        return Family::of(v);
    };
    let mut f = Family::none(v.notes.len());
    for k in &kin.parents {
        if let Some((child, parent)) = pair(v, &k.child, &k.parent) {
            f.add_parent(child, parent);
        }
    }
    for k in &kin.partners {
        if let Some((a, b)) = pair(v, &k.a, &k.b) {
            f.add_partners(a, b);
        }
    }
    f
}

/// Who stands with a house.
pub fn members(seat: &Seat, house: usize) -> BTreeSet<usize> {
    let v = seat.vault;
    let of = Of {
        note: v.notes[house].rel.clone(),
    };
    match ask(&MEMBERS, seat, &of) {
        Some(m) => m.iter().filter_map(|rel| v.index_of(rel)).collect(),
        None => Graph::build(v).members(house).into_iter().collect(),
    }
}

/// Every tie in the vault between people on rival sides.
pub fn tensions(seat: &Seat) -> Vec<Tension> {
    let v = seat.vault;
    let Some(found) = ask(&TENSIONS, seat, &Everything {}) else {
        let own = Graph::build(v).torn();
        return own
            .into_iter()
            .map(|t| Tension {
                a: t.a,
                b: t.b,
                tie: t.tie.into(),
                why: t.why,
            })
            .collect();
    };
    found
        .into_iter()
        .filter_map(|t| {
            let (a, b) = pair(v, &t.a, &t.b)?;
            Some(Tension {
                a,
                b,
                tie: t.tie,
                why: t.why,
            })
        })
        .collect()
}

fn pair(v: &Vault, a: &str, b: &str) -> Option<(usize, usize)> {
    Some((v.index_of(a)?, v.index_of(b)?))
}

/// The provider's answer, or None to do without. A provider that fails is reported.
fn ask<A: Serialize, R: DeserializeOwned>(f: &Function<A, R>, seat: &Seat, args: &A) -> Option<R> {
    match f.ask(seat, args) {
        Ok(r) => Some(r),
        Err(Problem::Unavailable) => None,
        Err(Problem::Failed(why)) => {
            lorewright_core::hook::note_trouble(NAME, "lineage", why);
            None
        }
    }
}
