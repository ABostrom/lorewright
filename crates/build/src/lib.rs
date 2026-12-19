//! `lorewright build`: the steps that keep generated parts of a vault up to date.
//!
//! Built in: `place-maps` (a crop of the world map at the top of every placed note), `world-map`
//! (a note with a pin for every placed note, for Obsidian's Leaflet plugin) and `map-report`
//! (where the map and the notes disagree). A vault adds its own in `.lorewright/build.toml`:
//!
//! ```toml
//! [map]
//! data = "maps/renascita.json"          # found automatically if left out
//! pages = "images/maps/places"
//! world_note = "World Map.md"
//!
//! [[step]]
//! name = "Export"
//! run = "python scripts/export.py"
//! ```

pub mod atlas;
pub mod fill;
pub mod map;
pub mod render;
pub mod trace;

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use lorewright_core::Vault;
use lorewright_core::tx::Tx;
use regex::Regex;
use serde::Deserialize;

pub const PLACES: &[&str] = &[
    "settlement",
    "landmark",
    "region",
    "continent",
    "range",
    "waterway",
    "feature",
    "realm",
];

#[derive(Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub map: MapConfig,
    #[serde(default, rename = "step")]
    pub steps: Vec<Step>,
}

#[derive(Deserialize, Default, Clone)]
pub struct MapConfig {
    pub data: Option<String>,
    pub image: Option<String>,
    pub pages: Option<String>,
    pub world_note: Option<String>,
}

#[derive(Deserialize, Clone)]
pub struct Step {
    pub name: String,
    pub run: String,
}

/// The world map, resolved to files.
pub struct MapFiles {
    pub data: PathBuf,
    pub image: PathBuf,
    pub pages: PathBuf,
    pub world_note: String,
}

impl Config {
    pub fn load(root: &Path) -> Result<Config, String> {
        let p = root.join(".lorewright/build.toml");
        match std::fs::read_to_string(&p) {
            Ok(t) => toml::from_str(&t).map_err(|e| format!("{}: {e}", p.display())),
            Err(_) => Ok(Config::default()),
        }
    }

    /// The world map's files, from the config or found: the first `maps/*.json` holding `features`
    /// that is not a map of one place (those carry `"of"`; see [`atlas`]).
    pub fn map_files(&self, root: &Path) -> Option<MapFiles> {
        let data = match &self.map.data {
            Some(d) => root.join(d),
            None => {
                let mut found: Vec<PathBuf> = std::fs::read_dir(root.join("maps"))
                    .ok()?
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x == "json"))
                    .filter(|p| {
                        std::fs::read_to_string(p)
                            .ok()
                            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                            .is_some_and(|v| v.get("features").is_some() && v.get("of").is_none())
                    })
                    .collect();
                found.sort();
                found.into_iter().next()?
            }
        };
        let image = match &self.map.image {
            Some(i) => root.join(i),
            None => {
                let text = std::fs::read_to_string(&data).ok()?;
                let v: serde_json::Value = serde_json::from_str(&text).ok()?;
                data.parent()?.join(v.get("image")?.as_str()?)
            }
        };
        Some(MapFiles {
            data,
            image,
            pages: root.join(self.map.pages.as_deref().unwrap_or("images/maps/places")),
            world_note: self
                .map
                .world_note
                .clone()
                .unwrap_or_else(|| "World Map.md".into()),
        })
    }
}

pub struct Outcome {
    /// One line per thing worth saying.
    pub lines: Vec<String>,
    /// Image files written (or that would be, on a dry run).
    pub images: Vec<PathBuf>,
}

static BLOCK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)\A\n?%% map: start.*?%% map: end %%\n").unwrap());

/// Put (or take away) the generated map block just under the frontmatter.
fn set_block(text: &str, image: Option<&str>) -> String {
    let text = text.replace("\r\n", "\n");
    let mut body_at = 0;
    if let Some(rest) = text.strip_prefix("---\n")
        && let Some(end) = rest.find("\n---")
    {
        let after = 4 + end + 4;
        body_at = text[after..]
            .find('\n')
            .map(|i| after + i + 1)
            .unwrap_or(text.len());
    }
    let (head, body) = text.split_at(body_at);
    let mut body = BLOCK.replace(body, "").into_owned();
    if let Some(img) = image {
        if !body.starts_with('\n') {
            body.insert(0, '\n');
        }
        body = format!(
            "\n%% map: start. Written by `lorewright build` from the world map: edit the map, not this. %%\n![[{img}]]\n%% map: end %%\n{body}"
        );
    }
    format!("{head}{body}")
}

/// Run the map steps on `vault`, staging note edits in `tx`. Images are written unless `dry_run`.
pub fn maps(
    vault: &Vault,
    tx: &mut Tx,
    only: &[String],
    dry_run: bool,
    steps: &[&str],
) -> Result<Outcome, String> {
    let cfg = Config::load(&vault.root)?;
    let Some(files) = cfg.map_files(&vault.root) else {
        return Ok(Outcome {
            lines: vec!["no world map in maps/: map steps skipped".into()],
            images: vec![],
        });
    };
    let atlas = atlas::Atlas::load(&vault.root);
    // Every map's places: the world map first, then maps of single places.
    let mut all: Vec<(String, BTreeMap<String, map::Feature>, PathBuf)> = Vec::new();
    for m in &atlas.maps {
        all.push((m.name.clone(), map::load(&m.data)?, m.image.clone()));
    }
    if all.is_empty() {
        all.push(("World".into(), map::load(&files.data)?, files.image.clone()));
    }
    let feats = all[0].1.clone();
    let by_name: BTreeMap<String, usize> = vault
        .notes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.stem.clone(), i))
        .collect();
    let traits = |name: &str| {
        by_name
            .get(name)
            .map(|&i| vault.notes[i].components.clone())
            .unwrap_or_default()
    };
    // The map a name is drawn from on its note: the most detailed one it is on.
    let depth = |k: usize| {
        if atlas.maps.is_empty() {
            0
        } else {
            atlas.trail(k).len()
        }
    };
    let best_map = |name: &str| -> Option<usize> {
        (0..all.len())
            .filter(|&k| all[k].1.contains_key(name))
            .max_by_key(|&k| depth(k))
    };
    let mut out = Outcome {
        lines: vec![],
        images: vec![],
    };
    let want = |s: &str| steps.is_empty() || steps.contains(&s);

    if want("map-report") {
        let mut missing: Vec<&String> = all
            .iter()
            .flat_map(|(_, f, _)| f.keys())
            .filter(|k| !by_name.contains_key(*k))
            .collect();
        missing.sort();
        missing.dedup();
        for (k, m) in atlas.maps.iter().enumerate().skip(1) {
            if m.of.as_deref().is_some_and(|o| !by_name.contains_key(o)) {
                out.lines.push(format!(
                    "{}: a map of {}, which has no note yet",
                    m.data.file_name().unwrap_or_default().to_string_lossy(),
                    m.name
                ));
            }
            if !m.image.exists() {
                out.lines.push(format!(
                    "{}'s map picture is missing: {}",
                    all[k].0,
                    m.image.display()
                ));
            }
        }
        if !missing.is_empty() {
            out.lines.push(format!(
                "on the map with no note yet ({}): {}",
                missing.len(),
                missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
            ));
        }
        // A town's note names a province, but the map puts it inside another region.
        for (name, f) in &feats {
            let Some(&i) = by_name.get(name) else { continue };
            let n = &vault.notes[i];
            let Some(prov) = n.field("province").map(lorewright_core::note::links) else {
                continue;
            };
            let Some(prov) = prov.first() else { continue };
            let pt = f.label_at();
            let inside: Vec<&String> = feats
                .iter()
                .filter(|(k, g)| traits(k).iter().any(|t| t == "region") && g.contains(pt))
                .map(|(k, _)| k)
                .collect();
            if !inside.is_empty() && !inside.iter().any(|k| k.eq_ignore_ascii_case(prov)) {
                out.lines.push(format!(
                    "{name}: note says province {prov}, map puts it in {}",
                    inside.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" / ")
                ));
            }
        }
    }

    if want("world-map") {
        let mut lines = vec![
            "---".to_string(),
            "components: [index]".into(),
            "status: draft".into(),
            "tags: []".into(),
            "aliases: [Map]".into(),
            "---".into(),
            "# World Map".into(),
            String::new(),
            "Written by `lorewright build` from the world map data. Edit the map in Lorewright".into(),
            "(Map, then Edit map), not here. Needs the Leaflet community plugin.".into(),
            String::new(),
            "```leaflet".into(),
            "id: renascita-world".into(),
            format!(
                "image: [[{}]]",
                files.image.file_name().unwrap_or_default().to_string_lossy()
            ),
            "bounds: [[0, 0], [100, 133.33]]".into(),
            "height: 800px".into(),
            "lat: 50".into(),
            "long: 66.67".into(),
            "minZoom: -2".into(),
            "maxZoom: 3".into(),
            "defaultZoom: -1".into(),
            "draw: false".into(),
        ];
        for (name, f) in &feats {
            let [x, y] = f.label_at();
            lines.push(format!(
                "marker: default, {:.2}, {:.2}, [[{name}]]",
                100.0 * (1.0 - y),
                133.33 * x
            ));
        }
        lines.push("```".into());
        lines.push(String::new());
        let text = lines.join("\n");
        if tx.read(&files.world_note).as_deref() != Some(text.as_str()) {
            tx.write(&files.world_note, text);
            out.lines
                .push(format!("{}: {} pins", files.world_note, feats.len()));
        }
    }

    if want("place-maps") {
        let targets: Vec<usize> = if only.is_empty() {
            (0..vault.notes.len())
                .filter(|&i| {
                    vault.notes[i]
                        .components
                        .iter()
                        .any(|c| PLACES.contains(&c.as_str()))
                })
                .collect()
        } else {
            only.iter().filter_map(|n| by_name.get(n).copied()).collect()
        };
        let mut bases: BTreeMap<usize, image::RgbaImage> = BTreeMap::new();
        let mut written = 0;
        for i in targets {
            let n = &vault.notes[i];
            let file = format!("{} map.jpg", n.stem);
            let on = best_map(&n.stem);
            if let Some(k) = on {
                if let std::collections::btree_map::Entry::Vacant(e) = bases.entry(k) {
                    let path = &all[k].2;
                    let img = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
                    let w = 3000.min(img.width());
                    let h = (img.height() as f64 * w as f64 / img.width() as f64).round() as u32;
                    e.insert(image::imageops::resize(
                        &img.to_rgba8(),
                        w,
                        h,
                        image::imageops::FilterType::Lanczos3,
                    ));
                }
                let img = render::place(&n.stem, &all[k].1, &traits, &bases[&k]);
                let mut buf = Cursor::new(Vec::new());
                let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 82)
                    .encode_image(&rgb)
                    .map_err(|e| e.to_string())?;
                let path = files.pages.join(&file);
                if std::fs::read(&path).ok().as_deref() != Some(buf.get_ref().as_slice()) {
                    if !dry_run {
                        std::fs::create_dir_all(&files.pages).map_err(|e| e.to_string())?;
                        std::fs::write(&path, buf.get_ref()).map_err(|e| e.to_string())?;
                    }
                    out.images.push(path);
                    written += 1;
                }
            }
            if let Some(text) = tx.read(&n.rel) {
                let new = set_block(&text, on.is_some().then_some(file.as_str()));
                if new != text.replace("\r\n", "\n") {
                    tx.write(&n.rel, new);
                }
            }
        }
        if written > 0 {
            out.lines.push(format!("{written} place map image(s) redrawn"));
        }
        // Images for notes that were renamed or deleted.
        if only.is_empty()
            && let Ok(dir) = std::fs::read_dir(&files.pages)
        {
            for e in dir.flatten() {
                let f = e.file_name().to_string_lossy().into_owned();
                if let Some(stem) = f.strip_suffix(" map.jpg")
                    && !(best_map(stem).is_some() && by_name.contains_key(stem))
                {
                    if !dry_run {
                        let _ = std::fs::remove_file(e.path());
                    }
                    out.lines.push(format!("removed {f}"));
                }
            }
        }
    }
    Ok(out)
}

/// The vault's own steps, from `.lorewright/build.toml`, run in its root. Stops at the first failure.
pub fn scripts(root: &Path) -> Result<Vec<String>, String> {
    let cfg = Config::load(root)?;
    let mut lines = Vec::new();
    for s in cfg.steps {
        let (sh, flag) = if cfg!(windows) {
            ("cmd", "/C")
        } else {
            ("sh", "-c")
        };
        let st = std::process::Command::new(sh)
            .arg(flag)
            .arg(&s.run)
            .current_dir(root)
            .status()
            .map_err(|e| format!("{}: {e}", s.name))?;
        if !st.success() {
            return Err(format!("step '{}' failed ({st})", s.name));
        }
        lines.push(format!("{}: ok", s.name));
    }
    Ok(lines)
}

/// Write a copy of `image` no wider or taller than `max` to `out` as JPEG, and give its size.
/// A picture already small enough is copied as it is.
pub fn preview(image: &Path, out: &Path, max: u32) -> Result<(u32, u32), String> {
    let (w, h) = image::image_dimensions(image).map_err(|e| format!("{}: {e}", image.display()))?;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if w.max(h) <= max {
        std::fs::copy(image, out).map_err(|e| format!("{}: {e}", out.display()))?;
        return Ok((w, h));
    }
    let img = image::open(image).map_err(|e| format!("{}: {e}", image.display()))?;
    let small = img.resize(max, max, image::imageops::FilterType::Triangle);
    small
        .to_rgb8()
        .save_with_format(out, image::ImageFormat::Jpeg)
        .map_err(|e| format!("{}: {e}", out.display()))?;
    Ok((small.width(), small.height()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn block_goes_under_frontmatter_once() {
        let t = "---\na: 1\n---\n# Town\n";
        let once = super::set_block(t, Some("Town map.jpg"));
        assert!(once.starts_with("---\na: 1\n---\n\n%% map: start"), "{once}");
        assert_eq!(super::set_block(&once, Some("Town map.jpg")), once);
        assert_eq!(super::set_block(&once, None), "---\na: 1\n---\n\n# Town\n");
    }
}
