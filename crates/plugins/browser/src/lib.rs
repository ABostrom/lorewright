//! The Content Browser: notes by trait, narrowed by words, chips or a typed query, as tiles or a table.
//!
//! A core panel, on by default, and a plugin like any other: a vault can switch it off in
//! `.lorewright/plugins.toml`. The panel works only through the app's `Host`; what it shows is
//! worked out in `lorewright-core` (`browse`, `views`).

use lorewright_panel::{Dock, PanelSpec, Slot, Takes};
use lorewright_plugin::{Info, Kind, Plugin};

mod notes;
mod panel;

#[cfg(feature = "ui")]
pub mod view;

pub struct Browser;

pub static BROWSER: Browser = Browser;

impl Plugin for Browser {
    fn info(&self) -> Info {
        Info::new(
            "browser",
            "Content Browser",
            "Notes by trait, narrowed by clicking or a typed query, as tiles or a table; saved views",
            Kind::View,
        )
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![
            PanelSpec::new("content-browser", "Content Browser", Dock::Bottom, &panel::make)
                .tip("Notes by trait, filter and query")
                .icon("layout-grid")
                .slots(vec![Slot::new("*", Dock::Bottom)])
                .takes(Takes::new(
                    "in browser",
                    "List these notes in the content browser",
                ))
                .keys(panel::KEYS)
                .was(&["ContentBrowser"]),
        ]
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
