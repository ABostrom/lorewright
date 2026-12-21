//! Where a panel's own state is kept while it is shut: a file per vault and role, on this computer
//! only, since how a panel was left is nobody else's business.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::runner::{Keep, Left};

#[derive(serde::Serialize, serde::Deserialize)]
struct File {
    /// The plugin that wrote `own`, which only it can read.
    plugin: String,
    #[serde(flatten)]
    left: Left,
}

fn path(dir: &Path, root: &Path, role: &str) -> PathBuf {
    // FNV-1a: the same in every build, which the standard library's isn't promised to be.
    let vault = root
        .to_string_lossy()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    // A role comes from a plugin, so it mustn't be able to name a file elsewhere.
    let role: String = role
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    dir.join(format!("{:016x}", vault)).join(format!("{role}.json"))
}

/// How the panel in `role` was left in the vault at `root`. Another plugin's panel in the same role
/// gives this one what they share, and not the rest.
pub fn load(dir: &Path, root: &Path, role: &str, plugin: &str) -> Left {
    let read = std::fs::read_to_string(path(dir, root, role)).ok();
    let Some(mut file) = read.and_then(|t| serde_json::from_str::<File>(&t).ok()) else {
        return Left::default();
    };
    if file.plugin != plugin {
        file.left.own.clear();
    }
    file.left
}

/// Writes how it is left, for [`crate::runner::Runner::start`].
pub fn keep(dir: &Path, root: &Path, role: &str, plugin: &str) -> Keep {
    let (path, plugin) = (path(dir, root, role), plugin.to_string());
    Arc::new(move |left| {
        let file = File {
            plugin: plugin.clone(),
            left: left.clone(),
        };
        if let Err(e) = write(&path, &file) {
            log::warn!("{}: {e}", path.display());
        }
    })
}

/// Beside it first, then over it, so a crash half way leaves the old one.
fn write(path: &Path, file: &File) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let new = path.with_extension("new");
    std::fs::write(&new, serde_json::to_vec(file)?)?;
    std::fs::rename(new, path)
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in, which would expand itself forever.
    use core::prelude::v1::test;

    use lorewright_panel::{Camera, Props};

    use super::*;

    #[test]
    fn another_plugin_in_the_role_gets_only_what_is_shared() {
        let dir = std::env::temp_dir().join(format!("lorewright-store-{}", std::process::id()));
        let (a, b) = (Path::new("/vault/a"), Path::new("/vault/b"));
        let left = Left {
            shared: Props::new().with("query", "folder:People"),
            own: "mine".into(),
            cameras: [("map".to_string(), Camera::default())].into(),
        };
        keep(&dir, a, "../map", "atlas")(&left);
        assert_eq!(load(&dir, a, "../map", "atlas"), left);
        let other = load(&dir, a, "../map", "globe");
        assert_eq!((other.own.as_str(), other.shared), ("", left.shared));
        assert_eq!(load(&dir, b, "../map", "atlas"), Left::default());
        assert!(dir.read_dir().unwrap().count() == 1, "written outside its folder");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
