//! Ink map: the vault's maps as a chart drawn in ink on parchment, from what the map files say alone.
//! Rivers are inked lines, ranges rows of peaks, regions hatched, and the painted picture isn't shown.
//!
//! It stands in for the Map plugin: same map files, same panel role (`map`), same contract
//! (`lorewright.places`). It shares that contract's crate with it, and the one that writes the map files
//! (`lorewright-map-data`), so that both leave them laid out alike. So it shows that a
//! plugin can be swapped for another without the rest of Lorewright noticing, and it is an example to
//! start from for a map of your own.
//!
//! It only shows maps, and says where a new place would go when another plugin makes one. It has no
//! editing, and doesn't draw the place maps on notes (the `maps`
//! step of `lorewright build`).

use lorewright_map_api::places;
use lorewright_plugin::contract::Contract;
use lorewright_plugin::{Command, Info, Kind, Needs, Plugin, Trust};

mod cli;
pub mod maps;
mod panel;
mod picture;

pub struct InkMap;

pub static INK: InkMap = InkMap;

impl Plugin for InkMap {
    fn info(&self) -> Info {
        Info {
            id: "map-ink",
            name: "Ink map",
            about: "The vault's maps as a chart in ink on parchment, in place of the Map plugin",
            kind: Kind::View,
            on_by_default: false,
            experimental: true,
        }
    }

    fn needs(&self) -> Needs {
        Needs {
            // The pictures are looked at for their size only.
            read: &["maps", "images"],
            write: &[],
        }
    }

    fn contracts(&self) -> Vec<Contract> {
        vec![
            Contract::new(places::NAME, places::VERSION, places::ABOUT)
                .answer(&places::MAPS, |seat, _| {
                    let mut maps = maps::load(&seat.vault.root)?;
                    if seat.reader != Trust::Full {
                        for m in &mut maps {
                            m.keep(|name| seat.vault.resolve(name).is_some());
                        }
                    }
                    Ok(maps)
                })
                .answer(&places::PICTURE, |seat, ask| picture::around(seat, &ask))
                .answer(&places::PUT, |seat, ask| maps::put(seat, &ask)),
        ]
    }

    fn panels(&self) -> Vec<lorewright_panel::PanelSpec> {
        vec![panel::spec()]
    }

    fn commands(&self) -> Vec<Command> {
        cli::commands()
    }
}
