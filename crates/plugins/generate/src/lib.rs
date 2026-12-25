//! The generate plugin: the app's Generate panel (`panel`) over the
//! generator engine in `lorewright-gen`. Run a vault's generators and pipelines into a draft,
//! change it (reroll a piece, name it by hand, switch stages off, apply a conflict's fixer), and
//! lock it in as one change. The `gen` command
//! ([`cli`]) does the same from the command line.

use lorewright_plugin::{Info, Kind, Plugin};

mod advanced;
pub mod cli;
mod jobs;
mod loose;
mod moves;
mod panel;

pub struct Generate;

/// The plugin, for the app's and the CLI's lists.
pub static GENERATE: Generate = Generate;

impl Plugin for Generate {
    fn info(&self) -> Info {
        Info::new(
            "generate",
            "Generate",
            "Draft villages, people and buildings from the vault's generators, then create the notes",
            Kind::Tool,
        )
    }

    fn needs(&self) -> lorewright_plugin::Needs {
        lorewright_plugin::Needs::NONE
            // The world map's picture, to tell land from sea: it can be anywhere in the vault.
            .read(&["*"])
            .write(&["maps"])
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
