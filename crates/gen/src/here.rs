//! What a place on the world map knows about its surroundings, for a generator started from a point
//! (`{here.region}`, `{here.river}`, `{here.kinds}`...). Distances are fractions of the map's width.
//!
//! | Key | What |
//! |---|---|
//! | `here.region` | the region whose area holds the point |
//! | `here.near_region` | the region most of the nearest placed settlements are in (when no area holds it) |
//! | `here.within` | every area that holds the point (regions, forests, swamps...) |
//! | `here.river` / `here.rivers` | the nearest river within reach / every one within reach |
//! | `here.water` | the nearest lake, sea, coast or estuary within reach |
//! | `here.range` | the nearest range or peak within reach |
//! | `here.settlement` / `here.settlements` | the nearest placed settlement / those within a day or two |
//! | `here.kinds` | the land around it: the kinds of the features it sits in, plus `river`, `coast`, `lake`, `mountains`, `foothills` |
//! | `here.x`, `here.y` | the point itself |

use std::collections::BTreeMap;

use lorewright_map_api::places::{Map, Place};
use lorewright_map_data::map::{Feature, Pt};

use crate::World;

/// How close counts, as fractions of the map.
pub const RIVER: f64 = 0.012;
pub const WATER: f64 = 0.015;
pub const MOUNTAINS: f64 = 0.02;
pub const FOOTHILLS: f64 = 0.045;
pub const NEIGHBOURS: f64 = 0.06;
/// A click this near a mark on the map is a click on it.
pub const MARK: f64 = 0.01;

#[derive(Debug, Default, Clone)]
pub struct Here {
    pub facts: BTreeMap<String, Vec<String>>,
}

impl Here {
    pub fn get(&self, key: &str) -> Vec<String> {
        self.facts.get(key).cloned().unwrap_or_default()
    }
}

/// The places of a map, as shapes that can be measured.
pub fn features(map: &Map) -> BTreeMap<String, Feature> {
    let shape = |p: &Place| {
        let (parts, label) = (p.parts.clone(), p.label);
        match p.kind.as_str() {
            "point" => p.at.map(|at| Feature::Point { at }),
            "line" => Some(Feature::Line { parts, label }),
            "area" => Some(Feature::Area { parts, label }),
            _ => None,
        }
    };
    (map.places.iter())
        .filter_map(|(name, p)| Some((name.clone(), shape(p)?)))
        .collect()
}

fn dist_seg(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx * dx + dy * dy;
    let t = if len == 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len).clamp(0.0, 1.0)
    };
    let (x, y) = (a[0] + t * dx, a[1] + t * dy);
    ((p[0] - x).powi(2) + (p[1] - y).powi(2)).sqrt()
}

/// Distance from `p` to a feature: to the point, the nearest stretch of a line, or an area's edge.
pub fn distance(f: &Feature, p: Pt) -> f64 {
    match f {
        Feature::Point { at } => ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2)).sqrt(),
        Feature::Line { parts, .. } => parts
            .iter()
            .flat_map(|part| part.windows(2).map(|w| dist_seg(p, w[0], w[1])))
            .fold(f64::MAX, f64::min),
        Feature::Area { parts, .. } => parts
            .iter()
            .flat_map(|poly| (0..poly.len()).map(move |i| dist_seg(p, poly[i], poly[(i + 1) % poly.len()])))
            .fold(f64::MAX, f64::min),
    }
}

fn put(h: &mut Here, k: &str, v: String) {
    h.facts.entry(k.to_string()).or_default().push(v);
}

/// Whether a painted pixel looks like open sea: pale, low and green-leaning (the parchment sea of
/// an Inkarnate-style map), unlike tan land or grey-white snow.
pub fn looks_like_water(p: [u8; 3]) -> bool {
    let [r, g, b] = p.map(|v| v as i32);
    r >= 180 && g >= 190 && g - r >= 4 && g - b >= 15 && r < 235
}

/// What the painted map shows at and around `at`: whether the point is on water, and whether the
/// sea is close (a ring `WATER` out).
pub fn water_around(img: &image::RgbImage, at: Pt) -> (bool, bool) {
    let (w, h) = (img.width() as f64, img.height() as f64);
    let px = |p: Pt| -> [u8; 3] {
        let x = (p[0] * w).clamp(0.0, w - 1.0) as u32;
        let y = (p[1] * h).clamp(0.0, h - 1.0) as u32;
        img.get_pixel(x, y).0
    };
    let on = looks_like_water(px(at));
    let mut wet = 0;
    for i in 0..32 {
        let a = i as f64 * std::f64::consts::TAU / 32.0;
        // The radius is a fraction of the width, so scale y by the image's shape.
        let p = [at[0] + WATER * a.cos(), at[1] + WATER * a.sin() * w / h];
        if looks_like_water(px(p)) {
            wet += 1;
        }
    }
    (on, wet >= 3)
}

/// The notes a run made at `at` could start from: the place marked there, and the smallest area that holds
/// it.
pub fn placed_at(world: &dyn World, at: Pt) -> Vec<String> {
    let Some(map) = world.world_map() else {
        return Vec::new();
    };
    let has_note = |name: &String| world.resolve(name).is_ok();
    let all = features(&map);
    let marked = (all.iter())
        .filter(|(name, f)| matches!(f, Feature::Point { .. }) && distance(f, at) <= MARK && has_note(name))
        .min_by(|a, b| distance(a.1, at).total_cmp(&distance(b.1, at)));
    let size = |f: &Feature| {
        let (x0, y0, x1, y1) = f.bbox();
        (x1 - x0) * (y1 - y0)
    };
    let holds = (all.iter())
        .filter(|(name, f)| matches!(f, Feature::Area { .. }) && f.contains(at) && has_note(name))
        .min_by(|a, b| size(a.1).total_cmp(&size(b.1)));
    let found = marked.into_iter().chain(holds);
    found.map(|(name, _)| name.clone()).collect()
}

/// The facts about `at`, read from the map and the notes its places point to.
pub fn here(world: &dyn World, map: &BTreeMap<String, Feature>, at: Pt) -> Here {
    here_with(world, map, None, at)
}

/// The same, with the painted map to tell land from sea.
pub fn here_with(
    world: &dyn World,
    map: &BTreeMap<String, Feature>,
    img: Option<&image::RgbImage>,
    at: Pt,
) -> Here {
    let mut h = Here::default();
    put(&mut h, "here.x", format!("{:.4}", at[0]));
    put(&mut h, "here.y", format!("{:.4}", at[1]));
    // Each placed feature with its note's components and kind.
    // (name, feature, its note's components, its kinds, its province, distance)
    type Placed<'m> = (
        &'m String,
        &'m Feature,
        Vec<String>,
        Vec<String>,
        Option<String>,
        f64,
    );
    let mut placed: Vec<Placed> = Vec::new();
    for (name, f) in map {
        let Ok(rel) = world.resolve(name) else { continue };
        let Ok(n) = world.note(&rel) else { continue };
        let kinds: Vec<String> = lorewright_core::query::values(&n, "kind")
            .iter()
            .map(|v| lorewright_core::note::scalar(v).trim().to_lowercase())
            .filter(|v| !v.is_empty())
            .collect();
        let province = lorewright_core::query::values(&n, "province")
            .first()
            .map(|v| {
                let v = lorewright_core::note::scalar(v).to_string();
                lorewright_core::note::links(&v).first().cloned().unwrap_or(v)
            })
            .filter(|v| !v.trim().is_empty());
        placed.push((name, f, n.traits.clone(), kinds, province, distance(f, at)));
    }
    let has = |c: &[String], t: &str| c.iter().any(|x| x == t);
    let mut kinds: Vec<String> = Vec::new();
    let add_kind = |k: &str, kinds: &mut Vec<String>| {
        if !kinds.iter().any(|x| x == k) {
            kinds.push(k.to_string());
        }
    };
    // Areas that hold it, smallest first.
    let mut within: Vec<(&String, f64, &Vec<String>, &Vec<String>)> = placed
        .iter()
        .filter(|p| p.1.contains(at))
        .map(|p| {
            let (x0, y0, x1, y1) = p.1.bbox();
            (p.0, (x1 - x0) * (y1 - y0), &p.2, &p.3)
        })
        .collect();
    within.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (name, _, comps, ks) in &within {
        put(&mut h, "here.within", (*name).clone());
        if has(comps, "region") && !h.facts.contains_key("here.region") {
            put(&mut h, "here.region", (*name).clone());
        }
        if has(comps, "feature") {
            for k in *ks {
                add_kind(k, &mut kinds);
            }
        }
    }
    let nearest = |pred: &dyn Fn(&Vec<String>, &Vec<String>) -> bool, reach: f64| {
        let mut v: Vec<(&String, f64)> = placed
            .iter()
            .filter(|p| pred(&p.2, &p.3) && p.5 <= reach)
            .map(|p| (p.0, p.5))
            .collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v.into_iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()
    };
    let rivers = nearest(
        &|c, k| has(c, "waterway") && (k.is_empty() || k.iter().any(|x| x == "river")),
        RIVER,
    );
    if let Some(r) = rivers.first() {
        put(&mut h, "here.river", r.clone());
        add_kind("river", &mut kinds);
    }
    for r in rivers {
        put(&mut h, "here.rivers", r);
    }
    for (n, k) in placed
        .iter()
        .filter(|p| has(&p.2, "waterway") && p.3.iter().any(|x| x != "river") && p.5 <= WATER)
        .map(|p| (p.0, &p.3))
    {
        if !h.facts.contains_key("here.water") {
            put(&mut h, "here.water", n.clone());
        }
        for x in k {
            let kind = match x.as_str() {
                "lake" => "lake",
                "estuary" => "estuary",
                _ => "coast",
            };
            add_kind(kind, &mut kinds);
        }
    }
    let ranges = nearest(&|c, _| has(c, "range"), FOOTHILLS);
    if let Some(r) = ranges.first() {
        put(&mut h, "here.range", r.clone());
        let d = placed.iter().find(|p| p.0 == r).map(|p| p.5).unwrap_or(1.0);
        add_kind(if d <= MOUNTAINS { "mountains" } else { "foothills" }, &mut kinds);
    }
    let towns = nearest(&|c, _| has(c, "settlement"), NEIGHBOURS);
    if let Some(t) = towns.first() {
        put(&mut h, "here.settlement", t.clone());
    }
    for t in &towns {
        put(&mut h, "here.settlements", t.clone());
    }
    if !h.facts.contains_key("here.region") {
        // The region most of the nearest settlements sit in.
        let mut close: Vec<_> = placed
            .iter()
            .filter(|p| has(&p.2, "settlement") && p.4.is_some())
            .collect();
        close.sort_by(|a, b| a.5.total_cmp(&b.5));
        let mut votes: BTreeMap<&String, f64> = BTreeMap::new();
        for p in close.iter().take(3) {
            *votes.entry(p.4.as_ref().unwrap()).or_default() += 1.0 / (p.5 + 0.01);
        }
        if let Some((r, _)) = votes.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
            put(&mut h, "here.near_region", r.clone());
        }
    }
    if let Some(img) = img {
        let (on, near) = water_around(img, at);
        if on {
            put(&mut h, "here.on_water", "yes".into());
        }
        if near && !kinds.iter().any(|k| k == "coast") {
            kinds.push("coast".into());
        }
    }
    for k in kinds {
        put(&mut h, "here.kinds", k);
    }
    h
}
