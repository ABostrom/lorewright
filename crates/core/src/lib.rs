//! The headless core: load a Markdown vault, read its trait schemas and check it.

pub mod action;
pub mod browse;
pub mod check;
pub mod complete;
pub mod crash;
pub mod fm;
pub mod hook;
pub mod note;
pub mod ops;
pub mod query;
pub mod render;
pub mod search;
pub mod snapshot;
pub mod tx;
pub mod typed;
pub mod types;
pub mod vault;
pub mod views;
pub mod visibility;

pub use action::{Action, ActionCx};
pub use check::{Finding, Findings, check};
pub use note::Note;
pub use tx::{Gate, Journal, Tx};
pub use types::Schema;
pub use vault::Vault;

/// The file name a map of the place `name` is kept under in `maps/`: `Lion's Rest.json`, with the
/// characters a file name can't hold turned into `-`.
pub fn map_file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '-' } else { c })
        .collect();
    format!("{safe}.json")
}
