//! The world map's data: where each place is, as fractions of the map image (x from the left,
//! y from the top). A point for a town, a line for a river or range, an area for a region.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub type Pt = [f64; 2];

/// A point written as `"x,y"` map fractions.
pub fn point(s: &str) -> Result<Pt, String> {
    let (x, y) = s.split_once(',').ok_or(format!("a point is \"x,y\": {s}"))?;
    let f = |v: &str| {
        v.trim()
            .parse::<f64>()
            .map_err(|_| format!("a point is \"x,y\": {s}"))
    };
    Ok([f(x)?, f(y)?])
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Feature {
    Point {
        at: Pt,
    },
    Line {
        parts: Vec<Vec<Pt>>,
        /// Where its name sits, when moved off the middle.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<Pt>,
    },
    Area {
        parts: Vec<Vec<Pt>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<Pt>,
    },
}

#[derive(Deserialize)]
struct File {
    features: BTreeMap<String, Feature>,
}

pub fn load(path: &Path) -> Result<BTreeMap<String, Feature>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The places in a map file's text.
pub fn parse(text: &str) -> Result<BTreeMap<String, Feature>, String> {
    let f: File = serde_json::from_str(text).map_err(|e| e.to_string())?;
    Ok(f.features)
}

/// Write `features` into the map file at `path`, keeping its other keys and the order of the places
/// already in it (new ones go at the end). Places missing from `features` are removed. The layout
/// matches what the map editor and Python's `json.dump(indent=2)` write, so diffs stay small.
pub fn save(path: &Path, features: &BTreeMap<String, Feature>) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let body = render(&text, features).map_err(|e| format!("{}: {e}", path.display()))?;
    write(path, &body)
}

/// Write a map file so that it is never seen half written.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The map file `text` with its places replaced by `features`, laid out as [`save`] writes it.
/// For a change that goes through a transaction (so Undo takes it back) instead of to disk.
pub fn render(text: &str, features: &BTreeMap<String, Feature>) -> Result<String, String> {
    let mut top: indexmap::IndexMap<String, serde_json::Value> =
        serde_json::from_str(text).map_err(|e| e.to_string())?;
    #[derive(Deserialize)]
    struct Keys {
        #[serde(default)]
        features: indexmap::IndexMap<String, serde::de::IgnoredAny>,
    }
    let old: Keys = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let old = old.features;
    let mut out: indexmap::IndexMap<String, &Feature> = indexmap::IndexMap::new();
    for name in old.keys() {
        if let Some(f) = features.get(name) {
            out.insert(name.clone(), f);
        }
    }
    for (name, f) in features {
        if !out.contains_key(name) {
            out.insert(name.clone(), f);
        }
    }
    // Keep the key order of every feature (kind first), which a plain Value would sort.
    let mut body = String::from("{\n");
    if !top.contains_key("features") {
        top.insert("features".into(), serde_json::Value::Null);
    }
    let n = top.len();
    for (i, (k, v)) in top.iter().enumerate() {
        let value = if k == "features" {
            ordered(&out, 1)?
        } else {
            indent(&serde_json::to_string_pretty(v).map_err(|e| e.to_string())?, 1)
        };
        body.push_str(&format!(
            "  {}: {}{}\n",
            serde_json::to_string(k).unwrap(),
            value,
            if i + 1 < n { "," } else { "" }
        ));
    }
    body.push_str("}\n");
    Ok(body)
}

/// Indent every line after the first by `level` steps of two spaces.
fn indent(s: &str, level: usize) -> String {
    let pad = "  ".repeat(level);
    s.lines()
        .enumerate()
        .map(|(i, l)| {
            if i == 0 {
                l.to_string()
            } else {
                format!("{pad}{l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn ordered(feats: &indexmap::IndexMap<String, &Feature>, level: usize) -> Result<String, String> {
    if feats.is_empty() {
        return Ok("{}".into());
    }
    let pad = "  ".repeat(level + 1);
    let mut s = String::from("{\n");
    let n = feats.len();
    for (i, (k, f)) in feats.iter().enumerate() {
        // A struct serialises its fields in order: kind first, then at / parts.
        let v = serde_json::to_string_pretty(f).map_err(|e| e.to_string())?;
        s.push_str(&format!(
            "{pad}{}: {}{}\n",
            serde_json::to_string(k).unwrap(),
            indent(&v, level + 1),
            if i + 1 < n { "," } else { "" }
        ));
    }
    s.push_str(&"  ".repeat(level));
    s.push('}');
    Ok(s)
}

impl Feature {
    /// Points that stand for it: the point, or its vertices and the midpoints between them.
    pub fn points(&self) -> Vec<Pt> {
        match self {
            Feature::Point { at } => vec![*at],
            Feature::Line { parts, .. } | Feature::Area { parts, .. } => {
                let mut out = Vec::new();
                for part in parts {
                    for w in part.windows(2) {
                        out.push(w[0]);
                        out.push([(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0]);
                    }
                    if let Some(l) = part.last() {
                        out.push(*l);
                    }
                }
                out
            }
        }
    }

    pub fn centre(&self) -> Pt {
        let p = self.points();
        let n = p.len().max(1) as f64;
        [
            p.iter().map(|q| q[0]).sum::<f64>() / n,
            p.iter().map(|q| q[1]).sum::<f64>() / n,
        ]
    }

    pub fn label_at(&self) -> Pt {
        match self {
            Feature::Point { at } => *at,
            Feature::Line { label: Some(l), .. } | Feature::Area { label: Some(l), .. } => *l,
            _ => self.centre(),
        }
    }

    pub fn bbox(&self) -> (f64, f64, f64, f64) {
        let p = self.points();
        let f = |i: usize, max: bool| {
            p.iter().map(|q| q[i]).fold(
                if max { f64::MIN } else { f64::MAX },
                if max { f64::max } else { f64::min },
            )
        };
        (f(0, false), f(1, false), f(0, true), f(1, true))
    }

    pub fn rank(&self) -> u8 {
        match self {
            Feature::Area { .. } => 0,
            Feature::Line { .. } => 1,
            Feature::Point { .. } => 2,
        }
    }

    /// Whether a point lies inside this area.
    pub fn contains(&self, pt: Pt) -> bool {
        let Feature::Area { parts, .. } = self else {
            return false;
        };
        parts.iter().any(|poly| {
            let mut hit = false;
            for i in 0..poly.len() {
                let (a, b) = (poly[i], poly[(i + poly.len() - 1) % poly.len()]);
                if (a[1] > pt[1]) != (b[1] > pt[1])
                    && pt[0] < (b[0] - a[0]) * (pt[1] - a[1]) / (b[1] - a[1]) + a[0]
                {
                    hit = !hit;
                }
            }
            hit
        })
    }
}

#[cfg(test)]
mod tests {
    /// Written as Python's `json.dump(indent=2)` and the map editor write it.
    const MAP: &str = r#"{
  "image": "../images/maps/world.jpg",
  "note": "Fractions of the map image.",
  "features": {
    "Zeta": {
      "kind": "point",
      "at": [
        0.712,
        0.739
      ]
    },
    "Alpha River": {
      "kind": "line",
      "parts": [
        [
          [
            0.1,
            0.2
          ],
          [
            0.15,
            0.25
          ]
        ]
      ]
    }
  }
}
"#;

    #[test]
    fn save_keeps_the_layout() {
        let tmp = std::env::temp_dir().join(format!("lw-map-{}.json", std::process::id()));
        std::fs::write(&tmp, MAP).unwrap();
        let mut feats = super::load(&tmp).unwrap();
        super::save(&tmp, &feats).unwrap();
        assert_eq!(std::fs::read_to_string(&tmp).unwrap(), MAP);
        // A moved place changes only its numbers; a new one goes at the end.
        feats.insert("Zeta".into(), super::Feature::Point { at: [0.5, 0.25] });
        feats.insert("Beta".into(), super::Feature::Point { at: [0.3, 0.4] });
        super::save(&tmp, &feats).unwrap();
        let text = std::fs::read_to_string(&tmp).unwrap();
        assert!(text.find("\"Zeta\"").unwrap() < text.find("\"Alpha River\"").unwrap());
        assert!(text.find("\"Alpha River\"").unwrap() < text.find("\"Beta\"").unwrap());
        assert!(text.contains("0.5,\n        0.25"));
        let _ = std::fs::remove_file(&tmp);
    }
}
