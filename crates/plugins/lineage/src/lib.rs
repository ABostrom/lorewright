//! The lineage plugin: families worked out from `parents`, `children` and `spouse` / `partners`.
//! [`kin`] is the maths, with no UI; the app gets a Family tree panel ([`view`], behind the `ui`
//! feature). The CLI's `kin`, `relation`, `ties` and `path` commands are the core's (`core::kin`).

use lorewright_plugin::{Info, Kind, Plugin};

pub mod kin;
#[cfg(feature = "ui")]
pub mod view;

pub struct Lineage;

/// The plugin, for the app's and the CLI's lists.
pub static LINEAGE: Lineage = Lineage;

impl Plugin for Lineage {
    fn info(&self) -> Info {
        Info {
            id: "lineage",
            name: "Lineage",
            about: "Family trees and kinship, worked out from parents, children and partners",
            kind: Kind::View,
            on_by_default: true,
        }
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Lineage {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "FamilyTree",
            label: "Family",
            tooltip: "The current character's family tree",
            home: lorewright_plugin_ui::DockPlacement::Center,
            make: view::make,
        }]
    }
}
