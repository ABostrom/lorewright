//! `lorewright.places`: where places are on the vault's maps, and a picture of part of one. Any
//! plugin that keeps maps may provide it, however it stores or draws them.
//!
//! Positions are fractions of the map's picture: x from the left, y from the top, 0 to 1.
//!
//! ```
//! # use lorewright_core::Vault;
//! # use lorewright_map_api::places::{All, MAPS};
//! # use lorewright_plugin::{Trust, contract::{Problem, Seat}};
//! # let vault = Vault::empty();
//! let seat = Seat { vault: &vault, schema: None, reader: Trust::Full };
//! match MAPS.ask(&seat, &All {}) {
//!     Ok(maps) => println!("{} maps", maps.len()),
//!     Err(Problem::Unavailable) => println!("no map plugin is on"),
//!     Err(why) => println!("{why}"),
//! }
//! ```
//!
//! **Who reads it.** A provider answers from the map files, which only a reader with full trust is
//! lent. To make something for others, ask at [`Trust::Full`](lorewright_core::visibility::Trust)
//! and leave out the places they may not see: a place is a note's name, and [`Map::keep`] does it.

use std::collections::BTreeMap;

use lorewright_plugin::contract::Function;
use serde::{Deserialize, Serialize};

pub const NAME: &str = "lorewright.places";
pub const VERSION: &str = "1.0";
pub const ABOUT: &str = "Where places are on the vault's maps, and pictures of parts of the world map";

/// Every map of the vault: the world map first, then the maps of single places. None at all is an
/// empty list.
pub const MAPS: Function<All, Vec<Map>> = Function::new(NAME, "1.0", "maps");

/// A picture of the world map around some places, marking only those, so that it gives nothing
/// else away. An error says why there is none.
pub const PICTURE: Function<Around, Picture> = Function::new(NAME, "1.0", "picture");

/// What [`MAPS`] is asked: nothing yet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct All {}

/// One map: its picture and what is placed on it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Map {
    /// The place it shows (the world map's own name for the first).
    pub name: String,
    /// The note it is a map of, if any.
    #[serde(default)]
    pub of: Option<String>,
    /// Which map of the list it sits inside.
    #[serde(default)]
    pub parent: Option<usize>,
    /// Its picture: a file of the vault, from the vault's folder (`images/maps/world.jpg`).
    pub image: String,
    /// What is on it, by the note's name. A name may have no note yet.
    #[serde(default)]
    pub places: BTreeMap<String, Place>,
}

impl Map {
    /// Leave out the places `shown` says no to.
    pub fn keep(&mut self, shown: impl Fn(&str) -> bool) {
        self.places.retain(|name, _| shown(name));
    }
}

/// Where a place is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// `point`, `line` (a river, a range) or `area` (a region).
    pub kind: String,
    /// Where a point is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    /// The pieces of a line or an area, each a run of corners.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Vec<[f64; 2]>>,
    /// Where the name of a line or an area goes, when somebody has chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<[f64; 2]>,
}

/// The topic a map panel shares the [`Spot`] last clicked as, whichever plugin it comes from, so that
/// another panel can make a place there: `cx.shared::<Spot>(POINT)`.
pub const POINT: &str = "lorewright.places/point";

/// A spot on a map.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    /// The note whose map it is on; None for the world map.
    #[serde(default)]
    pub map: Option<String>,
    pub at: [f64; 2],
}

/// What [`PICTURE`] is asked.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Around {
    /// The notes to show; those that aren't on the map are passed over.
    pub places: Vec<String>,
    /// About how many pixels the longer side should have. 0: enough for a printed page.
    #[serde(default)]
    pub size: u32,
}

/// A picture, ready to be put in a page or a file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    /// `image/jpeg`, `image/png` or `image/svg+xml`.
    pub mime: String,
    /// The file, in base64.
    pub base64: String,
}

impl Picture {
    pub fn new(mime: &str, file: &[u8]) -> Self {
        use base64::Engine as _;
        Picture {
            mime: mime.into(),
            base64: base64::engine::general_purpose::STANDARD.encode(file),
        }
    }

    /// For the `src` of an `<img>`.
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.mime, self.base64)
    }

    /// The file itself.
    pub fn file(&self) -> Result<Vec<u8>, String> {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD
            .decode(&self.base64)
            .map_err(|e| format!("the picture isn't base64: {e}"))
    }
}
