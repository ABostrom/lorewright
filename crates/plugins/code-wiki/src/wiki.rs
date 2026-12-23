//! What the pages say they cover, held against the code. The code repository is Lorewright's to read:
//! this asks it by contract (`lorewright.repo`), which gives names of files and commits.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use lorewright_code_wiki_api as api;
use lorewright_core::{Vault, glob, note::scalar};
use lorewright_plugin::contract::{Problem, Seat};
use lorewright_sync_api::{All, CHANGED, COMMITS, Differs, FILES, Names, REPOSITORY, Repository, Under};
use serde::{Deserialize, Serialize};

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
        self.glob(file).is_some()
    }

    /// The first of its globs that `file` matches.
    fn glob(&self, file: &str) -> Option<&str> {
        let mut all = self.covers.iter().map(String::as_str);
        all.find(|c| glob::matches(c, file))
    }

    /// The folders its globs can match inside. One that leads out of the repository matches nothing,
    /// and git would refuse to look there.
    fn folders(&self) -> impl Iterator<Item = String> {
        let inside =
            |c: &&String| !c.starts_with('/') && !c.contains('\\') && !c.split('/').any(|s| s == "..");
        let covers = self.covers.iter().filter(inside);
        covers.map(|c| glob::base(c).to_string())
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

/// The same, as the contract answers it.
pub fn describing(pages: &[Page], file: &str) -> api::Pages {
    let hits = pages.iter().filter_map(|p| {
        Some(api::Page {
            glob: p.glob(file)?.to_string(),
            note: p.note.clone(),
            name: p.name.clone(),
        })
    });
    api::Pages {
        pages: hits.collect(),
    }
}

fn is_source(file: &str) -> bool {
    let ext = file.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase());
    ext.is_some_and(|e| SOURCE.contains(&e.as_str()))
}

fn why(problem: Problem) -> String {
    match problem {
        Problem::Unavailable => "The \"Code repository\" plugin is off, which reads the code.".into(),
        Problem::Failed(why) => why,
    }
}

/// The names asked after so far, and whether each is a commit.
#[derive(Default)]
pub struct Known(Mutex<BTreeMap<String, bool>>);

/// The code repository. Each question starts git, so it is asked few: once for every file the pages
/// could cover, once for which commits there are, and once for each of those.
pub struct Code<'a> {
    seat: Seat<'a>,
    pub repository: Repository,
    /// The files under the pages' folders, sorted ([`Code::list`]).
    listed: RefCell<Vec<String>>,
    commits: Arc<Known>,
}

impl<'a> Code<'a> {
    /// An error when the vault documents no repository.
    pub fn of(seat: Seat<'a>) -> Result<Self, String> {
        Ok(Code {
            repository: REPOSITORY.ask(&seat, &All {}).map_err(why)?,
            seat,
            listed: RefCell::default(),
            commits: Arc::default(),
        })
    }

    /// With what others in the same check have learnt, and will.
    pub fn knowing(self, commits: Arc<Known>) -> Self {
        Code { commits, ..self }
    }

    /// Which of the pages' `verified_at` are commits there are.
    pub fn commits(&self, pages: &[Page]) -> Result<BTreeSet<String>, String> {
        // Held while git answers, so that rules side by side don't both ask.
        let mut known = self.commits.0.lock().unwrap_or_else(|e| e.into_inner());
        let named = pages.iter().map(|p| &p.verified_at);
        let new: BTreeSet<&String> = named
            .filter(|c| !c.is_empty() && !known.contains_key(*c))
            .collect();
        if !new.is_empty() {
            let commits: Vec<String> = new.into_iter().cloned().collect();
            let ask = Names {
                commits: commits.clone(),
            };
            let shas = COMMITS.ask(&self.seat, &ask).map_err(why)?.shas;
            known.extend(commits.into_iter().zip(shas.iter().map(Option::is_some)));
        }
        let there = known.iter().filter(|(_, there)| **there);
        Ok(there.map(|(c, _)| c.clone()).collect())
    }

    fn files(&self, folders: Vec<String>) -> Result<Vec<String>, String> {
        let ask = Under {
            folders,
            ..Default::default()
        };
        let mut files = FILES.ask(&self.seat, &ask).map_err(why)?.files;
        files.sort();
        Ok(files)
    }

    /// Read which files there are where the pages' globs point, for [`Code::has_file`].
    pub fn list(&self, pages: &[Page]) -> Result<(), String> {
        let folders = folders_of(pages.iter());
        // No folders would mean the whole repository.
        *self.listed.borrow_mut() = match folders.is_empty() {
            true => Vec::new(),
            false => self.files(folders)?,
        };
        Ok(())
    }

    /// Whether any of the listed files matches `pattern`.
    pub fn has_file(&self, pattern: &str) -> bool {
        let files = self.listed.borrow();
        // Sorted, so those that start as the pattern does stand together.
        let base = glob::base(pattern);
        let from = files.partition_point(|f| f.as_str() < base);
        let near = files[from..].iter().take_while(|f| f.starts_with(base));
        near.into_iter().any(|f| glob::matches(pattern, f))
    }

    /// The pages whose code has changed since they were checked. One that names no commit there is
    /// can't be told, and a rule of its own says so.
    pub fn behind(&self, pages: &[Page]) -> Result<Vec<Behind>, String> {
        let mut by_commit: BTreeMap<&str, Vec<&Page>> = BTreeMap::new();
        for page in pages.iter().filter(|p| !p.verified_at.is_empty()) {
            by_commit.entry(&page.verified_at).or_default().push(page);
        }
        let there = self.commits(pages)?;
        let mut out = Vec::new();
        for (commit, pages) in by_commit {
            let folders = folders_of(pages.iter().copied());
            if folders.is_empty() || !there.contains(commit) {
                continue;
            }
            let ask = Differs {
                commit: commit.into(),
                folders,
            };
            let files = CHANGED.ask(&self.seat, &ask).map_err(why)?.files;
            for page in pages {
                let changed: Vec<String> = files.iter().filter(|f| page.covers(f)).cloned().collect();
                if !changed.is_empty() {
                    let page = page.clone();
                    out.push(Behind { page, changed });
                }
            }
        }
        out.sort_by(|a, b| a.page.name.cmp(&b.page.name));
        Ok(out)
    }

    /// How every page stands, for whoever asks by contract.
    pub fn standing(&self, pages: &[Page]) -> Result<api::Standing, String> {
        let mut behind: BTreeMap<String, Vec<String>> = (self.behind(pages)?.into_iter())
            .map(|b| (b.page.note, b.changed))
            .collect();
        let there = self.commits(pages)?;
        let stands = |p: &Page| api::Stands {
            note: p.note.clone(),
            name: p.name.clone(),
            verified_at: p.verified_at.clone(),
            unknown: !p.verified_at.is_empty() && !there.contains(&p.verified_at),
            changed: behind.remove(&p.note).unwrap_or_default(),
        };
        Ok(api::Standing {
            commit: self.repository.commit.clone(),
            pages: pages.iter().map(stands).collect(),
        })
    }

    /// Source files under these folders that no page covers.
    pub fn uncovered(&self, pages: &[Page], folders: Vec<String>) -> Result<Vec<String>, String> {
        let mut files = self.files(folders)?;
        files.retain(|f| is_source(f) && !pages.iter().any(|p| p.covers(f)));
        Ok(files)
    }
}

/// The folders the pages' globs can match inside, each once.
fn folders_of<'p>(pages: impl Iterator<Item = &'p Page>) -> Vec<String> {
    let all: BTreeSet<String> = pages.flat_map(Page::folders).collect();
    all.into_iter().collect()
}
