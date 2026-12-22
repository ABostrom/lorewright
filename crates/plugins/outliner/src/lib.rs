//! The Outliner: the vault's folders and notes, with a filter box and the saved views.
//!
//! A core panel, on by default, and a plugin like any other: a vault can switch it off in
//! `.lorewright/plugins.toml`. The panel works only through the app's `Host`; what it shows is
//! worked out in `lorewright-core`.

use lorewright_panel::{Dock, PanelSpec, Slot};
use lorewright_plugin::{Info, Kind, Plugin};

mod panel;
#[cfg(test)]
mod panel_tests;

pub struct Outliner;

pub static OUTLINER: Outliner = Outliner;

impl Plugin for Outliner {
    fn info(&self) -> Info {
        Info::new(
            "outliner",
            "Outliner",
            "The vault's folders and notes as a tree, with a filter box and the saved views",
            Kind::View,
        )
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![
            PanelSpec::new("outliner", "Outliner", Dock::Left, &panel::make)
                .tip("The vault's folders and notes")
                .icon("folder-tree")
                .slots(vec![Slot::new("*", Dock::Left)])
                .was(&["Outliner"]),
        ]
    }
}
