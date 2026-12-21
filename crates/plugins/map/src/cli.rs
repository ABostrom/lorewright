//! The map plugin's commands: `maps` (list, new, place, find, fill), `here` (what the world map
//! knows about a point) and `trace` (follow the painted map between two points).

use std::path::PathBuf;

use lorewright_core::ops::Ops;
use lorewright_plugin::clap::{self, CommandFactory, Parser, Subcommand};
use lorewright_plugin::{Args, Command, CommandCx, Effect};
use serde_json::{Value as Json, json};

use crate::{Config, atlas, fill, map, trace};

type Res<T> = Result<T, String>;

const GROUP: &str = "Maps";

pub fn commands() -> Vec<Command> {
    vec![
        Command {
            name: "here",
            about: "<x,y>: what the world map knows about a point: the region, rivers, coast, mountains and settlements around it",
            help: "",
            effect: Effect::Reads,
            group: GROUP,
            args: Some(Args {
                clap: HereArgs::command,
                effects: &[],
            }),
            run: run_here,
        },
        Command {
            name: "trace",
            about: "<x,y> <x,y> [--map place]: follow the painted map from one point to another and print the corners",
            help: "",
            effect: Effect::Reads,
            group: GROUP,
            args: Some(Args {
                clap: TraceArgs::command,
                effects: &[],
            }),
            run: run_trace,
        },
        Command {
            name: "maps",
            about: "<list|new|place|find|fill>: the vault's maps, the world map and maps of single places",
            help: "",
            effect: Effect::Reads,
            group: GROUP,
            args: Some(Args {
                clap: MapsArgs::command,
                effects: &[
                    ("new", Effect::Writes),
                    ("place", Effect::Writes),
                    ("fill", Effect::WritesWith("--save")),
                ],
            }),
            run: run_maps,
        },
    ]
}

/// What the world map knows about a point ("x,y" fractions): the region, rivers, coast,
/// mountains and settlements around it. What a generator made there reads as `{here.*}`.
#[derive(Parser)]
#[command(name = "here", after_help = "Examples:\n  lorewright here 0.42,0.31 --json")]
struct HereArgs {
    /// A point on the world map, "x,y" fractions of the picture (from the left, from the top).
    at: String,
}

/// Follow the painted map from one point to another (map fractions "x,y"), along pixels like
/// those at the two ends: prints the corners as JSON, ready for the map file.
#[derive(Parser)]
#[command(
    name = "trace",
    after_help = "Examples:\n  lorewright trace 0.40,0.30 0.47,0.52"
)]
struct TraceArgs {
    /// Start point, "x,y" map fractions.
    from: String,
    /// End point, "x,y" map fractions.
    to: String,
    /// The place whose map to follow (default: the world map).
    #[arg(long, value_name = "place")]
    map: Option<String>,
}

/// The vault's maps: the world map, and maps of single places (a city, a district).
#[derive(Parser)]
#[command(
    name = "maps",
    after_help = "Examples:\n  lorewright maps list\n  lorewright maps find Millford\n  lorewright maps place Greyvale \"Old Gate\" --near 0.5,0.5"
)]
struct MapsArgs {
    #[command(subcommand)]
    action: MapCmd,
}

#[derive(Subcommand)]
enum MapCmd {
    /// Every map, nested under the map it sits in, with how many places each has.
    List,
    /// Give a place a map of its own from a picture: copies it to images/maps/ and starts
    /// maps/<place>.json (same format as the world map, keyed by note name).
    New {
        /// The note the map is of.
        place: String,
        /// The picture file.
        picture: PathBuf,
    },
    /// Put a note on a place's map as a point: at "x,y" (map fractions), or on a free spot of dry
    /// land near the middle (or near --near "x,y").
    Place {
        /// The place whose map it goes on.
        map: String,
        /// The note to place.
        name: String,
        /// Exactly here, "x,y" map fractions.
        #[arg(long, value_name = "x,y")]
        at: Option<String>,
        /// On free dry land near "x,y".
        #[arg(long, value_name = "x,y")]
        near: Option<String>,
    },
    /// Which maps a note is on, and where.
    Find {
        /// The note to look for.
        name: String,
    },
    /// Smart region fill: the outline of the painted region around "x,y" (map fractions), as an
    /// area's corners. With --save NAME it is written to the map as NAME's area.
    Fill {
        /// A point inside the region, "x,y" map fractions.
        at: String,
        /// The place whose map to fill on (default: the world map).
        #[arg(long, value_name = "place")]
        map: Option<String>,
        /// How far the fill spreads into different colours (default 30).
        #[arg(long, default_value_t = 30., value_name = "n")]
        spread: f64,
        /// Write the outline as this note's area.
        #[arg(long, value_name = "note")]
        save: Option<String>,
    },
}

fn run_here(cx: &CommandCx, args: &[String]) -> Res<String> {
    let HereArgs { at } = cx.parse(args)?;
    let at = map::point(&at)?;
    let files = Config::load(cx.root)?
        .map_files(cx.root)
        .ok_or("this vault has no world map")?;
    let map = map::load(&files.data)?;
    let ops = Ops::new(cx.vault, cx.schema, "here");
    let img = trace::open(&files.image).ok();
    let h = lorewright_gen::here::here_with(&ops, &map, img.as_ref(), at);
    if cx.json {
        return serde_json::to_string(&h.facts).map_err(|e| e.to_string());
    }
    let lines: Vec<String> = h
        .facts
        .iter()
        .map(|(k, v)| format!("{k}: {}", v.join("; ")))
        .collect();
    Ok(lines.join("\n"))
}

fn run_trace(cx: &CommandCx, args: &[String]) -> Res<String> {
    let TraceArgs { from, to, map } = cx.parse(args)?;
    let (a, b) = (xy(&from)?, xy(&to)?);
    let img = trace::open(&pick_map(cx, map.as_deref())?.image)?;
    let pts: Vec<[f64; 2]> = trace::trace(&img, a, b)
        .into_iter()
        .map(|p| [(p[0] * 1e4).round() / 1e4, (p[1] * 1e4).round() / 1e4])
        .collect();
    serde_json::to_string(&pts).map_err(|e| e.to_string())
}

/// "x,y" as map fractions.
fn xy(s: &str) -> Res<[f64; 2]> {
    let v: Vec<f64> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == 2 && v.iter().all(|c| (0.0..=1.0).contains(c)))
        .then(|| [v[0], v[1]])
        .ok_or(format!("expected x,y as fractions of the map (0 to 1): {s}"))
}

/// The map of `place`, or the world map.
fn pick_map(cx: &CommandCx, place: Option<&str>) -> Res<atlas::MapInfo> {
    let atlas = atlas::Atlas::load(cx.root);
    let i = match place {
        Some(p) => atlas.of_place(p).ok_or(format!("{p} has no map of its own"))?,
        None => 0,
    };
    atlas.maps.get(i).cloned().ok_or("this vault has no map".into())
}

fn run_maps(cx: &CommandCx, args: &[String]) -> Res<String> {
    let MapsArgs { action } = cx.parse(args)?;
    let mut out: Vec<String> = Vec::new();
    let rel = |p: &std::path::Path| {
        p.strip_prefix(cx.root)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/")
    };
    match action {
        MapCmd::List => {
            let a = atlas::Atlas::load(cx.root);
            if cx.json {
                let maps: Vec<Json> = a
                    .maps
                    .iter()
                    .map(|m| {
                        json!({"name": m.name, "of": m.of, "data": rel(&m.data), "image": rel(&m.image),
                               "parent": m.parent.map(|p| a.maps[p].name.clone()), "places": m.names.len()})
                    })
                    .collect();
                return Ok(Json::Array(maps).to_string());
            } else {
                fn show(
                    a: &atlas::Atlas,
                    i: usize,
                    depth: usize,
                    rel: &dyn Fn(&std::path::Path) -> String,
                    out: &mut Vec<String>,
                ) {
                    let m = &a.maps[i];
                    out.push(format!(
                        "{}{}  ({} places, {})",
                        "  ".repeat(depth),
                        m.name,
                        m.names.len(),
                        rel(&m.data)
                    ));
                    for c in a.children(i) {
                        show(a, c, depth + 1, rel, out);
                    }
                }
                if !a.maps.is_empty() {
                    show(&a, 0, 0, &rel, &mut out);
                }
            }
        }
        MapCmd::New { place, picture } => {
            if !matches!(
                cx.vault.resolve(&place),
                Some(lorewright_core::vault::Target::Note(_))
            ) {
                return Err(format!("no note called {place}: make the note first"));
            }
            if cx.dry_run {
                out.push(format!(
                    "would copy {} and write {}",
                    picture.display(),
                    rel(&atlas::file_for(cx.root, &place))
                ));
                return Ok(out.join("\n"));
            }
            let data = atlas::create(cx.root, &place, &picture)?;
            out.push(format!("{place} has a map: {}", rel(&data)));
        }
        MapCmd::Place {
            map: of,
            name,
            at,
            near,
        } => {
            let m = pick_map(cx, Some(&of))?;
            let at = match at {
                Some(a) => {
                    let a = xy(&a)?;
                    let mut feats = map::load(&m.data)?;
                    if let Some(f) = feats.get(&name) {
                        return Err(format!("{name} is already on {of}'s map, at {:?}", f.label_at()));
                    }
                    feats.insert(name.clone(), map::Feature::Point { at: a });
                    if !cx.dry_run {
                        map::save(&m.data, &feats)?;
                    }
                    a
                }
                None if cx.dry_run => {
                    let feats = map::load(&m.data)?;
                    let img = trace::open(&m.image).ok();
                    let near = near.as_deref().map(xy).transpose()?.unwrap_or([0.5, 0.5]);
                    atlas::free_spot(&feats, img.as_ref(), near, 0.04)
                }
                None => {
                    let near = near.as_deref().map(xy).transpose()?;
                    atlas::place_new(cx.root, &of, &name, near)?
                }
            };
            out.push(format!(
                "{name} on {of}'s map at {:.4},{:.4}{}",
                at[0],
                at[1],
                if cx.dry_run { " (dry run)" } else { "" }
            ));
        }
        MapCmd::Find { name } => {
            let a = atlas::Atlas::load(cx.root);
            let mut on = Vec::new();
            for i in a.holding(&name) {
                let feats = map::load(&a.maps[i].data)?;
                if let Some(f) = feats.get(&name) {
                    let at = f.label_at();
                    on.push(json!({"map": a.maps[i].name, "at": [at[0], at[1]]}));
                    if !cx.json {
                        out.push(format!("{}: {:.4},{:.4}", a.maps[i].name, at[0], at[1]));
                    }
                }
            }
            if let Some(i) = a.of_place(&name)
                && !cx.json
            {
                out.push(format!("has its own map: {}", rel(&a.maps[i].data)));
            }
            if cx.json {
                let own = a.of_place(&name).map(|i| rel(&a.maps[i].data));
                out.push(json!({"on": on, "own_map": own}).to_string());
            } else if on.is_empty() && a.of_place(&name).is_none() {
                out.push(format!("{name} is on no map"));
            }
        }
        MapCmd::Fill {
            at,
            map: of,
            spread,
            save,
        } => {
            let m = pick_map(cx, of.as_deref())?;
            let img = trace::open(&m.image)?;
            let f = fill::fill(&img, xy(&at)?, spread, 0.35)?;
            if let Some(name) = save {
                let mut feats = map::load(&m.data)?;
                let label = feats.get(&name).and_then(|f| match f {
                    map::Feature::Area { label, .. } | map::Feature::Line { label, .. } => *label,
                    _ => None,
                });
                feats.insert(
                    name.clone(),
                    map::Feature::Area {
                        parts: vec![f.corners.clone()],
                        label,
                    },
                );
                if !cx.dry_run {
                    map::save(&m.data, &feats)?;
                }
                out.push(format!(
                    "{name}: {} corners, {:.1}% of the map{}",
                    f.corners.len(),
                    f.share * 100.,
                    if cx.dry_run { " (dry run)" } else { "" }
                ));
            } else {
                out.push(serde_json::to_string(&f.corners).map_err(|e| e.to_string())?);
            }
        }
    }
    Ok(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_goes_on_a_map_and_is_found_there() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("docs")).unwrap();
        for n in ["Greyvale", "Old Gate"] {
            std::fs::write(root.join(format!("docs/{n}.md")), "# x\n").unwrap();
        }
        image::RgbImage::new(20, 20).save(root.join("plan.png")).unwrap();
        let vault = lorewright_core::Vault::open(root).unwrap();
        let run = |dry_run: bool, words: &[&str]| {
            let cx = CommandCx {
                root,
                vault: &vault,
                schema: None,
                json: false,
                dry_run,
                force: false,
                quiet: false,
                command: "maps",
                exit: Default::default(),
            };
            let args: Vec<String> = words.iter().map(|w| w.to_string()).collect();
            run_maps(&cx, &args)
        };
        let picture = root.join("plan.png");
        let new = ["new", "Greyvale", picture.to_str().unwrap()];
        assert!(run(true, &new).unwrap().starts_with("would copy"));
        assert_eq!(
            run(false, &["find", "Greyvale"]).unwrap(),
            "Greyvale is on no map"
        );
        run(false, &new).unwrap();
        run(true, &["place", "Greyvale", "Old Gate", "--at", "0.5,0.25"]).unwrap();
        assert_eq!(
            run(false, &["find", "Old Gate"]).unwrap(),
            "Old Gate is on no map"
        );
        run(false, &["place", "Greyvale", "Old Gate", "--at", "0.5,0.25"]).unwrap();
        assert!(
            run(false, &["find", "Old Gate"])
                .unwrap()
                .ends_with(": 0.5000,0.2500")
        );
        assert!(run(false, &["place", "Greyvale", "Old Gate", "--at", "2,2"]).is_err());
    }
}
