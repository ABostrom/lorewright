//! What the pages say they cover, held against the code. The code repository is Lorewright's to read:
//! this asks it by contract (`lorewright.repo`), which gives names of files and commits.

use std::cell::RefCell;
use std::collections::BTreeMap;

use lorewright_plugin_kit::core::{Vault, note::scalar};
use lorewright_plugin_kit::plugin::contract::{Problem, Seat};
use lorewright_sync_api::{All, CHANGED, COMMIT, FILES, Named, REPOSITORY, Repository, Under};
use serde::{Deserialize, Serialize};

use crate::glob;

/// Files that count as code.
const SOURCE: &[&str] = &["h", "hpp", "cpp", "inl", "cs", "ini", "py"];

/// A page that covers code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    /// Its path, and its name.
    pub note: String,
    pub name: String,
    pub covers: Vec<String>,
    /// The commit it was last checked against; empty when it doesn't say.
    pub verified_at: String,
}

impl Page {
    pub fn covers(&self, file: &str) -> bool {
        self.covers.iter().any(|c| glob::matches(c, file))
    }
}

/// A page whose code has changed since it was checked, with the files that have.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Behind {
    pub page: Page,
    pub changed: Vec<String>,
}

/// Every page that covers code, by name.
pub fn pages(vault: &Vault) -> Vec<Page> {
    let mut all: Vec<Page> = (vault.notes.iter())
        .filter_map(|n| {
            let covers: Vec<String> = (n.values("covers").iter())
                .map(|c| scalar(c.split(" #").next().unwrap_or_default().trim()).to_string())
                .filter(|c| !c.is_empty())
                .collect();
            let page = Page {
                note: n.rel.clone(),
                name: n.stem.clone(),
                covers,
                verified_at: n.value("verified_at").unwrap_or_default().to_string(),
            };
            (!page.covers.is_empty()).then_some(page)
        })
        .collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

/// Every page covering `file`, by name.
pub fn covering<'a>(pages: &'a [Page], file: &str) -> Vec<&'a str> {
    let hits = pages.iter().filter(|p| p.covers(file));
    hits.map(|p| p.name.as_str()).collect()
}

fn is_source(file: &str) -> bool {
    let ext = file.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase());
    ext.is_some_and(|e| SOURCE.contains(&e.as_str()))
}

fn why(problem: Problem) -> String {
    match problem {
        Problem::Unavailable => "The \"Git and sync\" plugin is off, which reads the code repository.".into(),
        Problem::Failed(why) => why,
    }
}

/// The code repository. It is asked the same thing once: pages are often stamped together, and cover
/// the same folders.
pub struct Code<'a> {
    seat: Seat<'a>,
    pub repository: Repository,
    files: Known<Vec<String>>,
    changed: Known<Vec<String>>,
    commits: Known<bool>,
}

type Known<T> = RefCell<BTreeMap<String, T>>;

fn once<T: Clone>(known: &Known<T>, of: &str, ask: impl FnOnce() -> Result<T, Problem>) -> Result<T, String> {
    if let Some(answer) = known.borrow().get(of) {
        return Ok(answer.clone());
    }
    let answer = ask().map_err(why)?;
    known.borrow_mut().insert(of.into(), answer.clone());
    Ok(answer)
}

impl<'a> Code<'a> {
    /// An error when the vault documents no repository.
    pub fn of(seat: Seat<'a>) -> Result<Self, String> {
        Ok(Code {
            repository: REPOSITORY.ask(&seat, &All {}).map_err(why)?,
            seat,
            files: Known::default(),
            changed: Known::default(),
            commits: Known::default(),
        })
    }

    pub fn has(&self, commit: &str) -> Result<bool, String> {
        once(&self.commits, commit, || {
            let commit = commit.into();
            Ok(COMMIT.ask(&self.seat, &Named { commit })?.sha.is_some())
        })
    }

    pub fn files(&self, folder: &str) -> Result<Vec<String>, String> {
        once(&self.files, folder, || {
            let folder = folder.into();
            Ok(FILES.ask(&self.seat, &Under { folder })?.files)
        })
    }

    fn changed_since(&self, commit: &str) -> Result<Vec<String>, String> {
        once(&self.changed, commit, || {
            let commit = commit.into();
            Ok(CHANGED.ask(&self.seat, &Named { commit })?.files)
        })
    }

    /// The pages whose code has changed since they were checked. One that names no commit there is
    /// can't be told, and a rule of its own says so.
    pub fn behind(&self, pages: &[Page]) -> Result<Vec<Behind>, String> {
        let mut out = Vec::new();
        for page in pages.iter().filter(|p| !p.verified_at.is_empty()) {
            if !self.has(&page.verified_at)? {
                continue;
            }
            let mut changed = self.changed_since(&page.verified_at)?;
            changed.retain(|f| page.covers(f));
            if !changed.is_empty() {
                let page = page.clone();
                out.push(Behind { page, changed });
            }
        }
        Ok(out)
    }

    /// Source files under a folder that no page covers.
    pub fn uncovered(&self, pages: &[Page], folder: &str) -> Result<Vec<String>, String> {
        let mut files = self.files(folder)?;
        files.retain(|f| is_source(f) && !pages.iter().any(|p| p.covers(f)));
        Ok(files)
    }
}
