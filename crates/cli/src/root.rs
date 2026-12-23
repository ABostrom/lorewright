//! Whether the folder a command runs in is one vault. Run one folder too high, every project below
//! would be read as one, and a rename would reach into them all.

use std::collections::BTreeSet;
use std::path::Path;

use lorewright_core::Vault;
use lorewright_core::vault::OTHER_APP;

/// What stands at the top of a vault or a project of its own.
const MARKS: &[&str] = &[".types", ".lorewright", ".git", OTHER_APP];

fn marked(folder: &Path) -> bool {
    MARKS.iter().any(|m| folder.join(m).exists())
}

/// Why `root` may not be the vault that is meant, if it may not.
pub fn doubt(root: &Path, vault: &Vault) -> Option<String> {
    if marked(root) || root.join("docs").is_dir() {
        return None;
    }
    let here = std::fs::canonicalize(root).ok()?;
    if let Some(up) = here.ancestors().skip(1).find(|a| a.join(".types").is_dir()) {
        return Some(format!("this folder is inside the vault at {}", up.display()));
    }
    // The folders with notes in them, not looking far down.
    let mut folders = BTreeSet::new();
    for n in &vault.notes {
        let ends = n.rel.match_indices('/').map(|(i, _)| &n.rel[..i]);
        folders.extend(ends.take(4));
    }
    let own = |f: &&str| marked(&root.join(f));
    let projects: Vec<&str> = folders.iter().copied().filter(own).collect();
    let docs: Vec<&str> = folders.iter().filter_map(|f| f.strip_suffix("/docs")).collect();
    let several = if projects.is_empty() && docs.len() > 1 {
        docs
    } else {
        projects
    };
    let first = several.first()?;
    Some(match several.len() {
        1 => format!("this folder isn't a vault of its own, and holds one: {first}"),
        n => format!(
            "this folder isn't a vault of its own, and holds {n}: {first}, {}{}",
            several[1],
            if n > 2 { "..." } else { "" }
        ),
    })
}
