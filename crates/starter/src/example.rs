//! The example world: a small vault to try things on, written out from the program itself.

use std::path::Path;

/// What its folder is called.
pub const EXAMPLE_FOLDER: &str = "Lorewright Example";

macro_rules! files {
    ($($rel:literal,)*) => {
        &[$(($rel, include_bytes!(concat!("../example/", $rel)))),*]
    };
}

const FILES: &[(&str, &[u8])] = files![
    ".lorewright/calendar.toml",
    ".lorewright/generators/aim.toml",
    ".lorewright/generators/piece.toml",
    ".lorewright/generators/shop.toml",
    ".lorewright/generators/shopkeeper.toml",
    ".lorewright/generators/village.toml",
    ".lorewright/generators/villager.toml",
    ".lorewright/lists/stock-chandlery.toml",
    ".lorewright/lists/stock-general store.toml",
    ".lorewright/lists/stock-smithy.toml",
    ".lorewright/lists/stock.toml",
    ".lorewright/names/saltreach.toml",
    ".lorewright/pipelines/shop.toml",
    ".lorewright/pipelines/village.toml",
    ".lorewright/threads/opposed.toml",
    ".lorewright/rules.toml",
    ".types/_common.toml",
    ".types/character.toml",
    ".types/era.toml",
    ".types/event.toml",
    ".types/faction.toml",
    ".types/handout.toml",
    ".types/item.toml",
    ".types/region.toml",
    ".types/settlement.toml",
    ".types/shop.toml",
    ".types/waterway.toml",
    "Factions/Salt Company.md",
    "Factions/The Ebb.md",
    "Factions/Tidewardens.md",
    "Handouts/A Letter from Wren.md",
    "History/The Age of Walls.md",
    "History/The Drowning.md",
    "History/The First Wall.md",
    "History/The Hanging of the Iron Gate.md",
    "History/The Hanging of the Long Gate.md",
    "History/The Orchard Winter.md",
    "History/The Salt Charter.md",
    "Index.md",
    "People/Bryn Marrin.md",
    "People/Corin Marrin.md",
    "People/Edda Marrin.md",
    "People/Hob Marrin.md",
    "People/Isolde Marrin.md",
    "People/Linnet Quill.md",
    "People/Perrin Marrin.md",
    "People/Tobias Quill.md",
    "People/Wren Marrin.md",
    "Places/Carrow Top.md",
    "Places/Greyfen.md",
    "Places/Harrowmouth.md",
    "Places/Last Orchard.md",
    "Places/River Carrow.md",
    "Places/Sedge Water.md",
    "Places/Sedgeby.md",
    "Places/The High Downs.md",
    "Places/The Saltreach.md",
    "Places/The Stray.md",
    "Places/The Takings.md",
    "Places/Whitepans.md",
    "images/maps/saltreach.jpg",
    "maps/world.json",
];

/// Write the example world into `root`, which must be new or empty: nothing of the user's is ever
/// written over.
pub fn example(root: &Path) -> Result<(), String> {
    let why = |at: &Path, e: std::io::Error| format!("{}: {e}", at.display());
    std::fs::create_dir_all(root).map_err(|e| why(root, e))?;
    let mut there = std::fs::read_dir(root).map_err(|e| why(root, e))?;
    if there.next().is_some() {
        return Err(format!("{} has something in it already", root.display()));
    }
    for (rel, bytes) in FILES {
        let at = root.join(rel);
        if let Some(dir) = at.parent() {
            std::fs::create_dir_all(dir).map_err(|e| why(dir, e))?;
        }
        std::fs::write(&at, bytes).map_err(|e| why(&at, e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_core::{Schema, Vault, check};

    fn on_disk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                on_disk(&p, root, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                out.push(rel);
            }
        }
    }

    #[test]
    fn every_file_of_the_example_ships() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("example");
        let mut there = Vec::new();
        on_disk(&root, &root, &mut there);
        there.sort();
        let mut listed: Vec<String> = FILES.iter().map(|(rel, _)| rel.to_string()).collect();
        listed.sort();
        assert_eq!(listed, there);
    }

    #[test]
    fn the_example_is_sound_but_for_the_note_left_to_write() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join(EXAMPLE_FOLDER);
        example(&root).unwrap();
        assert!(example(&root).unwrap_err().contains("already"));

        let plugins = lorewright_plugin::Plugins::new(lorewright_registry::built_in());
        let settings = lorewright_plugin::Settings::default();
        let _on = lorewright_core::snapshot::pin(std::sync::Arc::new(
            plugins.installed(&settings, Some(&root)).into_snapshot(),
        ));
        let vault = Vault::open(&root).unwrap();
        let schema = Schema::load(&root.join(".types")).unwrap();
        let found = check(&vault, &schema);
        let all: Vec<String> = (found.values().flatten())
            .map(|f| format!("{}: {}", f.rel, f.message))
            .collect();
        assert!(!all.is_empty(), "the rules ran");
        assert!(all.iter().all(|f| f.contains("[[The Lantern House]]")), "{all:?}");
    }
}
