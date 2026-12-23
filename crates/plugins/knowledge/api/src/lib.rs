//! The contract `lorewright.claims`: what is true in the vault, what is only claimed, and who tells or
//! believes it. The Knowledge plugin provides it.
//!
//! All of it is for readers of the whole vault (`Trust::Full`): claims say what is true and who lies. For
//! anyone else every answer is empty.

use lorewright_plugin::contract::Function;
use serde::{Deserialize, Serialize};

pub const NAME: &str = "lorewright.claims";
pub const VERSION: &str = "1.1";

/// The vault's claims, note by note in the vault's order.
pub const CLAIMS: Function<Of, Vec<Claim>> = Function::new(NAME, "1.0", "claims");

/// Links that are true but kept secret: `field:: [[Note]]` lines inside a `[!truth]` callout.
pub const SECRET_LINKS: Function<Fields, Vec<SecretLink>> = Function::new(NAME, "1.0", "secret-links");

/// Everything one person or group holds, with what they take from their faction, race or culture.
pub const HOLDS: Function<Whom, Vec<Held>> = Function::new(NAME, VERSION, "holds");

/// Which claims.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Of {
    /// Only the ones written in the note at this path; every one when there is none.
    #[serde(default)]
    pub note: Option<String>,
}

/// One claim, as `lorewright claims --json` prints it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    /// What a link to it says: `Kas#^kas-chose`.
    pub claim: String,
    pub title: String,
    /// `true`, `false`, `partly` or `open`.
    pub truth: String,
    pub holders: Vec<Holding>,
    /// The path of the note it is written in.
    pub note: String,
    /// Kept from everyone but the GM.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// What it says below its title.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Holders written as both believing it and knowing it false.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mixed: Vec<String>,
}

/// Someone who tells, believes or doubts a claim.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holding {
    /// The holder's name, which may have no note.
    pub holder: String,
    /// In words: `tells to deceive, knows false`.
    pub stance: String,
    /// What that comes to, given the truth: `lie`, `false belief`...
    pub case: String,
}

/// Whose beliefs: a note's name or path, or the name of somebody with no note.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Whom {
    pub name: String,
}

/// What somebody holds of one claim.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// As in [`Claim::claim`].
    pub claim: String,
    /// `believes`, `doubts`, `knows false`, or `unaware` when they only tell it.
    pub belief: String,
    /// The group they take it from, by name; none when it is their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
}

/// The fields to look for secret links in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fields {
    pub fields: Vec<String>,
}

/// A link written only in a secret, between notes by their paths.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretLink {
    /// The note the secret is written in.
    pub note: String,
    pub field: String,
    pub to: String,
}
