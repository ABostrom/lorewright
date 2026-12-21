//! What the Handouts plugin offers other plugins: a handout note as a page to print ([`PAGES`]).

use lorewright_core::{Note, Vault};
use lorewright_plugin::ServiceKey;

pub const PAGES: ServiceKey<PageService> = ServiceKey::new("handout.pages");

pub struct PageService {
    pub is_handout: fn(&Note) -> bool,
    /// Handout `note` as one HTML page, in its own style on the vault's paper, with the GM's
    /// parts cut.
    pub html: fn(&Vault, note: usize) -> String,
}
