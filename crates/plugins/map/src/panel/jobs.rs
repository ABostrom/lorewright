//! What the Map panel leaves to the background: writing the map and redrawing the notes' maps, and
//! giving a place a map of its own.

use lorewright_panel::Answer;
use lorewright_plugin::{Job, JobCx};
use serde::{Deserialize, Serialize};

use crate::edit::{self, Changes};
use crate::map;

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
    pub changes: Changes,
}

fn save(cx: &JobCx, json: &str) -> Result<Answer, String> {
    let ask: Save = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let names: Vec<String> = ask.changes.keys().cloned().collect();
    let mut redrawn = 0;
    // One step for the user to undo: the map and the notes that show it.
    cx.change(&format!("map: {}", names.join(", ")), |ops| {
        let text = ops.text(&ask.data)?;
        let mut places = map::parse(&text)?;
        edit::lay(ask.changes, &mut places);
        ops.tx_mut().write(&ask.data, map::render(&text, &places)?);
        let before = ops.tx_mut().staged().len();
        let (vault, schema) = (ops.vault(), ops.schema());
        let steps = ["place-maps", "world-map"];
        crate::draw::maps_telling(
            vault,
            schema,
            ops.tx_mut(),
            &names,
            false,
            &steps,
            &|name, part| cx.progress(&format!("Redrawing {name}'s map"), part),
        )?;
        redrawn = ops.tx_mut().staged().len() - before;
        Ok(())
    })?;
    Ok(Answer {
        line: format!("Saved {} place(s); {redrawn} note(s) redrawn", names.len()),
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
