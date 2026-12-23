//! What other plugins know of the systems: how each page stands against its code (`lorewright.code-wiki`)
//! and the open tasks about it (`lorewright.tasks`). With either plugin off, the map does without.

use std::collections::BTreeMap;

use lorewright_code_wiki_api::{self as wiki, STANDING, Stands};
use lorewright_core::Vault;
use lorewright_plugin::contract::{Problem, Seat, Use};
use lorewright_tasks_api::{FINISH, LIST, Task, Which};
use serde::{Deserialize, Serialize};

use crate::model::{System, Systems};
use lorewright_parts::count;

pub fn uses() -> Vec<Use> {
    vec![
        STANDING.used("mark the systems whose code has changed since their page was checked"),
        FINISH.used("show the open tasks about a system, and tick them off"),
    ]
}

/// The pages against their code.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Code {
    /// Nobody can say: the Code wiki plugin is off.
    #[default]
    Off,
    /// The repository can't be read, and why.
    Failed(String),
    Read {
        commit: String,
        /// By the page's path.
        pages: BTreeMap<String, Stands>,
    },
}

impl Code {
    /// This has the repository read, so in the app it is for a job.
    pub fn ask(seat: &Seat) -> Code {
        match STANDING.ask(seat, &wiki::Everything {}) {
            Ok(s) => Code::Read {
                commit: s.commit,
                pages: s.pages.into_iter().map(|p| (p.note.clone(), p)).collect(),
            },
            Err(Problem::Unavailable) => Code::Off,
            Err(Problem::Failed(why)) => Code::Failed(why),
        }
    }

    pub fn page(&self, note: &str) -> Option<&Stands> {
        match self {
            Code::Read { pages, .. } => pages.get(note),
            _ => None,
        }
    }

    /// What a page checked now is stamped with.
    pub fn commit(&self) -> Option<String> {
        match self {
            Code::Read { commit, .. } => Some(short(commit)),
            _ => None,
        }
    }
}

/// A commit's name as people write it.
pub fn short(commit: &str) -> String {
    commit.chars().take(9).collect()
}

/// The open tasks, in the board's order. None: the Task board is off.
pub fn tasks(seat: &Seat) -> Option<Vec<Task>> {
    let open = Which {
        open: true,
        ..Default::default()
    };
    match LIST.ask(seat, &open) {
        Ok(found) => Some(found.tasks),
        Err(Problem::Unavailable) => None,
        Err(Problem::Failed(why)) => {
            eprintln!("system map: the tasks couldn't be read: {why}");
            None
        }
    }
}

/// How a page stands, in a few words.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    /// It asks for work.
    pub loud: bool,
}

pub fn word(s: &Stands) -> Word {
    let (text, loud) = if !s.changed.is_empty() {
        (format!("{} changed", count(s.changed.len(), "file")), true)
    } else if s.unknown {
        ("Unknown commit".into(), true)
    } else if s.verified_at.is_empty() {
        ("Never checked".into(), true)
    } else {
        ("Up to date".into(), false)
    };
    Word { text, loud }
}

/// Everything known of one system beside its links.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fact {
    /// How it stands against its code: its own page, or else the pages that belong to it.
    pub word: Option<Word>,
    /// The open tasks about it or its pages, as places in the list they came from.
    pub tasks: Vec<usize>,
}

impl Fact {
    pub fn needs_work(&self) -> bool {
        !self.tasks.is_empty() || self.is_behind()
    }

    pub fn is_behind(&self) -> bool {
        self.word.as_ref().is_some_and(|w| w.loud)
    }
}

pub fn facts(vault: &Vault, systems: &Systems, code: &Code, tasks: &[Task]) -> Vec<Fact> {
    let of = |s: &System| {
        let mut notes = vec![s.note.as_str()];
        notes.extend(s.pages.iter().map(|&i| vault.notes[i].rel.as_str()));
        let own = code.page(&s.note).map(word);
        let pages = || notes[1..].iter().filter_map(|n| code.page(n)).map(word);
        let behind = pages().filter(|w| w.loud).count();
        let word = match own {
            Some(own) if own.loud || behind == 0 => Some(own),
            _ if behind > 0 => Some(Word {
                text: format!("{} behind", count(behind, "page")),
                loud: true,
            }),
            own => own.or_else(|| pages().next()),
        };
        let about = |t: &Task| t.about.iter().any(|a| notes.contains(&a.as_str()));
        Fact {
            word,
            tasks: (0..tasks.len()).filter(|&t| about(&tasks[t])).collect(),
        }
    };
    systems.all.iter().map(of).collect()
}
