//! Changing notes other than by typing: the commands (new, rename, delete), plugins' actions and
//! the panels' own edits. Each is one checked, undoable change.
//!
//! [`Lore::run_later`] works a change out away from the window, on the vault as it was when it
//! started, and writes it only if the notes it touches are still as they were. [`Lore::run`] does
//! it on the spot, for a caller that needs the answer at once (a panel's edit through
//! `Host::run`); there plugins' save hooks get [`SAVE_LIMIT`] and no more.

use gpui_kit::{Context, Task};
use lorewright_core::Gate;
use lorewright_core::ops::Ops;
use lorewright_core::tx::{Ready, TxError};

use super::saves::{SAVE_LIMIT, name_of};
use super::{Lore, LoreEvent};
use crate::background::away;

/// How a change is made.
pub struct Change {
    /// What it's called, for undo and history.
    pub label: String,
    /// Whether it may add checker errors: `Gate::Warn` for one the user has been warned about.
    pub gate: Gate,
    /// Open the note it makes, if it makes one.
    pub go_to_new: bool,
}

impl Change {
    pub fn new(label: impl Into<String>) -> Self {
        Change {
            label: label.into(),
            gate: Gate::Block,
            go_to_new: true,
        }
    }
}

/// A change that was made.
#[derive(Debug)]
pub struct Made<T> {
    /// What the change itself answered.
    pub said: T,
    /// What was done, in a line.
    pub summary: String,
    /// The note it made, now open.
    pub opened: Option<usize>,
}

/// Why a change wasn't made. Nothing was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// This note (its name) changed while the change was worked out. Running it again may do.
    Changed(String),
    /// This note (its name) has typing that clashes with its file, to be settled first.
    Unsettled(String),
    /// It couldn't be done, or the checker or a plugin said no.
    Refused(String),
}

impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Stopped::Changed(name) => write!(f, "{name} changed meanwhile, so nothing was written"),
            Stopped::Unsettled(name) => {
                write!(f, "{name} has typing that isn't saved; settle that first")
            }
            Stopped::Refused(why) => f.write_str(why),
        }
    }
}

/// A change worked out and asked about, with what it takes to finish it.
struct Worked<T> {
    said: T,
    log: Vec<String>,
    /// The first note it makes.
    new: Option<String>,
    /// None when it comes to nothing.
    ready: Option<Ready>,
}

fn work_out<T>(
    mut ops: Ops,
    gate: Gate,
    f: impl FnOnce(&mut Ops) -> Result<T, String>,
) -> Result<Worked<T>, Stopped> {
    let said = f(&mut ops).map_err(Stopped::Refused)?;
    let vault = ops.vault();
    let log = std::mem::take(&mut ops.log);
    let new = ops.created().first().map(|(_, rel)| rel.clone());
    let plan = ops.plan();
    if let Some(rel) = plan.changed_since(vault) {
        return Err(Stopped::Changed(name_of(rel).to_string()));
    }
    let ready = match plan.ask_within(gate, SAVE_LIMIT) {
        Ok(ready) => Some(ready),
        Err(TxError::Nothing) => None,
        Err(e) => return Err(Stopped::Refused(e.to_string())),
    };
    Ok(Worked {
        said,
        log,
        new,
        ready,
    })
}

impl Lore {
    /// Make a change on the spot: saves unsaved typing first, plans, checks (refuses if the vault
    /// would get worse), writes, journals, reloads. Returns a one-line summary.
    pub fn run(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        self.run_gated(label, Gate::Block, f, cx)
    }

    /// `run`, choosing what happens when the change would add checker errors: `Gate::Warn` writes
    /// anyway (for a change the user has already been warned about, like deleting a linked note).
    pub fn run_gated(
        &mut self,
        label: &str,
        gate: Gate,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        self.finish_saves(cx);
        let vault = self.vault.clone().ok_or("No vault open")?;
        let schema = self.schema.clone();
        let worked = work_out(Ops::new(&vault, schema.as_deref(), label), gate, f);
        let change = Change {
            gate,
            ..Change::new(label)
        };
        let from = self.current_rel();
        self.finish(change, worked, from, cx)
            .map(|made| made.summary)
            .map_err(|e| e.to_string())
    }

    /// Make a change without holding up the window, however long `f` or a plugin takes. `f` works
    /// on the vault as it is once the typing so far is saved. If a note the change touches is
    /// typed in or changes before it's done, nothing is written ([`Stopped::Changed`]).
    pub fn run_later<T: Send + 'static>(
        &mut self,
        change: Change,
        f: impl FnOnce(&mut Ops) -> Result<T, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Result<Made<T>, Stopped>> {
        self.save_all(cx);
        let saved = self.saves_done();
        let gone = || Stopped::Refused("the vault was closed".into());
        cx.spawn(async move |this, cx| {
            saved.await;
            let (vault, schema, from) = this
                .update(cx, |l, _| {
                    Some((l.vault.clone()?, l.schema.clone(), l.current_rel()))
                })
                .ok()
                .flatten()
                .ok_or_else(gone)?;
            let root = vault.root.clone();
            let (label, gate) = (change.label.clone(), change.gate);
            let worked = away(move || work_out(Ops::new(&vault, schema.as_deref(), label), gate, f))
                .await
                .unwrap_or_else(|| Err(Stopped::Refused("it crashed".into())));
            this.update(cx, |l, cx| {
                if l.root().as_ref() != Some(&root) {
                    return Err(gone());
                }
                l.finish(change, worked, from, cx)
            })
            .map_err(|_| gone())?
        })
    }

    /// [`Lore::make`] what was worked out. When a note turns out to have changed, the vault in memory
    /// is behind the files, so read it again: the next try then works on what is there.
    fn finish<T>(
        &mut self,
        change: Change,
        worked: Result<Worked<T>, Stopped>,
        from: Option<String>,
        cx: &mut Context<Self>,
    ) -> Result<Made<T>, Stopped> {
        let made = worked.and_then(|w| self.make(change, w, from, cx));
        if matches!(made, Err(Stopped::Changed(_))) {
            self.reload_here(cx);
        }
        made
    }

    /// Write a change that has been worked out, and show what it did. `from` is the note that was
    /// open when it started.
    fn make<T>(
        &mut self,
        change: Change,
        worked: Worked<T>,
        from: Option<String>,
        cx: &mut Context<Self>,
    ) -> Result<Made<T>, Stopped> {
        let Worked {
            said,
            log,
            new,
            ready,
        } = worked;
        let Some(ready) = ready else {
            return Ok(Made {
                said,
                summary: "No change".into(),
                opened: None,
            });
        };
        for e in ready.edits() {
            if let Some(d) = self.drafts.get(&e.rel) {
                let name = name_of(&e.rel).to_string();
                return Err(match d.stuck() {
                    true => Stopped::Unsettled(name),
                    false => Stopped::Changed(name),
                });
            }
        }
        let here = self.current_rel();
        // Go to the new note only if the user is still where they were, and not typing there.
        let settled = here == from && here.as_ref().is_none_or(|r| !self.drafts.contains_key(r));
        let new = new.filter(|_| change.go_to_new && settled);
        let keep = new.clone().or_else(|| here.map(|r| ready.follow(&r)));
        let n = ready.edits().len();
        let done = ready.write(self.journal.as_ref()).map_err(|e| match e {
            TxError::Conflict(rel) => Stopped::Changed(name_of(&rel).to_string()),
            e => Stopped::Refused(e.to_string()),
        })?;
        self.note_written(&done.files);
        // Our own write: the file watcher shouldn't reload everything a second time.
        self.last_write = std::time::Instant::now();
        self.reload_from_disk(keep, cx);
        self.tell_saved(&done.files, cx);
        let first = log.into_iter().next().unwrap_or(change.label);
        Ok(Made {
            said,
            summary: if n > 1 {
                format!("{first} ({n} files)")
            } else {
                first
            },
            opened: new.and_then(|rel| self.vault.as_ref()?.index_of(&rel)),
        })
    }

    /// Undo the newest journalled change. Returns what was undone.
    pub fn undo(&mut self, cx: &mut Context<Self>) -> Result<String, TxError> {
        self.finish_saves(cx);
        let (Some(vault), Some(journal)) = (self.vault.as_ref(), self.journal.as_ref()) else {
            return Err(TxError::Nothing);
        };
        let (entry, plan) = journal.plan_undo(vault)?;
        if let Some(e) = plan.edits.iter().find(|e| self.drafts.contains_key(&e.rel)) {
            return Err(TxError::Conflict(e.rel.clone()));
        }
        let done = plan.ask_within(Gate::Warn, SAVE_LIMIT)?.write(None)?;
        journal.undone(&entry)?;
        self.note_written(&done.files);
        self.last_write = std::time::Instant::now();
        self.reload_here(cx);
        self.tell_saved(&done.files, cx);
        Ok(entry.label)
    }

    /// Say how something went, where the note in use shows its status.
    pub fn say(&mut self, what: impl Into<String>, cx: &mut Context<Self>) {
        cx.emit(LoreEvent::Said(what.into()));
    }
}
