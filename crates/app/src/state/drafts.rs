//! Text typed into a note and not in its file yet.
//!
//! The typing lives here, by the note's path, and not only in the editor showing it. So nothing
//! that happens to the vault meanwhile (a command, a pull, another program, a slow plugin) can take
//! it away: a draft goes when its text is in the file, or when the user lets it go.
//!
//! A draft remembers the text it was typed over. When the file no longer says that, the two
//! are put together; when both changed the same words they [clash](Clash) and nothing is written until
//! the user picks one. Drafts that can't be written are
//! also kept on disk, so they're still there after a restart.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use lorewright_core::merge::merged;
use serde::{Deserialize, Serialize};

/// What happened to a note's file while text was being typed over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clash {
    /// It says something else now.
    Changed,
    /// It was deleted, or moved out of reach.
    Gone,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Draft {
    /// The file's text this was typed over; None when there was no file.
    pub base: Option<String>,
    pub text: String,
    /// The user has to pick a side before this can be saved.
    #[serde(skip)]
    pub clash: Option<Clash>,
    /// Why the last save didn't happen (a plugin refused it, the disk is full).
    #[serde(skip)]
    pub refused: Option<String>,
    /// The save under way, if any.
    #[serde(skip)]
    pub saving: Option<u64>,
    /// Asked to save again while one was under way.
    #[serde(skip)]
    pub again: bool,
    /// Since when another program's change has kept this from being written.
    #[serde(skip)]
    pub held_up: Option<Instant>,
    /// It will be tried again in a moment.
    #[serde(skip)]
    pub in_line: bool,
    /// The file's changes were put into this, and the editor may not show them yet.
    #[serde(skip)]
    pub unshown: bool,
}

impl Draft {
    pub fn new(base: Option<String>, text: String) -> Self {
        Draft {
            base,
            text,
            clash: None,
            refused: None,
            saving: None,
            again: false,
            held_up: None,
            in_line: false,
            unshown: false,
        }
    }

    /// Hold this against what the file says now. False when the file says the same as the typing,
    /// so there is nothing left to save.
    pub fn against(&mut self, disk: Option<&str>) -> bool {
        self.clash = match disk {
            _ if disk == Some(self.text.as_str()) => return false,
            _ if disk == self.base.as_deref() => None,
            None => Some(Clash::Gone),
            Some(_) => Some(Clash::Changed),
        };
        true
    }

    /// The file changed under the typing. Put the two together, if they changed different things: then this
    /// rests on the file as it is now. False when the user has to choose.
    pub fn joined(&mut self, disk: Option<&str>) -> bool {
        let (Some(base), Some(disk), Some(Clash::Changed)) = (&self.base, disk, self.clash) else {
            return false;
        };
        let Some(both) = merged(base, &self.text, disk) else {
            return false;
        };
        self.text = both;
        self.base = Some(disk.to_string());
        self.unshown = true;
        self.clash = None;
        self.refused = None;
        true
    }

    /// Whether it can't be written as things stand, so it has to be kept some other way.
    pub fn stuck(&self) -> bool {
        self.clash.is_some() || self.refused.is_some()
    }
}

/// Every draft, by its note's path.
pub type Drafts = BTreeMap<String, Draft>;

/// A file's text the way the editor holds it (`\n` line ends); None when there is no such file.
pub fn on_disk(path: &Path) -> std::io::Result<Option<String>> {
    match std::fs::read(path) {
        Ok(b) => Ok(Some(unix_lines(&String::from_utf8_lossy(&b)))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn unix_lines(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// Keep the stuck drafts in `file`, or remove it when there are none.
pub fn keep(file: &Path, drafts: &Drafts) -> std::io::Result<()> {
    let stuck: BTreeMap<&String, &Draft> = drafts.iter().filter(|(_, d)| d.stuck()).collect();
    if stuck.is_empty() {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let text = serde_json::to_string_pretty(&stuck).map_err(std::io::Error::other)?;
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, file)
}

/// The drafts kept in `file` when the app last closed.
pub fn kept(file: &Path) -> Drafts {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Drafts::new();
    };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        log::warn!("{} can't be read: {e}", file.display());
        // Out of the way, but not lost: the next keep would write over it.
        let _ = std::fs::rename(file, file.with_extension("json.unreadable"));
        Drafts::new()
    })
}

/// The one stretch where `old` and `new` differ: the bytes of `old` to replace, and with what.
pub fn difference<'a>(old: &str, new: &'a str) -> (std::ops::Range<usize>, &'a str) {
    let same = |a: &mut dyn Iterator<Item = char>, b: &mut dyn Iterator<Item = char>| {
        a.zip(b)
            .take_while(|(x, y)| x == y)
            .map(|(x, _)| x.len_utf8())
            .sum::<usize>()
    };
    let head = same(&mut old.chars(), &mut new.chars());
    let (a, b) = (&old[head..], &new[head..]);
    let tail = same(&mut a.chars().rev(), &mut b.chars().rev());
    (head..old.len() - tail, &b[..b.len() - tail])
}

/// Where byte `at` of a text ends up once `cut` is replaced by `len` bytes: a cursor keeps its
/// place in the words round it.
pub fn moved(at: usize, cut: &std::ops::Range<usize>, len: usize) -> usize {
    if at <= cut.start {
        at
    } else if at >= cut.end {
        at - cut.len() + len
    } else {
        cut.start + (at - cut.start).min(len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_clashes_only_when_the_file_says_something_new() {
        let mut d = Draft::new(Some("old".into()), "typed".into());
        assert!(d.against(Some("old")));
        assert_eq!(d.clash, None);
        assert!(d.against(Some("theirs")));
        assert_eq!(d.clash, Some(Clash::Changed));
        assert!(d.against(None));
        assert_eq!(d.clash, Some(Clash::Gone));
        // They took it back.
        assert!(d.against(Some("old")));
        assert_eq!(d.clash, None);
        // Someone else wrote the very same words.
        assert!(!d.against(Some("typed")));
    }

    #[test]
    fn only_stuck_drafts_are_kept() {
        let file = std::env::temp_dir().join(format!("lw-drafts-{}.json", std::process::id()));
        let mut drafts = Drafts::new();
        drafts.insert("A.md".into(), Draft::new(None, "fine".into()));
        let mut b = Draft::new(Some("old".into()), "stuck".into());
        b.against(None);
        drafts.insert("B.md".into(), b);
        keep(&file, &drafts).unwrap();
        let back = kept(&file);
        assert_eq!(back.keys().collect::<Vec<_>>(), ["B.md"]);
        assert_eq!(
            (back["B.md"].base.as_deref(), back["B.md"].text.as_str()),
            (Some("old"), "stuck")
        );
        drafts.remove("B.md");
        keep(&file, &drafts).unwrap();
        assert!(!file.exists() && kept(&file).is_empty());
    }

    #[test]
    fn the_cursor_keeps_its_place() {
        let (old, new) = ("updated: 2025\n\nThe é ends.", "updated: 2026-12\n\nThe é ends.");
        let (cut, with) = difference(old, new);
        assert_eq!((cut.clone(), with), (12..13, "6-12"));
        let at = old.find("ends").unwrap();
        assert_eq!(moved(at, &cut, with.len()), new.find("ends").unwrap());
        assert_eq!(moved(3, &cut, with.len()), 3);
        assert_eq!(difference("same", "same"), (4..4, ""));
        // A letter doubled: the head may not eat into the tail.
        assert_eq!(difference("aa", "aaa"), (2..2, "a"));
        assert_eq!(difference("é", "è"), (0..2, "è"));
    }
}
