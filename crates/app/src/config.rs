//! The app's own settings, kept in the user's config folder (never in the vault).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
struct Config {
    #[serde(default)]
    last_vault: Option<PathBuf>,
    /// The vaults opened on this computer, the last used first. None in a config from before the list
    /// was kept: [`known`] then works it out.
    #[serde(default)]
    vaults: Option<Vec<PathBuf>>,
    /// "latest" (every build from main) or "stable" (tagged releases only).
    #[serde(default)]
    update_channel: Option<String>,
    /// Keyboard shortcuts the user changed: command id -> keys (an empty list switches it off).
    #[serde(default)]
    keys: std::collections::BTreeMap<String, Vec<String>>,
    /// The note last open in each vault (vault folder -> note path), to start there next time.
    #[serde(default)]
    last_notes: std::collections::BTreeMap<String, String>,
    /// The notes that were open in each vault swapped away from, to open again on coming back.
    #[serde(default)]
    tabs: std::collections::BTreeMap<String, Vec<String>>,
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
    remember(&mut c, root);
    store(&c);
}

/// Whether two paths are one vault, going by how they are written (Windows ignores case).
pub fn same_vault(a: &Path, b: &Path) -> bool {
    a == b || cfg!(windows) && a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

/// The vaults opened on this computer, the last used first. Some may not be there now: a folder that
/// moved, or a drive that isn't plugged in.
pub fn vaults() -> Vec<PathBuf> {
    known(&load())
}

/// Take a vault off the list. Its folder is left alone.
pub fn forget_vault(root: &Path) {
    let mut c = load();
    forget(&mut c, root);
    store(&c);
}

fn known(c: &Config) -> Vec<PathBuf> {
    if let Some(list) = &c.vaults {
        return list.clone();
    }
    // Before the list was kept, each vault still left the note it was last on.
    let mut list: Vec<PathBuf> = c.last_vault.iter().cloned().collect();
    for root in c.last_notes.keys().map(PathBuf::from) {
        if root.is_absolute() && root.is_dir() && !list.iter().any(|v| same_vault(v, &root)) {
            list.push(root);
        }
    }
    list
}

fn remember(c: &mut Config, root: &Path) {
    let mut list = known(c);
    list.retain(|v| !same_vault(v, root));
    list.insert(0, root.to_path_buf());
    c.vaults = Some(list);
    c.last_vault = Some(root.to_path_buf());
}

fn forget(c: &mut Config, root: &Path) {
    let mut list = known(c);
    list.retain(|v| !same_vault(v, root));
    c.vaults = Some(list);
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

/// The notes open in this vault when it was last swapped away from.
pub fn tabs(root: &Path) -> Vec<String> {
    let mut c = load();
    c.tabs.remove(root.to_string_lossy().as_ref()).unwrap_or_default()
}

pub fn remember_tabs(root: &Path, notes: Vec<String>) {
    let mut c = load();
    c.tabs.insert(root.to_string_lossy().into_owned(), notes);
    store(&c);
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

#[cfg(test)]
mod tests {
    use super::{Config, forget, known, remember};
    use std::path::{Path, PathBuf};

    #[test]
    fn the_vault_last_opened_comes_first_and_once() {
        let mut c = Config::default();
        for v in ["/w/Millford", "/w/Ashford", "/w/Millford"] {
            remember(&mut c, Path::new(v));
        }
        assert_eq!(known(&c), ["/w/Millford", "/w/Ashford"].map(PathBuf::from));
        assert_eq!(c.last_vault.as_deref(), Some(Path::new("/w/Millford")));
    }

    #[test]
    fn a_config_from_before_the_list_brings_its_vaults() {
        let here = std::env::temp_dir().join(format!("lw-known-{}", std::process::id()));
        std::fs::create_dir_all(&here).unwrap();
        let mut c = Config {
            last_vault: Some("/w/Millford".into()),
            ..Config::default()
        };
        for root in [here.to_str().unwrap(), "/w/deleted long ago", "/w/Millford", "."] {
            c.last_notes.insert(root.into(), "A.md".into());
        }
        assert_eq!(known(&c), [PathBuf::from("/w/Millford"), here.clone()]);
        // Once taken off it stays off, though its last note is still known.
        forget(&mut c, &here);
        assert_eq!(known(&c), [PathBuf::from("/w/Millford")]);
        let kept: Config = toml::from_str(&toml::to_string(&c).unwrap()).unwrap();
        assert_eq!(known(&kept), [PathBuf::from("/w/Millford")]);
        std::fs::remove_dir_all(here).unwrap();
    }
}
