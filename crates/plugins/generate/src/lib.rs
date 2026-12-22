//! The generate plugin: the app's Generate panel ([`view`], behind the `ui` feature) over the
//! generator engine in `lorewright-gen`. Run a vault's generators and pipelines into a draft,
//! change it (reroll a piece, name it by hand, switch stages off, apply a conflict's fixer), and
//! lock it in as one change. The `gen` command
//! ([`cli`]) does the same from the command line.

use lorewright_plugin::{Info, Kind, Plugin};

pub mod cli;
mod jobs;
mod panel;
#[cfg(feature = "ui")]
pub mod view;

pub struct Generate;

/// The plugin, for the app's and the CLI's lists.
pub static GENERATE: Generate = Generate;

impl Plugin for Generate {
    fn info(&self) -> Info {
        Info {
            id: "generate",
            name: "Generate",
            about: "Draft villages, people and buildings from the vault's generators, then lock them in",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }

    fn needs(&self) -> lorewright_plugin::Needs {
        lorewright_plugin::Needs {
            // The world map's picture, to tell land from sea: it can be anywhere in the vault.
            read: &["*"],
            write: &["maps"],
        }
    }

    fn uses(&self) -> Vec<lorewright_plugin::contract::Use> {
        vec![
            lorewright_map_api::places::PUT
                .used("Reading the land at a point, and putting new places on the maps"),
        ]
    }

    fn commands(&self) -> Vec<lorewright_plugin::Command> {
        cli::commands()
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }

    fn jobs(&self) -> Vec<lorewright_plugin::Job> {
        jobs::jobs()
    }
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for Generate {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "GenView",
            label: "Generate",
            tooltip: "Generate villages, people and buildings from the open note or a map point",
            home: lorewright_plugin_ui::DockPlacement::Center,
            slots: const {
                &[lorewright_plugin_ui::Slot::new(
                    lorewright_plugin_ui::workspace::EVERYTHING,
                    lorewright_plugin_ui::DockPlacement::Right,
                )
                .under(300.)
                .order(1)]
            },
            takes: None,
            make: view::make,
        }]
    }
}
