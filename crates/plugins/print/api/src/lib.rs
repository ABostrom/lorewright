//! `lorewright.print`: an HTML page made into a PDF or a picture, for plugins that lay a page out
//! and can't run a browser themselves.

use lorewright_plugin::contract::Function;
use serde::{Deserialize, Serialize};

pub const NAME: &str = "lorewright.print";
pub const VERSION: &str = "1.0";

/// Print one page. An error says why it couldn't be, such as that no browser was found.
pub const PAGE: Function<Page, Printed> = Function::new(NAME, "1.0", "page");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Every sheet, as big as the page's own CSS says (`@page { size: A4 }`).
    Pdf,
    /// The first sheet, at twice screen size.
    Png,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    /// The whole page, with its styles and pictures inside it: it is printed away from the vault, so
    /// a link to a file there finds nothing.
    pub html: String,
    pub kind: Kind,
    /// The sheet a picture shows.
    pub width_mm: f32,
    pub height_mm: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Printed {
    /// The file, in base64.
    pub base64: String,
}

impl Printed {
    pub fn new(file: &[u8]) -> Self {
        use base64::Engine as _;
        Printed {
            base64: base64::engine::general_purpose::STANDARD.encode(file),
        }
    }

    /// The file itself.
    pub fn file(&self) -> Result<Vec<u8>, String> {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD
            .decode(&self.base64)
            .map_err(|e| format!("the printed page isn't base64: {e}"))
    }
}
