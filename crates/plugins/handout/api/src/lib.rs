//! What the Handouts plugin offers other plugins: the vault's handout notes as pages to print.

use lorewright_core::{Note, Vault};
use lorewright_plugin::ServiceKey;
use lorewright_plugin::contract::Function;
use serde::{Deserialize, Serialize};

/// The contract's name and version, for whoever provides it.
pub const NAME: &str = "lorewright.handouts";
pub const VERSION: &str = "1.0";

/// Every handout note the asker's vault holds, in the vault's order, as the page its readers get:
/// one whole HTML file in its own style on the vault's paper, with the keeper's parts cut. Ask as
/// the keeper: handouts sit under `Story/`, which nobody else's vault has.
pub const ALL_PAGES: Function<Pages, Vec<Page>> = Function::new(NAME, VERSION, "pages");

/// What [`ALL_PAGES`] is asked with: nothing yet.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Pages {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    /// The note's path: `Story/Letter.md`.
    pub note: String,
    pub html: String,
}

/// The same as a service, until the website asks the contract instead.
pub const PAGES: ServiceKey<PageService> = ServiceKey::new("handout.pages");

pub struct PageService {
    pub is_handout: fn(&Note) -> bool,
    /// Handout `note` as one HTML page, in its own style on the vault's paper, with the GM's
    /// parts cut.
    pub html: fn(&Vault, note: usize) -> String,
}
