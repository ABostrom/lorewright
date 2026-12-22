//! `maps list` and `maps find`, as the Map plugin has them. Its other commands change the maps, or
//! follow the painted picture, and this plugin does neither.

use lorewright_map_api::places::Map;
use lorewright_plugin::clap::{self, CommandFactory, Parser, Subcommand};
use lorewright_plugin::{Args, Command, CommandCx, Effect};
use serde_json::json;

use crate::maps;

pub fn commands() -> Vec<Command> {
    vec![Command {
        name: "maps",
        about: "<list|find>: the vault's maps, the world map and maps of single places",
        help: "",
        effect: Effect::Reads,
        group: "Maps",
        args: Some(Args {
            clap: &MapsArgs::command,
            effects: &[],
        }),
        run: &run,
    }]
}

/// The vault's maps: the world map, and maps of single places (a city, a district).
#[derive(Parser)]
#[command(
    name = "maps",
    after_help = "Examples:\n  lorewright maps list\n  lorewright maps find Millford"
)]
struct MapsArgs {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Every map, nested under the map it sits in, with how many places each has.
    List,
    /// Which maps a note is on, and where.
    Find {
        /// The note to look for.
        name: String,
    },
}

fn run(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let MapsArgs { action } = cx.parse(args)?;
    let (files, all) = maps::load_files(cx.root)?;
    match action {
        Action::List if cx.json => {
            let maps: Vec<_> = (all.iter().zip(&files))
                .map(|(m, file)| {
                    json!({"name": m.name, "of": m.of, "data": file, "image": m.image,
                           "parent": m.parent.map(|p| &all[p].name), "places": m.places.len()})
                })
                .collect();
            Ok(json!(maps).to_string())
        }
        Action::List => {
            let mut out = Vec::new();
            list(&all, &files, None, &mut out);
            Ok(out.join("\n"))
        }
        Action::Find { name } => {
            let own = maps::of_place(&all, &name).map(|i| &files[i]);
            let on: Vec<(&Map, maps::Pt)> = (all.iter())
                .filter_map(|m| Some((m, maps::middle(m.places.get(&name)?))))
                .collect();
            if cx.json {
                let on: Vec<_> = on
                    .iter()
                    .map(|(m, at)| json!({"map": m.name, "at": at}))
                    .collect();
                return Ok(json!({"on": on, "own_map": own}).to_string());
            }
            if on.is_empty() && own.is_none() {
                return Ok(format!("{name} is on no map"));
            }
            let lines = on.iter().map(|(m, [x, y])| format!("{}: {x:.4},{y:.4}", m.name));
            let own = own.map(|file| format!("has its own map: {file}"));
            Ok(lines.chain(own).collect::<Vec<_>>().join("\n"))
        }
    }
}

fn list(all: &[Map], files: &[String], inside: Option<usize>, out: &mut Vec<String>) {
    for (i, m) in all.iter().enumerate().filter(|(_, m)| m.parent == inside) {
        let deep = "  ".repeat(maps::trail(all, i).len() - 1);
        out.push(format!(
            "{deep}{}  ({} places, {})",
            m.name,
            m.places.len(),
            files[i]
        ));
        list(all, files, Some(i), out);
    }
}
