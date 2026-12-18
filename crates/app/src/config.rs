//! The app's own settings, kept in the user's config folder (never in `.obsidian`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
struct Config {
    #[serde(default)]
    last_vault: Option<PathBuf>,
}

fn config_file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Lorewright").join("config.toml"))
}

fn load() -> Config {
    config_file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn last_vault() -> Option<PathBuf> {
    load().last_vault.filter(|p| p.is_dir())
}

pub fn remember_vault(root: &Path) {
    let Some(file) = config_file() else { return };
    let mut c = load();
    c.last_vault = Some(root.to_path_buf());
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(s) = toml::to_string(&c) {
        let _ = std::fs::write(file, s);
    }
}
