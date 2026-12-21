//! What the Knowledge plugin offers other plugins: the claims written in a note, and links known
//! only from a secret ([`CLAIMS`]). All of it is the GM's: claims say what is true and who lies.

use lorewright_core::Vault;
use lorewright_plugin::ServiceKey;

pub const CLAIMS: ServiceKey<ClaimsService> = ServiceKey::new("knowledge.claims");

pub struct ClaimsService {
    /// Read the whole vault's claims.
    pub of: fn(&Vault) -> Box<dyn Claims>,
}

/// A vault's claims, read.
pub trait Claims {
    /// The claims written in `note`, in the shape `lorewright claims --json` prints (claim, title,
    /// truth, holders...).
    fn on(&self, v: &Vault, note: usize) -> Vec<serde_json::Value>;

    /// Links that are true but kept secret: `field:: [[Note]]` lines, for these fields, inside a
    /// `[!truth]` callout.
    fn secret_links(&self, v: &Vault, fields: &[&str]) -> Vec<SecretLink>;
}

/// A link written only in a secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretLink {
    /// The note the secret is written in (an index into the vault's notes, as is `to`).
    pub note: usize,
    pub field: String,
    pub to: usize,
}
