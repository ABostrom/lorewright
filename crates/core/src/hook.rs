//! Hook points: named places in a run where plugins step in, one after another, in a known order.
//!
//! There are four kinds of point:
//!
//! - **Collect**: every plugin adds to a list (checker rules, callouts, actions, build steps).
//!   These are the `Plugin` trait's list methods; the registry gathers them in plugin order.
//! - **Pipeline**: a value passes through each plugin in turn, and each may change it (a note's
//!   text as it is saved, a body's Markdown before it becomes HTML).
//! - **Gate**: each plugin may refuse, with a reason (before a save, before publishing). The
//!   first refusal stops the rest.
//! - **Event**: something has happened (notes saved, vault published). Each plugin may answer
//!   with edits, which are made afterwards as one more checked, undoable change (a rename's join
//!   the rename itself, [`NOTE_RENAMED`]).
//!
//! The order is the registry's plugin order, rearranged so every plugin runs after the ones it
//! names in `after` and before the ones in `before` (see `lorewright_plugin::Order`). Firing a
//! point while the same point is already running on this thread does nothing, so an event's own
//! edits don't set it off again; a gate that refuses when it breaks refuses then too. A handler that panics is skipped and reported; one that fails
//! leaves no edits behind. A gate that breaks can't say yes or no, so it declares which to take
//! ([`OnFailure`]). Native handlers can't be stopped part-way, so one that runs past its
//! budget is reported (`lorewright hooks`) rather than cut off.

use std::cell::RefCell;
use std::path::Path;
use std::sync::Mutex;

use crate::ops::Ops;
use crate::snapshot;
use crate::tx::Edit;
use crate::types::Schema;
use crate::vault::Vault;

/// How a point runs its handlers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Collect,
    Pipeline,
    Gate,
    Event,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Collect => "collect",
            Kind::Pipeline => "pipeline",
            Kind::Gate => "gate",
            Kind::Event => "event",
        }
    }
}

/// A named place plugins can step in. The core has its own ([`POINTS`]); a plugin adds the
/// points of the runs it owns (`Plugin::points`: Publish has `publish.before` and
/// `publish.done`), and other plugins hook into them the same way.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Point {
    pub name: &'static str,
    pub kind: Kind,
    pub about: &'static str,
    /// For a gate: what a handler that breaks counts as, unless the handler says otherwise.
    /// Refuse where a wrong yes can't be taken back (publishing); otherwise Allow.
    pub on_failure: OnFailure,
}

impl Point {
    /// A point of this kind; a gate's breakdowns are let through ([`Point::refusing`] changes it).
    pub const fn new(name: &'static str, kind: Kind, about: &'static str) -> Point {
        Point {
            name,
            kind,
            about,
            on_failure: OnFailure::Allow,
        }
    }

    /// A gate whose handler that breaks counts as a refusal.
    pub const fn refusing(self) -> Point {
        Point {
            on_failure: OnFailure::Refuse,
            ..self
        }
    }
}

/// Pipeline over each note's new text as it is written (any save: the editor, the CLI, actions).
/// Runs after the checker has looked, so keep the change small (a date stamp, tidy spacing).
pub const NOTE_SAVING: &str = "note.saving";
/// Gate before any save is written: refuse to keep the vault from a change.
pub const NOTE_BEFORE_SAVE: &str = "note.before-save";
/// Event after a save is written; edits made here are one more undoable change.
pub const NOTE_SAVED: &str = "note.saved";
/// Event as a note is renamed, once its links are rewritten and before anything is written: for
/// data kept by note name. `files` is the old path, then the new one ([`HookCx::renamed`]). Unlike
/// the other events, the edits made here join the rename's own change, so they show in its diff
/// and one undo takes back both. `vault` is still the vault from before the change; read through
/// the `Ops` for what is staged. Moving a note to another folder keeps its name, so doesn't fire
/// ([`NOTE_MOVED`] does).
pub const NOTE_RENAMED: &str = "note.renamed";
/// Event as notes are moved to other folders, one by one or many at once, for data that names a note by
/// its path. `files` is the old and the new path of each in turn ([`HookCx::moved`]). The rest is as at
/// [`NOTE_RENAMED`].
pub const NOTE_MOVED: &str = "note.moved";
/// Pipeline over a note body's Markdown before it becomes HTML (website, exports, handouts).
pub const RENDER_BODY: &str = "render.body";
/// The core's own points, in roughly the order a run meets them. Plugins add theirs
/// (`Plugin::points`); [`points`] lists both.
pub const POINTS: &[Point] = &[
    Point::new(
        "types",
        Kind::Collect,
        "traits each plugin brings (Plugin::types)",
    ),
    Point::new(
        "check.rules",
        Kind::Collect,
        "checker rules (Plugin::check_rules); findings come out in this order",
    ),
    Point::new("callouts", Kind::Collect, "callout types (Plugin::callouts)"),
    Point::new(
        "visibility",
        Kind::Collect,
        "what each audience mustn't read (Plugin::visibility)",
    ),
    Point::new(
        "actions",
        Kind::Collect,
        "undoable changes (Plugin::actions); an id given twice keeps the first",
    ),
    Point::new(
        "commands",
        Kind::Collect,
        "CLI commands (Plugin::commands); a name given twice keeps the first",
    ),
    Point::new(
        "build.steps",
        Kind::Collect,
        "`lorewright build` steps (Plugin::build_steps), run in this order",
    ),
    Point::new(
        "renderers",
        Kind::Collect,
        "code-block languages drawn as Markdown (Plugin::renderers); a language given twice keeps the first",
    ),
    Point::new(
        "completions",
        Kind::Collect,
        "suggestions while typing (Plugin::completions), in this order",
    ),
    Point::new("exporters", Kind::Collect, "export formats (Plugin::exporters)"),
    Point::new("importers", Kind::Collect, "import sources (Plugin::importers)"),
    Point::new(
        NOTE_RENAMED,
        Kind::Event,
        "as a note is renamed (files: old path, new path): edits here join the same change",
    ),
    Point::new(
        NOTE_MOVED,
        Kind::Event,
        "as notes are moved to other folders (files: old path, new path, for each): edits here join the same change",
    ),
    Point::new(
        NOTE_BEFORE_SAVE,
        Kind::Gate,
        "before a save is written: refuse with a reason",
    ),
    Point::new(
        NOTE_SAVING,
        Kind::Pipeline,
        "each saved note's new text, as it is written",
    ),
    Point::new(
        NOTE_SAVED,
        Kind::Event,
        "after a save: edits here are one more undoable change",
    ),
    Point::new(
        RENDER_BODY,
        Kind::Pipeline,
        "a body's Markdown before it becomes HTML",
    ),
];

/// Drop what can't stand, reporting it, as a snapshot is made ready
/// ([`crate::snapshot::Snapshot::settled`]): a point whose name the core or an earlier plugin
/// already has, then a hook at no point (nobody declares it, or the plugin that does is off) or
/// of another kind than its point.
pub(crate) fn settle(points: &mut Vec<(&'static str, Point)>, hooks: &mut Vec<Installed>) {
    let mut names: Vec<&'static str> = POINTS.iter().map(|p| p.name).collect();
    points.retain(|(plugin, p)| {
        let new = !names.contains(&p.name);
        if new {
            names.push(p.name);
        } else {
            report(p.name, plugin, "this point is already defined".into());
        }
        new
    });
    hooks.retain(|h| {
        let (at, kind) = (h.hook.point, h.hook.run.kind());
        match find(points, at) {
            Some(p) if p.kind == kind => return true,
            Some(p) => report(
                at,
                h.plugin,
                format!("is a {} point, but this hook is a {}", p.kind.word(), kind.word()),
            ),
            None => report(
                at,
                h.plugin,
                "no such point, or the plugin that has it is off".into(),
            ),
        }
        false
    });
}

/// A point by name among the core's and these.
fn find(points: &[(&'static str, Point)], name: &str) -> Option<Point> {
    POINTS
        .iter()
        .chain(points.iter().map(|(_, p)| p))
        .find(|p| p.name == name)
        .copied()
}

/// Every point: the core's, then the plugins', each with its owner (`""` for the core).
pub fn points() -> Vec<(&'static str, Point)> {
    POINTS
        .iter()
        .map(|p| ("", *p))
        .chain(snapshot::current().points.iter().copied())
        .collect()
}

/// A point by name, the core's or a plugin's.
pub fn point(name: &str) -> Option<Point> {
    find(&snapshot::current().points, name)
}

/// What a gate that breaks (a panic, an error in a package) counts as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnFailure {
    /// Stop: for a gate that keeps secrets in, where a wrong yes can't be taken back.
    Refuse,
    /// Carry on, reporting it: for a gate whose wrong no would lose someone's typing.
    Allow,
}

impl OnFailure {
    /// The safer of two answers: Refuse if either says so.
    pub fn stricter(self, other: OnFailure) -> OnFailure {
        if self == OnFailure::Refuse { self } else { other }
    }
}

/// What a gate at this point should declare unless it knows better, and what a package's
/// gate gets: the point's own answer ([`Point::on_failure`]), or Allow for an unknown point.
pub fn on_failure(point: &str) -> OnFailure {
    self::point(point).map_or(OnFailure::Allow, |p| p.on_failure)
}

/// What a handler is given.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct HookCx<'a> {
    /// The point firing.
    pub point: &'a str,
    /// The plugin whose handler this is (one fn can serve several, as a package's does).
    pub plugin: &'a str,
    /// The vault folder, when there is one (not on the website).
    pub root: Option<&'a Path>,
    /// The vault as it is now, where the caller has it loaded. Events always get it.
    pub vault: Option<&'a Vault>,
    pub schema: Option<&'a Schema>,
    /// The files the point is about, under `docs/`: being saved, saved, published, rendered.
    pub files: &'a [String],
    /// The edits about to be written ([`NOTE_BEFORE_SAVE`]); empty elsewhere.
    pub edits: &'a [Edit],
}

impl<'a> HookCx<'a> {
    pub fn new(point: &'a str) -> Self {
        HookCx {
            point,
            plugin: "",
            root: None,
            vault: None,
            schema: None,
            files: &[],
            edits: &[],
        }
    }

    /// The old and new names at [`NOTE_RENAMED`]; None at any other point.
    pub fn renamed(&self) -> Option<(&'a str, &'a str)> {
        let [old, new] = self.files else { return None };
        let stem = |rel: &'a str| {
            let file = rel.rsplit('/').next().unwrap_or(rel);
            file.strip_suffix(".md").unwrap_or(file)
        };
        (self.point == NOTE_RENAMED).then(|| (stem(old), stem(new)))
    }

    /// The old and new path of each note at [`NOTE_MOVED`] and [`NOTE_RENAMED`]; none at any other point.
    pub fn moved(&self) -> impl Iterator<Item = (&'a str, &'a str)> {
        let there = [NOTE_MOVED, NOTE_RENAMED].contains(&self.point);
        let files: &'a [String] = if there { self.files } else { &[] };
        let pairs = files.as_chunks().0.iter();
        pairs.map(|[old, new]| (old.as_str(), new.as_str()))
    }

    /// The answer of a gate that broke: reported, then refused or let through as it declared.
    pub fn gate_failed(&self, on_failure: OnFailure, why: &str) -> Result<(), String> {
        match on_failure {
            OnFailure::Refuse => {
                report(self.point, self.plugin, format!("{why}; refused, to be safe"));
                Err(format!(
                    "its check {why}, so this was stopped to be safe. Switch the plugin off to go on without it"
                ))
            }
            OnFailure::Allow => {
                report(self.point, self.plugin, format!("{why}; let through"));
                Ok(())
            }
        }
    }
}

/// A plugin's answer at one point. The kind must match the point's.
#[derive(Clone, Copy)]
pub enum Handler {
    /// Change the text in place.
    Pipeline(&'static (dyn Fn(&HookCx, &mut String) -> Result<(), String> + Sync)),
    /// `Err(reason)` refuses. The second part says what a crash counts as ([`on_failure`] has
    /// each point's usual answer). It can only be stricter than the point: at a point that
    /// refuses, a crash refuses whatever the handler says.
    Gate(&'static (dyn Fn(&HookCx) -> Result<(), String> + Sync), OnFailure),
    /// Make edits into the open change; they're checked and committed afterwards.
    Event(&'static (dyn Fn(&HookCx, &mut Ops) -> Result<(), String> + Sync)),
}

impl Handler {
    pub fn kind(&self) -> Kind {
        match self {
            Handler::Pipeline(_) => Kind::Pipeline,
            Handler::Gate(..) => Kind::Gate,
            Handler::Event(_) => Kind::Event,
        }
    }
}

/// One handler at one point.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Hook {
    pub point: &'static str,
    pub run: Handler,
}

impl Hook {
    pub const fn new(point: &'static str, run: Handler) -> Hook {
        Hook { point, run }
    }
}

/// A hook as installed: whose it is.
#[derive(Clone, Copy)]
pub struct Installed {
    pub plugin: &'static str,
    pub hook: Hook,
}

/// The hooks at a point, in the order they run.
pub fn at(point: &str) -> Vec<Installed> {
    snapshot::current()
        .hooks
        .iter()
        .filter(|h| h.hook.point == point)
        .copied()
        .collect()
}

/// Whether anything listens at a point (so the caller can skip loading what it would need).
pub fn listening(point: &str) -> bool {
    snapshot::current().hooks.iter().any(|h| h.hook.point == point)
}

/// Whether a plugin has a say before a save is written: a gate, or a pipeline over the text.
pub fn asked_to_save() -> bool {
    listening(NOTE_BEFORE_SAVE) || listening(NOTE_SAVING)
}

/// Something that went wrong at a point: a panic, a failure, a hook over its budget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub point: String,
    pub plugin: String,
    pub what: String,
}

static TROUBLE: Mutex<Vec<Trouble>> = Mutex::new(Vec::new());

/// The most recent troubles, oldest first (the last 50).
pub fn troubles() -> Vec<Trouble> {
    TROUBLE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Record trouble at a point (for hooks that swallow their own failure, as a package's gate
/// does), shown by `lorewright hooks`.
pub fn note_trouble(point: &str, plugin: &str, what: String) {
    report(point, plugin, what)
}

fn report(point: &str, plugin: &str, what: String) {
    let mut t = TROUBLE.lock().unwrap_or_else(|e| e.into_inner());
    t.push(Trouble {
        point: point.into(),
        plugin: plugin.into(),
        what,
    });
    let n = t.len();
    if n > 50 {
        t.drain(..n - 50);
    }
}

/// How long one handler should take, in milliseconds, before it is reported as slow.
pub fn budget_ms(kind: Kind) -> u128 {
    match kind {
        Kind::Event => 2000,
        _ => 250,
    }
}

thread_local! {
    static RUNNING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Mark `point` running on this thread for the length of `f`. None, without calling `f`, if it
/// already is: no re-entry.
pub fn guard<R>(point: &str, f: impl FnOnce() -> R) -> Option<R> {
    let busy = RUNNING.with(|r| r.borrow().iter().any(|p| p == point));
    if busy {
        return None;
    }
    RUNNING.with(|r| r.borrow_mut().push(point.to_string()));
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            RUNNING.with(|r| {
                r.borrow_mut().pop();
            });
        }
    }
    let _pop = Pop;
    Some(f())
}

/// Run `f` on a thread of its own, with what is installed here, and wait for it at most `limit`:
/// None when it isn't done by then (or crashed). It can't be stopped, so a late one carries on, and
/// its answer goes nowhere: `f` mustn't write anything.
pub fn within<T: Send + 'static>(
    limit: std::time::Duration,
    f: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    // The web build has no threads, and no packages to wait for.
    #[cfg(target_arch = "wasm32")]
    {
        let _ = limit;
        Some(f())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let plugins = snapshot::current();
        let running = RUNNING.with(|r| r.borrow().clone());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("plugin hooks".into())
            .spawn(move || {
                RUNNING.set(running);
                let _ = tx.send(snapshot::with(plugins, f));
            })
            .ok()?;
        rx.recv_timeout(limit).ok()
    }
}

/// Whether a point is running on this thread now.
pub fn running(point: &str) -> bool {
    RUNNING.with(|r| r.borrow().iter().any(|p| p == point))
}

/// Run one handler: catch a panic (reported, None) and time it.
fn call<R>(point: &str, plugin: &str, kind: Kind, f: impl FnOnce() -> R) -> Option<R> {
    match timed(point, plugin, kind, f) {
        Ok(r) => Some(r),
        Err(why) => {
            report(point, plugin, format!("crashed ({why}); skipped"));
            None
        }
    }
}

/// Run one handler, timing it: a panic is `Err` with its message, for the caller to report.
fn timed<R>(point: &str, plugin: &str, kind: Kind, f: impl FnOnce() -> R) -> Result<R, String> {
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    let start = std::time::Instant::now();
    let out = crate::crash::catch(f);
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    {
        let ms = start.elapsed().as_millis();
        if ms > budget_ms(kind) {
            report(
                point,
                plugin,
                format!("took {ms} ms (budget {} ms)", budget_ms(kind)),
            );
        }
    }
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    let _ = kind;
    out
}

/// Pass `text` through every pipeline hook at `point`. A hook that fails or crashes leaves the
/// text as it had it.
pub fn pipeline(cx: &HookCx, text: String) -> String {
    let point = cx.point;
    let hooks = at(point);
    if hooks.is_empty() {
        return text;
    }
    guard(point, || {
        let mut text = text.clone();
        for h in hooks {
            let Handler::Pipeline(run) = h.hook.run else {
                continue;
            };
            let hcx = HookCx {
                plugin: h.plugin,
                ..*cx
            };
            let mut next = text.clone();
            match call(point, h.plugin, Kind::Pipeline, || run(&hcx, &mut next)) {
                Some(Ok(())) => text = next,
                Some(Err(e)) => report(point, h.plugin, format!("failed: {e}")),
                None => {}
            }
        }
        text
    })
    .unwrap_or(text)
}

/// A gate's refusal: which plugin, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub plugin: String,
    pub reason: String,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} refused: {}", self.plugin, self.reason)
    }
}

/// Ask every gate hook at the point; the first to refuse stops it. A crashing gate is reported,
/// and refuses or not as it or its point declared, whichever is stricter ([`OnFailure`]). Asked
/// again from inside one of its own hooks, the gates can't be run, so the point answers as if
/// they had broken: a publish started inside `publish.before` doesn't slip past them.
pub fn gate(cx: &HookCx) -> Result<(), Refused> {
    let point = cx.point;
    let hooks = at(point);
    if hooks.is_empty() {
        return Ok(());
    }
    let at_point = on_failure(point);
    guard(point, || {
        for h in hooks {
            let Handler::Gate(run, declared) = h.hook.run else {
                continue;
            };
            let hcx = HookCx {
                plugin: h.plugin,
                ..*cx
            };
            let answer = timed(point, h.plugin, Kind::Gate, || run(&hcx)).unwrap_or_else(|why| {
                hcx.gate_failed(at_point.stricter(declared), &format!("crashed ({why})"))
            });
            if let Err(reason) = answer {
                return Err(Refused {
                    plugin: h.plugin.to_string(),
                    reason,
                });
            }
        }
        Ok(())
    })
    .unwrap_or_else(|| match at_point {
        OnFailure::Allow => Ok(()),
        OnFailure::Refuse => {
            let owner = points().into_iter().find(|(_, p)| p.name == point);
            let plugin = owner.map_or("", |(o, _)| o);
            let what = "asked again from inside one of its own checks";
            report(point, plugin, format!("{what}; refused, to be safe"));
            Err(Refused {
                plugin: if plugin.is_empty() { "core" } else { plugin }.to_string(),
                reason: format!("{point} was {what}, so this was stopped to be safe"),
            })
        }
    })
}

/// Tell every event hook at the point, each making its edits into `ops`. A hook that fails or
/// crashes has its edits taken back. Returns false, doing nothing, if the point is already
/// running here.
pub fn event(cx: &HookCx, ops: &mut Ops) -> bool {
    guard(cx.point, || run_events(cx, ops)).is_some()
}

/// Every event hook at `cx.point`, without the re-entry guard (the caller holds it).
fn run_events(cx: &HookCx, ops: &mut Ops) {
    let point = cx.point;
    for h in at(point) {
        let Handler::Event(run) = h.hook.run else {
            continue;
        };
        let hcx = HookCx {
            plugin: h.plugin,
            ..*cx
        };
        let mark = ops.mark();
        match call(point, h.plugin, Kind::Event, || run(&hcx, ops)) {
            Some(Ok(())) => {}
            Some(Err(e)) => {
                ops.back_to(mark);
                report(point, h.plugin, format!("failed: {e}"));
            }
            None => ops.back_to(mark),
        }
    }
}

/// The vault folder for a notes folder: its parent when the notes live in `docs/`, else itself.
pub fn vault_root(docs: &Path) -> &Path {
    match (docs.file_name(), docs.parent()) {
        (Some(n), Some(p)) if n == "docs" => p,
        _ => docs,
    }
}

/// After a commit under `docs`: fire [`NOTE_SAVED`] and commit what its hooks made, as one more
/// change in the same journal. The files that change wrote (empty if nothing listened).
pub fn after_save(docs: &Path, files: &[String], journal: Option<&crate::tx::Journal>) -> Vec<String> {
    let Some(change) = follow_up(docs, files) else {
        return Vec::new();
    };
    match change.write(journal) {
        Ok(c) => c.files,
        Err(e) => {
            follow_up_failed(&e);
            Vec::new()
        }
    }
}

/// Fire [`NOTE_SAVED`] for files saved under `docs`, and hand back the change its hooks made,
/// ready to write; None when there is none. This is the slow half of [`after_save`], for a caller
/// that asks from the background.
pub fn follow_up(docs: &Path, files: &[String]) -> Option<crate::tx::Ready> {
    if !listening(NOTE_SAVED) {
        return None;
    }
    // Held while the follow-up is asked about too, so its own save doesn't fire the point again.
    guard(NOTE_SAVED, || {
        let root = vault_root(docs);
        let vault = Vault::open(root).ok()?;
        let schema = Schema::load(&root.join(".types")).ok();
        let mut ops = Ops::new(&vault, schema.as_ref(), "after saving");
        let cx = HookCx {
            point: NOTE_SAVED,
            plugin: "",
            root: Some(root),
            vault: Some(&vault),
            schema: schema.as_ref(),
            files,
            edits: &[],
        };
        run_events(&cx, &mut ops);
        let plan = ops.plan();
        if plan.is_empty() {
            return None;
        }
        if let Some(rel) = plan.changed_since(&vault) {
            report(
                NOTE_SAVED,
                "",
                format!("its edits weren't written: {rel} changed meanwhile"),
            );
            return None;
        }
        plan.ask(crate::tx::Gate::Block)
            .map_err(|e| follow_up_failed(&e))
            .ok()
    })
    .flatten()
}

/// Report that a follow-up change ([`follow_up`]) wasn't written.
pub fn follow_up_failed(e: &dyn std::fmt::Display) {
    report(NOTE_SAVED, "", format!("its edits weren't written: {e}"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::Snapshot;
    use crate::tx::{Gate, Tx, TxError};

    // These only act on files whose names start `hooktest`.
    fn ours(cx: &HookCx) -> bool {
        cx.files.iter().any(|f| f.starts_with("hooktest"))
    }

    fn refuse(cx: &HookCx) -> Result<(), String> {
        if ours(cx)
            && cx
                .edits
                .iter()
                .any(|e| e.after.as_deref().is_some_and(|t| t.contains("forbidden")))
        {
            return Err("no forbidden words".into());
        }
        Ok(())
    }

    fn broken_gate(cx: &HookCx) -> Result<(), String> {
        if ours(cx) {
            panic!("on purpose");
        }
        Ok(())
    }

    fn shout(cx: &HookCx, text: &mut String) -> Result<(), String> {
        if ours(cx) {
            *text = text.replace("quiet", "LOUD");
        }
        Ok(())
    }

    fn broken(cx: &HookCx, text: &mut String) -> Result<(), String> {
        if ours(cx) {
            text.push_str("half-done");
            return Err("gave up".into());
        }
        Ok(())
    }

    fn crashes(cx: &HookCx, _text: &mut String) -> Result<(), String> {
        if ours(cx) && cx.point == NOTE_SAVING {
            panic!("on purpose");
        }
        Ok(())
    }

    fn log_saves(cx: &HookCx, ops: &mut Ops) -> Result<(), String> {
        if !ours(cx) || cx.files.iter().any(|f| f == "hooktest-log.md") {
            return Ok(());
        }
        let old = ops.tx_mut().read("hooktest-log.md").unwrap_or_default();
        ops.tx_mut()
            .write("hooktest-log.md", format!("{old}saved {}\n", cx.files.join(",")));
        Ok(())
    }

    fn keep_index(cx: &HookCx, ops: &mut Ops) -> Result<(), String> {
        let Some((old, new)) = cx.renamed().filter(|_| ours(cx)) else {
            return Ok(());
        };
        let text = ops.tx_mut().read("hooktest-index.md").unwrap_or_default();
        ops.tx_mut().write("hooktest-index.md", text.replace(old, new));
        Ok(())
    }

    fn half_index(cx: &HookCx, ops: &mut Ops) -> Result<(), String> {
        if ours(cx) {
            ops.tx_mut().write("hooktest-index.md", "half-done");
            return Err("gave up".into());
        }
        Ok(())
    }

    #[test]
    fn points_run_in_order_and_guard_themselves() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("docs")).unwrap();
        let v = Vault::open(d.path()).unwrap();
        let mk = |plugin, point, run| Installed {
            plugin,
            hook: Hook::new(point, run),
        };
        // A plugin's own point, as Publish brings `publish.before`; one that takes a core
        // point's name is refused.
        const PUBLISH_BEFORE: &str = "test.publish-before";
        let points = vec![
            (
                "pusher",
                Point::new(PUBLISH_BEFORE, Kind::Gate, "before pushing").refusing(),
            ),
            ("thief", Point::new(NOTE_SAVED, Kind::Event, "taken")),
        ];
        let hooks = vec![
            // Crashes on every save here; it declared Allow, so the gatekeeper is still asked.
            mk(
                "shaky",
                NOTE_BEFORE_SAVE,
                Handler::Gate(&broken_gate, OnFailure::Allow),
            ),
            mk(
                "gatekeeper",
                NOTE_BEFORE_SAVE,
                Handler::Gate(&refuse, OnFailure::Allow),
            ),
            mk(
                "secrets",
                PUBLISH_BEFORE,
                Handler::Gate(&broken_gate, OnFailure::Refuse),
            ),
            // No such point: dropped.
            mk("lost", "nowhere.at-all", Handler::Pipeline(&shout)),
            mk("broken", NOTE_SAVING, Handler::Pipeline(&broken)),
            mk("crashy", NOTE_SAVING, Handler::Pipeline(&crashes)),
            mk("shouter", NOTE_SAVING, Handler::Pipeline(&shout)),
            mk("logger", NOTE_SAVED, Handler::Event(&log_saves)),
            mk("indexer", NOTE_RENAMED, Handler::Event(&keep_index)),
            mk("half-indexer", NOTE_RENAMED, Handler::Event(&half_index)),
            // Wrong kind for its point: dropped.
            mk("muddled", NOTE_SAVED, Handler::Gate(&refuse, OnFailure::Allow)),
        ];
        let installed = Snapshot {
            points,
            hooks,
            ..Default::default()
        };
        let _pinned = snapshot::pin(installed.settled());
        assert_eq!(
            point(PUBLISH_BEFORE).map(|p| p.on_failure),
            Some(OnFailure::Refuse)
        );
        assert_eq!(
            super::points()
                .iter()
                .filter(|(_, p)| p.name == NOTE_SAVED)
                .count(),
            1
        );
        assert_eq!(at(NOTE_SAVED).len(), 1);

        let mut tx = Tx::new(&v, "write");
        tx.write("hooktest-a.md", "a forbidden word");
        let e = tx.plan(None).commit(Gate::Warn, None).unwrap_err();
        assert!(
            matches!(e, TxError::Refused(ref r) if r.plugin == "gatekeeper"),
            "{e}"
        );
        assert!(!d.path().join("docs/hooktest-a.md").exists());

        let mut tx = Tx::new(&v, "write");
        tx.write("hooktest-a.md", "a quiet word");
        let c = tx.plan(None).commit(Gate::Warn, None).unwrap();
        let read = |f: &str| std::fs::read_to_string(d.path().join("docs").join(f)).unwrap();
        // The broken pipeline's half-change is dropped; the crash is skipped; the shouter ran.
        assert_eq!(read("hooktest-a.md"), "a LOUD word");
        // The event's edit is one more change, and its own save didn't set it off again.
        assert_eq!(c.followed, vec!["hooktest-log.md".to_string()]);
        assert_eq!(read("hooktest-log.md"), "saved hooktest-a.md\n");
        let t = troubles();
        assert!(
            t.iter()
                .any(|t| t.plugin == "broken" && t.what.contains("gave up"))
        );
        assert!(
            t.iter()
                .any(|t| t.plugin == "crashy" && t.what.contains("crashed"))
        );
        assert!(t.iter().any(|t| t.plugin == "muddled"));
        assert!(
            t.iter()
                .any(|t| t.plugin == "lost" && t.what.starts_with("no such point"))
        );
        assert!(t.iter().any(|t| t.plugin == "thief"));
        assert!(
            t.iter()
                .any(|t| t.plugin == "shaky" && t.what == "crashed (on purpose); let through")
        );

        // A gate that keeps secrets in refuses when it breaks.
        let files = ["hooktest-a.md".to_string()];
        let cx = HookCx {
            files: &files,
            ..HookCx::new(PUBLISH_BEFORE)
        };
        let r = gate(&cx).unwrap_err();
        assert_eq!(r.plugin, "secrets");
        assert!(r.reason.contains("crashed (on purpose)"), "{r}");
        assert_eq!(on_failure(PUBLISH_BEFORE), OnFailure::Refuse);
        assert_eq!(on_failure(NOTE_BEFORE_SAVE), OnFailure::Allow);

        // A rename's event joins the rename: one change, one undo. A failing hook's edits don't.
        std::fs::write(d.path().join("docs/hooktest-index.md"), "hooktest-a: 1\n").unwrap();
        let v = Vault::open(d.path()).unwrap();
        let journal = crate::tx::Journal::open(d.path().join("journal")).unwrap();
        let mut ops = Ops::new(&v, None, "rename");
        ops.rename("hooktest-a", "hooktest-b", false).unwrap();
        let c = ops.plan().commit(Gate::Warn, Some(&journal)).unwrap();
        assert!(c.files.contains(&"hooktest-index.md".to_string()), "{c:?}");
        assert_eq!(read("hooktest-index.md"), "hooktest-b: 1\n");
        assert!(troubles().iter().any(|t| t.plugin == "half-indexer"));
        journal.undo(&Vault::open(d.path()).unwrap()).unwrap(); // the save log's
        journal.undo(&Vault::open(d.path()).unwrap()).unwrap();
        assert_eq!(read("hooktest-index.md"), "hooktest-a: 1\n");
        assert!(d.path().join("docs/hooktest-a.md").exists());

        // No re-entry: a point already running here does nothing.
        let inner = guard(RENDER_BODY, || guard(RENDER_BODY, || 1));
        assert_eq!(inner, Some(None));
    }

    const STRICT: &str = "test.strict";
    const EASY: &str = "test.easy";

    /// A gate that starts the run it guards again.
    fn asks_again(cx: &HookCx) -> Result<(), String> {
        gate(&HookCx::new(cx.point)).map_err(|r| r.to_string())
    }

    fn crash_always(_: &HookCx) -> Result<(), String> {
        panic!("on purpose")
    }

    /// The gates' answer with one hook at a point of its own.
    fn answer(
        point: &'static str,
        run: &'static (dyn Fn(&HookCx) -> Result<(), String> + Sync),
        declared: OnFailure,
    ) -> bool {
        let p = Point::new(point, Kind::Gate, "");
        let hook = Hook::new(point, Handler::Gate(run, declared));
        let installed = Snapshot {
            points: vec![("owner", if point == STRICT { p.refusing() } else { p })],
            hooks: vec![Installed { plugin: "p", hook }],
            ..Default::default()
        };
        snapshot::with(installed.settled(), || gate(&HookCx::new(point))).is_ok()
    }

    #[test]
    fn a_gate_asked_from_inside_itself_answers_as_its_point_does() {
        // Whatever the hook declares: it is the point that says what a missing answer means.
        assert!(!answer(STRICT, &asks_again, OnFailure::Allow));
        assert!(answer(EASY, &asks_again, OnFailure::Refuse));
        assert!(
            troubles()
                .iter()
                .any(|t| t.point == STRICT && t.plugin == "owner" && t.what.contains("inside"))
        );
    }

    #[test]
    fn a_crashing_gate_takes_the_stricter_of_its_answer_and_the_points() {
        use OnFailure::{Allow, Refuse};
        assert!(!answer(STRICT, &crash_always, Allow));
        assert!(!answer(STRICT, &crash_always, Refuse));
        assert!(!answer(EASY, &crash_always, Refuse));
        assert!(answer(EASY, &crash_always, Allow));
    }

    fn stall(cx: &HookCx, text: &mut String) -> Result<(), String> {
        if ours(cx) {
            std::thread::sleep(std::time::Duration::from_millis(400));
            text.push_str(" (rewritten)");
        }
        Ok(())
    }

    /// Asked with a limit, a slow hook costs its rewrite and never the text; undo asks no
    /// pipeline, so it puts back exactly what was there.
    #[test]
    fn a_slow_hook_never_costs_the_text() {
        use std::time::Duration;
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("docs")).unwrap();
        let file = d.path().join("docs/hooktest-a.md");
        std::fs::write(&file, "old").unwrap();
        let v = Vault::open(d.path()).unwrap();
        let journal = crate::tx::Journal::open(d.path().join("journal")).unwrap();
        let hook = Hook::new(NOTE_SAVING, Handler::Pipeline(&stall));
        let installed = Snapshot {
            hooks: vec![Installed { plugin: "slow", hook }],
            ..Default::default()
        };
        let _pinned = snapshot::pin(installed.settled());
        let plan = |text: &str| {
            let mut tx = Tx::new(&v, "write");
            tx.write("hooktest-a.md", text);
            tx.plan(None)
        };
        let read = || std::fs::read_to_string(&file).unwrap();

        let late = plan("new")
            .ask_within(Gate::Warn, Duration::from_millis(20))
            .unwrap();
        assert!(late.late());
        assert_eq!(read(), "old", "asking writes nothing");
        late.write(None).unwrap();
        assert_eq!(read(), "new");

        let long = Duration::from_secs(20);
        let ready = plan("newer").ask_within(Gate::Warn, long).unwrap();
        assert!(!ready.late());
        assert_eq!(ready.edits()[0].after.as_deref(), Some("newer (rewritten)"));
        ready.as_planned().write(None).unwrap();
        assert_eq!(read(), "newer");

        plan("newest").commit(Gate::Warn, Some(&journal)).unwrap();
        assert_eq!(read(), "newest (rewritten)");
        journal.undo(&v).unwrap();
        assert_eq!(read(), "newer");
    }
}
