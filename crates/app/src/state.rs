//! The open vault, the note being edited, and the checker's findings. Every panel watches this.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gpui_kit::{Context, EventEmitter};
use lorewright_core::ops::Ops;
use lorewright_core::tx::TxError;
use lorewright_core::vault::Target;
use lorewright_core::{Gate, Journal, Schema, Tx, Vault};

pub enum LoreEvent {
    /// A vault was opened (or reopened): everything should rebuild.
    VaultOpened,
    /// Another note became the current one.
    NoteOpened,
    /// The current note was saved and re-read.
    NoteSaved,
    /// Files changed underneath (a command, undo, another program): reload what is shown.
    Reloaded,
    /// The content browser's query was set from elsewhere (a saved query in the Outliner).
    QueryChosen(usize),
    /// The saved queries changed.
    QueriesChanged,
}

pub struct Lore {
    pub vault: Option<Vault>,
    pub schema: Option<Schema>,
    /// Index into `vault.notes`.
    pub current: Option<usize>,
    /// Back/forward history of opened notes.
    history: Vec<usize>,
    history_pos: usize,
    /// Checker findings per note path: (kind, message).
    pub problems: BTreeMap<String, Vec<(&'static str, String, bool)>>,
    pub problem_count: usize,
    pub error: Option<String>,
    /// Every write is journalled here so it can be undone, even after a restart.
    pub journal: Option<Journal>,
    /// Text typed in the editor but not saved yet, so a command can save it first.
    pub pending: Option<(usize, String)>,
    /// Saved views, kept in the vault's `.lorewright/queries.toml`.
    pub queries: Vec<lorewright_core::views::View>,
    /// The vault's content browser settings (`.lorewright/browse.toml`).
    pub browse: lorewright_core::browse::Config,
    /// Watches the vault for edits made by other programs (the CLI, git, an AI).
    watcher: Option<crate::watch::Watch>,
    /// When we last wrote, so our own writes don't count as outside changes.
    pub last_write: std::time::Instant,
    /// The last spot clicked on the world map (fractions of the image), for making things there.
    pub map_point: Option<[f64; 2]>,
}

impl EventEmitter<LoreEvent> for Lore {}

impl Lore {
    pub fn new() -> Self {
        Lore {
            vault: None,
            schema: None,
            current: None,
            history: Vec::new(),
            history_pos: 0,
            problems: BTreeMap::new(),
            problem_count: 0,
            error: None,
            journal: None,
            pending: None,
            queries: Vec::new(),
            browse: Default::default(),
            watcher: None,
            last_write: std::time::Instant::now(),
            map_point: None,
        }
    }

    pub fn open_vault(&mut self, root: &Path, cx: &mut Context<Self>) {
        match Vault::open(root) {
            Ok(vault) => {
                let schema = Schema::load(&root.join(".types")).ok();
                self.vault = Some(vault);
                self.schema = schema;
                self.journal = Journal::for_vault(root).ok();
                self.queries = lorewright_core::views::load(root);
                self.browse = lorewright_core::browse::Config::load(root);
                self.watcher = crate::watch::Watch::start(root);
                self.current = None;
                self.history.clear();
                self.history_pos = 0;
                self.error = None;
                crate::plugins::install_check_rules(root);
                self.recheck();
                crate::config::remember_vault(root);
                crate::look::apply(&crate::look::load(root), cx);
                // Start on the vault's index or first note so the editor isn't empty.
                let start = self.vault.as_ref().and_then(|v| {
                    v.notes
                        .iter()
                        .position(|n| n.rel.eq_ignore_ascii_case("index.md"))
                        .or_else(|| (!v.notes.is_empty()).then_some(0))
                });
                cx.emit(LoreEvent::VaultOpened);
                if let Some(i) = start {
                    self.open_note(i, cx);
                }
            }
            Err(e) => {
                self.error = Some(format!("Couldn't open {}: {e}", root.display()));
            }
        }
        cx.notify();
    }

    pub fn root(&self) -> Option<PathBuf> {
        self.vault.as_ref().map(|v| v.root.clone())
    }

    pub fn recheck(&mut self) {
        self.problems.clear();
        self.problem_count = 0;
        let (Some(vault), Some(schema)) = (&self.vault, &self.schema) else {
            return;
        };
        for (kind, list) in lorewright_core::check(vault, schema) {
            for f in list {
                self.problem_count += 1;
                self.problems
                    .entry(f.rel.clone())
                    .or_default()
                    .push((kind, f.message, f.warning));
            }
        }
    }

    pub fn open_note(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.current == Some(i) {
            return;
        }
        self.history.truncate(self.history_pos);
        self.history.push(i);
        self.history_pos = self.history.len();
        self.current = Some(i);
        cx.emit(LoreEvent::NoteOpened);
        cx.notify();
    }

    /// Open a link target (`Name`, `Folder/Name`, `Name#Heading`). Returns false if it isn't a note.
    pub fn follow(&mut self, target: &str, cx: &mut Context<Self>) -> bool {
        let target = target.split(['#', '^', '|']).next().unwrap_or(target).trim();
        let Some(vault) = &self.vault else {
            return false;
        };
        match vault.resolve(target) {
            Some(Target::Note(i)) => {
                self.open_note(i, cx);
                true
            }
            _ => false,
        }
    }

    pub fn back(&mut self, cx: &mut Context<Self>) {
        if self.history_pos > 1 {
            self.history_pos -= 1;
            self.current = Some(self.history[self.history_pos - 1]);
            cx.emit(LoreEvent::NoteOpened);
            cx.notify();
        }
    }

    pub fn forward(&mut self, cx: &mut Context<Self>) {
        if self.history_pos < self.history.len() {
            self.history_pos += 1;
            self.current = Some(self.history[self.history_pos - 1]);
            cx.emit(LoreEvent::NoteOpened);
            cx.notify();
        }
    }

    pub fn path_of(&self, i: usize) -> Option<PathBuf> {
        self.vault.as_ref().map(|v| v.docs.join(&v.notes[i].rel))
    }

    /// Save note `i` through a transaction: atomic write, refused if the file changed on disk, journalled
    /// for undo. Returns a warning if the save raised the checker's error count.
    pub fn save(&mut self, i: usize, text: &str, cx: &mut Context<Self>) -> Result<Option<String>, TxError> {
        self.pending = None;
        let Some(vault) = self.vault.as_ref() else {
            return Ok(None);
        };
        let rel = vault.notes[i].rel.clone();
        let mut tx = Tx::new(vault, format!("edit {}", vault.notes[i].stem));
        tx.write(&rel, text);
        let plan = tx.plan(self.schema.as_ref());
        if plan.is_empty() {
            return Ok(None);
        }
        let done = plan.commit(Gate::Warn, self.journal.as_ref())?;
        self.last_write = std::time::Instant::now();
        if let Some(v) = self.vault.as_mut() {
            v.reload(i)?;
        }
        self.recheck();
        cx.emit(LoreEvent::NoteSaved);
        cx.notify();
        Ok((done.errors_after > done.errors_before)
            .then(|| format!("{} new problem(s)", done.errors_after - done.errors_before)))
    }

    /// Undo the newest journalled change. Returns what was undone.
    pub fn undo(&mut self, cx: &mut Context<Self>) -> Result<String, TxError> {
        let (Some(vault), Some(journal)) = (self.vault.as_ref(), self.journal.as_ref()) else {
            return Err(TxError::Nothing);
        };
        let entry = journal.undo(vault)?;
        self.last_write = std::time::Instant::now();
        let keep = self
            .current
            .map(|i| self.vault.as_ref().unwrap().notes[i].rel.clone());
        self.reload_from_disk(keep, cx);
        Ok(entry.label)
    }

    /// Re-read the whole vault (after a command or undo), keeping the note shown if it still exists.
    pub fn reload_from_disk(&mut self, keep: Option<String>, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        match Vault::open(&root) {
            Ok(v) => {
                self.current = keep
                    .and_then(|rel| v.index_of(&rel))
                    .or(self.current.filter(|&i| i < v.notes.len()));
                self.history = self.current.into_iter().collect();
                self.history_pos = self.history.len();
                self.vault = Some(v);
                if let Ok(s) = Schema::load(&root.join(".types")) {
                    self.schema = Some(s);
                }
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        self.pending = None;
        self.recheck();
        cx.emit(LoreEvent::Reloaded);
        cx.notify();
    }

    /// Run commands as one change: saves unsaved typing first, plans, checks (refuses if the
    /// vault would get worse), writes, journals, reloads. Returns a one-line summary.
    pub fn run(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        if let Some((i, text)) = self.pending.take() {
            self.save(i, &text, cx).map_err(|e| e.to_string())?;
        }
        let vault = self.vault.as_ref().ok_or("No vault open")?;
        let current_rel = self.current.map(|i| vault.notes[i].rel.clone());
        let mut ops = Ops::new(vault, self.schema.as_ref(), label);
        f(&mut ops)?;
        let keep = ops
            .created()
            .first()
            .map(|(_, rel)| rel.clone())
            .or_else(|| current_rel.map(|r| ops.follow(&r)));
        let log = std::mem::take(&mut ops.log);
        let plan = ops.plan();
        if plan.is_empty() {
            return Ok("No change".into());
        }
        let n = plan.edits.len();
        plan.commit(Gate::Block, self.journal.as_ref())
            .map_err(|e| e.to_string())?;
        self.reload_from_disk(keep, cx);
        let first = log.first().cloned().unwrap_or_else(|| label.to_string());
        Ok(if n > 1 {
            format!("{first} ({n} files)")
        } else {
            first
        })
    }

    /// Called on a timer: reload if another program changed the vault (and we didn't just write).
    pub fn poll_outside_changes(&mut self, cx: &mut Context<Self>) {
        let Some(w) = &self.watcher else { return };
        if self.last_write.elapsed() < std::time::Duration::from_millis(1500) {
            w.take();
            return;
        }
        if w.take() {
            let keep = self
                .current
                .and_then(|i| Some(self.vault.as_ref()?.notes[i].rel.clone()));
            self.reload_from_disk(keep, cx);
        }
    }

    pub fn save_queries(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = self.root()
            && let Err(e) = lorewright_core::views::save(&root, &self.queries)
        {
            log::warn!("couldn't save views: {e}");
        }
        cx.emit(LoreEvent::QueriesChanged);
        cx.notify();
    }

    pub fn choose_query(&mut self, k: usize, cx: &mut Context<Self>) {
        cx.emit(LoreEvent::QueryChosen(k));
    }
}
