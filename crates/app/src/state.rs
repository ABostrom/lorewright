//! The open vault, the note being edited, and the checker's findings. Every panel watches this.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{AppContext as _, Context, EventEmitter, Task};
use lorewright_core::vault::Target;
use lorewright_core::{Findings, Journal, Schema, Vault};
use lorewright_plugin_ui::Problem;

mod changes;
pub mod drafts;
mod saves;

pub use changes::{Change, Made, Stopped};
pub use saves::name_of;

pub enum LoreEvent {
    /// A vault was opened (or reopened): everything should rebuild.
    VaultOpened,
    /// Another note became the current one.
    NoteOpened,
    /// The typing in the note at `rel` is in its file, and the vault has read it. `late`: plugins
    /// took too long to have their say, so it was saved as typed.
    NoteSaved { rel: String, late: bool },
    /// The typing in the note at this path couldn't be saved: its draft says why.
    NotSaved(String),
    /// Show the note at this path, whose file is gone but whose typing isn't.
    ShowDraft(String),
    /// How something went, for the note in use to show as its status.
    Said(String),
    /// Files changed underneath (a command, undo, another program): reload what is shown.
    Reloaded,
    /// The content browser's query was set from elsewhere (a saved query in the Outliner).
    QueryChosen(usize),
    /// The saved queries changed.
    QueriesChanged,
    /// A plugin's settings changed, for this vault.
    PluginSettings,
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
    /// Show the ways to mend a problem, by its id.
    Mend(String),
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
    /// What the checker found, by note path.
    pub problems: BTreeMap<String, Vec<Problem>>,
    pub problem_count: usize,
    /// The same as the checker gave it, by kind.
    pub findings: Arc<Findings>,
    /// The background check under way, if any; until it ends `problems` is the last one's.
    checking: Option<Task<()>>,
    /// The notes changed since the check under way began, so it runs once more when it ends.
    check_again: bool,
    /// What the last check found, with the vault as it was then.
    last_check: Option<Arc<Findings>>,
    /// What was wrong before the saves not checked yet, to tell what they added.
    before_saves: Option<Arc<Findings>>,
    pub error: Option<String>,
    /// The vault has no traits of its own, and the user hasn't said to leave it that way.
    pub offer_setup: bool,
    /// Every write is journalled here so it can be undone, even after a restart.
    pub journal: Option<Journal>,
    /// Text typed but not in its file yet, by note.
    drafts: drafts::Drafts,
    /// Some of it couldn't be written and is kept beside the journal.
    drafts_kept: bool,
    /// The files changed again while the vault was being read, so it has to be read once more.
    behind: bool,
    /// How many saves were started, to tell them apart.
    saves: u64,
    /// Told when no save is under way any more.
    waiting: Vec<futures::channel::oneshot::Sender<()>>,
    /// The plugin actions running in the background, by id.
    pub running: std::collections::BTreeSet<&'static str>,
    /// Files saved that plugins haven't been told of yet, and those they are being told of now.
    unanswered: std::collections::BTreeSet<String>,
    answering: Option<(std::collections::BTreeSet<String>, Task<()>)>,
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
    /// What each file this app wrote says since then (None: deleted), by path from the vault's
    /// root, so the watcher's news of our own writes doesn't count as an outside change.
    ours: std::collections::BTreeMap<String, Option<u64>>,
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
            findings: Default::default(),
            checking: None,
            check_again: false,
            last_check: None,
            before_saves: None,
            error: None,
            offer_setup: false,
            journal: None,
            drafts: Default::default(),
            drafts_kept: false,
            behind: false,
            saves: 0,
            waiting: Vec::new(),
            running: Default::default(),
            unanswered: Default::default(),
            answering: None,
            written: Default::default(),
            views: Default::default(),
            handoff: None,
            watcher: None,
            ours: Default::default(),
            active_editor: None,
        }
    }

    pub fn open_vault(&mut self, root: &Path, cx: &mut Context<Self>) {
        // What was typed belongs to the vault that is open now.
        self.close(cx);
        if let Some(what) = lorewright_core::tx::take_back_unfinished(root) {
            self.say(what, cx);
        }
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
                self.ours.clear();
                self.unanswered.clear();
                self.answering = None;
                self.history.clear();
                self.history_pos = 0;
                self.error = None;
                self.offer_setup = !lorewright_starter::has_traits(root) && !crate::config::left_plain(root);
                // Another vault's problems aren't this one's, nor is its check.
                self.checking = None;
                self.show_findings(&Default::default());
                self.recheck_soon(cx);
                crate::config::remember_vault(root);
                crate::look::apply(&crate::look::load(root), cx);
                self.bring_back_drafts(cx);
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

    /// Stop offering this vault traits.
    pub fn wave_setup_away(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = self.root() {
            crate::config::leave_plain(&root);
        }
        self.offer_setup = false;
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

    /// After a plugin's setting changed: the types may take a field's values from it.
    pub fn settings_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = self.root() {
            self.schema = Schema::load(&root.join(".types")).ok().map(Arc::new);
            self.recheck_soon(cx);
        }
        cx.emit(LoreEvent::PluginSettings);
        cx.notify();
    }

    /// After a plugin was switched, installed, updated or removed: let types, rules and panels follow.
    pub fn plugins_changed(&mut self, cx: &mut Context<Self>) {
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
        let found = Arc::new(found);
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
        self.last_check = Some(found);
        cx.emit(LoreEvent::Checked { new_problems });
        cx.notify();
    }

    fn show_findings(&mut self, found: &Arc<Findings>) {
        self.findings = found.clone();
        self.problems.clear();
        self.problem_count = 0;
        for (kind, list) in found.iter() {
            for f in list {
                self.problem_count += 1;
                self.problems.entry(f.rel.clone()).or_default().push(Problem {
                    id: f.id(kind),
                    kind,
                    message: f.message.clone(),
                    warning: f.warning,
                    fix: crate::problems::button(f),
                });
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

    /// Where a link in the open note leads.
    pub fn led_to(&self, vault: &Vault, target: &str) -> Option<Target> {
        Self::led_from(self.current, vault, target)
    }

    /// Where a link in note `from` leads.
    pub fn led_from(from: Option<usize>, vault: &Vault, target: &str) -> Option<Target> {
        let from = from.filter(|&i| i < vault.notes.len());
        from.map_or_else(|| vault.resolve(target), |i| vault.resolve_from(i, target))
    }

    /// Open a link target (`Name`, `Folder/Name`, `Name#Heading`). Returns false if it isn't a note.
    pub fn follow(&mut self, target: &str, cx: &mut Context<Self>) -> bool {
        let target = target.split(['#', '^', '|']).next().unwrap_or(target).trim();
        let Some(vault) = &self.vault else {
            return false;
        };
        match self.led_to(vault, target) {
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
        match self.vault.as_ref().and_then(|v| self.led_to(v, target)) {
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

    /// The path of the note being edited.
    pub fn current_rel(&self) -> Option<String> {
        Some(self.vault.as_ref()?.notes.get(self.current?)?.rel.clone())
    }

    /// Remember files just written through the journal (paths under docs/, or `../` beside it).
    /// Call it before reading them again: whatever another program writes after this is news.
    fn note_written(&mut self, files: &[String]) {
        let Some(v) = self.vault.as_ref() else { return };
        let found: Vec<String> = files
            .iter()
            .filter_map(|f| root_rel(&v.root, &v.docs, f))
            .collect();
        for f in &found {
            match print_of(&v.root.join(f)) {
                Ok(print) => self.ours.insert(f.clone(), print),
                Err(_) => self.ours.remove(f),
            };
        }
        self.written.extend(found);
    }

    /// A picture was put in the vault at `path`: links reach it now, and sync commits it with the
    /// note it was put in.
    pub fn file_added(&mut self, path: &Path) {
        self.file_written(path);
        if let Some(v) = self.vault.as_mut() {
            Arc::make_mut(v).add_file(path);
        }
    }

    /// The app wrote a file of the vault's that isn't a note: sync commits it too.
    pub fn file_written(&mut self, path: &Path) {
        if let Some(rel) = self
            .root()
            .and_then(|r| Some(path.strip_prefix(r).ok()?.to_path_buf()))
        {
            self.written.insert(rel.to_string_lossy().replace('\\', "/"));
        }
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

    /// Re-read the whole vault, staying on the note being edited.
    pub fn reload_here(&mut self, cx: &mut Context<Self>) {
        self.reload_from_disk(self.current_rel(), cx);
    }

    /// Re-read the whole vault (after a command or undo), keeping the note shown if it still
    /// exists. Typing that isn't saved stays as it is; where its file changed too, it's for the
    /// user to settle ([`drafts::Clash`]).
    pub fn reload_from_disk(&mut self, keep: Option<String>, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        // A file changed since we wrote it is read as it is now, so ours is no longer what's known.
        self.ours
            .retain(|f, print| print_of(&root.join(f)).is_ok_and(|now| now == *print));
        if let Some(what) = lorewright_core::tx::take_back_unfinished(&root) {
            self.say(what, cx);
        }
        match self.read_vault(&root, keep.as_ref()) {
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
                    if let Some(j) = rel_of(i).and_then(|r| self.where_now(&v, &r))
                        && history.last() != Some(&j)
                    {
                        history.push(j);
                    }
                    if k + 1 == self.history_pos {
                        pos = history.len();
                    }
                }
                // Deleted under someone's typing: stay there, on no note, until that is settled.
                let gone = keep.as_ref().is_some_and(|rel| {
                    let settled = !self.drafts.contains_key(rel) && !self.on_its_way(rel);
                    !settled && self.where_now(&v, rel).is_none()
                });
                let here = keep
                    .and_then(|rel| self.where_now(&v, &rel))
                    .or_else(|| pos.checked_sub(1).and_then(|p| history.get(p).copied()))
                    .or_else(|| {
                        v.notes
                            .iter()
                            .position(|n| n.rel.eq_ignore_ascii_case("index.md"))
                    })
                    .filter(|_| !gone);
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
        self.check_drafts(cx);
        // More than typing changed: what the check finds next isn't a save's doing.
        self.before_saves = None;
        self.recheck_soon(cx);
        cx.emit(LoreEvent::Reloaded);
        cx.notify();
    }

    #[cfg(test)]
    pub fn watch(&mut self) {
        self.watcher = crate::watch::Watch::start(&self.root().unwrap());
    }

    /// A note was not where the vault as it was read has it: read it again soon.
    pub fn read_again(&mut self) {
        self.behind = true;
    }

    /// Called on a timer: reload if another program changed the vault. A file that says what we
    /// last wrote to it is our own doing, however recent.
    pub fn poll_outside_changes(&mut self, cx: &mut Context<Self>) {
        let (Some(w), Some(root)) = (&self.watcher, self.root()) else {
            return;
        };
        // Read half way through a rename, a note would seem to be gone. Its news is still there next time.
        if self.journal.as_ref().is_some_and(Journal::being_written) {
            return;
        }
        let ours = |f: &String| {
            let print = self.ours.get(f);
            print.is_some() && print == print_of(&root.join(f)).ok().as_ref()
        };
        if !w.take().iter().all(ours) || self.behind {
            self.reload_here(cx);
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

/// A file's text boiled down to a number, to tell whether it changed; None when there is no file.
fn print_of(path: &Path) -> std::io::Result<Option<u64>> {
    use std::hash::{Hash as _, Hasher as _};
    match std::fs::read(path) {
        Ok(text) => {
            let mut h = std::hash::DefaultHasher::new();
            text.hash(&mut h);
            Ok(Some(h.finish()))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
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
            root_rel(root, docs, "../maps/world.json").as_deref(),
            Some("maps/world.json")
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
                    out.push(Finding::new(&n.rel, "bad"));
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

        let save = |l: &mut Lore, text: &str, cx: &mut gpui_kit::Context<Lore>| {
            let base = super::drafts::on_disk(&root.join("A.md")).unwrap();
            l.typed("A.md", &base, text.into());
            l.save("A.md", cx);
            assert!(l.drafts().is_empty());
        };
        // Two saves, one answer, against what was wrong before the first.
        lore.update(cx, |l, cx| {
            save(l, "bad bad\n", cx);
            assert!(l.is_checking());
            assert_eq!(l.problem_count, 1, "the last answer stays up");
            save(l, "bad bad bad\n", cx);
        });
        cx.run_until_parked();
        assert_eq!(seen.take(), [2]);
        assert_eq!(lore.read_with(cx, |l, _| l.problem_count), 3);

        lore.update(cx, |l, cx| save(l, "slow\n", cx));
        cx.run_until_parked();
        assert_eq!(seen.take(), [0]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
