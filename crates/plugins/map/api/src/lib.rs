//! What the Map plugin offers other plugins: the vault's maps, and a picture of the world map
//! around a few places ([`MAPS`]).

use std::path::{Path, PathBuf};

use lorewright_core::Vault;
use lorewright_plugin::ServiceKey;

pub const MAPS: ServiceKey<MapService> = ServiceKey::new("map.maps");

pub struct MapService {
    /// Every map of the vault at this root: the world map first, then maps of single places.
    pub all: fn(&Path) -> Result<Vec<Map>, String>,
    /// A JPEG of the world map around the places named, with only those marked on it, so it gives
    /// nothing else away. An error says why there is none.
    pub excerpt: fn(&Vault, places: &[String]) -> Result<Vec<u8>, String>,
}

/// One map: its picture and what is placed on it.
#[derive(Clone, Debug)]
pub struct Map {
    /// The place it shows (the world map's own name for the first).
    pub name: String,
    /// The note it is a map of, if any.
    pub of: Option<String>,
    /// Index of the map it sits inside.
    pub parent: Option<usize>,
    pub image: PathBuf,
    /// The places on it, as the map file holds them: name to `{ kind, at | parts }`, in fractions
    /// of the picture.
    pub features: serde_json::Value,
}
