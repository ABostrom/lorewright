//! The generate plugin: the app's Generate panel ([`view`], behind the `ui` feature) over the
//! generator engine in `lorewright-gen`. Run a vault's generators and pipelines into a draft,
//! change it (reroll a piece, name it by hand, switch stages off, apply a conflict's fixer), and
//! lock it in as one change. The CLI's `gen` command is the engine's own.

use std::path::Path;

use lorewright_build::atlas::{Atlas, place_new};
use lorewright_plugin::{Info, Kind, Plugin};

#[cfg(feature = "ui")]
pub mod view;

pub struct Generate;

/// The plugin, for the app's list.
pub static GENERATE: Generate = Generate;

impl Plugin for Generate {
    fn info(&self) -> Info {
        Info {
            id: "generate",
            name: "Generate",
            about: "Draft villages, people and buildings from the vault's generators, then lock them in",
            kind: Kind::Tool,
            on_by_default: true,
        }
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
            make: view::make,
        }]
    }
}

/// Pin each named place on the own map of the first place it sits in that has one (a building
/// made inside a town goes on the town's map). Gives "name (map)" for each one placed.
pub fn place_on_own_maps(root: &Path, made: &[(String, Vec<String>)]) -> Vec<String> {
    let atlas = Atlas::load(root);
    let mut out = Vec::new();
    for (name, parents) in made {
        let Some(map_of) = parents.iter().find(|p| atlas.of_place(p).is_some()) else {
            continue;
        };
        if !atlas.holding(name).is_empty() {
            continue;
        }
        if place_new(root, map_of, name, None).is_ok() {
            out.push(format!("{name} ({map_of})"));
        }
    }
    out
}
