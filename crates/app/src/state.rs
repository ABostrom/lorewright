//! The open vault, the note being edited, and the checker's findings. Every panel watches this.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gpui_kit::{Context, EventEmitter};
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
    /// Files changed underneath (undo): reload what is shown.
    Reloaded,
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
    pub problems: BTreeMap<String, Vec<(&'static str, String)>>,
    pub problem_count: usize,
    pub error: Option<String>,
    /// Every write is journalled here so it can be undone, even after a restart.
    pub journal: Option<Journal>,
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
        }
    }

    pub fn open_vault(&mut self, root: &Path, cx: &mut Context<Self>) {
        match Vault::open(root) {
            Ok(vault) => {
                let schema = Schema::load(&root.join(".types")).ok();
                self.vault = Some(vault);
                self.schema = schema;
                self.journal = Journal::for_vault(root).ok();
                self.current = None;
                self.history.clear();
                self.history_pos = 0;
                self.error = None;
                self.recheck();
                crate::config::remember_vault(root);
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
                    .push((kind, f.message));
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
        if let Some(v) = self.vault.as_mut() {
            for e in &entry.edits {
                match v.index_of(&e.rel) {
                    Some(i) if e.before.is_some() => v.reload(i)?,
                    _ => {
                        let text = e.before.clone();
                        v.put(&e.rel, text.as_deref());
                    }
                }
            }
        }
        self.recheck();
        cx.emit(LoreEvent::Reloaded);
        cx.notify();
        Ok(entry.label)
    }
}
