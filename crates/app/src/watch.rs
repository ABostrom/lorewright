//! Notices when something outside the app (the CLI, git, an editor, an AI) changes the vault.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use notify::{EventKind, RecursiveMode, Watcher as _};

pub struct Watch {
    changed: Arc<AtomicBool>,
    _watcher: notify::RecommendedWatcher,
}

impl Watch {
    pub fn start(root: &Path) -> Option<Watch> {
        let changed = Arc::new(AtomicBool::new(false));
        let flag = changed.clone();
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            let Ok(ev) = res else { return };
            if matches!(ev.kind, EventKind::Access(_)) {
                return;
            }
            let relevant = ev.paths.iter().any(|p| {
                let s = p.to_string_lossy();
                !s.contains("/.git") && !s.contains("\\.git") && (s.ends_with(".md") || s.ends_with(".toml"))
            });
            if relevant {
                flag.store(true, Ordering::Relaxed);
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

    /// Whether anything changed since last asked.
    pub fn take(&self) -> bool {
        self.changed.swap(false, Ordering::Relaxed)
    }
}
