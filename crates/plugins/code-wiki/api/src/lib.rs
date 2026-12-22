//! The contract `lorewright.code-wiki`: which pages of a wiki describe a file of its code. The Code
//! wiki plugin answers it from the pages' `covers:`.
//!
//! End a struct written out with `..Default::default()`: in later versions they may gain fields.

use lorewright_plugin::contract::Function;
use serde::{Deserialize, Serialize};

pub const CODE_WIKI: &str = "lorewright.code-wiki";

/// The pages that cover a file, by name.
pub const PAGES: Function<Covering, Pages> = Function::new(CODE_WIKI, "1.0", "pages");

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Covering {
    /// Its path from the repository's root, with `/` between names: `src/ball/Ball.cpp`.
    pub file: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pages {
    pub pages: Vec<Page>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    /// Its path under the notes folder.
    pub note: String,
    pub name: String,
    /// The first of its `covers` that matches the file: `src/ball/**`.
    pub glob: String,
}
