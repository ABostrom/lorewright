//! A picture of the world map around some places, for a handout: an SVG in the same hand as the panel.

use lorewright_map_api::places::{Around, Picture};
use lorewright_plugin::Trust;
use lorewright_plugin::contract::Seat;

use crate::maps::{self, Pt, Sort};

/// The picture is this many units across and down; `size` only says how large to show it.
const SIDE: f64 = 1000.;

pub fn around(seat: &Seat, ask: &Around) -> Result<Picture, String> {
    let vault = seat.vault;
    let maps = maps::load(&vault.root)?;
    let world = maps
        .first()
        .filter(|m| m.of.is_none())
        .ok_or("this vault has no world map")?;
    // Whom it is for sees no name of a note they can't.
    let may = |n: &str| seat.reader == Trust::Full || vault.resolve(n).is_some();
    let on: Vec<_> = (ask.places.iter())
        .filter(|n| may(n))
        .filter_map(|n| world.places.get_key_value(n.as_str()))
        .collect();
    if on.is_empty() {
        return Err("none of these places is on the map".into());
    }

    // Room round the places, and never closer than a tenth of the world, as a square.
    let tall = maps::tall(world);
    let all: Vec<Pt> = (on.iter())
        .flat_map(|(_, p)| maps::corners(p))
        .map(|[x, y]| [x, y * tall])
        .collect();
    let least = |i: usize| all.iter().map(|p| p[i]).fold(f64::MAX, f64::min);
    let most = |i: usize| all.iter().map(|p| p[i]).fold(f64::MIN, f64::max);
    let side = ((most(0) - least(0)).max(most(1) - least(1)) * 1.5).max(0.1);
    let from = [0, 1].map(|i| (least(i) + most(i) - side) / 2.);
    let spot = |[x, y]: Pt| [(x - from[0]) / side * SIDE, (y * tall - from[1]) / side * SIDE];

    let shown = if ask.size == 0 { 1600 } else { ask.size };
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000" width="{shown}" height="{shown}">
<defs><pattern id="hatch" width="14" height="14" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V14" stroke="#8a6d46" stroke-width="2"/></pattern></defs>
<rect width="1000" height="1000" fill="#efe3c6"/>
<rect x="14" y="14" width="972" height="972" fill="none" stroke="#3b2a1a" stroke-width="5"/>
<rect x="26" y="26" width="948" height="948" fill="none" stroke="#3b2a1a" stroke-width="1.5"/>
<g fill="none" stroke="#3b2a1a" stroke-width="2.5" stroke-linejoin="round" stroke-linecap="round">
<path d="M900 70l14 46-14 46-14-46zM854 116l46-14 46 14-46 14z"/>
"##
    );
    let path = |pts: &[Pt]| {
        let at: Vec<String> = pts.iter().map(|p| format!("{:.1} {:.1}", p[0], p[1])).collect();
        format!("M{}", at.join("L"))
    };
    let mut names = String::new();
    for (name, p) in on {
        let sort = maps::sort(vault, name, p);
        for part in &p.parts {
            let line = path(&part.iter().map(|q| spot(*q)).collect::<Vec<_>>());
            svg += &match sort {
                Sort::Water => format!("<path d=\"{line}\" stroke=\"#35566e\" stroke-width=\"7\"/>\n"),
                _ if p.kind == "area" => {
                    format!("<path d=\"{line}Z\" fill=\"url(#hatch)\" stroke-width=\"4\"/>\n")
                }
                Sort::Peaks => {
                    // The peaks are laid out in the picture's own units.
                    let line: Vec<Pt> = part.iter().map(|q| spot(*q)).collect();
                    let all = maps::peaks(&line, 1., 1., 44.);
                    let all: String = all.iter().map(|peak| path(peak)).collect();
                    format!("<path d=\"{all}\" fill=\"#efe3c6\" stroke-width=\"4\"/>\n")
                }
                _ => format!("<path d=\"{line}\" stroke-width=\"3\" stroke-dasharray=\"12 10\"/>\n"),
            };
        }
        let [x, y] = spot(maps::middle(p));
        if p.at.is_some() {
            svg += &format!(
                "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"13\" fill=\"#efe3c6\" stroke-width=\"4\"/><circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"4\" fill=\"#3b2a1a\"/>\n"
            );
        }
        let y = match sort {
            _ if p.at.is_some() => y - 26.,
            // Over the tops of the peaks.
            Sort::Peaks => y - 74.,
            _ => y,
        };
        // Kept inside the frame, at about 17 units a letter.
        let half = (name.chars().count() as f64 * 17. / 2.).min(460.);
        let x = x.clamp(34. + half, 966. - half);
        names += &format!("<text x=\"{x:.1}\" y=\"{y:.1}\">{}</text>\n", escape(name));
    }
    svg += &format!(
        "</g>\n<g font-family=\"IM Fell English, Palatino, Georgia, serif\" font-style=\"italic\" font-size=\"38\" text-anchor=\"middle\" fill=\"#3b2a1a\" stroke=\"#efe3c6\" stroke-width=\"8\" paint-order=\"stroke\">\n{names}</g>\n</svg>\n"
    );
    Ok(Picture::new("image/svg+xml", svg.as_bytes()))
}

fn escape(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
