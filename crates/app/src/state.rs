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
    /// Files this app has written since sync last asked (paths from the vault's root): every
    /// save, command and undo, so sync commits a rename's old and new paths together.
    written: std::collections::BTreeSet<String>,
    /// Saved views, kept in the vault's `.lorewright/queries.toml`.
    pub queries: Vec<lorewright_core::views::View>,
    /// A query on its way from one view to another: (panel name, query).
    pub handoff: Option<(String, String)>,
    /// The saved view the content browser last loaded or saved, by name, so Update knows what to
    /// write over and both the Outliner and the browser can mark it.
    pub loaded_view: Option<String>,
    /// The last deleted view and where it was, so it can be put back.
    pub deleted_view: Option<(usize, lorewright_core::views::View)>,
    /// The vault's content browser settings (`.lorewright/browse.toml`).
    pub browse: lorewright_core::browse::Config,
    /// Watches the vault for edits made by other programs (the CLI, git, an AI).
    watcher: Option<crate::watch::Watch>,
    /// When we last wrote, so our own writes don't count as outside changes.
    pub last_write: std::time::Instant,
    /// The last spot clicked on the world map (fractions of the image), for making things there.
    pub map_point: Option<[f64; 2]>,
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
            error: None,
            journal: None,
            pending: None,
            written: Default::default(),
            queries: Vec::new(),
            handoff: None,
            loaded_view: None,
            deleted_view: None,
            browse: Default::default(),
            watcher: None,
            last_write: std::time::Instant::now(),
            map_point: None,
            active_editor: None,
        }
    }

    pub fn open_vault(&mut self, root: &Path, cx: &mut Context<Self>) {
        match Vault::open(root) {
            Ok(vault) => {
                // Plugins first: they bring traits the schema loads, and checker rules.
                crate::plugins::install(root);
                let schema = Schema::load(&root.join(".types")).ok();
                self.vault = Some(vault);
                self.schema = schema;
                self.journal = Journal::for_vault(root).ok();
                self.queries = lorewright_core::views::load(root);
                self.loaded_view = None;
                self.deleted_view = None;
                self.browse = lorewright_core::browse::Config::load(root);
                self.watcher = crate::watch::Watch::start(root);
                self.current = None;
                self.history.clear();
                self.history_pos = 0;
                self.error = None;
                self.recheck();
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
        settings.set(&info, on);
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
            self.schema = Schema::load(&root.join(".types")).ok();
            self.recheck();
        }
        cx.emit(LoreEvent::PluginsChanged);
        cx.notify();
    }

    pub fn root(&self) -> Option<PathBuf> {
        self.vault.as_ref().map(|v| v.root.clone())
    }

    /// Errors (not warnings) in the last check.
    pub fn errors(&self) -> usize {
        self.problems.values().flatten().filter(|p| !p.2).count()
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
    /// for undo. Returns a warning if the save raised the checker's error count.
    pub fn save(&mut self, i: usize, text: &str, cx: &mut Context<Self>) -> Result<Option<String>, TxError> {
        self.pending = None;
        let Some(vault) = self.vault.as_ref() else {
            return Ok(None);
        };
        let rel = vault.notes[i].rel.clone();
        let mut tx = Tx::new(vault, format!("edit {}", vault.notes[i].stem));
        tx.write(&rel, text);
        // Typing never blocks a save (Gate::Warn), so the plan skips its before-and-after check:
        // the error count from the last check is the "before", and one check after the write
        // gives the "after" and refreshes the problems list. One check per save, not three.
        let plan = tx.plan(None);
        if plan.is_empty() {
            return Ok(None);
        }
        let before = self.errors();
        let done = plan.commit(Gate::Warn, self.journal.as_ref())?;
        self.note_written(&done.files);
        self.last_write = std::time::Instant::now();
        if let Some(v) = self.vault.as_mut() {
            v.reload(i)?;
        }
        self.recheck();
        let after = self.errors();
        cx.emit(LoreEvent::NoteSaved);
        cx.notify();
        Ok((after > before).then(|| format!("{} new problem(s)", after - before)))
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
                self.vault = Some(v);
                if let Ok(s) = Schema::load(&root.join(".types")) {
                    self.schema = Some(s);
                }
                // Views saved from the CLI or another program show up too.
                self.queries = lorewright_core::views::load(&root);
                if let Some(name) = &self.loaded_view
                    && !self.queries.iter().any(|v| &v.name == name)
                {
                    self.loaded_view = None;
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
        let mut ops = Ops::new(vault, self.schema.as_ref(), label);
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

    pub fn save_queries(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = self.root()
            && let Err(e) = lorewright_core::views::save(&root, &self.queries)
        {
            log::warn!("couldn't save views: {e}");
        }
        self.last_write = std::time::Instant::now();
        cx.emit(LoreEvent::QueriesChanged);
        cx.notify();
    }

    // ---- saved views: one place for the browser and the Outliner to change them ----

    pub fn view_index(&self, name: &str) -> Option<usize> {
        self.queries.iter().position(|v| v.name == name)
    }

    /// The view the browser is on, if it still exists.
    pub fn loaded(&self) -> Option<usize> {
        self.loaded_view.as_deref().and_then(|n| self.view_index(n))
    }

    /// Save a new view under a free name close to `name`; it becomes the loaded one.
    pub fn add_view(&mut self, mut view: lorewright_core::views::View, cx: &mut Context<Self>) {
        view.name = lorewright_core::views::free_name(&self.queries, view.name.trim());
        self.loaded_view = Some(view.name.clone());
        self.queries.push(view);
        self.save_queries(cx);
    }

    pub fn rename_view(&mut self, k: usize, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        if name.is_empty() || k >= self.queries.len() {
            return;
        }
        let others: Vec<_> = self
            .queries
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != k)
            .map(|(_, v)| v.clone())
            .collect();
        let name = lorewright_core::views::free_name(&others, name);
        if self.loaded_view.as_deref() == Some(self.queries[k].name.as_str()) {
            self.loaded_view = Some(name.clone());
        }
        self.queries[k].name = name;
        self.save_queries(cx);
    }

    /// Write `query` and `state` over view `k`.
    pub fn update_view(
        &mut self,
        k: usize,
        query: String,
        state: lorewright_core::browse::State,
        cx: &mut Context<Self>,
    ) {
        if let Some(v) = self.queries.get_mut(k) {
            v.query = query;
            v.state = Some(state);
            self.save_queries(cx);
        }
    }

    /// A copy just below the original, named "<name> copy"; the copy becomes the loaded one.
    pub fn clone_view(&mut self, k: usize, cx: &mut Context<Self>) {
        if let Some(mut v) = self.queries.get(k).cloned() {
            v.name = lorewright_core::views::free_name(&self.queries, &format!("{} copy", v.name));
            self.loaded_view = Some(v.name.clone());
            self.queries.insert(k + 1, v);
            self.save_queries(cx);
        }
    }

    pub fn delete_view(&mut self, k: usize, cx: &mut Context<Self>) {
        if k >= self.queries.len() {
            return;
        }
        let v = self.queries.remove(k);
        if self.loaded_view.as_deref() == Some(v.name.as_str()) {
            self.loaded_view = None;
        }
        self.deleted_view = Some((k, v));
        self.save_queries(cx);
    }

    pub fn undo_delete_view(&mut self, cx: &mut Context<Self>) {
        if let Some((k, mut v)) = self.deleted_view.take() {
            v.name = lorewright_core::views::free_name(&self.queries, &v.name);
            self.queries.insert(k.min(self.queries.len()), v);
            self.save_queries(cx);
        }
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
