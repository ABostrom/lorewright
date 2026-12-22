//! The map plugin: the vault's maps as a view. Every placed note is a pin, line or area on the
//! map image; click one to open its note, and opening a note brings it into view. A place with a
//! map of its own (a city) opens into it. Edit mode moves places, reshapes lines and areas,
//! traces along the painted map and places notes that aren't on it yet; Save writes the map file
//! and redraws the moved notes' maps as one undoable change.
//!
//! The plugin owns the maps: the map files (`maps/*.json`, maps of single places, tracing; in
//! `lorewright-map-data`, re-exported here, which the generator engine reads too), the drawing
//! behind the `maps` step of `lorewright build` (the place maps, the World Map note, the map
//! report: [`draw`], [`render`]), filling an area from the painted map ([`fill`]), carrying places over
//! when their note is renamed and finding the ones left behind ([`rename`]), the `maps`, `here` and
//! `trace` commands ([`cli`]), and the view. Other plugins read the maps through the contract
//! `lorewright.places` (`lorewright-map-api`).

use lorewright_core::hook::{self, Handler, Hook};
use lorewright_plugin::{Action, BuildCx, BuildStep, CheckRule, Info, Kind, Plugin};

pub use lorewright_map_data::{Config, MapConfig, MapFiles, atlas, map, trace};

pub mod cli;
pub mod draw;
pub mod edit;
pub mod fill;
pub mod kinds;
mod panel;
pub mod rename;
pub mod render;
mod scale;
mod service;

pub use draw::{Outcome, maps};

#[cfg(feature = "ui")]
pub mod view;

pub struct MapPlugin;

/// The plugin, for the app's and the CLI's lists.
pub static MAP: MapPlugin = MapPlugin;

impl Plugin for MapPlugin {
    fn info(&self) -> Info {
        Info {
            id: "map",
            name: "Map",
            about: "The world map and maps of places, with every placed note on them; light map editing",
            kind: Kind::View,
            on_by_default: true,
            experimental: false,
        }
    }

    fn needs(&self) -> lorewright_plugin::Needs {
        lorewright_plugin::Needs {
            read: &["*"],
            write: &["maps", "images"],
        }
    }

    fn commands(&self) -> Vec<lorewright_plugin::Command> {
        cli::commands()
    }

    fn contracts(&self) -> Vec<lorewright_plugin::contract::Contract> {
        vec![service::contract()]
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }

    fn jobs(&self) -> Vec<lorewright_plugin::Job> {
        panel::jobs::all()
    }

    fn build_steps(&self) -> Vec<BuildStep> {
        vec![BuildStep {
            name: "maps",
            parts: &["place-maps", "world-map", "map-report"],
            about: "the map at the top of each placed note, the World Map note, and where map and notes disagree",
            run: &maps_step,
        }]
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        vec![&rename::StalePin]
    }

    fn actions(&self) -> Vec<Action> {
        vec![rename::relink()]
    }

    fn hooks(&self) -> Vec<Hook> {
        vec![Hook {
            point: hook::NOTE_RENAMED,
            run: Handler::Event(&rename::follow),
        }]
    }
}

/// The map steps ([`draw::maps`]), narrowed to the parts asked for and the notes named.
fn maps_step(cx: &BuildCx, ops: &mut lorewright_core::ops::Ops) -> Result<Vec<String>, String> {
    let all = ["place-maps", "world-map", "map-report"];
    let parts: Vec<&str> = if cx.wants("maps") {
        all.to_vec()
    } else {
        all.into_iter().filter(|p| cx.steps.contains(p)).collect()
    };
    let vault = ops.vault();
    let schema = ops.schema();
    let out = draw::maps(vault, schema, ops.tx_mut(), cx.notes, cx.dry_run, &parts)?;
    Ok(out.lines)
}

/// The workspace built round the map.
const WORKSPACE: &str = "Map";

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for MapPlugin {
    fn workspaces(&self) -> Vec<lorewright_plugin_ui::WorkspaceSpec> {
        vec![lorewright_plugin_ui::WorkspaceSpec {
            name: WORKSPACE,
            about: "The map in the middle, with the note and its details beside it",
            note: lorewright_plugin_ui::DockPlacement::Right,
            open: [false, true, false],
            sizes: [240., 440., 220.],
        }]
    }

    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            panel: "MapView",
            label: "Map",
            tooltip: "The world map: every placed note, click to open",
            home: lorewright_plugin_ui::DockPlacement::Center,
            slots: const {
                &[
                    lorewright_plugin_ui::Slot::new(
                        lorewright_plugin_ui::workspace::EVERYTHING,
                        lorewright_plugin_ui::DockPlacement::Center,
                    )
                    .order(1),
                    lorewright_plugin_ui::Slot::new(WORKSPACE, lorewright_plugin_ui::DockPlacement::Center),
                ]
            },
            takes: None,
            make: view::make,
        }]
    }
}
