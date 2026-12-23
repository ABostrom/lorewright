//! Transactions: every write to a vault goes through here.
//!
//! A [`Tx`] stages whole-file edits in memory. [`Tx::plan`] turns them into a [`Plan`]: the exact
//! edits, a diff, and what the checker says before and after. [`Plan::commit`] writes the files
//! atomically (temp file, then rename), refuses if a file changed on disk since it was read, and
//! records the edits in a [`Journal`] so they can be undone later, even from another session.
//!
//! A commit is two halves, for a caller that mustn't wait (the app's window): [`Plan::ask`] is the
//! slow one, where plugins have their say and nothing is written, and [`Ready::write`] is the quick
//! one, which runs no plugin code.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::check::check_errors;
use crate::hook::{self, HookCx};
use crate::note::Note;
use crate::note::folded;
use crate::types::Schema;
use crate::vault::Vault;

/// One file's change. `None` before means a new file; `None` after means a delete.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[non_exhaustive]
pub struct Edit {
    pub rel: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

impl Edit {
    /// `before` or `after` is None where there is no such file then.
    pub fn new(rel: impl Into<String>, before: Option<String>, after: Option<String>) -> Edit {
        Edit {
            rel: rel.into(),
            before,
            after,
        }
    }
}

/// How strictly a commit treats new checker errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Refuse if the vault would have more errors than before (commands and scripts).
    Block,
    /// Write anyway and report it (typing in the editor, where half-typed links are normal).
    Warn,
}

#[derive(Debug)]
pub enum TxError {
    /// A file changed on disk after it was read.
    Conflict(String),
    /// The checker found more errors after the change than before.
    Worse {
        before: usize,
        after: usize,
    },
    Io(std::io::Error),
    Nothing,
    /// An edit would write outside docs/.
    Outside(String),
    /// A plugin's `note.before-save` gate said no.
    Refused(hook::Refused),
}

impl std::fmt::Display for TxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TxError::Refused(r) => write!(f, "not changed: {r}"),
            TxError::Conflict(rel) => write!(f, "{rel} changed on disk since it was read; nothing written"),
            TxError::Worse { before, after } => {
                let n = after.saturating_sub(*before);
                write!(
                    f,
                    "not changed: it would add {n} checker error(s) ({before} -> {after})"
                )
            }
            TxError::Io(e) => write!(f, "{e}"),
            TxError::Nothing => write!(f, "nothing to change"),
            TxError::Outside(rel) => write!(f, "{rel} is outside the vault's notes; nothing written"),
        }
    }
}

impl TxError {
    /// Whether another program was changing the vault, so that the same change may go in a little later.
    pub fn busy(&self) -> bool {
        matches!(self, TxError::Io(e) if e.kind() == std::io::ErrorKind::WouldBlock)
    }
}

impl std::error::Error for TxError {}

impl From<std::io::Error> for TxError {
    fn from(e: std::io::Error) -> Self {
        TxError::Io(e)
    }
}

/// Staged edits against a vault. Reads see the staged text.
pub struct Tx<'a> {
    vault: &'a Vault,
    label: String,
    staged: BTreeMap<String, Option<String>>,
    /// Files as they were when first read here. The change was worked out from this text, so it is
    /// what must still be there when the change is written.
    seen: RefCell<BTreeMap<String, Option<String>>>,
}

fn read_disk(docs: &Path, rel: &str) -> Option<String> {
    std::fs::read(docs.join(rel))
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Text as the vault keeps it on disk: if the file already uses CRLF, keep CRLF.
fn match_line_ends(before: Option<&str>, after: &str) -> String {
    if before.is_some_and(|b| b.contains("\r\n")) {
        after.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        after.to_string()
    }
}

impl<'a> Tx<'a> {
    pub fn new(vault: &'a Vault, label: impl Into<String>) -> Self {
        Tx {
            vault,
            label: label.into(),
            staged: BTreeMap::new(),
            seen: RefCell::default(),
        }
    }

    /// A file's text on disk, as it was when this transaction first read it.
    fn first_read(&self, rel: &str) -> Option<String> {
        self.seen
            .borrow_mut()
            .entry(rel.to_string())
            .or_insert_with(|| self.vault.read_file(rel))
            .clone()
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// Current text of a note: staged if changed, else from disk (or as a change planned around
    /// this one leaves it: see [`Vault::read_file`]).
    pub fn read(&self, rel: &str) -> Option<String> {
        match self.staged.get(rel) {
            Some(t) => t.clone(),
            None => self.first_read(rel),
        }
    }

    pub fn write(&mut self, rel: &str, text: impl Into<String>) {
        self.staged.insert(rel.to_string(), Some(text.into()));
    }

    pub fn delete(&mut self, rel: &str) {
        self.staged.insert(rel.to_string(), None);
    }

    /// What is staged so far, to put back with [`Tx::restore`].
    pub fn staged(&self) -> BTreeMap<String, Option<String>> {
        self.staged.clone()
    }

    pub fn restore(&mut self, staged: BTreeMap<String, Option<String>>) {
        self.staged = staged;
    }

    /// Work out the edits and run the checker over the result, without writing anything.
    pub fn plan(mut self, schema: Option<&Schema>) -> Plan {
        let mut edits = Vec::new();
        let deleted = Paths::of(self.staged.iter().filter(|(_, a)| a.is_none()).map(|(r, _)| r));
        for (rel, after) in std::mem::take(&mut self.staged) {
            // Renaming `larkford` to `Larkford`: on Windows and macOS both names are one file, which
            // already holds the text. Treat the new name as new, so the write isn't dropped and
            // only the old name's delete left (which would delete the note).
            let before = if after.is_some() && deleted.has_twin_of(&rel) {
                None
            } else {
                self.first_read(&rel)
            };
            let after = after.map(|a| match_line_ends(before.as_deref(), &a));
            if before != after {
                edits.push(Edit::new(rel, before, after));
            }
        }
        let mut added = Vec::new();
        let (errors_before, errors_after) = match schema {
            Some(schema) if !edits.is_empty() => {
                let mut next = self.vault.clone();
                next.put_many(edits.iter().map(|e| (e.rel.as_str(), e.after.as_deref())));
                next.plan_files(edits.iter().map(|e| (e.rel.as_str(), e.after.as_deref())));
                let (was, now) = (check_errors(self.vault, schema), check_errors(&next, schema));
                added = crate::check::new_errors(&was, &now);
                crate::check::error_counts(&was, &now)
            }
            _ => (0, 0),
        };
        Plan {
            label: self.label,
            docs: self.vault.docs.clone(),
            edits,
            moved: Vec::new(),
            errors_before,
            errors_after,
            added,
            exact: false,
            book: None,
        }
    }
}

/// Paths, for telling whether another differs from one of them only in letter case: the same file on a
/// case-insensitive disk (Windows, macOS). Moving a folder asks it of every note in there.
struct Paths(HashMap<String, Vec<String>>);

impl Paths {
    fn of<'p>(paths: impl IntoIterator<Item = &'p String>) -> Self {
        let mut all: HashMap<String, Vec<String>> = HashMap::new();
        for p in paths {
            all.entry(folded(p)).or_default().push(p.clone());
        }
        Paths(all)
    }

    fn has_twin_of(&self, rel: &str) -> bool {
        let same = self.0.get(&folded(rel));
        same.is_some_and(|same| same.iter().any(|p| p != rel))
    }
}

/// A worked-out transaction: look at it, then commit it or drop it.
#[derive(Debug, Clone)]
pub struct Plan {
    pub label: String,
    docs: PathBuf,
    pub edits: Vec<Edit>,
    /// Notes renamed or moved by it (old path, new path), for the journal's history of names.
    pub(crate) moved: Vec<(String, String)>,
    pub errors_before: usize,
    pub errors_after: usize,
    /// The errors the checker finds after the change and not before, as lines to show: `one-way
    /// link: Edda.md: …`.
    pub added: Vec<String>,
    /// Write exactly this text: an undo puts back what was there, so no plugin rewrites it.
    exact: bool,
    /// The journal's folder for a change that is not to be in the journal itself, an undo.
    book: Option<PathBuf>,
}

/// Whether every part of a path is an ordinary name, and none is the git repository.
fn plain_path(rel: &str) -> bool {
    // On Windows a colon names a drive or a hidden stream; elsewhere notes have it in their names.
    let drive = rel.as_bytes().get(1) == Some(&b':') && rel.as_bytes()[0].is_ascii_alphabetic();
    !rel.is_empty()
        && !drive
        && !(cfg!(windows) && rel.contains(':'))
        && !rel.contains(['\\', '\0'])
        && rel.split('/').all(|p| {
            // Windows drops dots and spaces at the end, and knows `.git` as `git~1` too.
            let name = p.trim_end_matches(['.', ' ']).to_ascii_lowercase();
            !name.is_empty() && name != ".git" && !name.starts_with("git~")
        })
}

/// Whether there is a file whose name is written just so, on a disk that may not mind about case.
fn spelled(path: &Path) -> bool {
    let files = path.parent().and_then(|d| std::fs::read_dir(d).ok());
    let same = |f: std::fs::DirEntry| Some(f.file_name().as_os_str()) == path.file_name();
    files.into_iter().flatten().flatten().any(same)
}

/// Clear away the half-written files that a program left beside the note at `path`.
fn sweep(path: &Path) {
    let files = path.parent().and_then(|d| std::fs::read_dir(d).ok());
    for f in files.into_iter().flatten().flatten() {
        if f.file_name().to_string_lossy().ends_with(".lorewright-tmp") {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// Write `text` to `path` so a crash never leaves half a file, and so that a link never leads the
/// text elsewhere: the file beside it is always a new one, and the rename replaces a link at `path`.
fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    use std::hash::BuildHasher;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tries = 0;
    let (tmp, mut f) = loop {
        // A new random number each time: nobody can put something in its place beforehand.
        let n = std::hash::RandomState::new().hash_one(tries);
        // Not the note's own name with more after it, which could be longer than a disk allows.
        let tmp = path.with_file_name(format!(".{n:016x}.lorewright-tmp"));
        match std::fs::File::create_new(&tmp) {
            Ok(f) => break (tmp, f),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && tries < 8 => tries += 1,
            Err(e) => return Err(e),
        }
    };
    // The file keeps who may read it.
    if let Ok(was) = std::fs::symlink_metadata(path)
        && was.is_file()
    {
        let _ = f.set_permissions(was.permissions());
    }
    let done = (f.write_all(text.as_bytes()))
        .and_then(|()| f.sync_all())
        .and_then(|()| std::fs::rename(&tmp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }

    /// A short unified diff of every edit, for `--dry-run` and review.
    pub fn diff(&self) -> String {
        let mut out = String::new();
        for e in &self.edits {
            let a = e.before.as_deref().unwrap_or("");
            let b = e.after.as_deref().unwrap_or("");
            let d = similar::TextDiff::from_lines(a, b);
            out.push_str(
                &d.unified_diff()
                    .context_radius(1)
                    .header(&format!("a/{}", e.rel), &format!("b/{}", e.rel))
                    .to_string(),
            );
        }
        out
    }

    /// Where a note's path ends up after the renames and moves in this change.
    pub fn follow(&self, rel: &str) -> String {
        // Each move once: two notes may have swapped names.
        self.moved.iter().fold(
            rel.to_string(),
            |at, (from, to)| {
                if *from == at { to.clone() } else { at }
            },
        )
    }

    /// The first note this edits whose text wasn't as `vault` has it when the change was worked
    /// out: `vault` was read earlier, so the edits may rest on text that is gone.
    pub fn changed_since(&self, vault: &Vault) -> Option<&str> {
        self.edits
            .iter()
            .filter(|e| e.rel.ends_with(".md"))
            .find(|e| {
                let was = vault.index_of(&e.rel).map(|i| &vault.notes[i]);
                let now = e
                    .before
                    .as_ref()
                    .map(|t| Note::parse(e.rel.clone(), &t.replace("\r\n", "\n")));
                was != now.as_ref()
            })
            .map(|e| e.rel.as_str())
    }

    /// Write the edits. Refuses, writing nothing, if any file changed on disk since it was read or
    /// (with [`Gate::Block`]) if the checker would report more errors. Then plugins hear of the
    /// save (`note.saved`), and what they change is written too.
    pub fn commit(self, gate: Gate, journal: Option<&Journal>) -> Result<Committed, TxError> {
        let docs = self.docs.clone();
        let mut done = self.ask(gate)?.write(journal)?;
        done.followed = hook::after_save(&docs, &done.files, journal);
        Ok(done)
    }

    /// Ask the plugins about the edits: a gate may refuse the whole change, a pipeline may touch
    /// each note's text. Nothing is written until [`Ready::write`]. A plugin can be slow, so a
    /// window asks from the background, or with [`Plan::ask_within`].
    pub fn ask(self, gate: Gate) -> Result<Ready, TxError> {
        self.allowed(gate)?;
        self.ask_plugins()
    }

    /// [`ask`](Plan::ask), waiting for the plugins at most `limit`. If they aren't done by then the
    /// edits go ahead as they are ([`Ready::late`]), and what the plugins say later is dropped.
    pub fn ask_within(self, gate: Gate, limit: Duration) -> Result<Ready, TxError> {
        self.allowed(gate)?;
        if !hook::asked_to_save() {
            return Ok(self.ready());
        }
        let asked = self.clone();
        hook::within(limit, move || asked.ask_plugins()).unwrap_or_else(|| {
            let what = format!("took over {} ms; saved without it", limit.as_millis());
            hook::note_trouble(hook::NOTE_SAVING, "", what);
            Ok(Ready {
                late: true,
                ..self.ready()
            })
        })
    }

    fn ready(self) -> Ready {
        Ready {
            plan: self,
            unasked: None,
            late: false,
        }
    }

    /// Why [`Gate::Block`] would refuse this, with the first few new errors, one to a line. None
    /// when it adds none.
    pub fn worse(&self) -> Option<String> {
        const SHOWN: usize = 5;
        if self.errors_after <= self.errors_before {
            return None;
        }
        let mut out = TxError::Worse {
            before: self.errors_before,
            after: self.errors_after,
        }
        .to_string();
        for line in self.added.iter().take(SHOWN) {
            out.push_str(&format!("\n  {line}"));
        }
        if self.added.len() > SHOWN {
            out.push_str(&format!("\n  and {} more", self.added.len() - SHOWN));
        }
        Some(out)
    }

    /// What can be said without the plugins: there is something to write, the checker allows it,
    /// and it stays inside the vault.
    fn allowed(&self, gate: Gate) -> Result<(), TxError> {
        if self.edits.is_empty() {
            return Err(TxError::Nothing);
        }
        if gate == Gate::Block && self.errors_after > self.errors_before {
            return Err(TxError::Worse {
                before: self.errors_before,
                after: self.errors_after,
            });
        }
        for e in &self.edits {
            // Notes live under docs/; vault files such as maps/*.json are reached as `../maps/…`.
            // Nothing may go further out than the vault, be written by an absolute path, or touch
            // the git repository, whose hooks run as programs.
            let beside = if self.docs == hook::vault_root(&self.docs) {
                None
            } else {
                e.rel.strip_prefix("../")
            };
            if !plain_path(beside.unwrap_or(&e.rel)) {
                return Err(TxError::Outside(e.rel.clone()));
            }
        }
        Ok(())
    }

    fn ask_plugins(mut self) -> Result<Ready, TxError> {
        let files: Vec<String> = self.edits.iter().map(|e| e.rel.clone()).collect();
        let cx = HookCx {
            root: Some(hook::vault_root(&self.docs)),
            files: &files,
            edits: &self.edits,
            ..HookCx::new(hook::NOTE_BEFORE_SAVE)
        };
        hook::gate(&cx).map_err(TxError::Refused)?;
        if self.exact || !hook::listening(hook::NOTE_SAVING) {
            return Ok(self.ready());
        }
        let unasked = self.edits.clone();
        for e in &mut self.edits {
            let Some(after) = e.after.take() else { continue };
            let one = [e.rel.clone()];
            let cx = HookCx {
                root: Some(hook::vault_root(&self.docs)),
                files: &one,
                ..HookCx::new(hook::NOTE_SAVING)
            };
            e.after = Some(hook::pipeline(&cx, after));
        }
        self.edits.retain(|e| e.before != e.after);
        if self.edits.is_empty() {
            return Err(TxError::Nothing);
        }
        Ok(Ready {
            unasked: Some(unasked),
            ..self.ready()
        })
    }
}

/// A change the plugins have had their say on ([`Plan::ask`]), ready to write.
#[derive(Debug)]
pub struct Ready {
    plan: Plan,
    /// The edits as they were before a pipeline touched them.
    unasked: Option<Vec<Edit>>,
    late: bool,
}

impl Ready {
    /// What will be written.
    pub fn edits(&self) -> &[Edit] {
        &self.plan.edits
    }

    /// Whether the plugins ran out of time, so the edits are as they were planned.
    pub fn late(&self) -> bool {
        self.late
    }

    /// Drop what the plugins rewrote (their refusal still stands): for text typed on since.
    pub fn as_planned(mut self) -> Self {
        if let Some(edits) = self.unasked.take() {
            self.plan.edits = edits;
        }
        self
    }

    /// See [`Plan::follow`].
    pub fn follow(&self, rel: &str) -> String {
        self.plan.follow(rel)
    }

    /// Write the edits, or nothing if any file changed on disk since it was read. Runs no plugin
    /// code: telling them of the save is the caller's to do ([`hook::follow_up`]).
    pub fn write(self, journal: Option<&Journal>) -> Result<Committed, TxError> {
        self.plan.write(journal, Duration::from_secs(2))
    }

    /// [`write`](Ready::write), waiting at most `wait` for another program that is changing the vault
    /// ([`TxError::busy`]).
    pub fn write_within(self, journal: Option<&Journal>, wait: Duration) -> Result<Committed, TxError> {
        self.plan.write(journal, wait)
    }
}

fn drop_empty_folders(docs: &Path, rel: &str) {
    let mut dir = docs.join(rel).parent().map(Path::to_path_buf);
    while let Some(d) = dir {
        if d == docs || !d.starts_with(docs) || std::fs::remove_dir(&d).is_err() {
            break;
        }
        dir = d.parent().map(Path::to_path_buf);
    }
}

/// Make the edits on disk. If one can't be made, those before it are taken back: gives the error, and
/// whether everything is as it was.
fn put_edits(docs: &Path, edits: &[Edit]) -> Result<(), (std::io::Error, bool)> {
    let put = |rel: &str, text: &Option<String>| match text {
        Some(t) => write_atomic(&docs.join(rel), t),
        None => match std::fs::remove_file(docs.join(rel)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            done => done,
        },
    };
    // New files before old ones go, so that no text is ever nowhere. But where only the case of a name
    // changes, a case-insensitive disk has one file for both, and the old name must go first.
    let written = Paths::of((edits.iter().filter(|e| e.after.is_some())).map(|e| &e.rel));
    let mut order: Vec<&Edit> = edits.iter().collect();
    order.sort_by_key(|e| match e.after {
        None if written.has_twin_of(&e.rel) => 0,
        Some(_) => 1,
        None => 2,
    });
    for (n, e) in order.iter().enumerate() {
        if let Err(err) = put(&e.rel, &e.after) {
            let mut back = true;
            for d in order[..n].iter().rev() {
                back &= put(&d.rel, &d.before).is_ok();
            }
            return Err((err, back));
        }
    }
    // A folder left with nothing in it (its notes moved or deleted) goes too, as it would in
    // any file manager's move. Only truly empty folders, and never docs/ itself.
    for e in edits.iter().filter(|e| e.after.is_none()) {
        drop_empty_folders(docs, &e.rel);
    }
    Ok(())
}

impl Plan {
    fn write(self, journal: Option<&Journal>, wait: Duration) -> Result<Committed, TxError> {
        let _writing = writing();
        let book = journal.map(|j| j.dir.clone()).or_else(|| self.book.clone());
        let book = book.map(|dir| Journal { dir });
        let held = book.as_ref().map(|b| b.lock_file(wait));
        let _held = held.transpose()?;
        if let Some(book) = &book {
            book.take_back(&self.docs)?;
        }
        let deleted = Paths::of(self.edits.iter().filter(|e| e.after.is_none()).map(|e| &e.rel));
        for e in &self.edits {
            // A case-only rename's new name reads as the old file on a case-insensitive disk;
            // the old name's own check covers it.
            let twin = e.before.is_none() && deleted.has_twin_of(&e.rel);
            if !twin && read_disk(&self.docs, &e.rel) != e.before {
                return Err(TxError::Conflict(e.rel.clone()));
            }
        }
        // Kept whole before a note is touched, so that a change cut short can be taken back. One file is
        // written in one go, and needs no such care.
        if let Some(book) = &book
            && self.edits.len() > 1
        {
            book.begin(&self.label, &self.edits, &self.moved)?;
        }
        if let Err((err, back)) = put_edits(&self.docs, &self.edits) {
            if let Some(book) = book.filter(|_| back) {
                let _ = std::fs::remove_file(book.unfinished());
            }
            return Err(err.into());
        }
        match (journal, &book) {
            (Some(_), Some(book)) if self.edits.len() > 1 => book.finish()?,
            (Some(j), _) => j.record(&self.label, &self.edits, &self.moved)?,
            (None, Some(book)) if self.edits.len() > 1 => std::fs::remove_file(book.unfinished())?,
            _ => {}
        }
        Ok(Committed {
            label: self.label,
            files: self.edits.into_iter().map(|e| e.rel).collect(),
            errors_before: self.errors_before,
            errors_after: self.errors_after,
            followed: Vec::new(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct Committed {
    pub label: String,
    pub files: Vec<String>,
    pub errors_before: usize,
    pub errors_after: usize,
    /// Files changed afterwards by plugins answering the save (`note.saved`), as their own
    /// undoable change.
    pub followed: Vec<String>,
}

/// A journal entry: one committed transaction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    /// Seconds since 1970.
    pub at: u64,
    pub label: String,
    pub edits: Vec<Edit>,
    /// Notes it renamed or moved (old path, new path). Entries from before this was kept have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<(String, String)>,
}

/// What one journal entry did to notes' names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NameChanges {
    /// Notes renamed: (old name, new name).
    pub renamed: Vec<(String, String)>,
    /// Names of notes deleted.
    pub deleted: Vec<String>,
}

impl Entry {
    fn name_changes(&self) -> NameChanges {
        let stem = |rel: &str| {
            let file = rel.rsplit('/').next().unwrap_or(rel);
            file.strip_suffix(".md").unwrap_or(file).to_string()
        };
        NameChanges {
            renamed: self
                .moved
                .iter()
                .map(|(from, to)| (stem(from), stem(to)))
                .filter(|(from, to)| from != to)
                .collect(),
            deleted: self
                .edits
                .iter()
                .filter(|e| e.after.is_none() && e.rel.ends_with(".md"))
                .filter(|e| !self.moved.iter().any(|(from, _)| *from == e.rel))
                .map(|e| stem(&e.rel))
                .collect(),
        }
    }
}

/// Committed transactions, newest last, one JSON file each. Lives outside the vault (the app's own
/// data folder), so the repo stays clean.
pub struct Journal {
    dir: PathBuf,
}

/// Saves to the same file within this many seconds fold into one entry, so undo after a typing
/// burst undoes the burst rather than the last 0.8 seconds of it.
const COALESCE_SECS: u64 = 120;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Whether this program holds a vault from [`Journal::lock`].
static HELD: AtomicBool = AtomicBool::new(false);

/// One change is written at a time in this program too.
fn writing() -> MutexGuard<'static, ()> {
    static WRITING: Mutex<()> = Mutex::new(());
    WRITING.lock().unwrap_or_else(|e| e.into_inner())
}

/// A vault held for a change ([`Journal::lock`]).
#[must_use]
#[derive(Debug)]
pub struct Lock {
    file: Option<std::fs::File>,
    /// What to tell the user about a change that was found unfinished.
    pub taken_back: Option<String>,
}

impl Drop for Lock {
    fn drop(&mut self) {
        // Where HELD is on, the lock that is dropped is the one that set it: no other has a file.
        if self.file.is_some() {
            HELD.store(false, Ordering::Release);
        }
    }
}

/// Before the notes at `root` are read: take back a change that a program left unfinished, unless one is
/// being written right now. Gives what to say about it.
pub fn take_back_unfinished(root: &Path) -> Option<String> {
    let journal = Journal {
        dir: Journal::dir_for(root),
    };
    if !journal.unfinished().exists() || HELD.load(Ordering::Acquire) {
        return None;
    }
    let docs = crate::vault::docs_of(root);
    let mut lock = journal.lock(&docs, Duration::ZERO).ok()?;
    lock.taken_back.take()
}

impl Journal {
    pub fn open(dir: impl Into<PathBuf>) -> std::io::Result<Self> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir)?;
        Ok(Journal { dir })
    }

    /// The journal for a vault in the user's data folder: `<data>/Lorewright/journal/<vault key>`.
    pub fn for_vault(root: &Path) -> std::io::Result<Self> {
        Journal::open(Journal::dir_for(root))
    }

    fn dir_for(root: &Path) -> PathBuf {
        let base = std::env::var_os("LOREWRIGHT_DATA")
            .map(PathBuf::from)
            .or_else(dirs::data_dir)
            .unwrap_or_else(std::env::temp_dir);
        let canon = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let name = canon
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut h: u64 = 0xcbf29ce484222325;
        for b in canon.to_string_lossy().as_bytes() {
            h = (h ^ *b as u64).wrapping_mul(0x100000001b3);
        }
        base.join("Lorewright")
            .join("journal")
            .join(format!("{name}-{h:016x}"))
    }

    /// Take the vault for a change, from reading the notes to writing them, waiting up to `wait` for a
    /// program that has it. A change another program left unfinished is taken back first, and
    /// [`Lock::taken_back`] says which. Held until dropped. A disk without file locks gives no
    /// protection, and no trouble either.
    pub fn lock(&self, docs: &Path, wait: Duration) -> Result<Lock, TxError> {
        let _writing = writing();
        let mut lock = self.lock_file(wait)?;
        lock.taken_back = self.take_back(docs)?;
        if lock.file.is_some() {
            HELD.store(true, Ordering::Release);
        }
        Ok(lock)
    }

    fn lock_file(&self, wait: Duration) -> Result<Lock, TxError> {
        use std::fs::TryLockError;
        let none = Lock {
            file: None,
            taken_back: None,
        };
        if HELD.load(Ordering::Acquire) {
            return Ok(none);
        }
        let Ok(file) = std::fs::File::create(self.dir.join("lock")) else {
            return Ok(none);
        };
        let start = std::time::Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) if start.elapsed() >= wait => {
                    let busy =
                        "another change to this vault is still being written; nothing changed, try again";
                    return Err(std::io::Error::new(std::io::ErrorKind::WouldBlock, busy).into());
                }
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(20)),
                Err(TryLockError::Error(_)) => return Ok(none),
            }
        }
        Ok(Lock {
            file: Some(file),
            taken_back: None,
        })
    }

    /// Whether another program is writing a change of several notes at this moment, so that some are new and
    /// some still old.
    pub fn being_written(&self) -> bool {
        self.unfinished().exists() && self.lock_file(Duration::ZERO).is_err()
    }

    /// Where the note that was at `rel` has been renamed or moved to since, one place after the other. Empty
    /// if something else was done to it last. Looks at the newest few hundred changes.
    pub fn moved_to(&self, rel: &str) -> Vec<String> {
        let mut moves: Vec<Entry> = Vec::new();
        for id in self.ids().into_iter().rev().take(300) {
            let entry = std::fs::read(self.path(id)).ok();
            let Some(entry) = entry.and_then(|b| serde_json::from_slice::<Entry>(&b).ok()) else {
                continue;
            };
            let from_here = entry.moved.iter().any(|(from, _)| from == rel);
            if !from_here && entry.edits.iter().any(|e| e.rel == rel) {
                break;
            }
            if !entry.moved.is_empty() {
                moves.push(entry);
            }
            if from_here {
                let mut places = vec![rel.to_string()];
                for entry in moves.iter().rev() {
                    let last = places.last();
                    if let Some((_, to)) = entry.moved.iter().find(|(from, _)| Some(from) == last) {
                        places.push(to.clone());
                    }
                }
                places.remove(0);
                return places;
            }
        }
        Vec::new()
    }

    /// Where a change is kept while it is being written.
    fn unfinished(&self) -> PathBuf {
        self.dir.join("unfinished")
    }

    fn begin(&self, label: &str, edits: &[Edit], moved: &[(String, String)]) -> std::io::Result<()> {
        let entry = Entry {
            id: self.ids().last().map_or(1, |id| id + 1),
            at: now(),
            label: label.to_string(),
            edits: edits.to_vec(),
            moved: moved.to_vec(),
        };
        let json = serde_json::to_string_pretty(&entry).map_err(std::io::Error::other)?;
        write_atomic(&self.unfinished(), &json)
    }

    /// The change begun is all written: it is the newest entry now.
    fn finish(&self) -> std::io::Result<()> {
        let id = self.ids().last().map_or(1, |id| id + 1);
        std::fs::rename(self.unfinished(), self.path(id))
    }

    /// Put the notes back as they were before a change that was cut short, if there is one. A file that
    /// was edited since is left alone. Gives what to say about it.
    fn take_back(&self, docs: &Path) -> std::io::Result<Option<String>> {
        let kept = self.unfinished();
        let Ok(json) = std::fs::read(&kept) else {
            return Ok(None);
        };
        let Ok(entry) = serde_json::from_slice::<Entry>(&json) else {
            // Nothing that can be read: put it aside, for a person to look at.
            std::fs::rename(&kept, kept.with_extension("unreadable"))?;
            return Ok(None);
        };
        let names = |gone: bool| {
            let some = entry.edits.iter().filter(|e| e.after.is_none() == gone);
            Paths::of(some.map(|e| &e.rel))
        };
        let (deleted, written) = (names(true), names(false));
        let rels: Vec<String> = entry.edits.iter().map(|e| e.rel.clone()).collect();
        let (mut back, mut edited) = (Vec::new(), Vec::new());
        for e in entry.edits {
            // Where only the case of a name changes, either name may read the one file there is: go by how
            // the disk spells it.
            let new_name = e.before.is_none() && deleted.has_twin_of(&e.rel);
            let old_name = e.after.is_none() && written.has_twin_of(&e.rel);
            let now = match new_name || old_name {
                true if !spelled(&docs.join(&e.rel)) => None,
                _ => read_disk(docs, &e.rel),
            };
            if now == e.before {
                continue;
            }
            match now == e.after {
                true => back.push(Edit::new(e.rel, e.after, e.before)),
                false => edited.push(e.rel),
            }
        }
        put_edits(docs, &back).map_err(|(e, _)| e)?;
        for rel in &rels {
            sweep(&docs.join(rel));
            drop_empty_folders(docs, rel);
        }
        std::fs::remove_file(&kept)?;
        let mut said = format!("a change was cut short and has been taken back: {}", entry.label);
        if !edited.is_empty() {
            said.push_str(&format!(
                " (edited since, so left as they are: {})",
                edited.join(", ")
            ));
        }
        Ok(Some(said))
    }

    /// Its folder, where the app also keeps what else it remembers about the vault.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, id: u64) -> PathBuf {
        self.dir.join(format!("{id:012}.json"))
    }

    /// Entries, oldest first.
    pub fn entries(&self) -> Vec<Entry> {
        (self.ids().into_iter())
            .filter_map(|id| serde_json::from_slice(&std::fs::read(self.path(id)).ok()?).ok())
            .collect()
    }

    /// The entries' numbers, oldest first.
    fn ids(&self) -> Vec<u64> {
        let mut ids: Vec<u64> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json")?.parse().ok())
            .collect();
        ids.sort();
        ids
    }

    /// The renames and deletes of notes in the journal, oldest first. Entries hold whole files, so
    /// each is read once and remembered until its file changes.
    pub fn name_changes(&self) -> Vec<NameChanges> {
        type Seen = BTreeMap<PathBuf, (Option<SystemTime>, u64, NameChanges)>;
        static SEEN: std::sync::Mutex<Seen> = std::sync::Mutex::new(BTreeMap::new());
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<(u64, NameChanges)> = Vec::new();
        for f in std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
        {
            let path = f.path();
            let id = path
                .file_name()
                .and_then(|n| n.to_str()?.strip_suffix(".json")?.parse().ok());
            let (Some(id), Ok(meta)) = (id, f.metadata()) else {
                continue;
            };
            let stamp = (meta.modified().ok(), meta.len());
            if let Some((at, len, known)) = seen.get(&path)
                && (*at, *len) == stamp
            {
                out.push((id, known.clone()));
                continue;
            }
            let Some(entry) = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Entry>(&b).ok())
            else {
                continue;
            };
            let changes = entry.name_changes();
            seen.insert(path, (stamp.0, stamp.1, changes.clone()));
            out.push((id, changes));
        }
        out.sort_by_key(|(id, _)| *id);
        out.into_iter()
            .map(|(_, c)| c)
            .filter(|c| *c != NameChanges::default())
            .collect()
    }

    pub fn last(&self) -> Option<Entry> {
        self.entries().pop()
    }

    fn record(&self, label: &str, edits: &[Edit], moved: &[(String, String)]) -> std::io::Result<()> {
        let t = now();
        if let Some(mut last) = self.last()
            && last.label == label
            && t.saturating_sub(last.at) <= COALESCE_SECS
            && last.edits.len() == 1
            && edits.len() == 1
            && last.edits[0].rel == edits[0].rel
            && last.edits[0].after == edits[0].before
        {
            last.edits[0].after = edits[0].after.clone();
            last.at = t;
            return self.save(&last);
        }
        let id = self.entries().last().map_or(1, |e| e.id + 1);
        self.save(&Entry {
            id,
            at: t,
            label: label.to_string(),
            edits: edits.to_vec(),
            moved: moved.to_vec(),
        })
    }

    fn save(&self, e: &Entry) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(e).map_err(std::io::Error::other)?;
        let path = self.path(e.id);
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(tmp, path)
    }

    /// Drop the newest entry without writing anything: for when its files have been edited
    /// since (in another app, or by hand) and undoing it would overwrite that work. Older entries
    /// stay undoable.
    pub fn forget_newest(&self) -> std::io::Result<Option<Entry>> {
        let Some(entry) = self.last() else {
            return Ok(None);
        };
        std::fs::remove_file(self.path(entry.id))?;
        Ok(Some(entry))
    }

    /// Undo the newest entry: write each file back as it was. Refuses if a file has changed since.
    pub fn undo(&self, vault: &Vault) -> Result<Entry, TxError> {
        let (entry, plan) = self.plan_undo(vault)?;
        plan.commit(Gate::Warn, None)?;
        self.undone(&entry)?;
        Ok(entry)
    }

    /// The newest entry and the change that takes it back. Once that is written (without a
    /// journal), say so with [`Journal::undone`].
    pub fn plan_undo(&self, vault: &Vault) -> Result<(Entry, Plan), TxError> {
        let entry = self.last().ok_or(TxError::Nothing)?;
        let plan = Plan {
            label: format!("undo: {}", entry.label),
            docs: vault.docs.clone(),
            edits: entry
                .edits
                .iter()
                .rev()
                .map(|e| Edit::new(e.rel.clone(), e.after.clone(), e.before.clone()))
                .collect(),
            moved: Vec::new(),
            errors_before: 0,
            errors_after: 0,
            added: Vec::new(),
            exact: true,
            book: Some(self.dir.clone()),
        };
        Ok((entry, plan))
    }

    /// Drop an entry that has been taken back.
    pub fn undone(&self, entry: &Entry) -> std::io::Result<()> {
        std::fs::remove_file(self.path(entry.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn writing_a_file_never_goes_through_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let (file, secret) = (dir.path().join("a.md"), dir.path().join("secret"));
        std::fs::write(&secret, "mine").unwrap();
        std::os::unix::fs::symlink(&secret, &file).unwrap();
        std::os::unix::fs::symlink(&secret, dir.path().join("a.md.lorewright-tmp")).unwrap();
        write_atomic(&file, "new").unwrap();
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "mine");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        assert!(!file.is_symlink());
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            3,
            "nothing is left over"
        );
    }

    fn temp_vault(name: &str) -> (PathBuf, Vault) {
        let root = std::env::temp_dir().join(format!("lw-tx-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(
            root.join("docs/A.md"),
            "---\ncomponents: [x]\n---\nSee [[B]].\r\n",
        )
        .unwrap();
        std::fs::write(root.join("docs/B.md"), "# B\n").unwrap();
        let v = Vault::open(&root).unwrap();
        (root, v)
    }

    #[cfg(unix)]
    #[test]
    fn case_only_rename_keeps_the_note() {
        // `b.md` is the same file as `B.md`, as on a Mac's disk, or by a stand-in for one.
        let (root, vault) = temp_vault("case");
        if !root.join("docs/b.md").exists() {
            std::os::unix::fs::symlink("B.md", root.join("docs/b.md")).unwrap();
        }
        let journal = Journal::open(root.join("journal")).unwrap();
        let mut tx = Tx::new(&vault, "rename");
        tx.delete("B.md");
        tx.write("b.md", "# B\n");
        let plan = tx.plan(None);
        assert_eq!(plan.edits.len(), 2, "the write must not be dropped");
        plan.commit(Gate::Warn, Some(&journal)).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("docs/b.md")).unwrap(), "# B\n");
        let vault = Vault::open(&root).unwrap();
        journal.undo(&vault).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("docs/B.md")).unwrap(), "# B\n");
    }

    #[test]
    fn forget_drops_a_step_edited_since() {
        let (root, vault) = temp_vault("forget");
        let journal = Journal::open(root.join("journal")).unwrap();
        let mut tx = Tx::new(&vault, "first");
        tx.write("C.md", "# C\n");
        tx.plan(None).commit(Gate::Warn, Some(&journal)).unwrap();
        let vault = Vault::open(&root).unwrap();
        let mut tx = Tx::new(&vault, "second");
        tx.write("B.md", "# B\nMore.\n");
        tx.plan(None).commit(Gate::Warn, Some(&journal)).unwrap();
        // Edited elsewhere: undo refuses, forget drops the step and writes nothing.
        std::fs::write(root.join("docs/B.md"), "# B\nMine.\n").unwrap();
        let vault = Vault::open(&root).unwrap();
        assert!(matches!(journal.undo(&vault), Err(TxError::Conflict(_))));
        assert_eq!(journal.forget_newest().unwrap().unwrap().label, "second");
        assert_eq!(
            std::fs::read_to_string(root.join("docs/B.md")).unwrap(),
            "# B\nMine.\n"
        );
        assert_eq!(journal.undo(&vault).unwrap().label, "first");
        assert!(!root.join("docs/C.md").exists());
    }

    #[test]
    fn a_note_with_the_longest_name_a_disk_takes_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let name = format!("{}.md", "đ".repeat(120));
        write_atomic(&dir.path().join(&name), "One").unwrap();
        write_atomic(&dir.path().join(&name), "Two").unwrap();
        let there: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().collect();
        assert_eq!(there.len(), 1);
        assert_eq!(std::fs::read_to_string(there[0].path()).unwrap(), "Two");
    }

    #[test]
    fn only_ordinary_paths_in_the_vault_are_written() {
        for good in [
            "A.md",
            "People/Edda Vey.md",
            "maps/world.json",
            ".lorewright/look.toml",
            "a.git/x.md",
        ] {
            assert!(plain_path(good), "{good}");
        }
        for bad in [
            "",
            "/etc/x",
            "a//b",
            "..",
            "../x",
            "a/../../x",
            "./x",
            "C:/x",
            "a\\b",
            ".git/hooks/pre-commit",
            "docs/.GIT/config",
            ".git./config",
            "GIT~1/config",
        ] {
            assert!(!plain_path(bad), "{bad}");
        }
        for colon in [
            "Mill: a history.md",
            "Places/Mill: a history.md",
            "Mill.md:hidden",
        ] {
            assert_eq!(plain_path(colon), !cfg!(windows), "{colon}");
        }
    }

    #[test]
    fn plan_commit_undo() {
        let (root, vault) = temp_vault("basic");
        let journal = Journal::open(root.join("journal")).unwrap();
        let mut tx = Tx::new(&vault, "edit");
        tx.write("B.md", "# B\nMore.\n");
        tx.write("C.md", "# C\n");
        let plan = tx.plan(None);
        assert_eq!(plan.edits.len(), 2);
        assert!(plan.diff().contains("+More."));
        plan.commit(Gate::Block, Some(&journal)).unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("docs/B.md")).unwrap(),
            "# B\nMore.\n"
        );
        assert!(root.join("docs/C.md").exists());

        let vault = Vault::open(&root).unwrap();
        journal.undo(&vault).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("docs/B.md")).unwrap(), "# B\n");
        assert!(!root.join("docs/C.md").exists());
        assert!(journal.entries().is_empty());
    }

    #[test]
    fn keeps_crlf_and_refuses_conflicts() {
        let (root, vault) = temp_vault("crlf");
        let mut tx = Tx::new(&vault, "edit");
        tx.write("A.md", "---\ncomponents: [x]\n---\nSee [[B]] and more.\n");
        let plan = tx.plan(None);
        assert!(plan.edits[0].after.as_deref().unwrap().contains("\r\n"));
        // Someone else edits the file before we commit.
        std::fs::write(root.join("docs/A.md"), "changed elsewhere").unwrap();
        assert!(matches!(
            plan.commit(Gate::Block, None),
            Err(TxError::Conflict(_))
        ));
        assert_eq!(
            std::fs::read_to_string(root.join("docs/A.md")).unwrap(),
            "changed elsewhere"
        );
    }

    #[test]
    fn journal_knows_renames_and_deletes_until_undone() {
        let (root, _) = temp_vault("names");
        let journal = Journal::open(root.join("journal")).unwrap();
        let run = |f: &dyn Fn(&mut crate::ops::Ops)| {
            let vault = Vault::open(&root).unwrap();
            let mut ops = crate::ops::Ops::new(&vault, None, "change");
            f(&mut ops);
            ops.plan().commit(Gate::Warn, Some(&journal)).unwrap();
        };
        run(&|ops| ops.rename("B", "C", false).unwrap());
        run(&|ops| ops.move_to("C", "Places").unwrap());
        run(&|ops| ops.delete("C").unwrap());
        let renamed = NameChanges {
            renamed: vec![("B".into(), "C".into())],
            deleted: vec![],
        };
        let deleted = NameChanges {
            renamed: vec![],
            deleted: vec!["C".into()],
        };
        assert_eq!(journal.name_changes(), [renamed.clone(), deleted]);
        journal.undo(&Vault::open(&root).unwrap()).unwrap();
        assert_eq!(journal.name_changes(), [renamed]);
    }

    #[test]
    fn typing_bursts_coalesce() {
        let (root, vault) = temp_vault("burst");
        let journal = Journal::open(root.join("journal")).unwrap();
        for text in ["# B\n1\n", "# B\n12\n", "# B\n123\n"] {
            let vault = Vault::open(&root).unwrap();
            let mut tx = Tx::new(&vault, "edit B");
            tx.write("B.md", text);
            tx.plan(None).commit(Gate::Warn, Some(&journal)).unwrap();
        }
        assert_eq!(journal.entries().len(), 1);
        journal.undo(&vault).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("docs/B.md")).unwrap(), "# B\n");
    }

    /// A change is held to the text it was worked out from, not to what is there when it is planned.
    #[test]
    fn a_note_is_found_again_by_its_renames() {
        let (root, vault) = temp_vault("moved-to");
        let journal = Journal::open(root.join("journal")).unwrap();
        let entry = |edits: &[&str], moved: &[(&str, &str)]| {
            let edit = |r: &&str| Edit::new(*r, None, Some("x\n".into()));
            let edits: Vec<Edit> = edits.iter().map(edit).collect();
            let moved: Vec<_> = moved
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect();
            // Of another file each time, so that no two fold into one.
            journal.record("x", &edits, &moved).unwrap();
        };
        entry(&["A.md", "B.md"], &[("A.md", "B.md")]);
        entry(&["C.md"], &[]);
        entry(&["B.md", "D.md"], &[("B.md", "D.md")]);
        assert_eq!(journal.moved_to("A.md"), ["B.md", "D.md"]);
        assert!(journal.moved_to("C.md").is_empty() && journal.moved_to("Z.md").is_empty());
        // Two that swapped names, each only once.
        entry(&["C.md", "D.md"], &[("C.md", "D.md"), ("D.md", "C.md")]);
        assert_eq!(journal.moved_to("A.md"), ["B.md", "D.md", "C.md"]);
        // Another note by the old name since.
        entry(&["A.md"], &[]);
        assert!(journal.moved_to("A.md").is_empty());
        assert!(!journal.being_written() && !vault.docs.join("Z.md").exists());
    }

    #[test]
    fn a_change_cut_short_is_taken_back() {
        let (root, vault) = temp_vault("cut-short");
        let docs = vault.docs.clone();
        let journal = Journal::open(root.join("journal")).unwrap();
        let before = [("A.md", "a\n"), ("B.md", "b\n"), ("C.md", "c\n")];
        let edit = |rel: &str, a: Option<&str>, b: Option<&str>| {
            Edit::new(rel, a.map(String::from), b.map(String::from))
        };
        let edits = [
            edit("A.md", Some("a\n"), None),
            edit("New/Z.md", None, Some("a\n")),
            edit("B.md", Some("b\n"), Some("b2\n")),
            edit("C.md", Some("c\n"), Some("c2\n")),
        ];
        // However far it got, and whatever was edited since.
        for done in 0..=edits.len() {
            for (rel, text) in before {
                std::fs::write(docs.join(rel), text).unwrap();
            }
            journal.begin("rename A to Z", &edits, &[]).unwrap();
            put_edits(&docs, &edits[..done]).unwrap();
            std::fs::write(docs.join("C.md"), "by hand\n").unwrap();
            let said = journal.take_back(&docs).unwrap().unwrap();
            assert!(said.contains("rename A to Z") && said.contains("C.md"), "{said}");
            assert_eq!(read_disk(&docs, "A.md").as_deref(), Some("a\n"), "{done}");
            assert_eq!(read_disk(&docs, "B.md").as_deref(), Some("b\n"), "{done}");
            assert_eq!(read_disk(&docs, "C.md").as_deref(), Some("by hand\n"));
            assert!(!docs.join("New").exists());
            assert!(journal.take_back(&docs).unwrap().is_none() && journal.entries().is_empty());
        }
        // One that is finished is an entry, to undo as any other.
        std::fs::write(docs.join("C.md"), "c\n").unwrap();
        let vault = Vault::open(&root).unwrap();
        let mut tx = Tx::new(&vault, "two");
        tx.write("B.md", "b3\n");
        tx.write("C.md", "c3\n");
        tx.plan(None).commit(Gate::Warn, Some(&journal)).unwrap();
        assert!(!journal.unfinished().exists());
        assert_eq!(journal.entries().len(), 1);
        journal.undo(&Vault::open(&root).unwrap()).unwrap();
        assert_eq!(read_disk(&docs, "C.md").as_deref(), Some("c\n"));
        assert!(!journal.unfinished().exists());
    }

    #[test]
    fn a_change_rests_on_what_it_first_read() {
        let (root, vault) = temp_vault("first-read");
        let disk = root.join("docs/B.md");
        let mut tx = Tx::new(&vault, "edit");
        let read = tx.read("B.md").unwrap();
        std::fs::write(&disk, "# B\nTyped meanwhile.\n").unwrap();
        tx.write("B.md", format!("{read}Added.\n"));
        let plan = tx.plan(None);
        assert_eq!(plan.changed_since(&vault), None);
        assert!(matches!(plan.commit(Gate::Warn, None), Err(TxError::Conflict(_))));
        assert_eq!(std::fs::read_to_string(&disk).unwrap(), "# B\nTyped meanwhile.\n");
        // Read afresh, the edit would land, but `vault` is older than the text it rests on.
        let mut tx = Tx::new(&vault, "edit");
        tx.write("B.md", "# B\n");
        assert_eq!(tx.plan(None).changed_since(&vault), Some("B.md"));
    }
}
