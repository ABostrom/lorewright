//! The headless core: load a Markdown vault, read its trait schemas and check it.

pub mod action;
pub mod browse;
pub mod check;
pub mod complete;
pub mod crash;
pub mod fm;
pub mod footnotes;
pub mod glob;
pub mod hook;
pub mod mdlink;
pub mod merge;
pub mod misspelt;
pub mod note;
pub mod ops;
pub mod query;
pub mod rank;
mod relink;
pub mod render;
pub mod search;
pub mod snapshot;
pub mod tx;
pub mod typed;
pub mod types;
pub mod vault;
pub mod views;
pub mod visibility;
pub mod walk;

pub use action::{Action, ActionCx};
pub use check::{Finding, Findings, check};
pub use note::Note;
pub use tx::{Gate, Journal, Tx};
pub use types::Schema;
pub use vault::Vault;
