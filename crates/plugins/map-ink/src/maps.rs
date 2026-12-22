//! The map files (`maps/*.json`), as the contract describes maps.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lorewright_core::vault::Target;
use lorewright_core::{Vault, walk};
use lorewright_map_api::places::{Change, File, Map, Place, Put, Spot};
use lorewright_map_data::atlas;
use lorewright_plugin::Trust;
use lorewright_plugin::contract::Seat;
use serde::Deserialize;

pub type Pt = [f64; 2];

#[derive(Deserialize)]
struct MapFile {
    #[serde(default)]
    of: Option<String>,
    image: Option<String>,
    features: BTreeMap<String, Place>,
}

/// What `.lorewright/build.toml` may say of the world map.
#[derive(Default, Deserialize)]
struct Config {
    #[serde(default)]
    map: World,
}

#[derive(Default, Deserialize)]
struct World {
    data: Option<String>,
    image: Option<String>,
}

fn json_files(dir: &Path, deep: bool, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() && deep {
            json_files(&p, deep, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            out.push(p);
        }
    }
}

fn read(p: &Path) -> Option<MapFile> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

/// Every map: the world's first, which says of no place that it is its map, then those of places.
pub fn load(root: &Path) -> Result<Vec<Map>, String> {
    Ok(load_files(root)?.1)
}

/// The same, and before them the file each is kept in (`maps/renascita.json`).
pub fn load_files(root: &Path) -> Result<(Vec<String>, Vec<Map>), String> {
    let config: Config = match std::fs::read_to_string(root.join(".lorewright/build.toml")) {
        Ok(t) => toml::from_str(&t).map_err(|e| format!(".lorewright/build.toml: {e}"))?,
        Err(_) => Config::default(),
    };
    let folder = root.join("maps");
    let world = config.map.data.map(|d| root.join(d)).or_else(|| {
        let mut top = Vec::new();
        json_files(&folder, false, &mut top);
        top.sort();
        top.into_iter().find(|p| read(p).is_some_and(|f| f.of.is_none()))
    });
    let mut files = Vec::new();
    json_files(&folder, true, &mut files);
    files.retain(|p| Some(p) != world.as_ref());
    files.sort();

    let (mut kept, mut out) = (Vec::new(), Vec::new());
    for p in world.iter().chain(&files) {
        let is_world = Some(p) == world.as_ref();
        let Some(f) = read(p).filter(|f| is_world || f.of.is_some()) else {
            continue;
        };
        let image = match (&config.map.image, &f.image) {
            (Some(i), _) if is_world => root.join(i),
            (_, Some(i)) => walk::beside(p.parent().unwrap_or(root), i),
            _ => continue,
        };
        let (width, height) = image::image_dimensions(&image).unwrap_or_default();
        kept.push(from_root(root, p));
        out.push(Map {
            name: f.of.clone().unwrap_or_else(|| title(p)),
            of: f.of,
            parent: None,
            image: from_root(root, &image),
            width,
            height,
            places: f.features,
        });
    }
    for i in 1..out.len() {
        out[i].parent = Some(parent(&out, i));
    }
    Ok((kept, out))
}

/// `renascita.json` is a map called Renascita.
fn title(p: &Path) -> String {
    let stem = p.file_stem().unwrap_or_default().to_string_lossy();
    let mut c = stem.chars();
    (c.next().map(|f| f.to_uppercase().to_string()).unwrap_or_default()) + c.as_str()
}

/// The map that has the place map `i` is of on it, not counting the ones inside it; the world's when
/// none has. Where several do, the one furthest in.
fn parent(maps: &[Map], i: usize) -> usize {
    let of = maps[i].of.clone().unwrap_or_default();
    (0..maps.len())
        .filter(|&j| j != i && maps[j].places.keys().any(|k| k.eq_ignore_ascii_case(&of)))
        .map(|j| (trail(maps, j), j))
        .filter(|(above, _)| !above.contains(&i))
        .max_by_key(|(above, j)| (above.len(), std::cmp::Reverse(*j)))
        .map_or(0, |(_, j)| j)
}

/// The maps from the world's down to `i`.
pub fn trail(maps: &[Map], i: usize) -> Vec<usize> {
    let mut out = vec![i];
    while let Some(up) = maps.get(out[out.len() - 1]).and_then(|m| m.parent)
        && !out.contains(&up)
    {
        out.push(up);
    }
    out.reverse();
    out
}

/// The map of a place's own.
pub fn of_place(maps: &[Map], name: &str) -> Option<usize> {
    let is = |m: &Map| m.of.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(name));
    maps.iter().position(is)
}

/// How tall a map is for its width: positions are fractions of its picture, so a chart of them needs
/// to be the same shape.
pub fn tall(map: &Map) -> f64 {
    match (map.width, map.height) {
        (0, _) | (_, 0) => 0.75,
        (w, h) => f64::from(h) / f64::from(w),
    }
}

/// The map files with these places on them, for whoever asks to write.
pub fn put(seat: &Seat, ask: &Put) -> Result<Change, String> {
    if seat.reader != Trust::Full {
        return Err("only a reader with full trust may change the maps".into());
    }
    let root = &seat.vault.root;
    let wanted: Vec<_> = (ask.places.iter())
        .map(|p| atlas::Put {
            name: &p.name,
            map_of: p.map.as_deref(),
            at: p.at.map_or(atlas::Spot::Near([0.5, 0.5]), atlas::Spot::At),
        })
        .collect();
    let change = atlas::put(root, &wanted)?;
    let maps = ask.places.iter().map(|p| p.map.clone());
    Ok(Change {
        files: (change.files.into_iter())
            .map(|(path, text)| File {
                path: from_root(root, &path),
                text,
            })
            .collect(),
        spots: maps.zip(change.spots).map(|(map, at)| Spot { map, at }).collect(),
    })
}

fn from_root(root: &Path, file: &Path) -> String {
    (file.strip_prefix(root).unwrap_or(file).to_string_lossy()).replace('\\', "/")
}

/// Every corner of a place, or where it is.
pub fn corners(p: &Place) -> impl Iterator<Item = Pt> {
    p.at.into_iter().chain(p.parts.iter().flatten().copied())
}

/// Where a place's name goes: a point's spot, a line's middle corner, the middle of an area.
pub fn middle(p: &Place) -> Pt {
    let longest = p.parts.iter().max_by_key(|p| p.len());
    match (p.at.or(p.label), longest) {
        (Some(at), _) => at,
        (_, Some(l)) if !l.is_empty() && p.kind == "line" => l[l.len() / 2],
        (_, Some(l)) if !l.is_empty() => {
            let sum = l.iter().fold([0., 0.], |s, q| [s[0] + q[0], s[1] + q[1]]);
            sum.map(|v| v / l.len() as f64)
        }
        _ => [0.5, 0.5],
    }
}

/// How a place is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sort {
    Town,
    Water,
    Peaks,
    Land,
    /// A building, a ruin, a road.
    Site,
}

/// By the traits of its note; a name with no note yet goes by its shape.
pub fn sort(vault: &Vault, name: &str, place: &Place) -> Sort {
    let traits = match vault.resolve(name) {
        Some(Target::Note(i)) => vault.notes[i].components.as_slice(),
        _ => &[],
    };
    let known = traits.iter().find_map(|t| match t.as_str() {
        "settlement" => Some(Sort::Town),
        "waterway" => Some(Sort::Water),
        "range" => Some(Sort::Peaks),
        "region" | "continent" | "feature" => Some(Sort::Land),
        "landmark" => Some(Sort::Site),
        _ => None,
    });
    known.unwrap_or(if place.kind == "area" {
        Sort::Land
    } else {
        Sort::Site
    })
}

/// Peaks in a row along a line, as their left foot, top and right foot, `size` wide. In units where
/// the map is `wide` across and `wide * tall` down.
pub fn peaks(line: &[Pt], wide: f64, tall: f64, size: f64) -> Vec<[Pt; 3]> {
    let line: Vec<Pt> = line.iter().map(|p| [p[0] * wide, p[1] * wide * tall]).collect();
    let mut out: Vec<[Pt; 3]> = Vec::new();
    let mut left = size / 2.;
    for ends in line.windows(2) {
        let (a, b) = (ends[0], ends[1]);
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        while left <= long {
            let t = left / long;
            let [x, y] = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            // Every other one lower, so that it looks drawn and not stamped.
            let high = if out.len().is_multiple_of(2) {
                size * 1.1
            } else {
                size * 0.75
            };
            out.push([
                [x - size / 2., y + size / 4.],
                [x, y - high],
                [x + size / 2., y + size / 4.],
            ]);
            left += size * 0.9;
        }
        left -= long;
    }
    out
}
