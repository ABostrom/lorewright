//! The world map's data: where each place is, as fractions of the map image (x from the left,
//! y from the top). A point for a town, a line for a river or range, an area for a region.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

pub type Pt = [f64; 2];

#[derive(Deserialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Feature {
    Point { at: Pt },
    Line { parts: Vec<Vec<Pt>> },
    Area { parts: Vec<Vec<Pt>> },
}

#[derive(Deserialize)]
struct File {
    features: BTreeMap<String, Feature>,
}

pub fn load(path: &Path) -> Result<BTreeMap<String, Feature>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let f: File = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(f.features)
}

impl Feature {
    /// Points that stand for it: the point, or its vertices and the midpoints between them.
    pub fn points(&self) -> Vec<Pt> {
        match self {
            Feature::Point { at } => vec![*at],
            Feature::Line { parts } | Feature::Area { parts } => {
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
        let Feature::Area { parts } = self else {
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
