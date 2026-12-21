//! What the Ties plugin offers other plugins: the tie graph ([`graph`]), the kinship worked out from
//! it ([`kin`]), and the service that hands a vault's graph over ([`GRAPH`]). A model with no
//! plugin in it, so Lineage builds on it without linking the Ties plugin.

use lorewright_core::Vault;
use lorewright_plugin::ServiceKey;

pub mod graph;
pub mod kin;

pub use graph::Graph;

/// Builds the tie graph for a vault.
pub struct GraphService {
    pub build: for<'a> fn(&'a Vault) -> Graph<'a>,
}

pub const GRAPH: ServiceKey<GraphService> = ServiceKey::new("ties.graph");
