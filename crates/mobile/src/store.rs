//! The app's folder on the phone: `vault/` (the notes), `pictures/` (those looked at so far) and
//! `state.json`, which says what they are a copy of. `state.json` is written last, so an update cut
//! short is simply done again.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(crate) struct State {
    pub repo: String,
    pub commit: String,
    /// Seconds since 1970.
    pub updated: u64,
    /// Files kept on the phone: path to fingerprint.
    pub notes: BTreeMap<String, String>,
    /// Pictures that can be fetched: path to fingerprint.
    pub pictures: BTreeMap<String, String>,
}

/// A path that stays inside the vault's folder.
fn safe(path: &str) -> bool {
    !path.contains('\\')
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// Whether a repository's notes are its `docs/` alone, as the desktop app decides it
/// ([`lorewright_core::vault::docs_of`]).
fn notes_in_docs(files: &BTreeMap<String, String>) -> bool {
    let under = |folder: &str| files.keys().any(|p| p.starts_with(folder));
    let note_in = |docs: bool| (files.keys()).any(|p| p.ends_with(".md") && p.starts_with("docs/") == docs);
    if !under("docs/") || files.contains_key(lorewright_core::vault::WHERE_NOTES_ARE) {
        return false;
    }
    let other = lorewright_core::vault::OTHER_APP;
    let other_app_above = under(&format!("{other}/")) && !under(&format!("docs/{other}/"));
    under(".types/") || !(other_app_above || (!note_in(true) && note_in(false)))
}

impl State {
    /// What to keep of a repository's files. Notes come from `docs/` when that is where
    /// they are, and never from hidden folders.
    pub fn of(repo: &str, commit: &str, files: BTreeMap<String, String>) -> Self {
        let docs = notes_in_docs(&files);
        let hidden = |p: &str| p.split('/').any(|s| s.starts_with('.'));
        let ext = |p: &str| {
            p.rsplit_once('.')
                .map(|(_, e)| e.to_lowercase())
                .unwrap_or_default()
        };
        let mut notes = BTreeMap::new();
        let mut pictures = BTreeMap::new();
        for (path, sha) in files.into_iter().filter(|(p, _)| safe(p)) {
            let note = path.ends_with(".md") && !hidden(&path) && (!docs || path.starts_with("docs/"));
            if note || path == ".lorewright/look.toml" {
                notes.insert(path, sha);
            } else if !hidden(&path)
                && ["png", "jpg", "jpeg", "webp", "gif", "svg"].contains(&ext(&path).as_str())
            {
                pictures.insert(path, sha);
            }
        }
        State {
            repo: repo.into(),
            commit: commit.into(),
            updated: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            notes,
            pictures,
        }
    }
}

pub(crate) struct Store {
    dir: PathBuf,
}

fn problem(path: &Path, e: std::io::Error) -> String {
    format!("Can't save to the phone ({}: {e})", path.display())
}

/// Written beside and moved into place, so a file is never half there.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let part = path.with_added_extension("part");
    path.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&part, bytes))
        .and_then(|()| std::fs::rename(&part, path))
        .map_err(|e| problem(path, e))
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Store { dir }
    }

    pub fn vault(&self) -> PathBuf {
        self.dir.join("vault")
    }

    pub fn load(&self) -> Option<State> {
        serde_json::from_slice(&std::fs::read(self.dir.join("state.json")).ok()?).ok()
    }

    pub fn save(&self, state: &State) -> Result<(), String> {
        let text = serde_json::to_vec(state).map_err(|e| e.to_string())?;
        write(&self.dir.join("state.json"), &text)
    }

    pub fn has(&self, path: &str) -> bool {
        self.vault().join(path).is_file()
    }

    /// Forget the vault that is here, to make room for another.
    pub fn clear(&self) -> Result<(), String> {
        let state = self.dir.join("state.json");
        if state.exists() {
            std::fs::remove_file(&state).map_err(|e| problem(&state, e))?;
        }
        for dir in [self.vault(), self.dir.join("pictures")] {
            if dir.exists() {
                std::fs::remove_dir_all(&dir).map_err(|e| problem(&dir, e))?;
            }
        }
        Ok(())
    }

    pub fn apply(&self, changed: &[(String, Vec<u8>)], gone: &[&String]) -> Result<(), String> {
        // Removed first: a note renamed only by case is both, and some disks see one file.
        for path in gone {
            let path = self.vault().join(path);
            if path.exists() {
                std::fs::remove_file(&path).map_err(|e| problem(&path, e))?;
            }
        }
        for (path, bytes) in changed {
            write(&self.vault().join(path), bytes)?;
        }
        Ok(())
    }

    pub fn picture(&self, sha: &str) -> Option<Vec<u8>> {
        std::fs::read(self.dir.join("pictures").join(sha)).ok()
    }

    /// Keep a picture for next time. Not being able to is no reason not to show it now.
    pub fn keep_picture(&self, sha: &str, bytes: &[u8]) {
        if sha.chars().all(|c| c.is_ascii_hexdigit()) {
            let _ = write(&self.dir.join("pictures").join(sha), bytes);
        }
    }
}
