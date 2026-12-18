//! The headless core: load a Markdown vault, read its trait schemas and check it.

pub mod check;
pub mod note;
pub mod types;
pub mod vault;

pub use check::{Finding, Findings, check};
pub use note::Note;
pub use types::Schema;
pub use vault::Vault;
