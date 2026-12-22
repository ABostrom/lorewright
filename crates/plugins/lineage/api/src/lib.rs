//! The contract `lorewright.families`: a note's kin, in words ("half-sister", "uncle Esk's wife"). The
//! Lineage plugin provides it, and any other plugin may instead. The website's family lists come from
//! it.
//!
//! Notes are named by their paths in the vault. Kin known only from a secret are told to nobody who
//! mustn't read the secret: the vault a provider works from has it cut out.

use lorewright_plugin::contract::Function;
use serde::{Deserialize, Serialize};

pub const NAME: &str = "lorewright.families";
pub const VERSION: &str = "1.0";

/// The kin of some notes, or of every note.
pub const KIN: Function<Of, Vec<Kinfolk>> = Function::new(NAME, VERSION, "kin");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Of {
    /// The notes to tell the kin of; without it, every note's. Ask for many at once rather than one
    /// by one: the whole vault's families are worked out for each question.
    #[serde(default)]
    pub notes: Option<Vec<String>>,
    /// How far out to go, in parent, child or partner links.
    pub steps: usize,
}

/// One note's kin, nearest first. A note with none is left out of the answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kinfolk {
    pub note: String,
    pub kin: Vec<Relative>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relative {
    pub note: String,
    /// What they are to the note asked about. "(secret)" at the end marks kinship known only from a
    /// secret.
    pub word: String,
    /// The third person the word names (Esk), for a caller that keeps some notes hidden.
    #[serde(default)]
    pub names: Option<String>,
}
