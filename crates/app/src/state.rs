//! The open vault, the note being edited, and the checker's findings. Every panel watches this.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gpui_kit::{Context, EventEmitter};
use lorewright_core::vault::Target;
use lorewright_core::{Schema, Vault};

pub enum LoreEvent {
    /// A vault was opened (or reopened): everything should rebuild.
    VaultOpened,
    /// Another note became the current one.
    NoteOpened,
    /// The current note was saved and re-read.
    NoteSaved,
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
        }
    }

    pub fn open_vault(&mut self, root: &Path, cx: &mut Context<Self>) {
        match Vault::open(root) {
            Ok(vault) => {
                let schema = Schema::load(&root.join(".types")).ok();
                self.vault = Some(vault);
                self.schema = schema;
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

    /// Write `text` (with `\n` line ends) to note `i`, keeping the file's own line ends.
    pub fn save(&mut self, i: usize, text: &str, cx: &mut Context<Self>) -> std::io::Result<()> {
        let Some(path) = self.path_of(i) else {
            return Ok(());
        };
        let crlf = std::fs::read(&path)
            .map(|b| b.windows(2).any(|w| w == b"\r\n"))
            .unwrap_or(false);
        let out = if crlf {
            text.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            text.to_string()
        };
        std::fs::write(&path, out)?;
        if let Some(v) = self.vault.as_mut() {
            v.reload(i)?;
        }
        self.recheck();
        cx.emit(LoreEvent::NoteSaved);
        cx.notify();
        Ok(())
    }
}
