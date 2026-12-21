//! The open vault, the note being edited, and the checker's findings. Every panel watches this.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{AppContext as _, Context, EventEmitter, Task};
use lorewright_core::ops::Ops;
use lorewright_core::tx::TxError;
use lorewright_core::vault::Target;
use lorewright_core::{Findings, Gate, Journal, Schema, Tx, Vault};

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
    /// A plugin was switched on or off for this vault.
    PluginsChanged,
    /// The user asked to see the current note (Ctrl K, search): bring the note panel to the front,
    /// even if another tab (Map, Graph) is in front of it.
    /// `line` (0-based, in the file) is where to look: a search hit.
    ShowNote { edit: bool, line: Option<usize> },
    /// A view handed a query to another view ("Show on timeline", "Show in browser"): bring
    /// that panel forward; it picks the query up with [`Lore::take_query`].
    QueryHandedTo(String),
    /// Open note `i` in a new note tab, beside the one in use.
    OpenTab(usize),
    /// The note panel in use was closed.
    TabClosed,
    /// A background check finished: the problems list is up to date. `new_problems` is how many
    /// errors the saves since the last one added.
    Checked { new_problems: usize },
}

pub struct Lore {
    /// Shared, so a check can read them in the background while the app carries on.
    pub vault: Option<Arc<Vault>>,
    pub schema: Option<Arc<Schema>>,
    /// Index into `vault.notes`.
    pub current: Option<usize>,
    /// Back/forward history of opened notes.
    history: Vec<usize>,
    history_pos: usize,
    /// Checker findings per note path: (kind, message).
    pub problems: BTreeMap<String, Vec<(&'static str, String, bool)>>,
    pub problem_count: usize,
    /// The background check under way, if any; until it ends `problems` is the last one's.
    checking: Option<Task<()>>,
    /// The notes changed since the check under way began, so it runs once more when it ends.
    check_again: bool,
    /// What the last check found, with the vault as it was then.
    last_check: Option<Arc<Findings>>,
    /// What was wrong before the saves not checked yet, to tell what they added.
    before_saves: Option<Arc<Findings>>,
    pub error: Option<String>,
    /// Every write is journalled here so it can be undone, even after a restart.
    pub journal: Option<Journal>,
    /// Text typed in the editor but not saved yet, so a command can save it first.
    pub pending: Option<(usize, String)>,
    /// Files this app has written since sync last asked (paths from the vault's root): every
    /// save, command and undo, so sync commits a rename's old and new paths together.
    written: std::collections::BTreeSet<String>,
    /// Saved views, kept in the vault's `.lorewright/queries.toml`, with the one the content
    /// browser has loaded and the last one deleted.
    pub views: lorewright_core::views::Saved,
    /// A query on its way from one view to another: (panel name, query).
    pub handoff: Option<(String, String)>,
    /// Watches the vault for edits made by other programs (the CLI, git, an AI).
    watcher: Option<crate::watch::Watch>,
    /// When we last wrote, so our own writes don't count as outside changes.
    pub last_write: std::time::Instant,
    /// Values views share with each other, by type ([`lorewright_plugin_ui::share`]): the map's
    /// last clicked point, for Generate to make a place there.
    pub shared: std::collections::HashMap<std::any::TypeId, std::rc::Rc<dyn std::any::Any>>,
    /// The note panel in use (the last one clicked or typed in), when there are several; `None`
    /// means the main one. Opening a note shows it there.
    pub active_editor: Option<gpui_kit::WeakEntity<crate::editor::NoteEditor>>,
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
            checking: None,
            check_again: false,
            last_check: None,
            before_saves: None,
            error: None,
            journal: None,
            pending: None,
            written: Default::default(),
            views: Default::default(),
            handoff: None,
            watcher: None,
            last_write: std::time::Instant::now(),
            shared: Default::default(),
            active_editor: None,
        }
    }

    pub fn open_vault(&mut self, root: &Path, cx: &mut Context<Self>) {
        match Vault::open(root) {
            Ok(vault) => {
                // Plugins first: they bring traits the schema loads, and checker rules.
                crate::plugins::install(root);
                let schema = Schema::load(&root.join(".types")).ok().map(Arc::new);
                self.vault = Some(Arc::new(vault));
                crate::look::follow_types(schema.as_deref());
                self.schema = schema;
                self.journal = Journal::for_vault(root).ok();
                self.views = lorewright_core::views::Saved::new(lorewright_core::views::load(root));
                self.watcher = crate::watch::Watch::start(root);
                self.current = None;
                self.history.clear();
                self.history_pos = 0;
                self.error = None;
                // Another vault's problems aren't this one's, nor is its check.
                self.checking = None;
                self.show_findings(&Default::default());
                self.recheck_soon(cx);
                crate::config::remember_vault(root);
                crate::look::apply(&crate::look::load(root), cx);
                // Start where the user left off, else on the vault's index or first note so the
                // editor isn't empty.
                let last = crate::config::last_note(root);
                let start = self.vault.as_ref().and_then(|v| {
                    v.notes
                        .iter()
                        .position(|n| last.as_deref() == Some(n.rel.as_str()))
                        .or_else(|| {
                            v.notes
                                .iter()
                                .position(|n| n.rel.eq_ignore_ascii_case("index.md"))
                        })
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

    /// Switch a plugin on or off for this vault (`.lorewright/plugins.toml`), and bring its checks
    /// and panels in line straight away.
    pub fn set_plugin(&mut self, id: &str, on: bool, cx: &mut Context<Self>) -> Result<(), String> {
        let root = self.root().ok_or("No vault open")?;
        let all = crate::plugins::all();
        let info = all
            .get(id)
            .ok_or_else(|| format!("no plugin called '{id}'"))?
            .info();
        let mut settings = lorewright_plugin_ui::Settings::load(&root)?;
        if on {
            // Switch on what it needs too.
            all.switch_on(&mut settings, id);
        } else {
            settings.set(&info, on);
        }
        settings.save(&root)?;
        self.plugins_changed(cx);
        Ok(())
    }

    /// After an extension was installed, updated or removed: load the extensions folder again,
    /// then let types, rules and panels follow, as a switch does.
    pub fn extensions_changed(&mut self, cx: &mut Context<Self>) {
        lorewright_extension_host::reload();
        self.plugins_changed(cx);
    }

    fn plugins_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = self.root() {
            crate::plugins::install(&root);
            self.schema = Schema::load(&root.join(".types")).ok().map(Arc::new);
            crate::look::follow_types(self.schema.as_deref());
            self.recheck_soon(cx);
        }
        cx.emit(LoreEvent::PluginsChanged);
        cx.notify();
    }

    pub fn root(&self) -> Option<PathBuf> {
        self.vault.as_ref().map(|v| v.root.clone())
    }

    /// Whether a background check is under way.
    pub fn is_checking(&self) -> bool {
        self.checking.is_some()
    }

    /// Check the vault in the background, so a big vault or a slow rule never freezes the
    /// window. The last problems stay up until the new ones are ready ([`LoreEvent::Checked`]).
    /// One check at a time: asked again meanwhile, it runs once more when it ends, on the notes as
    /// they are then.
    fn recheck_soon(&mut self, cx: &mut Context<Self>) {
        self.last_check = None;
        if self.checking.is_some() {
            self.check_again = true;
            return;
        }
        self.check_again = false;
        let (Some(vault), Some(schema)) = (self.vault.clone(), self.schema.clone()) else {
            self.before_saves = None;
            self.show_findings(&Default::default());
            return;
        };
        // The rules that go with this schema, even if a plugin is switched before it runs.
        let plugins = lorewright_core::snapshot::current();
        self.checking = Some(cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn(async move {
                    lorewright_core::snapshot::with(plugins, || lorewright_core::check(&vault, &schema))
                })
                .await;
            let _ = this.update(cx, |l, cx| l.checked(found, cx));
        }));
    }

    /// A background check ended with these findings.
    fn checked(&mut self, found: Findings, cx: &mut Context<Self>) {
        self.checking = None;
        self.show_findings(&found);
        if self.check_again {
            // Out of date already, but newer than what was up.
            self.recheck_soon(cx);
            cx.notify();
            return;
        }
        let new_problems = self.before_saves.take().map_or(0, |before| {
            let (before, after) = lorewright_core::check::error_counts(&before, &found);
            after.saturating_sub(before)
        });
        self.last_check = Some(Arc::new(found));
        cx.emit(LoreEvent::Checked { new_problems });
        cx.notify();
    }

    fn show_findings(&mut self, found: &Findings) {
        self.problems.clear();
        self.problem_count = 0;
        for (kind, list) in found {
            for f in list {
                self.problem_count += 1;
                self.problems
                    .entry(f.rel.clone())
                    .or_default()
                    .push((*kind, f.message.clone(), f.warning));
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
        self.remember_current();
        cx.emit(LoreEvent::NoteOpened);
        cx.notify();
    }

    /// Note the open note in the app's config, so the vault reopens on it.
    fn remember_current(&self) {
        if let (Some(v), Some(i)) = (self.vault.as_ref(), self.current)
            && let Some(n) = v.notes.get(i)
        {
            crate::config::remember_note(&v.root, &n.rel);
        }
    }

    /// Open note `i` and bring the note panel to the front: for "go to this note" commands.
    pub fn show_note(&mut self, i: usize, cx: &mut Context<Self>) {
        self.open_note(i, cx);
        cx.emit(LoreEvent::ShowNote {
            edit: false,
            line: None,
        });
    }

    /// `show_note`, with the editor at `line` (0-based, frontmatter included): a search hit.
    pub fn show_note_at(&mut self, i: usize, line: usize, cx: &mut Context<Self>) {
        self.open_note(i, cx);
        cx.emit(LoreEvent::ShowNote {
            edit: false,
            line: Some(line),
        });
    }

    /// `show_note`, ready to type in: for a note just made.
    pub fn edit_note(&mut self, i: usize, cx: &mut Context<Self>) {
        self.open_note(i, cx);
        cx.emit(LoreEvent::ShowNote {
            edit: true,
            line: None,
        });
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

    /// Open a link target in a new tab. Returns false if it isn't a note.
    pub fn follow_in_tab(&mut self, target: &str, cx: &mut Context<Self>) -> bool {
        let target = target.split(['#', '^', '|']).next().unwrap_or(target).trim();
        match self.vault.as_ref().and_then(|v| v.resolve(target)) {
            Some(Target::Note(i)) => {
                cx.emit(LoreEvent::OpenTab(i));
                true
            }
            _ => false,
        }
    }

    pub fn back(&mut self, cx: &mut Context<Self>) {
        if self.history_pos > 1 {
            self.history_pos -= 1;
            self.current = Some(self.history[self.history_pos - 1]);
            self.remember_current();
            cx.emit(LoreEvent::NoteOpened);
            cx.notify();
        }
    }

    pub fn forward(&mut self, cx: &mut Context<Self>) {
        if self.history_pos < self.history.len() {
            self.history_pos += 1;
            self.current = Some(self.history[self.history_pos - 1]);
            self.remember_current();
            cx.emit(LoreEvent::NoteOpened);
            cx.notify();
        }
    }

    pub fn path_of(&self, i: usize) -> Option<PathBuf> {
        self.vault.as_ref().map(|v| v.docs.join(&v.notes[i].rel))
    }

    /// Save note `i` through a transaction: atomic write, refused if the file changed on disk, journalled
    /// for undo. The vault is checked afterwards in the background; [`LoreEvent::Checked`] says
    /// whether the save added problems.
    pub fn save(&mut self, i: usize, text: &str, cx: &mut Context<Self>) -> Result<(), TxError> {
        self.pending = None;
        let Some(vault) = self.vault.as_ref() else {
            return Ok(());
        };
        let rel = vault.notes[i].rel.clone();
        let mut tx = Tx::new(vault, format!("edit {}", vault.notes[i].stem));
        tx.write(&rel, text);
        // Typing never blocks a save (Gate::Warn), so the plan skips its before-and-after check:
        // the last check is the "before", and the one that follows the write is the "after".
        let plan = tx.plan(None);
        if plan.is_empty() {
            return Ok(());
        }
        let done = plan.commit(Gate::Warn, self.journal.as_ref())?;
        self.note_written(&done.files);
        self.last_write = std::time::Instant::now();
        if let Some(v) = self.vault.as_mut() {
            Arc::make_mut(v).reload(i)?;
        }
        // None while a check is under way: the saves before it already said what to compare with.
        if let Some(last) = self.last_check.take() {
            self.before_saves = Some(last);
        }
        self.recheck_soon(cx);
        cx.emit(LoreEvent::NoteSaved);
        cx.notify();
        Ok(())
    }

    /// Undo the newest journalled change. Returns what was undone.
    pub fn undo(&mut self, cx: &mut Context<Self>) -> Result<String, TxError> {
        let (Some(vault), Some(journal)) = (self.vault.as_ref(), self.journal.as_ref()) else {
            return Err(TxError::Nothing);
        };
        let entry = journal.undo(vault)?;
        let files: Vec<String> = entry.edits.iter().map(|e| e.rel.clone()).collect();
        self.note_written(&files);
        self.last_write = std::time::Instant::now();
        let keep = self
            .current
            .map(|i| self.vault.as_ref().unwrap().notes[i].rel.clone());
        self.reload_from_disk(keep, cx);
        Ok(entry.label)
    }

    /// Remember files written through the journal (paths under docs/, or `../` beside it).
    fn note_written(&mut self, files: &[String]) {
        let Some(v) = self.vault.as_ref() else { return };
        let found: Vec<String> = files
            .iter()
            .filter_map(|f| root_rel(&v.root, &v.docs, f))
            .collect();
        self.written.extend(found);
    }

    /// The files written since this was last asked, for sync to commit (and only those).
    pub fn take_written(&mut self) -> Vec<String> {
        std::mem::take(&mut self.written).into_iter().collect()
    }

    /// The newest undo step's label, if there is one.
    pub fn newest_step(&self) -> Option<String> {
        self.journal.as_ref()?.last().map(|e| e.label)
    }

    /// Drop the newest undo step without writing (its files were edited since).
    pub fn forget_newest_step(&mut self) -> Option<String> {
        self.journal
            .as_ref()?
            .forget_newest()
            .ok()
            .flatten()
            .map(|e| e.label)
    }

    /// Re-read the whole vault (after a command or undo), keeping the note shown if it still exists.
    pub fn reload_from_disk(&mut self, keep: Option<String>, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        match Vault::open(&root) {
            Ok(v) => {
                // Back and forward survive the reload: carry the history over by path, dropping
                // notes that are gone. Indexes shift when notes come and go, so never reuse one.
                let rel_of = |i: usize| {
                    self.vault
                        .as_ref()
                        .and_then(|o| o.notes.get(i))
                        .map(|n| n.rel.clone())
                };
                let mut history = Vec::new();
                let mut pos = 0;
                for (k, &i) in self.history.iter().enumerate() {
                    if let Some(j) = rel_of(i).and_then(|r| v.index_of(&r))
                        && history.last() != Some(&j)
                    {
                        history.push(j);
                    }
                    if k + 1 == self.history_pos {
                        pos = history.len();
                    }
                }
                let here = keep
                    .and_then(|rel| v.index_of(&rel))
                    .or_else(|| pos.checked_sub(1).and_then(|p| history.get(p).copied()))
                    .or_else(|| {
                        v.notes
                            .iter()
                            .position(|n| n.rel.eq_ignore_ascii_case("index.md"))
                    });
                if let Some(h) = here
                    && (pos == 0 || history.get(pos - 1) != Some(&h))
                {
                    // A note made or renamed by the command: it becomes the newest step.
                    history.truncate(pos);
                    history.push(h);
                    pos = history.len();
                }
                self.current = here;
                self.history = history;
                self.history_pos = pos;
                self.vault = Some(Arc::new(v));
                if let Ok(s) = Schema::load(&root.join(".types")) {
                    crate::look::follow_types(Some(&s));
                    self.schema = Some(Arc::new(s));
                }
                // Views saved from the CLI or another program show up too.
                self.views.reload(lorewright_core::views::load(&root));
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        self.pending = None;
        // More than typing changed: what the check finds next isn't a save's doing.
        self.before_saves = None;
        self.recheck_soon(cx);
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
        self.run_inner(label, gate, true, f, cx)
    }

    /// `run` that stays on the current note even when the change makes a new one (a note made
    /// from the editor's selection: the editor keeps the note it was on).
    pub fn run_in_place(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        self.run_inner(label, Gate::Block, false, f, cx)
    }

    fn run_inner(
        &mut self,
        label: &str,
        gate: Gate,
        go_to_new: bool,
        f: impl FnOnce(&mut Ops) -> Result<(), String>,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        if let Some((i, text)) = self.pending.take() {
            self.save(i, &text, cx).map_err(|e| e.to_string())?;
        }
        let vault = self.vault.as_ref().ok_or("No vault open")?;
        let current_rel = self.current.map(|i| vault.notes[i].rel.clone());
        let mut ops = Ops::new(vault, self.schema.as_deref(), label);
        f(&mut ops)?;
        let keep = ops
            .created()
            .first()
            .filter(|_| go_to_new)
            .map(|(_, rel)| rel.clone())
            .or_else(|| current_rel.map(|r| ops.follow(&r)));
        let log = std::mem::take(&mut ops.log);
        let plan = ops.plan();
        if plan.is_empty() {
            return Ok("No change".into());
        }
        let n = plan.edits.len();
        let done = plan
            .commit(gate, self.journal.as_ref())
            .map_err(|e| e.to_string())?;
        self.note_written(&done.files);
        // Our own write: the file watcher shouldn't reload everything a second time.
        self.last_write = std::time::Instant::now();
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

    /// Change the saved views (`f` gets them all), then write them to the vault and tell every
    /// view.
    pub fn edit_views(&mut self, f: impl FnOnce(&mut lorewright_core::views::Saved), cx: &mut Context<Self>) {
        let before = self.views.list.clone();
        f(&mut self.views);
        if self.views.list != before
            && let Some(root) = self.root()
            && let Err(e) = lorewright_core::views::save(&root, &self.views.list)
        {
            log::warn!("couldn't save views: {e}");
        }
        self.last_write = std::time::Instant::now();
        cx.emit(LoreEvent::QueriesChanged);
        cx.notify();
    }

    /// Show `query` in the view whose panel is `panel` (the content browser is "ContentBrowser").
    pub fn hand_query(&mut self, panel: &str, query: String, cx: &mut Context<Self>) {
        self.handoff = Some((panel.to_string(), unwrap_parens(query.trim()).to_string()));
        cx.emit(LoreEvent::QueryHandedTo(panel.to_string()));
    }

    /// The query handed to `panel`, if one is waiting for it.
    pub fn take_query(&mut self, panel: &str) -> Option<String> {
        match &self.handoff {
            Some((p, _)) if p == panel => self.handoff.take().map(|(_, q)| q),
            _ => None,
        }
    }

    pub fn choose_query(&mut self, k: usize, cx: &mut Context<Self>) {
        cx.emit(LoreEvent::QueryChosen(k));
    }
}

/// `(a && b)` -> `a && b`, so a query passed back and forth doesn't gain brackets each time.
fn unwrap_parens(q: &str) -> &str {
    let mut q = q;
    while q.starts_with('(') && q.ends_with(')') {
        // Only when the first bracket closes at the very end.
        let mut depth = 0;
        let closes_at_end = q.char_indices().all(|(i, c)| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            depth > 0 || i == q.len() - 1
        });
        if !closes_at_end {
            break;
        }
        q = q[1..q.len() - 1].trim();
    }
    q
}

#[cfg(test)]
mod tests {
    #[test]
    fn unwrap_parens() {
        assert_eq!(super::unwrap_parens("((a == b))"), "a == b");
        assert_eq!(super::unwrap_parens("(a) && (b)"), "(a) && (b)");
        assert_eq!(super::unwrap_parens(""), "");
    }
}

/// A journalled path (from docs/, maybe `../maps/x.json`) as a path from the vault's root, with
/// `/` separators: `docs/A.md`, `maps/x.json`. None when it lands outside the vault.
fn root_rel(root: &std::path::Path, docs: &std::path::Path, f: &str) -> Option<String> {
    use std::path::{Component, PathBuf};
    let tidy = |p: &std::path::Path| -> PathBuf {
        let mut out = PathBuf::new();
        for c in p.components() {
            match c {
                Component::ParentDir => {
                    out.pop();
                }
                Component::CurDir => {}
                c => out.push(c),
            }
        }
        out
    };
    let full = tidy(&docs.join(f));
    let rel = full.strip_prefix(tidy(root)).ok()?;
    Some(rel.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod written_tests {
    // Not `super::*`: that brings gpui's own `test` attribute.
    use super::root_rel;
    use std::path::Path;

    #[test]
    fn journal_paths_become_vault_paths() {
        let (root, docs) = (Path::new("/v"), Path::new("/v/docs"));
        assert_eq!(root_rel(root, docs, "R/A b.md").as_deref(), Some("docs/R/A b.md"));
        assert_eq!(
            root_rel(root, docs, "../maps/renascita.json").as_deref(),
            Some("maps/renascita.json")
        );
        assert_eq!(root_rel(root, docs, "../../elsewhere.md"), None);
    }
}

#[cfg(test)]
mod check_tests {
    // Rust's own, not the one `gpui_kit::*` brings in.
    use core::prelude::v1::test;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui_kit::{AppContext as _, TestAppContext};
    use lorewright_core::check::{Cx, Finding, Rule};
    use lorewright_core::{Schema, Vault};

    use super::{Lore, LoreEvent};

    /// Every `bad` in a note is an error; a note that says `slow` runs it out of time.
    struct Bad;
    impl Rule for Bad {
        fn kind(&self) -> &'static str {
            "bad word"
        }
        fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
            for n in &cx.vault.notes {
                if n.body.contains("slow") {
                    *out = vec![Finding::out_of_time("took too long".into())];
                    return;
                }
                for _ in n.body.matches("bad") {
                    out.push(Finding::new(&n.rel, "bad".into()));
                }
            }
        }
    }

    /// Saves don't wait for the check. It runs once for the saves made meanwhile, and says how
    /// many problems they added; running out of time isn't one.
    #[gpui_kit::test]
    fn a_save_is_checked_in_the_background(cx: &mut TestAppContext) {
        let root = std::env::temp_dir().join(format!("lw-save-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("A.md"), "bad\n").unwrap();
        let installed = lorewright_core::snapshot::Snapshot {
            rules: vec![&Bad],
            ..Default::default()
        };
        let _pinned = lorewright_core::snapshot::pin(installed.settled());
        let vault = Vault::open(&root).unwrap();
        let lore = cx.new(|_| {
            let mut l = Lore::new();
            l.vault = Some(Arc::new(vault));
            l.schema = Some(Arc::new(Schema::default()));
            l
        });
        let seen: Rc<RefCell<Vec<usize>>> = Default::default();
        let log = seen.clone();
        let _sub = cx.update(|cx| {
            cx.subscribe(&lore, move |_, ev: &LoreEvent, _| {
                if let LoreEvent::Checked { new_problems } = ev {
                    log.borrow_mut().push(*new_problems);
                }
            })
        });
        lore.update(cx, |l, cx| l.recheck_soon(cx));
        cx.run_until_parked();
        assert_eq!(seen.take(), [0]);
        assert_eq!(lore.read_with(cx, |l, _| l.problem_count), 1);

        // Two saves, one answer, against what was wrong before the first.
        lore.update(cx, |l, cx| {
            l.save(0, "bad bad\n", cx).unwrap();
            assert!(l.is_checking());
            assert_eq!(l.problem_count, 1, "the last answer stays up");
            l.save(0, "bad bad bad\n", cx).unwrap();
        });
        cx.run_until_parked();
        assert_eq!(seen.take(), [2]);
        assert_eq!(lore.read_with(cx, |l, _| l.problem_count), 3);

        lore.update(cx, |l, cx| l.save(0, "slow\n", cx).unwrap());
        cx.run_until_parked();
        assert_eq!(seen.take(), [0]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
