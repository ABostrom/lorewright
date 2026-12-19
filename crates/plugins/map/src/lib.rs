//! The map plugin: the vault's maps as a view. Every placed note is a pin, line or area on the
//! map image; click one to open its note, and opening a note brings it into view. A place with a
//! map of its own (a city) opens into it. Edit mode moves places, reshapes lines and areas,
//! traces along the painted map and places notes that aren't on it yet; Save writes the map file
//! and redraws the moved notes' maps as one undoable change.
//!
//! The map data and drawing (`maps/*.json`, the place maps, the World Map note) are
//! `lorewright-build`'s, shared with `lorewright build`; this crate is the view.

use lorewright_plugin::{Info, Kind, Plugin};

#[cfg(feature = "ui")]
pub mod view;

pub struct MapPlugin;

/// The plugin, for the app's and the CLI's lists.
pub static MAP: MapPlugin = MapPlugin;

impl Plugin for MapPlugin {
    fn info(&self) -> Info {
        Info {
            id: "map",
            name: "Map",
            about: "The world map and maps of places, with every placed note on them; light map editing",
            kind: Kind::View,
            on_by_default: true,
        }
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for MapPlugin {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "MapView",
            label: "Map",
            tooltip: "The world map: every placed note, click to open",
            home: lorewright_plugin_ui::DockPlacement::Center,
            make: view::make,
        }]
    }
}
