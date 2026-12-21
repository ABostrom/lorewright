//! The Content Browser: notes by trait, narrowed by words, chips or a typed query, as tiles or a table.
//!
//! A core panel, on by default, and a plugin like any other: a vault can switch it off in
//! `.lorewright/plugins.toml`. The panel works only through the app's `Host`; what it shows is
//! worked out in `lorewright-core` (`browse`, `views`).

use lorewright_plugin::{Info, Kind, Plugin};

#[cfg(feature = "ui")]
pub mod view;

pub struct Browser;

pub static BROWSER: Browser = Browser;

impl Plugin for Browser {
    fn info(&self) -> Info {
        Info {
            id: "browser",
            name: "Content Browser",
            about: "Notes by trait, narrowed by clicking or a typed query, as tiles or a table; saved views",
            kind: Kind::View,
            on_by_default: true,
            experimental: false,
        }
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Browser {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            // Saved layouts find the panel by this name: never change it.
            panel: view::PANEL,
            label: "Content Browser",
            tooltip: "Notes by trait, filter and query",
            home: lorewright_plugin_ui::DockPlacement::Bottom,
            slots: const {
                &[lorewright_plugin_ui::Slot::new(
                    lorewright_plugin_ui::workspace::ANY,
                    lorewright_plugin_ui::DockPlacement::Bottom,
                )]
            },
            takes: Some(lorewright_plugin_ui::Takes {
                place: "in browser",
                about: "List these notes in the content browser",
                picked: false,
            }),
            make: view::make,
        }]
    }
}
