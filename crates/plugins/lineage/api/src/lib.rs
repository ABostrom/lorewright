//! What the Lineage plugin offers other plugins: a note's kin, in words ([`FAMILIES`]).

use lorewright_core::Vault;
use lorewright_plugin::ServiceKey;

pub const FAMILIES: ServiceKey<FamilyService> = ServiceKey::new("lineage.families");

pub struct FamilyService {
    /// Work out the whole vault's families. With `secrets`, ties known only from a secret count
    /// too, and what runs through one is marked "(secret)": pass false for anything the players or
    /// the public will read.
    pub of: fn(&Vault, secrets: bool) -> Box<dyn Families>,
}

/// A vault's families, worked out.
pub trait Families {
    /// Everyone related to `note` by blood or marriage within `steps` parent, child or partner
    /// links, nearest first.
    fn kin(&self, v: &Vault, note: usize, steps: usize) -> Vec<Kin>;
}

/// One of a note's kin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kin {
    /// The relative (an index into the vault's notes).
    pub note: usize,
    /// What they are to the note asked about: "half-sister", "uncle Esk's wife".
    pub word: String,
    /// The third person the word names (Esk), for a caller that keeps some notes hidden.
    pub names: Option<usize>,
}
