//! The sources Lorewright brings to `lorewright import`: a folder of Markdown (such as a vault
//! from another app), a `lorewright export json` file, and what Kanka, World Anvil, Notion, LegendKeeper and Word
//! save. Each only reads, and returns notes as data; making them one checked, undoable change is
//! Lorewright's own (`crates/exchange`).

use std::collections::BTreeMap;

use lorewright_plugin::{Importer, Info, Kind, Plugin};

mod common;
mod json;
mod kanka;
mod legendkeeper;
mod markdown;
mod notion;
mod word;
mod worldanvil;

pub use json::{from_export, import_json};
pub use kanka::import_kanka;
pub use legendkeeper::import_legendkeeper;
pub use markdown::import_markdown;
pub use notion::import_notion;
pub use word::import_word;
pub use worldanvil::import_worldanvil;

pub struct Import;
pub static IMPORT: Import = Import;

impl Plugin for Import {
    fn info(&self) -> Info {
        Info::new(
            "import",
            "Import formats",
            "Sources for `lorewright import`: a folder of Markdown, a JSON export, Kanka, World Anvil, Notion, LegendKeeper and Word",
            Kind::Tool,
        )
    }

    fn importers(&self) -> Vec<Importer> {
        vec![
            Importer::new(
                "markdown",
                "a folder of .md files (a vault from another app, a notes folder): each file a note, keeping its frontmatter",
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
            Importer::new(
                "kanka",
                "a campaign exported from Kanka as JSON (the zip): entries, links, pictures, and what is private kept so",
                &import_kanka,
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
mod kanka_tests;
#[cfg(test)]
mod tests;
