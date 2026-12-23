//! Which files a packaged plugin's change may touch: notes, the canvases among them, and the folders its
//! manifest says it writes.

use std::path::Path;

use lorewright_core::Vault;
use lorewright_core::ops::Change;
use lorewright_plugin::Needs;

/// The change, if every file in it is one the plugin may write.
pub fn checked(vault: &Vault, needs: &Needs, change: Change) -> Result<Change, String> {
    for e in &change.edits {
        allowed(vault, needs, &e.rel).map_err(|why| format!("it may not write {}: {why}", e.rel))?;
    }
    // The history of names is kept from these, so they must say what the edits do.
    let edit = |rel: &str| change.edits.iter().find(|e| e.rel == rel);
    for (from, to) in &change.moved {
        // One note may move twice in a change: only where it began and ended has an edit.
        let left =
            edit(from).is_some_and(|e| e.before.is_some()) || change.moved.iter().any(|(_, t)| t == from);
        let came = edit(to).is_some_and(|e| e.after.is_some()) || change.moved.iter().any(|(f, _)| f == to);
        if !left || !came {
            return Err(format!("it says {from} moved to {to}, and its edits don't"));
        }
    }
    for (name, rel) in &change.created {
        let moved_on = change.moved.iter().any(|(from, _)| from == rel);
        if !moved_on && !edit(rel).is_some_and(|e| e.after.is_some()) {
            return Err(format!("it says it made {name} at {rel}, and its edits don't"));
        }
    }
    Ok(change)
}

/// Whether a path from the notes' folder is of a canvas a plugin may read and write as it does notes: the
/// other kind of file people write in a vault, which can be at the top of one, where no folder is.
pub fn is_canvas(vault: &Vault, rel: &str) -> bool {
    !rel.starts_with("../") && has_ending(rel, &["canvas"]) && allowed(vault, &Needs::NONE, rel).is_ok()
}

fn has_ending(path: &str, endings: &[&str]) -> bool {
    let of = Path::new(path).extension();
    of.is_some_and(|x| endings.iter().any(|e| x.eq_ignore_ascii_case(e)))
}

fn allowed(vault: &Vault, needs: &Needs, rel: &str) -> Result<(), String> {
    let flat = vault.docs == vault.root;
    let (path, outside_notes) = match rel.strip_prefix("../") {
        Some(rest) if !flat => (rest, true),
        _ => (rel, false),
    };
    let plain = !path.contains(['\\', ':', '\0'])
        && path
            .split('/')
            .all(|p| !p.is_empty() && !p.starts_with('.') && !p.ends_with(['.', ' ']));
    if !plain {
        return Err("that isn't an ordinary path in the vault".into());
    }
    let note = !outside_notes && has_ending(path, &["md", "canvas"]);
    let folder = needs
        .write
        .iter()
        .find(|w| path.strip_prefix(**w).is_some_and(|rest| rest.starts_with('/')));
    let base = match folder {
        Some(w) if outside_notes || flat => vault.root.join(w),
        _ if note => vault.docs.clone(),
        _ => return Err("it is neither a note nor in a folder the plugin says it writes".into()),
    };
    // A link on the way, or the file itself, could still lead out. What is there already mustn't.
    let file = vault.path_of(rel);
    let there = file.ancestors().find(|p| p.symlink_metadata().is_ok());
    let inside = match (there.map(Path::canonicalize), base.canonicalize()) {
        (Some(Ok(at)), Ok(base)) => at.starts_with(&base) || base.starts_with(&at),
        // A link to nothing.
        (Some(Err(_)), _) => false,
        // Nothing on disk: a vault held in memory, or a folder still to be made.
        _ => true,
    };
    if inside {
        Ok(())
    } else {
        Err("a link there leads out of its folder".into())
    }
}

#[cfg(test)]
mod tests {
    use lorewright_core::vault::OTHER_APP;

    use super::*;

    #[test]
    fn a_plugin_writes_notes_and_the_folders_it_named() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for d in ["docs/People", "maps", ".git/hooks", "elsewhere"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let v = Vault::open(root).unwrap();
        let needs = Needs::NONE.write(&["maps"]);
        let ok = |rel: &str| allowed(&v, &needs, rel).is_ok();
        for good in [
            "Edda.md",
            "People/Edda Vey.md",
            "New/Deep/Note.MD",
            "Boards/Act two.canvas",
            "../maps/world.json",
        ] {
            assert!(ok(good), "{good}");
        }
        for bad in [
            "../.git/hooks/pre-commit",
            "../maps/../.git/hooks/pre-commit",
            "../.lorewright/plugins.toml",
            "../.github/workflows/ci.yml",
            "../mapsx/world.json",
            "../maps",
            "../README.md",
            "../Act two.canvas",
            &format!("{OTHER_APP}/x.canvas"),
            "../../outside.md",
            "People/run.sh",
            &format!("{OTHER_APP}/x.md"),
            "/etc/x.md",
            "C:/x.md",
            "a\\b.md",
            "",
        ] {
            assert!(!ok(bad), "{bad}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join(".git"), root.join("maps/link")).unwrap();
            assert!(!ok("../maps/link/hooks/pre-commit"));
            for (to, name) in [(".git/config", "config.json"), ("gone", "gone.json")] {
                std::os::unix::fs::symlink(root.join(to), root.join("maps").join(name)).unwrap();
                assert!(!ok(&format!("../maps/{name}")), "{name}");
            }
        }
    }
}
