//! Details: the current note's traits, fields, problems, backlinks and unlinked mentions, as a form.
//!
//! A core panel, on by default, and a plugin like any other: a vault can switch it off in
//! `.lorewright/plugins.toml`. The panel works only through the app's `Host`; what it shows is
//! worked out in `lorewright-core` (`fm`, `search`, `types`).

use lorewright_plugin::{Info, Kind, Plugin};

#[cfg(feature = "ui")]
pub mod view;

pub struct Details;

pub static DETAILS: Details = Details;

impl Plugin for Details {
    fn info(&self) -> Info {
        Info {
            id: "details",
            name: "Details",
            about: "The current note's traits and fields as a form, with its problems, backlinks and unlinked mentions",
            kind: Kind::View,
            on_by_default: true,
            experimental: false,
        }
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Details {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            // Saved layouts find the panel by this name: never change it.
            panel: "Details",
            label: "Details",
            tooltip: "The current note's traits, fields and links",
            home: lorewright_plugin_ui::DockPlacement::Right,
            // Under the note in the Map workspace; at the side everywhere else.
            slots: const {
                &[
                    lorewright_plugin_ui::Slot::new(
                        lorewright_plugin_ui::workspace::ANY,
                        lorewright_plugin_ui::DockPlacement::Right,
                    ),
                    lorewright_plugin_ui::Slot::new("Map", lorewright_plugin_ui::DockPlacement::Right)
                        .under(280.),
                ]
            },
            takes: None,
            make: view::make,
        }]
    }
}
