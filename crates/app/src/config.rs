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

fn layout_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("Lorewright").join("layout.json"))
}

/// The dock layout the user left, if it was saved by this layout version.
pub fn load_layout() -> Option<gpui_kit::component::dock::DockAreaState> {
    let text = std::fs::read_to_string(layout_path()?).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save_layout(state: &gpui_kit::component::dock::DockAreaState) {
    let Some(path) = layout_path() else { return };
    if let Ok(text) = serde_json::to_string_pretty(state) {
        let _ = std::fs::create_dir_all(path.parent().unwrap());
        let _ = std::fs::write(path, text);
    }
}
