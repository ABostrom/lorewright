//! How a vault syncs, kept in the vault, in `.lorewright/sync.toml`:
//!
//! ```toml
//! auto = true          # sync in the background while the app is open (off unless set)
//! every_minutes = 5    # how often
//! commit = true        # commit the notes saved in the app (else only pull and push)
//! push = true          # publish commits (else only bring changes in)
//! remote = "origin"    # the remote to publish to (else GitHub's, the upstream, or origin)
//! ```

use std::path::{Path, PathBuf};

use lorewright_sync_api::Settings;

fn path(root: &Path) -> PathBuf {
    root.join(".lorewright").join("sync.toml")
}

/// The vault's settings, or the usual ones where the file is missing or won't read.
pub fn load(root: &Path) -> Settings {
    std::fs::read_to_string(path(root))
        .ok()
        .and_then(|t| toml::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save(root: &Path, settings: &Settings) -> Result<(), String> {
    let p = path(root);
    let bad = |e: std::io::Error| format!("{}: {e}", p.display());
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(bad)?;
    }
    let text = toml::to_string(settings).map_err(|e| e.to_string())?;
    std::fs::write(&p, text).map_err(bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        let tmp = std::env::temp_dir().join(format!("lw-sync-set-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        assert_eq!(load(&tmp), Settings::default());
        let s = Settings {
            auto: true,
            every_minutes: 10,
            ..Default::default()
        };
        save(&tmp, &s).unwrap();
        assert_eq!(load(&tmp), s);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
