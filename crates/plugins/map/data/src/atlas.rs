//! Every map in a vault, and how they nest.
//!
//! The world map is the vault's main map file (`maps/renascita.json`, or whatever `.lorewright/build.toml`
//! names). Any place can have a map of its own, in the same format, keyed by note name:
//!
//! ```json
//! {
//!   "of": "Lion's Rest",
//!   "image": "../images/maps/Lion's Rest.jpg",
//!   "features": { "Old Gate": { "kind": "point", "at": [0.41, 0.63] } }
//! }
//! ```
//!
//! saved as `maps/<Note>.json`. `of` names the place the map shows. A map's parent is the map that has
//! that place on it, so the world map holds Lion's Rest, and Lion's Rest's map holds its districts and
//! buildings (which can have maps of their own in turn).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::map::{self, Feature, Pt};

#[derive(Clone, Debug)]
pub struct MapInfo {
    /// The place the map shows: its `of`, or for the world map the file's name.
    pub name: String,
    /// The note the map is of, when it says (the world map may not).
    pub of: Option<String>,
    pub data: PathBuf,
    pub image: PathBuf,
    /// The map this one sits inside: the one that has `of` on it.
    pub parent: Option<usize>,
    /// The names placed on it.
    pub names: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Atlas {
    /// The world map first, if there is one.
    pub maps: Vec<MapInfo>,
}

fn read_head(text: Option<String>) -> Option<(Option<String>, Option<String>, Vec<String>)> {
    let text = text?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let feats = v.get("features")?.as_object()?;
    Some((
        v.get("of").and_then(|s| s.as_str()).map(str::to_string),
        v.get("image").and_then(|s| s.as_str()).map(str::to_string),
        feats.keys().cloned().collect(),
    ))
}

/// The file name a map of `name` is kept under in `maps/`: `Lion's Rest.json`, with the characters a
/// file name can't hold turned into `-`.
pub fn file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '-' } else { c })
        .collect();
    format!("{safe}.json")
}

/// The file a map of `name` is kept in.
pub fn file_for(root: &Path, name: &str) -> PathBuf {
    root.join("maps").join(file_name(name))
}

impl Atlas {
    /// Find the vault's maps: the world map, then every other `maps/**/*.json` holding `features`.
    pub fn load(root: &Path) -> Atlas {
        Self::load_with(root, |p| std::fs::read_to_string(p).ok())
    }

    /// [`Atlas::load`], getting the text of each map file from `read`: for a change to one that isn't
    /// written yet.
    pub fn load_with(root: &Path, read: impl Fn(&Path) -> Option<String>) -> Atlas {
        let cfg = crate::Config::load(root).unwrap_or_default();
        let mut maps = Vec::new();
        let world = cfg.map_files(root);
        if let Some(w) = &world
            && let Some((of, _, names)) = read_head(read(&w.data))
        {
            maps.push(MapInfo {
                name: of.clone().unwrap_or_else(|| {
                    let s = w
                        .data
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    let mut c = s.chars();
                    c.next()
                        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                        .unwrap_or(s)
                }),
                of,
                data: w.data.clone(),
                image: w.image.clone(),
                parent: None,
                names,
            });
        }
        let mut files = Vec::new();
        let mut stack = vec![root.join("maps")];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "json")
                    && world.as_ref().is_none_or(|w| w.data != p)
                {
                    files.push(p);
                }
            }
        }
        files.sort();
        for data in files {
            let Some((of, image, names)) = read_head(read(&data)) else {
                continue;
            };
            // Only maps of a place count; any other features file stays out of the way.
            let Some(of) = of else { continue };
            let Some(image) = image else { continue };
            let image = lorewright_core::walk::beside(data.parent().unwrap_or(root), &image);
            maps.push(MapInfo {
                name: of.clone(),
                of: Some(of),
                data,
                image,
                parent: None,
                names,
            });
        }
        let mut atlas = Atlas { maps };
        atlas.link();
        atlas
    }

    /// Work out each map's parent: the map that has its place on it (the world map if several do).
    fn link(&mut self) {
        let n = self.maps.len();
        for i in 0..n {
            let Some(of) = self.maps[i].of.clone() else {
                continue;
            };
            let holders: Vec<usize> = (0..n)
                .filter(|&j| j != i && self.maps[j].names.iter().any(|k| k.eq_ignore_ascii_case(&of)))
                .collect();
            // Prefer the deepest holder that doesn't loop back to this map.
            let mut best: Option<(usize, usize)> = None;
            for j in holders {
                let mut depth = 0;
                let mut at = Some(j);
                let mut looped = false;
                while let Some(k) = at {
                    if k == i {
                        looped = true;
                        break;
                    }
                    depth += 1;
                    at = self.maps[k].parent;
                    if depth > n {
                        break;
                    }
                }
                if !looped && best.is_none_or(|(_, d)| depth > d) {
                    best = Some((j, depth));
                }
            }
            self.maps[i].parent = best
                .map(|b| b.0)
                .or(if i == 0 { None } else { Some(0) })
                .filter(|&p| p != i);
        }
    }

    /// The map of the place called `name`, if it has one.
    pub fn of_place(&self, name: &str) -> Option<usize> {
        self.maps
            .iter()
            .position(|m| m.of.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(name)))
    }

    /// The maps `name` is placed on, most detailed (deepest) first.
    pub fn holding(&self, name: &str) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.maps.len())
            .filter(|&i| self.maps[i].names.iter().any(|k| k == name))
            .collect();
        out.sort_by_key(|&i| std::cmp::Reverse(self.trail(i).len()));
        out
    }

    /// The maps from the top down to `i`, for a breadcrumb: world, city, district…
    pub fn trail(&self, i: usize) -> Vec<usize> {
        let mut out = vec![i];
        let mut at = self.maps.get(i).and_then(|m| m.parent);
        while let Some(p) = at {
            if out.contains(&p) {
                break;
            }
            out.push(p);
            at = self.maps[p].parent;
        }
        out.reverse();
        out
    }

    /// The maps directly inside map `i`.
    pub fn children(&self, i: usize) -> Vec<usize> {
        (0..self.maps.len())
            .filter(|&j| self.maps[j].parent == Some(i))
            .collect()
    }
}

/// Start a map for the place `of` from the picture at `picture`: copies the picture to
/// `images/maps/<of>.<ext>` and writes `maps/<of>.json` with no places yet. Gives the data file.
pub fn create(root: &Path, of: &str, picture: &Path) -> Result<PathBuf, String> {
    let data = file_for(root, of);
    if data.exists() {
        return Err(format!("{} already has a map ({})", of, data.display()));
    }
    let ext = picture
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_else(|| "jpg".into());
    image::image_dimensions(picture).map_err(|e| format!("{}: {e}", picture.display()))?;
    let stem = data.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let img_rel = format!("images/maps/{stem}.{ext}");
    let img = root.join(&img_rel);
    // The sandbox can't tell the full path of a file, but there a picked one is never the vault's.
    let same = matches!((picture.canonicalize(), img.canonicalize()), (Ok(a), Ok(b)) if a == b);
    if !same {
        if img.exists() {
            return Err(format!(
                "{} is already there: pick it, or rename the picture",
                img_rel
            ));
        }
        std::fs::create_dir_all(img.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::copy(picture, &img).map_err(|e| format!("{}: {e}", img.display()))?;
    }
    std::fs::create_dir_all(data.parent().unwrap()).map_err(|e| e.to_string())?;
    let text = format!(
        "{{\n  \"of\": {},\n  \"image\": {},\n  \"note\": \"Coordinates are fractions of the map image: x from the left edge, y from the top, both 0 to 1.\",\n  \"features\": {{}}\n}}\n",
        serde_json::to_string(of).unwrap(),
        serde_json::to_string(&format!("../{img_rel}")).unwrap()
    );
    std::fs::write(&data, text).map_err(|e| format!("{}: {e}", data.display()))?;
    Ok(data)
}

/// Tells water from land on a map picture: the sea is the colour that runs round the picture's
/// edge (parchment-grey on some maps, blue on others), and anything clearly blue is water too.
pub struct Water {
    sea: Option<[f64; 3]>,
}

impl Water {
    pub fn of(img: &image::RgbImage) -> Water {
        let (w, h) = (img.width(), img.height());
        let mut edge: Vec<[u8; 3]> = Vec::new();
        let step = (w.max(h) / 400).max(1);
        for x in (0..w).step_by(step as usize) {
            edge.push(img.get_pixel(x, 0).0);
            edge.push(img.get_pixel(x, h - 1).0);
        }
        for y in (0..h).step_by(step as usize) {
            edge.push(img.get_pixel(0, y).0);
            edge.push(img.get_pixel(w - 1, y).0);
        }
        let med = |c: usize| {
            let mut v: Vec<u8> = edge.iter().map(|p| p[c]).collect();
            v.sort_unstable();
            v.get(v.len() / 2).copied().unwrap_or(0) as f64
        };
        let sea = [med(0), med(1), med(2)];
        let near = |p: &[u8; 3]| Self::close(sea, *p);
        // The edge must mostly be one colour, and not the whole picture (a map with no sea).
        let edge_share = edge.iter().filter(|p| near(p)).count() as f64 / edge.len().max(1) as f64;
        let mut all = (0, 0);
        for y in (0..h).step_by((h / 60).max(1) as usize) {
            for x in (0..w).step_by((w / 60).max(1) as usize) {
                all.0 += near(&img.get_pixel(x, y).0) as usize;
                all.1 += 1;
            }
        }
        let share = all.0 as f64 / all.1.max(1) as f64;
        Water {
            sea: (edge_share > 0.6 && share < 0.85).then_some(sea),
        }
    }

    fn close(sea: [f64; 3], p: [u8; 3]) -> bool {
        let [r, g, b] = p.map(|v| v as f64);
        ((r - sea[0]).powi(2) + (g - sea[1]).powi(2) + (b - sea[2]).powi(2)).sqrt() < 22.
    }

    pub fn is_water(&self, p: [u8; 3]) -> bool {
        let [r, g, b] = p.map(|v| v as f64);
        self.sea.is_some_and(|s| Self::close(s, p)) || (b > r + 30. && b + 10. >= g)
    }
}

/// A spot for a new point on a map: dry land, clear of the places already there, as near `near`
/// (map fractions) as it can be. `img` is the map picture, if it could be read.
pub fn free_spot(feats: &BTreeMap<String, Feature>, img: Option<&image::RgbImage>, near: Pt, gap: f64) -> Pt {
    let taken: Vec<Pt> = feats
        .values()
        .filter(|f| matches!(f, Feature::Point { .. }))
        .map(Feature::label_at)
        .collect();
    let water = img.map(Water::of);
    let dry = |p: Pt| {
        let (Some(img), Some(water)) = (img, water.as_ref()) else {
            return true;
        };
        let (x, y) = (
            (p[0] * img.width() as f64) as u32,
            (p[1] * img.height() as f64) as u32,
        );
        // Look at a small patch, so the edge of a river counts as water too.
        let r = (img.width().max(img.height()) / 400).max(2) as i64;
        let mut wet = 0;
        for dy in [-r, 0, r] {
            for dx in [-r, 0, r] {
                let (px, py) = (
                    (x as i64 + dx).clamp(0, img.width() as i64 - 1) as u32,
                    (y as i64 + dy).clamp(0, img.height() as i64 - 1) as u32,
                );
                if water.is_water(img.get_pixel(px, py).0) {
                    wet += 1;
                }
            }
        }
        // Paper texture can match the sea here and there: a few wet pixels don't make water.
        wet <= 2
    };
    let clear = |p: Pt| {
        taken
            .iter()
            .all(|q| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt() >= gap)
    };
    // Spiral out from `near`.
    let golden = std::f64::consts::PI * (3. - 5f64.sqrt());
    for k in 0..4000 {
        let r = gap * 0.6 * (k as f64).sqrt();
        let a = k as f64 * golden;
        let p = [near[0] + r * a.cos(), near[1] + r * a.sin()];
        if !(0.02..=0.98).contains(&p[0]) || !(0.02..=0.98).contains(&p[1]) {
            continue;
        }
        let p = [(p[0] * 10000.).round() / 10000., (p[1] * 10000.).round() / 10000.];
        if dry(p) && clear(p) {
            return p;
        }
    }
    near
}

/// A place to put on a map, as a point.
pub struct Put<'a> {
    pub name: &'a str,
    /// The place whose map it goes on; None for the world map.
    pub map_of: Option<&'a str>,
    pub at: Spot,
}

/// Where a place is to go.
#[derive(Clone, Copy)]
pub enum Spot {
    At(Pt),
    /// On dry land, clear of the other places, as near this as can be; or where it is already.
    Near(Pt),
}

/// What [`put`] would change.
#[derive(Debug)]
pub struct Change {
    /// Each map file that changes, and its new text.
    pub files: BTreeMap<PathBuf, String>,
    /// Where each place goes, in the order asked.
    pub spots: Vec<Pt>,
}

/// Work out putting places on their maps, or moving them there. Writes nothing.
pub fn put(root: &Path, places: &[Put]) -> Result<Change, String> {
    struct Open {
        text: String,
        feats: BTreeMap<String, Feature>,
        changed: bool,
        picture: Option<image::RgbImage>,
    }
    let atlas = Atlas::load(root);
    let mut open: BTreeMap<usize, Open> = BTreeMap::new();
    let mut spots = Vec::new();
    for p in places {
        let i = match p.map_of {
            None => (atlas.maps.first().map(|_| 0)).ok_or("this vault has no world map")?,
            Some(of) => atlas
                .of_place(of)
                .ok_or_else(|| format!("{of} has no map of its own"))?,
        };
        let m = &atlas.maps[i];
        if let std::collections::btree_map::Entry::Vacant(e) = open.entry(i) {
            let text = std::fs::read_to_string(&m.data).map_err(|e| format!("{}: {e}", m.data.display()))?;
            e.insert(Open {
                feats: map::parse(&text).map_err(|e| format!("{}: {e}", m.data.display()))?,
                text,
                changed: false,
                picture: None,
            });
        }
        let Some(o) = open.get_mut(&i) else { continue };
        let at = match (p.at, o.feats.get(p.name)) {
            (Spot::At(at), _) => at,
            (Spot::Near(_), Some(f)) => {
                spots.push(f.label_at());
                continue;
            }
            (Spot::Near(near), None) => {
                // Looked at only here: opening a big picture takes a while.
                if o.picture.is_none() {
                    o.picture = crate::trace::open(&m.image).ok();
                }
                free_spot(&o.feats, o.picture.as_ref(), near, 0.04)
            }
        };
        let new = Feature::Point { at };
        if o.feats.get(p.name) != Some(&new) {
            o.feats.insert(p.name.to_string(), new);
            o.changed = true;
        }
        spots.push(at);
    }
    let mut files = BTreeMap::new();
    for (i, o) in open.into_iter().filter(|(_, o)| o.changed) {
        files.insert(atlas.maps[i].data.clone(), map::render(&o.text, &o.feats)?);
    }
    Ok(Change { files, spots })
}

/// Put `name` on the map of `map_of` as a point near `near` (the map's middle if None), on dry land
/// and clear of other places. Leaves a place that is already there where it is. Gives where it went.
pub fn place_new(root: &Path, map_of: &str, name: &str, near: Option<Pt>) -> Result<Pt, String> {
    let change = put(
        root,
        &[Put {
            name,
            map_of: Some(map_of),
            at: Spot::Near(near.unwrap_or([0.5, 0.5])),
        }],
    )?;
    for (file, text) in &change.files {
        map::write(file, text)?;
    }
    Ok(change.spots[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault() -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "lw-atlas-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("maps")).unwrap();
        std::fs::create_dir_all(root.join("images/maps")).unwrap();
        // A green world with a blue sea on its right half.
        let mut img = image::RgbImage::from_pixel(200, 100, image::Rgb([90, 140, 70]));
        for y in 0..100 {
            for x in 100..200 {
                img.put_pixel(x, y, image::Rgb([40, 90, 170]));
            }
        }
        img.save(root.join("images/maps/world.png")).unwrap();
        std::fs::write(
            root.join("maps/world.json"),
            r#"{"image": "../images/maps/world.png", "features": {"Town": {"kind": "point", "at": [0.25, 0.5]}}}"#,
        )
        .unwrap();
        root
    }

    #[test]
    fn city_maps_nest_under_the_world() {
        let root = vault();
        let pic = root.join("town.png");
        image::RgbImage::from_pixel(100, 100, image::Rgb([90, 140, 70]))
            .save(&pic)
            .unwrap();
        let data = create(&root, "Town", &pic).unwrap();
        assert!(data.ends_with("maps/Town.json"));
        assert!(root.join("images/maps/Town.png").exists());
        let at = place_new(&root, "Town", "Old Gate", None).unwrap();
        assert_eq!(at, [0.5, 0.5]);
        let next = place_new(&root, "Town", "Smithy", None).unwrap();
        assert_ne!(next, at, "a second place keeps clear of the first");
        let atlas = Atlas::load(&root);
        assert_eq!(atlas.maps.len(), 2);
        assert_eq!(atlas.maps[0].name, "World");
        let town = atlas.of_place("Town").unwrap();
        assert_eq!(atlas.maps[town].parent, Some(0));
        assert_eq!(atlas.trail(town), vec![0, town]);
        assert_eq!(atlas.holding("Smithy"), vec![town]);
        assert_eq!(atlas.holding("Town"), vec![0]);
        assert!(create(&root, "Town", &pic).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn new_places_stay_off_water() {
        let root = vault();
        let img = crate::trace::open(&root.join("images/maps/world.png")).unwrap();
        let feats = map::load(&root.join("maps/world.json")).unwrap();
        let p = free_spot(&feats, Some(&img), [0.75, 0.5], 0.04);
        assert!(p[0] < 0.5, "moved onto land: {p:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
