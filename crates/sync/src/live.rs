//! What the engine knows of each vault while it is open, and the work on it, one job at a time.
//!
//! Whoever asks (the app's background rounds, a panel's button, a command), the work goes through
//! here, so it never runs twice at once and everyone hears how things stand: [`listen`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use lorewright_core::Journal;
use lorewright_sync_api::{
    Clashes, Clashing, Configure, Done, Pick, Publish, Report, Round, Settings, Settle, State, Status,
};

use crate::{clash, git, github, round, settings};

/// How things stand after something happened.
#[derive(Clone, Debug)]
pub struct News {
    pub root: PathBuf,
    pub state: State,
    /// Files came in from elsewhere: what is in memory is out of date.
    pub came_in: bool,
}

type Listener = Arc<dyn Fn(News) + Send + Sync>;

#[derive(Default)]
struct Live {
    state: State,
    /// Files Lorewright wrote since the last round: the ones background sync commits.
    written: BTreeSet<String>,
    /// When it was opened in the app.
    opened: Option<SystemTime>,
    /// Whether a changed file is still as Lorewright's undo journal left it, worked out once each.
    as_written: BTreeMap<String, bool>,
    /// What clashed, by the two commits it was worked out for.
    met: Option<(String, Option<Clashing>)>,
    /// Goes up as work begins: what was read before it is out of date.
    worked: u64,
}

static LIVE: Mutex<BTreeMap<PathBuf, Live>> = Mutex::new(BTreeMap::new());
static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);

fn live() -> MutexGuard<'static, BTreeMap<PathBuf, Live>> {
    LIVE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Hear of every change to a vault's [`State`], on whatever thread it came about. There is one
/// listener, the app.
pub fn listen(f: impl Fn(News) + Send + Sync + 'static) {
    *LISTENER.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(f));
}

fn tell(root: &Path, came_in: bool) {
    let listener = LISTENER.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let state = live().get(root).map(|l| l.state.clone());
    if let (Some(tell), Some(state)) = (listener, state) {
        tell(News {
            root: root.to_path_buf(),
            state,
            came_in,
        });
    }
}

/// The vault was opened: what was known of it is from before.
pub fn opened(root: &Path) {
    let mut all = live();
    let l = all.entry(root.to_path_buf()).or_default();
    // Work under way goes on, and still ends for everyone.
    let busy = l.state.busy.take();
    *l = Live {
        state: State {
            busy,
            settings: settings::load(root),
            ..State::default()
        },
        opened: Some(SystemTime::now()),
        // What is being read now is about the time before.
        worked: l.worked + 1,
        ..Live::default()
    };
    drop(all);
    tell(root, false);
}

/// Lorewright wrote these files (saves, renames, undo): the next round commits them.
pub fn wrote(root: &Path, files: impl IntoIterator<Item = String>) {
    let mut all = live();
    let l = all.entry(root.to_path_buf()).or_default();
    l.written.extend(files);
}

/// Read git again. `fetch`: ask the remote what is new first (being offline is no error). While
/// work is under way, what was known before it is the answer.
pub fn look(root: &Path, fetch: bool) -> Result<Status, String> {
    if let Some(known) = live().get(root).filter(|l| l.state.busy.is_some()) {
        return known.state.status.clone().ok_or_else(|| busy(&known.state));
    }
    let worked = || live().get(root).map_or(0, |l| l.worked);
    let at = worked();
    let status = read(root, fetch);
    let clashing = clashing(root, &status);
    if worked() != at {
        return status;
    }
    let before = live().get(root).map(|l| l.state.clone());
    keep(root, &status, clashing);
    if live().get(root).map(|l| l.state.clone()) != before {
        tell(root, false);
    }
    status
}

fn read(root: &Path, fetch: bool) -> Result<Status, String> {
    if !git::is_repo(root) {
        return Err("This vault isn't a git repository.".into());
    }
    if fetch {
        let _ = git::fetch(root);
    }
    let status = git::status(root)?;
    let mut fresh = fresh(root, &status);
    Ok(status.told(|file| fresh.remove(file)))
}

/// Where the branch is on the remote, when both that and this one have moved on.
fn parted(status: &Result<Status, String>) -> Option<String> {
    let s = status.as_ref().ok().filter(|s| s.ahead > 0 && s.behind > 0)?;
    Some(format!("{}/{}", s.remote.as_ref()?.name, s.branch))
}

/// What waits for somebody to choose. It is worked out once for any two states, and only where git can
/// do that without touching the vault: an older one is asked when changes are brought in.
fn clashing(root: &Path, status: &Result<Status, String>) -> Option<Clashing> {
    let theirs = parted(status)?;
    let both = git::run(root, &["rev-parse", "HEAD", &theirs]).ok()?;
    let known = live().get(root).and_then(|l| l.met.clone());
    if let Some((_, found)) = known.filter(|(of, _)| *of == both) {
        return found;
    }
    let found = clash::beside(root, &theirs).ok()??.clashing();
    let mut all = live();
    all.entry(root.to_path_buf()).or_default().met = Some((both, found.clone()));
    found
}

/// Remember what git said.
fn keep(root: &Path, status: &Result<Status, String>, clashing: Option<Clashing>) {
    let mut all = live();
    let l = all.entry(root.to_path_buf()).or_default();
    l.state.clashing = clashing;
    match status {
        Ok(s) => {
            l.state.error.clear();
            l.state.status = Some(s.clone());
        }
        Err(e) => {
            l.state.status = None;
            l.state.error = e.clone();
        }
    }
}

/// The changed files that are most likely meant to go out: written by Lorewright, here or from its
/// command line, or by any program since the vault was opened.
fn fresh(root: &Path, status: &git::Status) -> BTreeSet<String> {
    let files = || status.changes.iter().map(|c| &c.path);
    let (written, opened, mut known) = {
        let mut all = live();
        let l = all.entry(root.to_path_buf()).or_default();
        l.as_written.retain(|f, _| files().any(|c| c == f));
        (l.written.clone(), l.opened, l.as_written.clone())
    };
    let lately = |file: &str| {
        let when = std::fs::metadata(root.join(file)).and_then(|m| m.modified());
        opened.is_some_and(|o| when.is_ok_and(|w| w >= o))
    };
    let (mut fresh, rest): (BTreeSet<String>, BTreeSet<String>) =
        (files().cloned()).partition(|f| written.contains(f) || lately(f));
    if rest.iter().any(|f| !known.contains_key(f)) {
        // The journal can be long, so it is only read for a file not met before.
        let ours = still_as_written(root);
        for f in &rest {
            known.entry(f.clone()).or_insert_with(|| ours.contains(f));
        }
        if let Some(l) = live().get_mut(root) {
            l.as_written.clone_from(&known);
        }
    }
    fresh.extend(rest.into_iter().filter(|f| known[f]));
    fresh
}

/// Files whose newest change in Lorewright's undo journal is still what is on disk: changes
/// Lorewright made, wherever they were made from.
pub fn still_as_written(root: &Path) -> BTreeSet<String> {
    let Ok(journal) = Journal::for_vault(root) else {
        return BTreeSet::new();
    };
    let docs = lorewright_core::vault::docs_of(root);
    let mut newest: BTreeMap<String, Option<String>> = BTreeMap::new();
    for e in journal.entries() {
        for ed in e.edits {
            newest.insert(ed.rel, ed.after);
        }
    }
    let same =
        |(rel, after): &(String, Option<String>)| std::fs::read_to_string(docs.join(rel)).ok() == *after;
    (newest.into_iter().filter(same))
        .filter_map(|(rel, _)| from_root(root, &docs, &rel))
        .collect()
}

/// `../maps/world.json` under the notes folder, as `maps/world.json`.
fn from_root(root: &Path, docs: &Path, rel: &str) -> Option<String> {
    let folder = docs.strip_prefix(root).ok()?;
    let mut parts: Vec<String> = (folder.components())
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    for part in rel.split('/') {
        match part {
            ".." => drop(parts.pop()?),
            "." | "" => {}
            p => parts.push(p.to_string()),
        }
    }
    Some(parts.join("/"))
}

fn busy(state: &State) -> String {
    let what = state.busy.as_deref().unwrap_or_default().trim_end_matches('…');
    format!("{what} is still going on. Try again when it is done.")
}

/// Ends the work, however it went: everybody else waits for that.
struct Working<'a>(&'a Path);

impl Drop for Working<'_> {
    fn drop(&mut self) {
        if let Some(l) = live().get_mut(self.0) {
            l.state.busy = None;
        }
    }
}

/// Do work that changes the repository, alone; `f` says how many commits came in. Everyone hears as
/// it starts, and once it is over and git has been read again.
fn work<T>(root: &Path, what: &str, f: impl FnOnce() -> Result<(T, usize), String>) -> Result<T, String> {
    {
        let mut all = live();
        let l = all.entry(root.to_path_buf()).or_default();
        if l.state.busy.is_some() {
            return Err(busy(&l.state));
        }
        l.state.busy = Some(what.into());
        l.worked += 1;
    }
    let working = Working(root);
    tell(root, false);
    let done = f();
    let status = read(root, false);
    let clashing = clashing(root, &status);
    keep(root, &status, clashing);
    drop(working);
    tell(root, matches!(done, Ok((_, n)) if n > 0));
    done.map(|(t, _)| t)
}

pub fn pull(root: &Path) -> Result<Done, String> {
    work(root, "Pulling…", || {
        let came = git::pull(root)?;
        Ok((Done { line: came.line }, came.commits))
    })
}

pub fn publish(root: &Path, ask: &Publish) -> Result<Done, String> {
    let message = match ask.message.trim() {
        "" => round::message_for(&ask.files),
        m => m.to_string(),
    };
    work(root, "Publishing…", || {
        let done = git::publish(root, &ask.files, &message)?;
        Ok((Done { line: done.line }, done.commits))
    })
}

/// One round ([`round::sync_once`]), held back while the checker finds errors.
pub fn round(root: &Path, ask: Round) -> Result<Report, String> {
    let mut go = round::Round {
        commit: ask.files,
        message: ask.message,
        push: ask.push,
    };
    if ask.auto {
        let s = settings::load(root);
        go.push = s.push;
        if s.commit {
            let written = live().get(root).map(|l| l.written.clone());
            go.commit.extend(written.unwrap_or_default());
        }
    }
    work(root, "Syncing…", || {
        let done = round::sync_once(root, &go, &round::checker_errors);
        if let Some(l) = live().get_mut(root) {
            if done.as_ref().is_ok_and(|r| r.committed > 0) {
                // Only what this round sent: files saved while it ran wait for the next.
                l.written.retain(|f| !go.commit.contains(f));
            }
            l.state.trouble = done.as_ref().err().cloned().unwrap_or_default();
            if let Ok(report) = &done {
                l.state.last = Some(report.clone());
            }
        }
        let report = done?;
        let pulled = report.pulled;
        Ok((report, pulled))
    })
}

/// Everything that somebody has to choose, and what was chosen lately.
pub fn clashes(root: &Path) -> Result<Clashes, String> {
    let status = read(root, false);
    let settled = clash::settled(root);
    let Some(theirs) = parted(&status) else {
        status?;
        return Ok(Clashes {
            settled,
            ..Clashes::default()
        });
    };
    let met = clash::meet(root, &theirs)?;
    let both = git::run(root, &["rev-parse", "HEAD", &theirs])?;
    if let Some(l) = live().get_mut(root) {
        l.met = Some((both, met.clashing()));
    }
    Ok(Clashes {
        files: met.clashes(root),
        settled,
    })
}

/// Settle every clash as chosen, and push as a round does.
pub fn settle(root: &Path, ask: &Settle) -> Result<Report, String> {
    let written = live().get(root).map(|l| l.written.clone()).unwrap_or_default();
    let push = settings::load(root).push;
    work(root, "Settling…", || {
        let done = settle_now(root, ask, &written, push);
        if let (Ok(report), Some(l)) = (&done, live().get_mut(root)) {
            l.state.last = Some(report.clone());
            l.state.trouble.clear();
        }
        let report = done?;
        let pulled = report.pulled;
        Ok((report, pulled))
    })
}

fn settle_now(root: &Path, ask: &Settle, written: &BTreeSet<String>, push: bool) -> Result<Report, String> {
    if clash::merging(root) {
        return Err("A merge is half done in git. Finish it there, or take it back, first.".into());
    }
    let status = git::status(root)?;
    let (remote, _) = status
        .remote
        .clone()
        .ok_or("This vault has no remote to sync with.")?;
    let theirs = format!("{remote}/{}", status.branch);
    // Saved since the last round: part of what clashes. If that makes a clash another one, its choice
    // no longer counts and it is looked at again.
    let unsent = clash::unpublished(root, &status, &theirs);
    if let Some(other) = unsent.iter().find(|f| !written.contains(*f)) {
        return Err(format!(
            "{other} has changes that aren't published, made outside Lorewright. Publish it first."
        ));
    }
    if !unsent.is_empty() {
        git::commit(root, &unsent, &round::message_for(&unsent))?;
    }
    let met = clash::meet(root, &theirs)?;
    if met.clashing().is_none() {
        return Err("Nothing clashes any more. Sync brings the changes in.".into());
    }
    met.settled_by(&ask.choices)?;
    let before = round::fresh_safety_ref(root);
    let marked = git::run(root, &["update-ref", &before, "HEAD", ""]).is_ok();
    let told = ask.choices.iter().map(|c| {
        let picks: Vec<&str> = c.picks.iter().map(|p| word(*p)).collect();
        format!("{}: {}", c.file, picks.join(", "))
    });
    let told: Vec<String> = told.collect();
    let message = format!(
        "Merge changes from {remote}\n\nSettled in Lorewright:\n{}",
        told.join("\n")
    );
    if let Err(e) = met.finish(root, &message, &ask.choices) {
        if marked {
            let _ = git::run(root, &["update-ref", "-d", &before]);
        }
        return Err(format!("Nothing was changed: {e}"));
    }
    let round = round::Round {
        push,
        ..round::Round::default()
    };
    // It is settled whatever comes now: a push that has to wait goes with the next round.
    let mut report = round::sync_once(root, &round, &round::checker_errors).unwrap_or_else(|e| Report {
        waiting: vec![e],
        ..Report::default()
    });
    report.settled = told.len();
    report.pulled += status.behind;
    report.committed += unsent.len();
    report.safety_ref = marked.then_some(before);
    Ok(report)
}

fn word(pick: Pick) -> &'static str {
    match pick {
        Pick::Mine => "mine",
        Pick::Theirs => "theirs",
        Pick::Both => "both",
    }
}

pub fn connect(root: &Path, url: &str) -> Result<Done, String> {
    let url = url.trim();
    if url.is_empty() || url.starts_with('-') {
        return Err("That isn't a repository's address.".into());
    }
    work(root, "Connecting…", || {
        github::connect(root, url)?;
        let line = "Will publish there.".into();
        Ok((Done { line }, 0))
    })
}

pub fn configure(root: &Path, changes: Configure) -> Result<Settings, String> {
    let mut to = settings::load(root);
    changes.apply(&mut to);
    settings::save(root, &to)?;
    let mut all = live();
    let l = all.entry(root.to_path_buf()).or_default();
    l.state.settings = to.clone();
    drop(all);
    tell(root, false);
    Ok(to)
}

/// How things stood when last looked.
pub fn state(root: &Path) -> State {
    live().get(root).map(|l| l.state.clone()).unwrap_or_default()
}
