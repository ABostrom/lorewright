//! The contract `lorewright.note-view`: a live block in a note ([`lorewright_panel::PanelSpec::block`])
//! as plain Markdown, for everything that shows notes and isn't the app: the website, exports,
//! handouts, the phone.
//!
//! Each plugin is asked for its own blocks alone, so many may provide it.

use serde::{Deserialize, Serialize};

use crate::contract::Function;

pub const NAME: &str = "lorewright.note-view";
pub const VERSION: &str = "1.0";

/// The Markdown to show in the block's place. Empty when there is nothing to show, and then a view a
/// type carries is left out, its heading and all.
///
/// The vault holds only what the reader may see.
pub const DRAW: Function<Block, String> = Function::new(NAME, VERSION, "draw");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    /// The word after the opening fence.
    pub lang: String,
    /// What is between the fences.
    pub text: String,
    /// The path of the note it is in, when it is in one.
    #[serde(default)]
    pub note: Option<String>,
}
