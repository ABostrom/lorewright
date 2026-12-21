//! A map handout's picture: a clean crop of the world map around the places the handout reveals,
//! naming only those, so it gives nothing else away.

use image::ImageEncoder as _;
use lorewright_core::Vault;

/// The picture's longer side, in pixels: enough for a printed page.
const SIZE: u32 = 1600;

/// A JPEG of the world map around `names`; an error says why there is none.
pub fn jpeg(vault: &Vault, names: &[String]) -> Result<Vec<u8>, String> {
    if !lorewright_plugin::is_running("map") {
        return Err("the Map plugin is off".into());
    }
    let root = &vault.root;
    let files = lorewright_map::Config::load(root)?
        .map_files(root)
        .ok_or("this vault has no world map")?;
    let feats = lorewright_map::map::load(&files.data)?;
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    if !names.iter().any(|n| feats.contains_key(*n)) {
        return Err("none of the places in reveals: is on the map".into());
    }
    let base = image::open(&files.image)
        .map_err(|e| format!("{}: {e}", files.image.display()))?
        .to_rgba8();
    let img = lorewright_map::render::excerpt(&names, &feats, &base, SIZE)
        .ok_or("none of the places in reveals: is on the map")?;
    let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88)
        .write_image(&rgb, rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}
