//! The Map plugin's map files, kept apart from the plugin so the generator engine (which the
//! plugin crates sit on) can read them too: where each place is on a map (`maps/*.json`), the maps
//! of single places ([`atlas`]), and tracing along the painted map ([`trace`]). The drawing (place
//! maps, the World Map note, the map report) is the plugin's, in `lorewright-map`.
//!
//! Where the world map is comes from `[map]` in `.lorewright/build.toml`, or is found:
//!
//! ```toml
//! [map]
//! data = "maps/renascita.json"          # found automatically if left out
//! pages = "images/maps/places"
//! world_note = "World Map.md"
//! ```

pub mod atlas;
pub mod map;
pub mod trace;

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The point last clicked on the world map, as fractions of the image. The map view shares it
/// with the other views (`lorewright_plugin_ui::share`), and Generate can make a place there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapPoint(pub [f64; 2]);

/// The map part of `.lorewright/build.toml` (its `[[step]]`s are the build's own).
#[derive(Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub map: MapConfig,
}

#[derive(Deserialize, Default, Clone)]
pub struct MapConfig {
    pub data: Option<String>,
    pub image: Option<String>,
    pub pages: Option<String>,
    pub world_note: Option<String>,
}

/// The world map, resolved to files.
pub struct MapFiles {
    pub data: PathBuf,
    pub image: PathBuf,
    pub pages: PathBuf,
    pub world_note: String,
}

impl Config {
    pub fn load(root: &Path) -> Result<Config, String> {
        let p = root.join(".lorewright/build.toml");
        match std::fs::read_to_string(&p) {
            Ok(t) => toml::from_str(&t).map_err(|e| format!("{}: {e}", p.display())),
            Err(_) => Ok(Config::default()),
        }
    }

    /// The world map's files, from the config or found: the first `maps/*.json` holding `features`
    /// that is not a map of one place (those carry `"of"`; see [`atlas`]).
    pub fn map_files(&self, root: &Path) -> Option<MapFiles> {
        let data = match &self.map.data {
            Some(d) => root.join(d),
            None => {
                let mut found: Vec<PathBuf> = std::fs::read_dir(root.join("maps"))
                    .ok()?
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x == "json"))
                    .filter(|p| {
                        std::fs::read_to_string(p)
                            .ok()
                            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                            .is_some_and(|v| v.get("features").is_some() && v.get("of").is_none())
                    })
                    .collect();
                found.sort();
                found.into_iter().next()?
            }
        };
        let image = match &self.map.image {
            Some(i) => root.join(i),
            None => {
                let text = std::fs::read_to_string(&data).ok()?;
                let v: serde_json::Value = serde_json::from_str(&text).ok()?;
                lorewright_core::walk::beside(data.parent()?, v.get("image")?.as_str()?)
            }
        };
        Some(MapFiles {
            data,
            image,
            pages: root.join(self.map.pages.as_deref().unwrap_or("images/maps/places")),
            world_note: self
                .map
                .world_note
                .clone()
                .unwrap_or_else(|| "World Map.md".into()),
        })
    }
}
