//! Notices when something outside the app (the CLI, git, an editor, an AI) changes the vault.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use notify::{EventKind, RecursiveMode, Watcher as _};

pub struct Watch {
    changed: Arc<Mutex<BTreeSet<String>>>,
    _watcher: notify::RecommendedWatcher,
}

impl Watch {
    pub fn start(root: &Path) -> Option<Watch> {
        let changed = Arc::new(Mutex::new(BTreeSet::new()));
        let news = changed.clone();
        // Some systems report the folder's real path when it was opened through a link.
        let roots = [Some(root.to_path_buf()), root.canonicalize().ok()];
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            let Ok(ev) = res else { return };
            if matches!(ev.kind, EventKind::Access(_)) {
                return;
            }
            let mut found: Vec<String> = ev
                .paths
                .iter()
                .map(|p| from_root(&roots, p))
                .filter(|s| matters(s))
                .collect();
            if ev.need_rescan() {
                // The system lost track of what changed: no file by this name is ever ours.
                found.push(String::new());
            }
            if !found.is_empty() {
                news.lock().unwrap_or_else(PoisonError::into_inner).extend(found);
            }
        })
        .map_err(|e| log::warn!("file watching off: {e}"))
        .ok()?;
        // Without a docs/ folder the notes are anywhere in the vault.
        let docs = lorewright_core::vault::docs_of(root);
        let folders = match docs == root {
            true => vec![docs],
            false => vec![docs, root.join(".types")],
        };
        for p in folders {
            if p.is_dir()
                && let Err(e) = watcher.watch(&p, RecursiveMode::Recursive)
            {
                log::warn!("can't watch {}: {e}", p.display());
            }
        }
        Some(Watch {
            changed,
            _watcher: watcher,
        })
    }

    /// The files that changed since last asked, this app's own writes among them: paths from the
    /// vault's root, with `/`.
    pub fn take(&self) -> BTreeSet<String> {
        std::mem::take(&mut *self.changed.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Whether the file at this path from the vault's root is a note, a board or a trait. Hidden folders hold
/// neither notes nor boards.
fn matters(path: &str) -> bool {
    match path.strip_prefix(".types/") {
        Some(_) => path.ends_with(".toml"),
        None => {
            [".md", ".canvas"].iter().any(|e| path.ends_with(e))
                && !path.split('/').any(|part| part.starts_with('.'))
        }
    }
}

fn from_root(roots: &[Option<PathBuf>], path: &Path) -> String {
    let inside = roots.iter().flatten().find_map(|r| path.strip_prefix(r).ok());
    inside.unwrap_or(path).to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_noticed_wherever_the_notes_are() {
        for notes in ["docs/People", "People"] {
            let dir = tempfile::tempdir().unwrap();
            for d in [notes, ".types", ".git"] {
                std::fs::create_dir_all(dir.path().join(d)).unwrap();
            }
            let watch = Watch::start(dir.path()).unwrap();
            let files = [
                ".git/x.md".into(),
                ".types/a.toml".into(),
                format!("{notes}/A.md"),
                format!("{notes}/B.canvas"),
                format!("{notes}/c.png"),
            ];
            for f in &files {
                std::fs::write(dir.path().join(f), "text").unwrap();
            }
            let want = BTreeSet::from([files[1].clone(), files[2].clone(), files[3].clone()]);
            let mut seen = BTreeSet::new();
            for _ in 0..100 {
                seen.append(&mut watch.take());
                if seen == want {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            assert_eq!(seen, want, "{notes}");
        }
    }
}
