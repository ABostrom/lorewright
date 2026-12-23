//! The map drawing behind `lorewright build`'s `maps` step: `place-maps` (a crop of the world map
//! at the top of every placed note), `world-map` (a note with a pin for every placed note, as a
//! `leaflet` block that a Leaflet plugin draws) and `map-report` (where the map and the notes disagree). Where the
//! files are comes from `[map]` in `.lorewright/build.toml` (see [`crate::Config`]).

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use lorewright_core::Vault;
use lorewright_core::tx::Tx;
use lorewright_core::types::Schema;
use regex::Regex;

use crate::{Config, atlas, map, render, scale};

pub struct Outcome {
    /// One line per thing worth saying.
    pub lines: Vec<String>,
    /// Image files written (or that would be, on a dry run).
    pub images: Vec<PathBuf>,
}

/// A file of the vault as a transaction names it: by its path from the notes folder, which the maps
/// and pictures may sit beside.
pub fn beside_notes(vault: &Vault, file: &Path) -> Option<String> {
    let up = if vault.docs == vault.root { "" } else { "../" };
    let rel = file.strip_prefix(&vault.root).ok()?.to_string_lossy();
    Some(format!("{up}{}", rel.replace('\\', "/")))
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
    schema: Option<&Schema>,
    tx: &mut Tx,
    only: &[String],
    dry_run: bool,
    steps: &[&str],
) -> Result<Outcome, String> {
    maps_telling(vault, schema, tx, only, dry_run, steps, &|_, _| Ok(()))
}

/// Hears how far something has got: a line, and 0 to 1. Its error stops the work.
pub type Tell<'a> = &'a dyn Fn(&str, Option<f32>) -> Result<(), String>;

/// [`maps`], saying how far it has got to `tell`, whose error stops it. A map file staged in `tx` is
/// drawn as it will be.
pub fn maps_telling(
    vault: &Vault,
    schema: Option<&Schema>,
    tx: &mut Tx,
    only: &[String],
    dry_run: bool,
    steps: &[&str],
    tell: Tell,
) -> Result<Outcome, String> {
    let cfg = Config::load(&vault.root)?;
    let Some(files) = cfg.map_files(&vault.root) else {
        return Ok(Outcome {
            lines: vec!["no world map in maps/: map steps skipped".into()],
            images: vec![],
        });
    };
    let staged = tx.staged();
    let read = |p: &Path| match beside_notes(vault, p).and_then(|rel| staged.get(&rel).cloned()) {
        Some(text) => text,
        None => std::fs::read_to_string(p).ok(),
    };
    let places = |p: &Path| {
        let text = read(p).ok_or_else(|| format!("{}: it can't be read", p.display()))?;
        map::parse(&text).map_err(|e| format!("{}: {e}", p.display()))
    };
    let atlas = atlas::Atlas::load_with(&vault.root, read);
    // Every map's places: the world map first, then maps of single places.
    let mut all: Vec<(String, BTreeMap<String, map::Feature>, PathBuf)> = Vec::new();
    for m in &atlas.maps {
        all.push((m.name.clone(), places(&m.data)?, m.image.clone()));
    }
    if all.is_empty() {
        all.push(("World".into(), places(&files.data)?, files.image.clone()));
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
            .map(|&i| vault.notes[i].traits.clone())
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
            "id: world-map".into(),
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
                    // The traits marked `place = true` in the vault's types.
                    schema.is_some_and(|s| s.is_place(&vault.notes[i].traits))
                })
                .collect()
        } else {
            only.iter().filter_map(|n| by_name.get(n).copied()).collect()
        };
        let mut bases: BTreeMap<usize, render::Base> = BTreeMap::new();
        let mut written = 0;
        let count = targets.len();
        for (done, i) in targets.into_iter().enumerate() {
            let n = &vault.notes[i];
            tell(&n.stem, Some(done as f32 / count as f32))?;
            let file = format!("{} map.jpg", n.stem);
            let on = best_map(&n.stem);
            if let Some(k) = on {
                if let std::collections::btree_map::Entry::Vacant(e) = bases.entry(k) {
                    let path = &all[k].2;
                    let img = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
                    let w = 3000.min(img.width());
                    let h = (img.height() as f64 * w as f64 / img.width() as f64).round() as u32;
                    let whole = [0, 0, img.width(), img.height()];
                    e.insert(render::Base::new(scale::scale(&img.to_rgba8(), whole, w, h)));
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
