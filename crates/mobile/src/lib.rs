//! The phone app's engine. It keeps a copy of a vault from GitHub in one folder on the phone, and
//! answers the app's screens from that copy, so reading and searching work with no connection.
//!
//! The screens (`mobile/ui`) ask for everything through [`Phone::call`], with JSON in and out.
//! The Android shell (`mobile/src-tauri`) and the browser preview (`examples/serve.rs`) are both
//! thin wrappers over it, so what is tested in a browser is what runs on the phone.
//!
//! The copy is read-only for now: nothing here writes to GitHub.

mod github;
mod read;
mod store;

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError, RwLock};

use serde_json::{Value, json};

pub use github::GitHub;
use store::Store;

pub struct Phone {
    github: GitHub,
    store: Store,
    /// The open vault, or `None` before the first download.
    open: RwLock<Option<read::Open>>,
    /// Held while downloading, so that two updates never write at once.
    updating: Mutex<()>,
    progress: Progress,
}

/// How far a download has got, for the app to show.
#[derive(Default)]
pub(crate) struct Progress {
    pub done: AtomicUsize,
    pub total: AtomicUsize,
}

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args[key].as_str().ok_or_else(|| format!("{key} is missing"))
}

impl Phone {
    /// `dir` is the app's own folder. A vault downloaded earlier opens straight away.
    pub fn new(dir: impl Into<PathBuf>, github: GitHub) -> Self {
        let store = Store::new(dir.into());
        let open = store.load().and_then(|s| read::Open::new(&store, s).ok());
        Phone {
            github,
            store,
            open: RwLock::new(open),
            updating: Mutex::new(()),
            progress: Progress::default(),
        }
    }

    /// Everything the screens ask for, by name.
    pub fn call(&self, name: &str, args: &Value) -> Result<Value, String> {
        match name {
            "status" => Ok(self.with(|o| Ok(o.status())).unwrap_or(Value::Null)),
            "connect" => self.update(&github::repo_name(text(args, "repo")?)?),
            "update" => {
                let repo = self.with(|o| Ok(o.state.repo.clone()))?;
                self.update(&repo)
            }
            "progress" => Ok(json!({
                "done": self.progress.done.load(Ordering::Relaxed),
                "total": self.progress.total.load(Ordering::Relaxed),
            })),
            "look" => Ok(json!(lorewright_site::look::css(&self.store.vault()))),
            "kinds" => self.with(|o| Ok(o.kinds())),
            "list" => self.with(|o| Ok(o.list(text(args, "kind")?))),
            "search" => self.with(|o| Ok(o.search(text(args, "query")?))),
            "note" => self.with(|o| o.note(text(args, "name")?)),
            _ => Err(format!("The app asked for something unknown: {name}")),
        }
    }

    /// A picture by file name. Pictures are fetched the first time they are looked at, then kept.
    pub fn image(&self, name: &str) -> Result<Vec<u8>, String> {
        let (repo, commit, path, sha) = self.with(|o| {
            let (path, sha) = o
                .picture(name)
                .ok_or_else(|| format!("{name} isn't in this vault"))?;
            Ok((
                o.state.repo.clone(),
                o.state.commit.clone(),
                path.to_string(),
                sha.to_string(),
            ))
        })?;
        if let Some(bytes) = self.store.picture(&sha) {
            return Ok(bytes);
        }
        let bytes = self.github.file(&repo, &commit, &path)?;
        self.store.keep_picture(&sha, &bytes);
        Ok(bytes)
    }

    fn with<T>(&self, f: impl FnOnce(&read::Open) -> Result<T, String>) -> Result<T, String> {
        let open = self.open.read().unwrap_or_else(PoisonError::into_inner);
        f(open.as_ref().ok_or("No vault is open yet")?)
    }

    /// Bring the copy up to date with `repo`. All downloading happens before anything on the phone
    /// changes, so losing the connection halfway leaves the vault as it was.
    fn update(&self, repo: &str) -> Result<Value, String> {
        let Ok(_one) = self.updating.try_lock() else {
            return Err("An update is already running".into());
        };
        self.progress.done.store(0, Ordering::Relaxed);
        self.progress.total.store(0, Ordering::Relaxed);
        let old = self.store.load().filter(|s| s.repo.eq_ignore_ascii_case(repo));
        let commit = self.github.newest(repo)?;
        if old.as_ref().is_some_and(|o| o.commit == commit) {
            return Ok(json!({ "changed": 0, "removed": 0 }));
        }
        let files = self.github.files(repo, &commit)?;
        let new = store::State::of(repo, &commit, files);
        if !new.notes.keys().any(|p| p.ends_with(".md")) {
            return Err(format!("{repo} has no notes in it"));
        }
        let none = Default::default();
        let had = old.as_ref().map_or(&none, |o| &o.notes);
        let want: Vec<&String> = new
            .notes
            .iter()
            .filter(|(p, sha)| had.get(*p) != Some(*sha) || !self.store.has(p))
            .map(|(p, _)| p)
            .collect();
        let gone: Vec<&String> = had.keys().filter(|p| !new.notes.contains_key(*p)).collect();
        let got = self.github.many(repo, &commit, &want, &self.progress)?;

        // Readers wait only from here: writing files and opening them again.
        let mut open = self.open.write().unwrap_or_else(PoisonError::into_inner);
        if old.is_none() {
            *open = None;
            self.store.clear()?;
        }
        self.store.apply(&got, &gone)?;
        self.store.save(&new)?;
        let out = json!({ "changed": got.len(), "removed": gone.len() });
        *open = Some(read::Open::new(&self.store, new)?);
        Ok(out)
    }
}
