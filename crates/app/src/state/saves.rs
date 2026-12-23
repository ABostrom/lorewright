//! Saving what's typed. An editor hands its text over with every key ([`Lore::typed`]) and asks
//! for a save when the typing pauses ([`Lore::save`]).
//!
//! Plugins have their say on a save away from the window, for at most [`SAVE_LIMIT`]; the file
//! itself is only ever written on the window's thread, which runs no plugin code. So nothing can
//! come between a look at the typing and the write that goes with it, and a slow plugin holds up
//! neither the window nor, beyond the limit, the save.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::Context;
use lorewright_core::hook;
use lorewright_core::tx::{Ready, TxError};
use lorewright_core::{Gate, Journal, Tx, Vault};

use super::drafts::{self, Clash, Draft, Drafts, on_disk, unix_lines};
use super::{Lore, LoreEvent};
use crate::background::away;

/// The longest a save waits for plugins. After that the text is saved as it was typed.
pub const SAVE_LIMIT: Duration = Duration::from_secs(1);

/// How long a save made while typing waits for another program that is changing the vault, and how soon it
/// tries again.
const TURN: Duration = Duration::from_millis(30);
const NEXT_TURN: Duration = Duration::from_millis(250);

/// One draft on its way to its file.
struct Job {
    id: u64,
    vault: Arc<Vault>,
    rel: String,
    base: Option<String>,
    text: String,
}

/// What a save came to, before anything is written.
enum Asked {
    /// The file already says this: nothing to write.
    Same(Option<String>),
    /// The file no longer says what was typed over.
    Clash,
    Write(Ready),
    Failed(TxError),
}

impl Job {
    /// Compare with the file, and ask the plugins. Writes nothing.
    fn ask(&self, limit: Duration) -> Asked {
        let disk = match on_disk(&self.vault.docs.join(&self.rel)) {
            Ok(disk) => disk,
            Err(e) => return Asked::Failed(e.into()),
        };
        if disk.as_ref() == Some(&self.text) {
            return Asked::Same(disk);
        }
        if disk != self.base {
            return Asked::Clash;
        }
        let mut tx = Tx::new(&self.vault, format!("edit {}", name_of(&self.rel)));
        tx.write(&self.rel, self.text.as_str());
        // Typing never blocks a save (Gate::Warn), so the plan skips its before-and-after check:
        // the last check is the "before", and the one that follows the write is the "after".
        let plan = tx.plan(None);
        if plan
            .edits
            .iter()
            .any(|e| e.before.as_deref().map(unix_lines) != self.base)
        {
            return Asked::Clash;
        }
        match plan.ask_within(Gate::Warn, limit) {
            Ok(ready) => Asked::Write(ready),
            // The plugins turned it into what is there already.
            Err(TxError::Nothing) => Asked::Same(disk),
            Err(e) => Asked::Failed(e),
        }
    }
}

/// `R/Places/Ashford.md` -> `Ashford`.
pub fn name_of(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel).trim_end_matches(".md")
}

impl Lore {
    /// Every note with typing that isn't in its file yet.
    pub fn drafts(&self) -> &Drafts {
        &self.drafts
    }

    /// The notes whose typing clashes with their file, for the user to settle.
    pub fn clashes(&self) -> impl Iterator<Item = &str> {
        self.drafts
            .iter()
            .filter(|(_, d)| d.clash.is_some())
            .map(|(rel, _)| rel.as_str())
    }

    /// The text of the note at `rel` is now `text`, typed over `base`.
    pub fn typed(&mut self, rel: &str, base: &Option<String>, text: String) {
        let Some(d) = self.drafts.get_mut(rel) else {
            if base.as_ref() != Some(&text) {
                self.drafts.insert(rel.into(), Draft::new(base.clone(), text));
            }
            return;
        };
        d.text = text;
        if *base == d.base {
            d.unshown = false;
        } else if d.unshown {
            // The editor hasn't shown yet what was put in from the file, so its text lacks that: the next
            // save puts it in again.
            d.base = base.clone();
        }
        // Back to what the file says: nothing to save after all.
        if d.saving.is_none() && d.clash.is_none() && d.base.as_ref() == Some(&d.text) {
            self.drafts.remove(rel);
            self.keep_drafts();
        }
    }

    /// Save the typing in the note at `rel`: an atomic write, journalled for undo. It is refused
    /// if the file changed on disk since the typing began ([`drafts::Clash`]).
    /// [`LoreEvent::NoteSaved`] or [`LoreEvent::NotSaved`] says how it went; the vault is
    /// checked afterwards in the background, and [`LoreEvent::Checked`] says whether the save
    /// added problems.
    pub fn save(&mut self, rel: &str, cx: &mut Context<Self>) {
        match self.drafts.get_mut(rel) {
            None => return,
            // Nothing is written until it's settled; what's typed on meanwhile is kept.
            Some(d) if d.clash.is_some() => return self.keep_drafts(),
            Some(d) if d.in_line => return,
            Some(d) if d.saving.is_some() => {
                d.again = true;
                return;
            }
            Some(_) => {}
        }
        // With no plugin to wait for, there is nothing to go to the background for.
        if !hook::asked_to_save() {
            return self.save_now(rel, SAVE_LIMIT, TURN, cx);
        }
        let Some(job) = self.job(rel) else { return };
        cx.spawn(async move |this, cx| {
            let (id, rel, text) = (job.id, job.rel.clone(), job.text.clone());
            let asked = away(move || job.ask(SAVE_LIMIT)).await;
            let asked =
                asked.unwrap_or_else(|| Asked::Failed(TxError::Io(std::io::Error::other("it stopped"))));
            let _ = this.update(cx, |l, cx| l.asked(id, &rel, &text, asked, TURN, cx));
        })
        .detach();
    }

    /// Start saving everything typed.
    pub fn save_all(&mut self, cx: &mut Context<Self>) {
        for rel in self.drafts.keys().cloned().collect::<Vec<_>>() {
            self.save(&rel, cx);
        }
    }

    /// Save everything typed before going on, holding the window for at most [`SAVE_LIMIT`]: for a
    /// change made on the spot, another vault, or the app closing. A save under way is overtaken.
    pub fn finish_saves(&mut self, cx: &mut Context<Self>) {
        let until = Instant::now() + SAVE_LIMIT;
        for rel in self.drafts.keys().cloned().collect::<Vec<_>>() {
            if self.drafts.get(&rel).is_some_and(|d| d.clash.is_none()) {
                let left = until.saturating_duration_since(Instant::now());
                self.save_now(&rel, left, left, cx);
            }
        }
        self.keep_drafts();
    }

    /// The app is closing, or this vault is: [`Lore::finish_saves`], and let plugins answer the last saves in what
    /// is left of the same limit.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        let until = Instant::now() + SAVE_LIMIT;
        self.finish_saves(cx);
        let mut files = std::mem::take(&mut self.unanswered);
        if let Some((asked, _)) = self.answering.take() {
            files.extend(asked);
        }
        let Some(docs) = self.vault.as_ref().map(|v| v.docs.clone()) else {
            return;
        };
        if files.is_empty() || !hook::listening(hook::NOTE_SAVED) {
            return;
        }
        let files: Vec<String> = files.into_iter().collect();
        let left = until.saturating_duration_since(Instant::now());
        if let Some(Some(change)) = hook::within(left, move || hook::follow_up(&docs, &files))
            && let Err(e) = change.write(self.journal.as_ref())
        {
            hook::follow_up_failed(&e);
        }
    }

    fn save_now(&mut self, rel: &str, limit: Duration, turn: Duration, cx: &mut Context<Self>) {
        if let Some(job) = self.job(rel) {
            let asked = job.ask(limit);
            self.asked(job.id, rel, &job.text, asked, turn, cx);
        }
    }

    fn job(&mut self, rel: &str) -> Option<Job> {
        let vault = self.vault.clone()?;
        let d = self.drafts.get_mut(rel)?;
        self.saves += 1;
        d.saving = Some(self.saves);
        d.again = false;
        Some(Job {
            id: self.saves,
            vault,
            rel: rel.to_string(),
            base: d.base.clone(),
            text: d.text.clone(),
        })
    }

    /// The plugins have been asked about save `id`, of `text`: write it. The draft goes once its
    /// text is in the file; what was typed meanwhile stays, over the text just written. While another
    /// program changes the vault it is held up, for `turn` here and then by trying again.
    fn asked(
        &mut self,
        id: u64,
        rel: &str,
        text: &str,
        asked: Asked,
        turn: Duration,
        cx: &mut Context<Self>,
    ) {
        // Overtaken by a later save, or its note was let go of.
        let Some(d) = self.drafts.get_mut(rel).filter(|d| d.saving == Some(id)) else {
            return self.tell_waiting();
        };
        d.saving = None;
        let again = std::mem::take(&mut d.again);
        let more = d.text != text;
        let mut late = false;
        let wrote = match asked {
            Asked::Same(disk) => Ok((disk, None)),
            Asked::Clash => Err(None),
            Asked::Failed(e) => Err(Some(e)),
            Asked::Write(ready) => {
                late = ready.late();
                // A rewrite of text that has moved on is dropped; the next save asks again.
                let ready = if more { ready.as_planned() } else { ready };
                let now = ready
                    .edits()
                    .first()
                    .and_then(|e| e.after.as_deref())
                    .map(unix_lines);
                match ready.write_within(self.journal.as_ref(), turn) {
                    Ok(done) => Ok((now, Some(done.files))),
                    Err(TxError::Conflict(_)) => Err(None),
                    Err(e) => Err(Some(e)),
                }
            }
        };
        match wrote {
            Ok((now, files)) => {
                if more {
                    d.base = now;
                    d.refused = None;
                    d.held_up = None;
                } else {
                    self.drafts.remove(rel);
                }
                self.keep_drafts();
                if let Some(files) = files {
                    self.saved(rel, &files, cx);
                }
                cx.emit(LoreEvent::NoteSaved {
                    rel: rel.to_string(),
                    late,
                });
            }
            // The vault in memory is out of date too: read it again, which puts the two together and saves
            // that, or finds the clash.
            Err(None) => {
                self.reload_here(cx);
                let waits = |d: &Draft| d.stuck() || d.saving.is_some() || d.held_up.is_some();
                // Behind, it will be tried again when the vault is read again.
                if !self.behind
                    && let Some(d) = self.drafts.get_mut(rel).filter(|d| !waits(d))
                {
                    d.refused = Some("its file was being changed".into());
                }
                if self.drafts.get(rel).is_some_and(Draft::stuck) {
                    cx.emit(LoreEvent::NotSaved(rel.to_string()));
                }
            }
            Err(Some(e)) if e.busy() => {
                let since = *d.held_up.get_or_insert_with(Instant::now);
                let queued = std::mem::replace(&mut d.in_line, true);
                // Not worth a word unless it goes on. Then it's also kept on disk.
                if turn > TURN || since.elapsed() > SAVE_LIMIT * 2 {
                    d.refused = Some("another program is changing the vault; it will be tried again".into());
                    self.keep_drafts();
                    cx.emit(LoreEvent::NotSaved(rel.to_string()));
                }
                if !queued {
                    let rel = rel.to_string();
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(NEXT_TURN).await;
                        let _ = this.update(cx, |l, cx| {
                            if let Some(d) = l.drafts.get_mut(&rel) {
                                d.in_line = false;
                                l.save(&rel, cx);
                            }
                        });
                    })
                    .detach();
                }
                self.tell_waiting();
                return cx.notify();
            }
            Err(Some(e)) => {
                d.refused = Some(e.to_string());
                self.keep_drafts();
                cx.emit(LoreEvent::NotSaved(rel.to_string()));
            }
        }
        if again {
            self.save(rel, cx);
        }
        self.tell_waiting();
        cx.notify();
    }

    /// Let whoever waits for the saves go on, if none is under way ([`Lore::saves_done`]).
    fn tell_waiting(&mut self) {
        if self.drafts.values().all(|d| d.saving.is_none()) {
            for w in self.waiting.drain(..) {
                let _ = w.send(());
            }
        }
    }

    /// Bring the rest in line with a note just written.
    fn saved(&mut self, rel: &str, files: &[String], cx: &mut Context<Self>) {
        self.note_written(files);
        let read = self.vault.as_mut().is_some_and(|v| {
            v.index_of(rel)
                .is_some_and(|i| Arc::make_mut(v).reload(i).is_ok())
        });
        if read {
            // None while a check is under way: the saves before it already said what to compare
            // with.
            if let Some(last) = self.last_check.take() {
                self.before_saves = Some(last);
            }
            self.recheck_soon(cx);
        } else {
            // Written again after it was deleted: it's a new note to the vault.
            let keep = self.current_rel().unwrap_or_else(|| rel.to_string());
            self.reload_from_disk(Some(keep), cx);
        }
        self.tell_saved(files, cx);
    }

    /// Settle a clash: with `mine`, the typing replaces the file (undo brings the file's text
    /// back); otherwise the typing is dropped.
    pub fn settle(&mut self, rel: &str, mine: bool, cx: &mut Context<Self>) {
        let Some(path) = self.vault.as_ref().map(|v| v.docs.join(rel)) else {
            return;
        };
        if !mine {
            self.drafts.remove(rel);
            self.keep_drafts();
            return self.reload_here(cx);
        }
        let Some(d) = self.drafts.get_mut(rel) else { return };
        match on_disk(&path) {
            Ok(disk) => {
                d.base = disk;
                d.clash = None;
                d.refused = None;
                self.save(rel, cx);
            }
            Err(e) => {
                d.refused = Some(e.to_string());
                cx.emit(LoreEvent::NotSaved(rel.to_string()));
            }
        }
        cx.notify();
    }

    /// Show the note at `rel` to settle its clash, even when its file is gone.
    pub fn show_draft(&mut self, rel: &str, cx: &mut Context<Self>) {
        match self.vault.as_ref().and_then(|v| v.index_of(rel)) {
            Some(i) => self.show_note(i, cx),
            None => {
                self.current = None;
                cx.emit(LoreEvent::ShowDraft(rel.to_string()));
                cx.notify();
            }
        }
    }

    /// The vault was read again: hold every draft against its file as it is now. One whose note
    /// moved or was renamed goes with it, and what else changed in the file is put into the typing.
    pub(super) fn check_drafts(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.vault.clone() else { return };
        self.behind = false;
        let mut moved = Vec::new();
        let drafts = std::mem::take(&mut self.drafts);
        let typed_in: Vec<String> = drafts.keys().cloned().collect();
        for (rel, mut d) in drafts {
            let mut at = rel.clone();
            // Never onto a note with typing of its own (two notes can share a name).
            let to = self.where_now(&v, &rel).map(|i| &v.notes[i].rel);
            // By its name alone it may be another note, whose text has no place in this one.
            let same = v.index_of(&rel).is_some() || self.renamed(&v, &rel).is_some();
            if let Some(to) = to.filter(|to| !typed_in.contains(to)) {
                at = to.clone();
                moved.push(at.clone());
                // A save under way is for the old place, and so is the next try.
                d.saving = None;
                d.in_line = false;
            }
            match on_disk(&v.docs.join(&at)) {
                Ok(disk) if !d.against(disk.as_deref()) => {}
                Ok(disk) => {
                    // Renamed since the vault was read, or being renamed now.
                    if d.clash == Some(Clash::Gone) && self.on_its_way(&at) {
                        d.clash = None;
                        self.behind = true;
                    }
                    if same && d.joined(disk.as_deref()) {
                        d.saving = None;
                        moved.push(at.clone());
                    }
                    self.drafts.insert(at, d);
                }
                Err(e) => {
                    d.refused = Some(e.to_string());
                    self.drafts.insert(at, d);
                }
            }
        }
        self.keep_drafts();
        for rel in moved {
            self.save(&rel, cx);
        }
        cx.notify();
    }

    /// Pick up the drafts that couldn't be written when this vault was last closed.
    pub(super) fn bring_back_drafts(&mut self, cx: &mut Context<Self>) {
        self.drafts = self
            .journal
            .as_ref()
            .map(|j| drafts::kept(&kept_in(j.dir())))
            .unwrap_or_default();
        self.drafts_kept = !self.drafts.is_empty();
        self.check_drafts(cx);
        // Whatever stood in the way may be gone.
        self.save_all(cx);
    }

    /// Keep what can't be written where a restart finds it.
    fn keep_drafts(&mut self) {
        let stuck = self.drafts.values().any(Draft::stuck);
        if !stuck && !self.drafts_kept {
            return;
        }
        let Some(j) = &self.journal else { return };
        match drafts::keep(&kept_in(j.dir()), &self.drafts) {
            Ok(()) => self.drafts_kept = stuck,
            Err(e) => log::warn!("unsaved typing couldn't be kept: {e}"),
        }
    }

    /// Resolves once no save is under way.
    pub(super) fn saves_done(&mut self) -> impl Future<Output = ()> + 'static {
        let wait = self.drafts.values().any(|d| d.saving.is_some()).then(|| {
            let (tx, rx) = futures::channel::oneshot::channel();
            self.waiting.push(tx);
            rx
        });
        async move {
            if let Some(rx) = wait {
                let _ = rx.await;
            }
        }
    }

    /// Tell the plugins these files were saved (`note.saved`), in the background, and write what
    /// they make of it. One round at a time: files saved meanwhile go in the next.
    pub(super) fn tell_saved(&mut self, files: &[String], cx: &mut Context<Self>) {
        if !hook::listening(hook::NOTE_SAVED) {
            return;
        }
        self.unanswered.extend(files.iter().cloned());
        if self.answering.is_some() || self.unanswered.is_empty() {
            return;
        }
        let Some(docs) = self.vault.as_ref().map(|v| v.docs.clone()) else {
            return;
        };
        let round = std::mem::take(&mut self.unanswered);
        let files: Vec<String> = round.iter().cloned().collect();
        let job = {
            let docs = docs.clone();
            away(move || hook::follow_up(&docs, &files))
        };
        let task = cx.spawn(async move |this, cx| {
            let change = job.await.flatten();
            let _ = this.update(cx, |l, cx| {
                l.answering = None;
                if l.vault.as_ref().is_some_and(|v| v.docs == docs) {
                    if let Some(change) = change {
                        l.write_answer(change, cx);
                    }
                    l.tell_saved(&[], cx);
                }
            });
        });
        self.answering = Some((round, task));
    }

    /// Write a change plugins made in answer to a save, unless a note in it has been typed in
    /// since (that note's next save asks them again).
    fn write_answer(&mut self, change: Ready, cx: &mut Context<Self>) {
        let typed = change.edits().iter().find(|e| self.drafts.contains_key(&e.rel));
        if let Some(e) = typed {
            return hook::follow_up_failed(&format!("{} was being typed in", e.rel));
        }
        match change.write(self.journal.as_ref()) {
            Ok(done) => {
                self.note_written(&done.files);
                self.reload_here(cx);
            }
            Err(e) => hook::follow_up_failed(&e),
        }
    }
}

impl Lore {
    /// The note that was at `rel`, in `v`: still there, or where a change renamed or moved it to, or the
    /// only one of that name.
    pub fn where_now(&self, v: &Vault, rel: &str) -> Option<usize> {
        let there = v.index_of(rel).or_else(|| self.renamed(v, rel));
        there.or_else(|| find_again(v, rel))
    }

    /// Whether the note that was at `rel` was renamed or moved, or is being so right now: a vault that doesn't
    /// have it was read too early.
    pub fn on_its_way(&self, rel: &str) -> bool {
        let known = |j: &Journal| j.being_written() || !j.moved_to(rel).is_empty();
        self.journal.as_ref().is_some_and(known)
    }

    /// The vault at `root` as it is now, with the notes in use wherever they were renamed to meanwhile.
    pub(super) fn read_vault(&self, root: &Path, shown: Option<&String>) -> std::io::Result<Vault> {
        let mut v = Vault::open(root)?;
        for _ in 0..5 {
            let mut used = self.drafts.keys().chain(shown);
            if !used.any(|rel| self.where_now(&v, rel).is_none() && self.on_its_way(rel)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
            v = Vault::open(root)?;
        }
        Ok(v)
    }

    fn renamed(&self, v: &Vault, rel: &str) -> Option<usize> {
        // The vault may have been read between two renames.
        let places = self.journal.as_ref()?.moved_to(rel);
        places.iter().rev().find_map(|to| v.index_of(to))
    }
}

/// The note that was at `rel`: still there, or the only one of that name (it moved).
fn find_again(v: &Vault, rel: &str) -> Option<usize> {
    v.index_of(rel).or_else(|| {
        let mut named = (0..v.notes.len()).filter(|&i| v.notes[i].stem == name_of(rel));
        named.next().filter(|_| named.next().is_none())
    })
}

fn kept_in(dir: &Path) -> std::path::PathBuf {
    dir.join("unsaved.json")
}
