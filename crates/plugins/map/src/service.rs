//! What the plugin offers others: the contract `lorewright.places` (`lorewright-map-api`). Every map,
//! and a clean crop of the world map naming only the places asked for.

use image::ImageEncoder as _;
use lorewright_core::Vault;
use lorewright_map_api::places::{self, Around, Picture, Place};
use lorewright_plugin::Trust;
use lorewright_plugin::contract::{Contract, Seat};

use crate::atlas::Atlas;
use crate::map::Feature;

/// The picture's longer side, in pixels, when nobody says: enough for a printed page.
const SIZE: u32 = 1600;

/// `lorewright.places`, as this plugin answers it.
pub fn contract() -> Contract {
    Contract::new(places::NAME, places::VERSION, places::ABOUT)
        .answer(&places::MAPS, |seat, _| maps(seat))
        .answer(&places::PICTURE, |seat, ask| picture(seat, &ask))
}

fn maps(seat: &Seat) -> Result<Vec<places::Map>, String> {
    let root = &seat.vault.root;
    let mut out = Vec::new();
    for m in Atlas::load(root).maps {
        let image = m.image.strip_prefix(root).unwrap_or(&m.image);
        let mut map = places::Map {
            name: m.name,
            of: m.of,
            parent: m.parent,
            image: image.to_string_lossy().replace('\\', "/"),
            places: crate::map::load(&m.data)?
                .into_iter()
                .map(|(name, f)| (name, place(f)))
                .collect(),
        };
        if seat.reader != Trust::Full {
            map.keep(|name| seat.vault.resolve(name).is_some());
        }
        out.push(map);
    }
    Ok(out)
}

fn place(f: Feature) -> Place {
    let (kind, at, parts, label) = match f {
        Feature::Point { at } => ("point", Some(at), Vec::new(), None),
        Feature::Line { parts, label } => ("line", None, parts, label),
        Feature::Area { parts, label } => ("area", None, parts, label),
    };
    Place {
        kind: kind.into(),
        at,
        parts,
        label,
    }
}

fn picture(seat: &Seat, ask: &Around) -> Result<Picture, String> {
    let size = if ask.size == 0 {
        SIZE
    } else {
        ask.size.min(4 * SIZE)
    };
    // Whom it is for sees no name of a note they can't.
    let mut names = ask.places.clone();
    names.retain(|n| seat.reader == Trust::Full || seat.vault.resolve(n).is_some());
    Ok(Picture::new("image/jpeg", &draw(seat.vault, &names, size)?))
}

/// A JPEG of the world map around `names`; an error says why there is none.
fn draw(vault: &Vault, names: &[String], size: u32) -> Result<Vec<u8>, String> {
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
    let img = crate::render::excerpt(&names, &feats, &base, size)
        .ok_or("none of the places in reveals: is on the map")?;
    let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88)
        .write_image(&rgb, rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}
