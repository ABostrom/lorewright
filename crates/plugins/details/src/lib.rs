//! Details: the current note's traits, fields, problems, backlinks and unlinked mentions, as a form.
//!
//! A core panel, on by default, and a plugin like any other: a vault can switch it off in
//! `.lorewright/plugins.toml`. What it shows is worked out in [`form`] and `lorewright-core`. It is
//! drawn twice while Lorewright moves to 2.0: [`panel`] is the new one, plain data, and `view` (behind
//! the `ui` feature) the gpui one it replaces.

use lorewright_plugin::{Info, Kind, Plugin};

pub mod form;
pub mod panel;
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

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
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
