//! The sources Lorewright brings to `lorewright import`: a folder of Markdown (such as an Obsidian
//! vault) and a `lorewright export json` file. Each only reads, and returns notes as data; making them
//! one checked, undoable change is Lorewright's own (`crates/exchange`).

use std::collections::BTreeMap;

use lorewright_plugin::{Importer, Info, Kind, Plugin};

mod json;
mod markdown;

pub use json::{from_export, import_json};
pub use markdown::import_markdown;

pub struct Import;
pub static IMPORT: Import = Import;

impl Plugin for Import {
    fn info(&self) -> Info {
        Info {
            id: "import",
            name: "Import formats",
            about: "Sources for `lorewright import`: a folder of Markdown and a JSON export",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }

    fn importers(&self) -> Vec<Importer> {
        vec![
            Importer {
                name: "markdown",
                about: "a folder of .md files (an Obsidian vault, a notes folder): each file a note, keeping its frontmatter",
                run: &import_markdown,
            },
            Importer {
                name: "json",
                about: "lore.json as `lorewright export json` writes it, so an export comes back in",
                run: &import_json,
            },
        ]
    }
}

/// Is an option set to yes (`flat=yes`, `flat=true`, `flat`)?
pub(crate) fn yes(options: &BTreeMap<String, String>, key: &str) -> bool {
    options
        .get(key)
        .is_some_and(|v| matches!(v.to_lowercase().as_str(), "yes" | "true" | "1" | "on"))
}

#[cfg(test)]
mod tests;
