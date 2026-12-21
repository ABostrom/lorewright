//! The Outliner: the vault's folders and notes, with a filter box and the saved views.
//!
//! A core panel, on by default, and a plugin like any other: a vault can switch it off in
//! `.lorewright/plugins.toml`. The panel works only through the app's `Host`; what it shows is
//! worked out in `lorewright-core`.

use lorewright_plugin::{Info, Kind, Plugin};

#[cfg(feature = "ui")]
pub mod view;

pub struct Outliner;

pub static OUTLINER: Outliner = Outliner;

impl Plugin for Outliner {
    fn info(&self) -> Info {
        Info {
            id: "outliner",
            name: "Outliner",
            about: "The vault's folders and notes as a tree, with a filter box and the saved views",
            kind: Kind::View,
            on_by_default: true,
            experimental: false,
        }
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Outliner {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            // Saved layouts find the panel by this name: never change it.
            panel: "Outliner",
            label: "Outliner",
            tooltip: "The vault's folders and notes",
            home: lorewright_plugin_ui::DockPlacement::Left,
            slots: const {
                &[lorewright_plugin_ui::Slot::new(
                    lorewright_plugin_ui::workspace::ANY,
                    lorewright_plugin_ui::DockPlacement::Left,
                )]
            },
            takes: None,
            make: view::make,
        }]
    }
}
