//! The sources Lorewright brings to `lorewright import`: a folder of Markdown (such as an Obsidian
//! vault), a `lorewright export json` file, and a World Anvil world export. Each only reads, and returns notes as data; making them
//! one checked, undoable change is Lorewright's own (`crates/exchange`).

use std::collections::BTreeMap;

use lorewright_plugin::{Importer, Info, Kind, Plugin};

mod json;
mod markdown;
mod worldanvil;

pub use json::{from_export, import_json};
pub use markdown::import_markdown;
pub use worldanvil::import_worldanvil;

pub struct Import;
pub static IMPORT: Import = Import;

impl Plugin for Import {
    fn info(&self) -> Info {
        Info::new(
            "import",
            "Import formats",
            "Sources for `lorewright import`: a folder of Markdown, a JSON export, a World Anvil export",
            Kind::Tool,
        )
    }

    fn importers(&self) -> Vec<Importer> {
        vec![
            Importer::new(
                "markdown",
                "a folder of .md files (an Obsidian vault, a notes folder): each file a note, keeping its frontmatter",
                &import_markdown,
            ),
            Importer::new(
                "json",
                "lore.json as `lorewright export json` writes it, so an export comes back in",
                &import_json,
            ),
            Importer::new(
                "worldanvil",
                "a World Anvil world export (JSON), zipped or not: each article and timeline entry a note, secrets kept behind the screen",
                &import_worldanvil,
            ),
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
