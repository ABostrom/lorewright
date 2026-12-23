//! The contract `lorewright.ties`: how a vault's notes are tied to one another, as plain data. The Ties
//! plugin provides it, and any other plugin may instead: one that reads kinship from other fields,
//! say, or counts sides another way. Lineage draws its trees from the answers.
//!
//! Notes are named by their paths in the vault.

use lorewright_plugin::contract::Function;
use serde::{Deserialize, Serialize};

pub const NAME: &str = "lorewright.ties";
pub const VERSION: &str = "1.0";

/// Every parent, child and partner tie in the vault.
pub const KIN: Function<Everything, Kin> = Function::new(NAME, VERSION, "kin");

/// Who stands with a house or a faction: its members, and those of what belongs to it.
pub const MEMBERS: Function<Of, Vec<String>> = Function::new(NAME, VERSION, "members");

/// The ties between people who stand on rival sides.
pub const TENSIONS: Function<Everything, Vec<Tension>> = Function::new(NAME, VERSION, "tensions");

/// Ask about the whole vault.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Everything {}

/// Ask about one note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Of {
    pub note: String,
}

/// Each tie is given once, whichever of the two notes says so.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kin {
    #[serde(default)]
    pub parents: Vec<Parent>,
    #[serde(default)]
    pub partners: Vec<Partners>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parent {
    pub parent: String,
    pub child: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Partners {
    pub a: String,
    pub b: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tension {
    pub a: String,
    pub b: String,
    /// What they are to each other: "spouse", "parent", "sibling", "friends".
    pub tie: String,
    /// Why it pulls: "House Orrin and House Vennick are rivals".
    pub why: String,
}
