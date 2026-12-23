//! The contract `lorewright.code-wiki`: which pages of a wiki describe a file of its code, and which of
//! them the code has left behind. The Code wiki plugin answers it from the pages' `covers:` and
//! `verified_at:`.
//!
//! End a struct written out with `..Default::default()`: in later versions they may gain fields.

use lorewright_plugin::contract::Function;
use serde::{Deserialize, Serialize};

pub const CODE_WIKI: &str = "lorewright.code-wiki";

/// The pages that cover a file, by name.
pub const PAGES: Function<Covering, Pages> = Function::new(CODE_WIKI, "1.0", "pages");
/// How every page that covers code stands against it, by name. It has the repository read, so ask for it
/// from a job.
pub const STANDING: Function<Everything, Standing> = Function::new(CODE_WIKI, "1.1", "standing");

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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Everything {}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Standing {
    /// The commit checked out: what a page checked now is stamped with.
    pub commit: String,
    pub pages: Vec<Stands>,
}

/// How one page stands against its code.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stands {
    /// Its path under the notes folder.
    pub note: String,
    pub name: String,
    /// The commit it was last checked against. Empty: it doesn't say.
    pub verified_at: String,
    /// The repository has no such commit, so what changed since can't be told.
    pub unknown: bool,
    /// The files it covers that have changed since.
    pub changed: Vec<String>,
}
