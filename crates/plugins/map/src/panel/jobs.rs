//! What the Map panel leaves to the background: writing the map and redrawing the notes' maps, and
//! giving a place a map of its own.

use std::collections::{BTreeMap, BTreeSet};

use lorewright_panel::Answer;
use lorewright_plugin::{Job, JobCx};
use serde::{Deserialize, Serialize};

use crate::edit;
use crate::map::{self, Feature};

pub const SAVE: &str = "save-map";
pub const GIVE_MAP: &str = "give-map";

pub fn all() -> Vec<Job> {
    vec![
        Job {
            name: SAVE,
            about: "Writes the map file, and redraws the maps of the places that changed",
            run: &save,
        },
        Job {
            name: GIVE_MAP,
            about: "Gives a place a map of its own, from a picture",
            run: &give_map,
        },
    ]
}

/// What [`SAVE`] is given.
#[derive(Serialize, Deserialize)]
pub struct Save {
    /// The map file, by its path from the notes folder.
    pub data: String,
    pub places: BTreeMap<String, Feature>,
    /// The names that were in the file when it was read: a name in it now that isn't one of these was
    /// added since, and is kept.
    pub known: BTreeSet<String>,
    /// The places that changed.
    pub names: Vec<String>,
}

fn save(cx: &JobCx, json: &str) -> Result<Answer, String> {
    let ask: Save = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut redrawn = 0;
    // One step for the user to undo: the map and the notes that show it.
    cx.change(&format!("map: {}", ask.names.join(", ")), |ops| {
        let text = ops.text(&ask.data)?;
        let places = edit::merge(ask.places, &ask.known, map::parse(&text)?);
        ops.tx_mut().write(&ask.data, map::render(&text, &places)?);
        let before = ops.tx_mut().staged().len();
        let (vault, schema) = (ops.vault(), ops.schema());
        let steps = ["place-maps", "world-map"];
        crate::draw::maps_telling(
            vault,
            schema,
            ops.tx_mut(),
            &ask.names,
            false,
            &steps,
            &|name, part| cx.progress(&format!("Redrawing {name}'s map"), part),
        )?;
        redrawn = ops.tx_mut().staged().len() - before;
        Ok(())
    })?;
    Ok(Answer {
        line: format!("Saved {} place(s); {redrawn} note(s) redrawn", ask.names.len()),
        json: None,
    })
}

fn give_map(cx: &JobCx, json: &str) -> Result<Answer, String> {
    let name: String = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let picture = cx.picked.first().ok_or("no picture was picked")?;
    crate::atlas::create(&cx.vault.root, &name, picture)?;
    Ok(Answer {
        line: name,
        json: None,
    })
}
