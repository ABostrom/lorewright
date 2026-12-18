//! The headless core: load a Markdown vault, read its trait schemas and check it.

pub mod check;
pub mod fm;
pub mod note;
pub mod ops;
pub mod query;
pub mod tx;
pub mod types;
pub mod vault;

pub use check::{Finding, Findings, check};
pub use note::Note;
pub use tx::{Gate, Journal, Tx};
pub use types::Schema;
pub use vault::Vault;
