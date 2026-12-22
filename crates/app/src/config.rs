//! The app's own settings, kept in the user's config folder (never in `.obsidian`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
struct Config {
    #[serde(default)]
    last_vault: Option<PathBuf>,
    /// "latest" (every build from main) or "stable" (tagged releases only).
    #[serde(default)]
    update_channel: Option<String>,
    /// Keyboard shortcuts the user changed: command id -> keys (an empty list switches it off).
    #[serde(default)]
    keys: std::collections::BTreeMap<String, Vec<String>>,
    /// The note last open in each vault (vault folder -> note path), to start there next time.
    #[serde(default)]
    last_notes: std::collections::BTreeMap<String, String>,
    /// The top bar hidden (its menu then sits in the bottom bar).
    #[serde(default)]
    hide_top_bar: bool,
    /// Notes were last edited in Live mode, so they open in it.
    #[serde(default)]
    live: bool,
    /// Vaults of plain notes to stop offering traits for.
    #[serde(default)]
    left_plain: std::collections::BTreeSet<String>,
    /// The dictionary spelling is checked with (see [`crate::spelling`]), or "off".
    #[serde(default)]
    spelling: Option<String>,
}

/// The app's own folder, outside any vault.
pub fn folder() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("Lorewright"))
}

fn config_file() -> Option<PathBuf> {
    Some(folder()?.join("config.toml"))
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
    let mut c = load();
    c.last_vault = Some(root.to_path_buf());
    store(&c);
}

/// The note last open in this vault, if any.
pub fn last_note(root: &Path) -> Option<String> {
    load()
        .last_notes
        .get(&root.to_string_lossy().into_owned())
        .cloned()
}

pub fn remember_note(root: &Path, rel: &str) {
    let mut c = load();
    let key = root.to_string_lossy().into_owned();
    if c.last_notes.get(&key).map(String::as_str) != Some(rel) {
        c.last_notes.insert(key, rel.to_string());
        store(&c);
    }
}

/// Whether the user said to leave this vault's notes plain.
pub fn left_plain(root: &Path) -> bool {
    load().left_plain.contains(root.to_string_lossy().as_ref())
}

pub fn leave_plain(root: &Path) {
    let mut c = load();
    c.left_plain.insert(root.to_string_lossy().into_owned());
    store(&c);
}

/// Which updates this copy takes: every build from main, or tagged releases only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Channel {
    Latest,
    Stable,
}

impl Channel {
    pub fn name(self) -> &'static str {
        match self {
            Channel::Latest => "latest",
            Channel::Stable => "stable",
        }
    }
}

pub fn channel() -> Channel {
    match load().update_channel.as_deref() {
        Some("stable") => Channel::Stable,
        _ => Channel::Latest,
    }
}

pub fn set_channel(ch: Channel) {
    let mut c = load();
    c.update_channel = Some(ch.name().to_string());
    store(&c);
}

pub fn top_bar_hidden() -> bool {
    load().hide_top_bar
}

pub fn set_top_bar_hidden(hidden: bool) {
    let mut c = load();
    c.hide_top_bar = hidden;
    store(&c);
}

/// Whether notes open in Live mode: they do once it has been picked, until another mode is.
pub fn live() -> bool {
    load().live
}

pub fn set_live(live: bool) {
    let mut c = load();
    if c.live != live {
        c.live = live;
        store(&c);
    }
}

/// Where panels keep how they were left.
pub fn panels_folder() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("Lorewright").join("panels"))
}

fn store(c: &Config) {
    let Some(file) = config_file() else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(s) = toml::to_string(c) {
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

/// The dictionary the user chose, if they have.
pub fn spelling() -> Option<String> {
    load().spelling
}

pub fn set_spelling(id: &str) {
    let mut c = load();
    c.spelling = Some(id.to_string());
    store(&c);
}

/// The user's own keyboard shortcuts, by command id.
pub fn keys() -> std::collections::BTreeMap<String, Vec<String>> {
    load().keys
}

/// Set a command's keys (`None` puts the defaults back).
pub fn set_keys(id: &str, keys: Option<Vec<String>>) {
    let mut c = load();
    match keys {
        Some(k) => c.keys.insert(id.to_string(), k),
        None => c.keys.remove(id),
    };
    store(&c);
}
