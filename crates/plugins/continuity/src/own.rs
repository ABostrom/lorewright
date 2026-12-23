//! Date rules of a vault's own, in `.lorewright/continuity.toml`:
//!
//! ```toml
//! [[rule]]
//! notes = "faction"          # a query: the notes the rule is for
//! field = "founders"         # the field that links the others
//! must = "start during"      # the note began while each of them was there
//! ```

use std::path::Path;

use lorewright_core::query::{self, Expr};
use serde::Deserialize;

pub const FILE: &str = ".lorewright/continuity.toml";

/// What a rule asks of a note and each one it links.
#[derive(Clone, Copy, PartialEq, Debug, Deserialize)]
pub enum Must {
    /// They share some time.
    #[serde(rename = "overlap")]
    Overlap,
    /// The note began while the linked one was there.
    #[serde(rename = "start during")]
    StartDuring,
    /// All of the note was within the linked one.
    #[serde(rename = "be within")]
    Within,
    /// The note began no earlier than the linked one.
    #[serde(rename = "start after")]
    StartAfter,
    /// The note began no later than the linked one.
    #[serde(rename = "start before")]
    StartBefore,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    notes: String,
    field: String,
    must: Must,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    rule: Vec<Written>,
}

pub struct Own {
    pub notes: Expr,
    pub field: String,
    pub must: Must,
}

/// The vault's own rules, and what in the file couldn't be used.
pub fn load(root: &Path) -> (Vec<Own>, Vec<String>) {
    let text = match std::fs::read_to_string(root.join(FILE)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Default::default(),
        Err(e) => return (Vec::new(), vec![format!("{FILE}: {e}")]),
    };
    let file: File = match toml::from_str(&text) {
        Ok(file) => file,
        Err(e) => return (Vec::new(), vec![format!("{FILE}: {}", e.to_string().trim_end())]),
    };
    let (mut rules, mut trouble) = (Vec::new(), Vec::new());
    for (k, r) in file.rule.into_iter().enumerate() {
        match query::parse(&r.notes) {
            Ok(notes) => rules.push(Own {
                notes,
                field: r.field,
                must: r.must,
            }),
            Err(why) => trouble.push(format!("{FILE}: rule {}: notes = \"{}\": {why}", k + 1, r.notes)),
        }
    }
    (rules, trouble)
}
