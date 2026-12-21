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
                .filter(|s| !s.contains("/.git") && (s.ends_with(".md") || s.ends_with(".toml")))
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
        for dir in ["docs", ".types"] {
            let p = root.join(dir);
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

fn from_root(roots: &[Option<PathBuf>], path: &Path) -> String {
    let inside = roots.iter().flatten().find_map(|r| path.strip_prefix(r).ok());
    inside.unwrap_or(path).to_string_lossy().replace('\\', "/")
}
