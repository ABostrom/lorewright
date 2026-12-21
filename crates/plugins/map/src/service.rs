//! What the plugin offers others (`lorewright-map-api`): every map, and a clean crop of the world
//! map for a map handout, naming only the places asked for.

use std::path::Path;

use image::ImageEncoder as _;
use lorewright_core::Vault;
use lorewright_map_api::{Map, MapService};

pub static MAPS: MapService = MapService { all, excerpt };

fn all(root: &Path) -> Result<Vec<Map>, String> {
    let atlas = crate::atlas::Atlas::load(root);
    atlas
        .maps
        .into_iter()
        .map(|m| {
            let at = |e: &dyn std::fmt::Display| format!("{}: {e}", m.data.display());
            let text = std::fs::read_to_string(&m.data).map_err(|e| at(&e))?;
            let mut v: serde_json::Value = serde_json::from_str(&text).map_err(|e| at(&e))?;
            Ok(Map {
                name: m.name,
                of: m.of,
                parent: m.parent,
                image: m.image,
                features: v
                    .get_mut("features")
                    .map(serde_json::Value::take)
                    .unwrap_or_default(),
            })
        })
        .collect()
}

/// The picture's longer side, in pixels: enough for a printed page.
const SIZE: u32 = 1600;

/// A JPEG of the world map around `names`; an error says why there is none.
fn excerpt(vault: &Vault, names: &[String]) -> Result<Vec<u8>, String> {
    let root = &vault.root;
    let files = crate::Config::load(root)?
        .map_files(root)
        .ok_or("this vault has no world map")?;
    let feats = crate::map::load(&files.data)?;
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    if !names.iter().any(|n| feats.contains_key(*n)) {
        return Err("none of the places in reveals: is on the map".into());
    }
    let base = image::open(&files.image)
        .map_err(|e| format!("{}: {e}", files.image.display()))?
        .to_rgba8();
    let img = crate::render::excerpt(&names, &feats, &base, SIZE)
        .ok_or("none of the places in reveals: is on the map")?;
    let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88)
        .write_image(&rgb, rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}
