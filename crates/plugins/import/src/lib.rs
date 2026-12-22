//! The sources Lorewright brings to `lorewright import`: a folder of Markdown (such as an Obsidian
//! vault), a `lorewright export json` file, and what Notion, LegendKeeper and Word save. Each only reads, and returns notes as data; making them
//! one checked, undoable change is Lorewright's own (`crates/exchange`).

use std::collections::BTreeMap;

use lorewright_plugin::{Importer, Info, Kind, Plugin};

mod common;
mod json;
mod legendkeeper;
mod markdown;
mod notion;
mod word;

pub use json::{from_export, import_json};
pub use legendkeeper::import_legendkeeper;
pub use markdown::import_markdown;
pub use notion::import_notion;
pub use word::import_word;

pub struct Import;
pub static IMPORT: Import = Import;

impl Plugin for Import {
    fn info(&self) -> Info {
        Info::new(
            "import",
            "Import formats",
            "Sources for `lorewright import`: a folder of Markdown, a JSON export, Notion, LegendKeeper and Word",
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
                "notion",
                "a Markdown & CSV export from Notion (the .zip, or the folder it unpacks to): each page a note, a database's columns its fields",
                &import_notion,
            ),
            Importer::new(
                "legendkeeper",
                "a .lk file from LegendKeeper's project settings: each page a note, its properties fields, what was hidden kept from players",
                &import_legendkeeper,
            ),
            Importer::new(
                "word",
                "a Word document (.docx) or a folder of them: each a note, or each heading down to a level with --opt split=2",
                &import_word,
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
mod export_tests;
#[cfg(test)]
mod tests;
