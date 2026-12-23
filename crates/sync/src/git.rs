//! Keeping a vault in step with its git remote: what changed, pull, and publish (commit + push).
//! Plain git, for any host; GitHub's own parts are in [`crate::github`]. Runs the user's own
//! `git`, so their usual sign-in (credential manager, gh) is used.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use lorewright_sync_api as api;

use crate::clash;

/// One changed file, as `git status` reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// Two-letter status: index then worktree (`" M"`, `"??"`, `" D"`, `"R "`...).
    pub code: String,
    pub path: String,
}

impl Status {
    /// As the contract has it. `fresh` says whether a file's change was made in Lorewright lately.
    pub fn told(&self, mut fresh: impl FnMut(&str) -> bool) -> api::Status {
        api::Status {
            branch: self.branch.clone(),
            remote: self.remote.clone().map(|(name, url)| api::Remote {
                service: crate::github::is_github(&url).then(|| "GitHub".into()),
                name,
                url,
            }),
            ahead: self.ahead,
            behind: self.behind,
            changes: (self.changes.iter())
                .map(|c| api::Change {
                    file: c.path.clone(),
                    change: c.word().into(),
                    fresh: fresh(&c.path),
                })
                .collect(),
        }
    }
}

impl Change {
    pub fn deleted(&self) -> bool {
        self.code.contains('D')
    }
    pub fn untracked(&self) -> bool {
        self.code == "??"
    }
    /// A plain word for the change.
    pub fn word(&self) -> &'static str {
        if self.untracked() || self.code.contains('A') {
            "new"
        } else if self.deleted() {
            "deleted"
        } else if self.code.contains('R') {
            "renamed"
        } else {
            "changed"
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub branch: String,
    /// The remote publishing goes to, and its URL.
    pub remote: Option<(String, String)>,
    /// Commits here and not on the remote, and there and not here (as of the last fetch).
    pub ahead: usize,
    pub behind: usize,
    pub changes: Vec<Change>,
}

pub(crate) fn git(root: &Path) -> Command {
    let mut c = Command::new("git");
    // Names as they are, not `"caf\\303\\251.md"`.
    c.args(["-c", "core.quotepath=off", "-C"]).arg(root);
    c.env("GIT_TERMINAL_PROMPT", "0");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        c.creation_flags(0x0800_0000); // no console window
    }
    c
}

/// The vault's own `.git` folder, where it has one: what is in there needs no asking git, and starting
/// it is slow on Windows. None in a folder of a bigger repository or a linked worktree.
fn own_git(root: &Path) -> Option<PathBuf> {
    let dir = root.join(".git");
    (dir.join("HEAD").is_file() && std::env::var_os("GIT_DIR").is_none()).then_some(dir)
}

/// A place in git's own folder.
pub(crate) fn in_git(root: &Path, name: &str) -> Result<PathBuf, String> {
    if let Some(dir) = own_git(root) {
        return Ok(dir.join(name));
    }
    let at = run(root, &["rev-parse", "--git-path", name])?;
    Ok(root.join(at.trim_end_matches(['\n', '\r'])))
}

/// The vault's folder from the top of its repository (`wiki/`), empty when it is the top.
pub(crate) fn prefix(root: &Path) -> Result<String, String> {
    if own_git(root).is_some() {
        return Ok(String::new());
    }
    Ok(run(root, &["rev-parse", "--show-prefix"])?.trim().to_string())
}

pub(crate) fn run(root: &Path, args: &[&str]) -> Result<String, String> {
    run_with(root, args, None)
}

pub(crate) fn run_with(root: &Path, args: &[&str], input: Option<&[u8]>) -> Result<String, String> {
    finish(git(root), args, input)
}

pub(crate) fn finish(mut cmd: Command, args: &[&str], input: Option<&[u8]>) -> Result<String, String> {
    cmd.args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("git: {e}"))?;
    if let (Some(data), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(data).map_err(|e| format!("git: {e}"))?;
    }
    let out = child.wait_with_output().map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let msg = err.trim();
        Err(format!(
            "git {}: {}",
            args.first().unwrap_or(&""),
            if msg.is_empty() { "failed" } else { msg }
        ))
    }
}

/// What git answers to a long question, as it is. It answers as it reads, so it is asked on the side.
pub(crate) fn answer(mut cmd: Command, args: &[&str], ask: Vec<u8>) -> Result<Vec<u8>, String> {
    let told = |e: std::io::Error| format!("git: {e}");
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(told)?;
    let stdin = child.stdin.take();
    let asking = std::thread::spawn(move || stdin.map(|mut to| to.write_all(&ask)));
    let out = child.wait_with_output().map_err(told)?;
    let _ = asking.join();
    match out.status.success() {
        true => Ok(out.stdout),
        false => Err(format!("git {} failed", args.first().unwrap_or(&""))),
    }
}

/// Files that are never published: backups and leftovers that tools (a sync, a merge tool, an
/// editor, the operating system) leave in a vault. Each is a name pattern (`*` for any run of
/// characters) matched against every part of a path, so a folder that matches hides everything in
/// it. Lorewright keeps these in the repository's `.git/info/exclude` (never committed, so no vault
/// needs a `.gitignore` for them), and leaves them out of [`status`] even where it can't write that.
pub const NEVER_PUBLISHED: &[&str] = &[
    // Copies kept by a sync or a by-hand pull before it changed anything.
    ".sync-backup*",
    "*.sync-backup",
    // Left by merges and merge tools.
    "*.orig",
    "*.rej",
    "*_BACKUP_*",
    "*_BASE_*",
    "*_LOCAL_*",
    "*_REMOTE_*",
    // Half-written files (Lorewright's own `*.json.tmp` included) and editor leftovers.
    "*.tmp",
    "*~",
    "*.swp",
    "~$*",
    ".~lock.*",
    // Operating-system clutter.
    "Thumbs.db",
    "ehthumbs.db",
    "desktop.ini",
    ".DS_Store",
];

const EXCLUDE_START: &str = "# lorewright: never published (kept up to date by Lorewright)";
const EXCLUDE_END: &str = "# lorewright: end";

/// Whether `name` matches `pattern`, where `*` stands for any run of characters. Case is ignored,
/// as on Windows and macOS.
fn name_matches(pattern: &str, name: &str) -> bool {
    let (p, n) = (pattern.to_lowercase(), name.to_lowercase());
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 {
        return p == n;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !n.starts_with(first) || n.len() < first.len() + last.len() || !n.ends_with(last) {
        return false;
    }
    let mut rest = &n[first.len()..n.len() - last.len()];
    for mid in &parts[1..parts.len() - 1] {
        match rest.find(mid) {
            Some(i) => rest = &rest[i + mid.len()..],
            None => return false,
        }
    }
    true
}

/// Whether a path (from the vault's root, `/` between parts) is one that is never published.
pub fn never_published(path: &str) -> bool {
    path.trim_end_matches('/')
        .split(['/', '\\'])
        .any(|part| NEVER_PUBLISHED.iter().any(|p| name_matches(p, part)))
}

/// Keep Lorewright's block of [`NEVER_PUBLISHED`] in the repository's `.git/info/exclude`, so
/// `git status` (here, in GitHub Desktop, anywhere) passes over them. Writes only when the block is
/// missing or out of date; whatever else the file holds stays as it is.
pub fn keep_excludes(root: &Path) -> Result<(), String> {
    let path = in_git(root, "info/exclude")?;
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let block = std::iter::once(EXCLUDE_START)
        .chain(NEVER_PUBLISHED.iter().copied())
        .chain(std::iter::once(EXCLUDE_END))
        .collect::<Vec<_>>()
        .join("\n");
    let mut kept: Vec<&str> = Vec::new();
    let mut inside = false;
    for line in old.lines() {
        if line == EXCLUDE_START {
            inside = true;
        } else if inside && line == EXCLUDE_END {
            inside = false;
        } else if !inside {
            kept.push(line);
        }
    }
    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }
    let mut new = kept.join("\n");
    if !new.is_empty() {
        new.push_str("\n\n");
    }
    new.push_str(&block);
    new.push('\n');
    if new == old {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))
}

/// Whether the folder is in a git repository.
pub fn is_repo(root: &Path) -> bool {
    if own_git(root).is_some() {
        return true;
    }
    // Without asking git where there is plainly none: on a Mac without Apple's developer tools,
    // every start of git asks the user to install them.
    let full = root.canonicalize().unwrap_or_else(|_| root.into());
    if !full.ancestors().any(|d| d.join(".git").exists()) {
        return false;
    }
    run(root, &["rev-parse", "--is-inside-work-tree"]).is_ok_and(|s| s.trim() == "true")
}

/// The repository's remotes, as (name, push address).
pub fn remotes(root: &Path) -> Vec<(String, String)> {
    let Ok(list) = run(root, &["remote", "-v"]) else {
        return Vec::new();
    };
    list.lines()
        .filter(|l| l.ends_with("(push)"))
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            Some((it.next()?.to_string(), it.next()?.to_string()))
        })
        .collect()
}

/// The remote to publish to: the one `.lorewright/sync.toml` names (`remote = "x"`), else the
/// GitHub one ([`crate::github::pick`]), else the branch's upstream remote, else `origin`, else
/// the first.
fn publish_remote(root: &Path, upstream: Option<&str>) -> Option<(String, String)> {
    let remotes = remotes(root);
    let named = crate::settings::load(root).remote;
    let upstream = upstream.and_then(|s| s.split('/').next());
    let by_name = |want: &str| remotes.iter().find(|(n, _)| n == want);
    named
        .as_deref()
        .and_then(by_name)
        .or_else(|| crate::github::pick(&remotes))
        .or_else(|| upstream.and_then(by_name))
        .or_else(|| by_name("origin"))
        .or(remotes.first())
        .cloned()
}

/// Add a remote, or repoint it if it exists.
pub fn set_remote(root: &Path, name: &str, url: &str) -> Result<(), String> {
    if run(root, &["remote", "get-url", name]).is_ok() {
        run(root, &["remote", "set-url", name, url]).map(|_| ())
    } else {
        run(root, &["remote", "add", name, url]).map(|_| ())
    }
}

/// Parse `git status --porcelain=v1 -z` output.
pub fn parse_changes(z: &str) -> Vec<Change> {
    let mut out = Vec::new();
    let mut it = z.split('\0').filter(|s| !s.is_empty());
    while let Some(entry) = it.next() {
        if entry.len() < 4 {
            continue;
        }
        let code = entry[..2].to_string();
        let path = entry[3..].to_string();
        if code.contains('R') || code.contains('C') {
            it.next(); // the old name
        }
        out.push(Change { code, path });
    }
    out
}

/// [`run`] without taking git's lock to tidy its index, so that looking at the vault never makes a
/// commit running beside it fail.
fn quietly(root: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = git(root);
    cmd.env("GIT_OPTIONAL_LOCKS", "0");
    finish(cmd, args, None)
}

/// Why nothing about git works in a vault without it.
pub(crate) const NO_REPO: &str = "This vault isn't a git repository.";

/// The first line of `git status --branch`: `main...origin/main [ahead 1, behind 2]`.
#[derive(Debug, Default, PartialEq)]
struct Tip {
    branch: String,
    /// The branch it follows (`origin/main`), and how far this one is ahead of it and behind.
    upstream: Option<String>,
    apart: Option<(usize, usize)>,
}

fn parse_tip(line: &str) -> Tip {
    // Before the first commit, and on no branch.
    let line = ["No commits yet on ", "Initial commit on "]
        .iter()
        .find_map(|p| line.strip_prefix(p))
        .unwrap_or(line);
    if line == "HEAD (no branch)" {
        return Tip {
            branch: "HEAD".into(),
            ..Tip::default()
        };
    }
    let Some((branch, rest)) = line.split_once("...") else {
        return Tip {
            branch: line.into(),
            ..Tip::default()
        };
    };
    let (upstream, how) = match rest.split_once(" [") {
        Some((u, how)) => (u, how.trim_end_matches(']')),
        None => (rest, ""),
    };
    let mut apart = Some((0, 0));
    for part in how.split(", ").filter(|p| !p.is_empty()) {
        let n = part
            .split_once(' ')
            .and_then(|(way, n)| Some((way, n.parse().ok()?)));
        apart = match (apart, n) {
            (Some((_, behind)), Some(("ahead", n))) => Some((n, behind)),
            (Some((ahead, _)), Some(("behind", n))) => Some((ahead, n)),
            // `gone`, or `different` where git is told not to count.
            _ => None,
        };
    }
    Tip {
        branch: branch.into(),
        upstream: Some(upstream.into()),
        apart,
    }
}

/// What has changed, and how far this branch is from the remote's (without fetching).
pub fn status(root: &Path) -> Result<Status, String> {
    // Porcelain paths run from the repository's top; a vault in a sub-folder of one wants them
    // from its own root (they go back to git as pathspecs, which run from there), and only its own.
    let prefix = prefix(root).map_err(|e| if is_repo(root) { e } else { NO_REPO.into() })?;
    // Backups and leftovers stay out of the list: through git's own exclude file where it can be
    // written, and by name here either way (a file git already tracks still shows when it changes).
    let _ = keep_excludes(root);
    let said = quietly(
        root,
        &[
            "status",
            "--porcelain=v1",
            "--branch",
            "-z",
            "--untracked-files=all",
            "--",
            ".",
        ],
    )?;
    let (tip, changes) = said.split_once('\0').unwrap_or((&said, ""));
    let tip = parse_tip(tip.strip_prefix("## ").unwrap_or(tip));
    let changes = parse_changes(changes)
        .into_iter()
        .filter_map(|c| {
            Some(Change {
                path: c.path.strip_prefix(prefix.as_str())?.to_string(),
                ..c
            })
        })
        .filter(|c| !(c.untracked() && never_published(&c.path)))
        .collect();
    let mut s = Status {
        remote: publish_remote(root, tip.upstream.as_deref()),
        branch: tip.branch,
        ahead: 0,
        behind: 0,
        changes,
    };
    match tip.apart {
        Some(n) if tip.upstream == there(&s) => (s.ahead, s.behind) = n,
        _ => count(root, &mut s),
    }
    Ok(s)
}

/// This branch on the remote: `origin/main`.
fn there(s: &Status) -> Option<String> {
    let (name, _) = s.remote.as_ref()?;
    Some(format!("{name}/{}", s.branch))
}

/// Count again how far the branch is from the remote's: all that a fetch can change.
pub(crate) fn count(root: &Path, s: &mut Status) {
    (s.ahead, s.behind) = (0, 0);
    let Some(there) = there(s) else { return };
    let range = format!("HEAD...{there}");
    if let Ok(said) = run(root, &["rev-list", "--left-right", "--count", &range]) {
        let mut n = said.split_whitespace().map(|x| x.parse().unwrap_or(0));
        s.ahead = n.next().unwrap_or(0);
        s.behind = n.next().unwrap_or(0);
    } else {
        // The remote has no such branch yet: everything here is new to it.
        s.ahead = run(root, &["rev-list", "--count", "HEAD"])
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
    }
}

/// Fetch the remote's copy of this branch, and count again how far apart the two are. A remote that has
/// no such branch yet, as a new one hasn't, has nothing to bring in.
pub fn fetch(root: &Path, s: &mut Status) -> Result<(), String> {
    let (name, _) = s.remote.clone().ok_or("this vault has no remote to fetch from")?;
    if let Err(why) = run(root, &["fetch", &name, &s.branch]) {
        // It answers with an error, too, when it was reached and has no branch of that name.
        let branch = format!("refs/heads/{}", s.branch);
        return match run(root, &["ls-remote", "--heads", &name, &branch]) {
            Ok(found) if found.trim().is_empty() => Ok(()),
            _ => Err(why),
        };
    }
    count(root, s);
    Ok(())
}

/// What came in, and a line that says so.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pulled {
    pub commits: usize,
    pub line: String,
}

/// Bring in what the remote has: fast-forward when possible, otherwise merge. Local edits that
/// aren't committed stay as they are; git refuses (and nothing changes) if the merge would touch them.
/// Changes to the same note are put together ([`clash`]), and nothing changes either while somebody has
/// to choose.
pub fn pull(root: &Path) -> Result<Pulled, String> {
    let mut s = status(root)?;
    if !clash::merging(root) {
        fetch(root, &mut s)?;
    }
    bring_in(root, &s)
}

/// [`pull`] of what is fetched already.
pub(crate) fn bring_in(root: &Path, s: &Status) -> Result<Pulled, String> {
    if clash::merging(root) {
        return Err("A merge is half done in git. Finish it there, or take it back, and sync again.".into());
    }
    let (name, _) = s.remote.clone().ok_or("no remote")?;
    if s.behind == 0 {
        return Ok(Pulled {
            commits: 0,
            line: "Already up to date.".into(),
        });
    }
    let theirs = format!("{name}/{}", s.branch);
    if s.ahead == 0 && run(root, &["merge", "--ff-only", &theirs]).is_ok() {
        return Ok(Pulled {
            commits: s.behind,
            line: format!("Brought in {} change(s).", s.behind),
        });
    }
    let merged = Pulled {
        commits: s.behind,
        line: format!("Merged {} change(s) from {name}.", s.behind),
    };
    let met = clash::meet(root, &theirs)?;
    if let Some(files) = clash::said(&met) {
        return Err(format!(
            "{files} changed both here and on {name}, so nothing was changed. Resolve the conflicts under \
             Publish, or with `lorewright settle`."
        ));
    }
    let done = if met.is_clean() {
        run(root, &["merge", "--no-edit", &theirs]).map(drop)
    } else {
        met.finish(root, &format!("Merge changes from {name}"), &[])
    };
    match done {
        Ok(()) => Ok(merged),
        Err(e) => {
            let _ = run(root, &["merge", "--abort"]);
            Err(match clash::unpublished(root, s, &theirs) {
                files if files.is_empty() => format!("Couldn't merge cleanly, so nothing was changed. {e}"),
                files => format!(
                    "{} changed on {name} too, and what you changed here isn't published yet, so nothing \
                     was brought in. Publish it, and the two are put together.",
                    files.join(", ")
                ),
            })
        }
    }
}

/// Commit exactly `paths` (new, changed or deleted files), and nothing else that has changed.
pub fn commit(root: &Path, paths: &[String], message: &str) -> Result<(), String> {
    let list = paths.iter().map(|p| format!("{p}\0")).collect::<String>();
    run_with(
        root,
        &["add", "--all", "--pathspec-from-file=-", "--pathspec-file-nul"],
        Some(list.as_bytes()),
    )?;
    run_with(
        root,
        &[
            "commit",
            "--quiet",
            "-m",
            message,
            "--pathspec-from-file=-",
            "--pathspec-file-nul",
        ],
        Some(list.as_bytes()),
    )?;
    Ok(())
}

/// Commit exactly `paths` (new, changed or deleted files; nothing else that has changed), then
/// bring in the remote's changes and push. With no paths, pushes what is already committed. Answers
/// with what was done, in a line, and how many commits came in on the way.
pub fn publish(root: &Path, paths: &[String], message: &str) -> Result<Pulled, String> {
    before_push(root, paths)?;
    let (mut said, mut commits) = (Vec::new(), 0);
    if !paths.is_empty() {
        commit(root, paths, message)?;
        said.push(format!("Committed {} file(s).", paths.len()));
    }
    let mut s = status(root)?;
    let (name, _) = s.remote.clone().ok_or("this vault has no remote to publish to")?;
    // The remote may have moved on (another computer, a cloud edit): take that in first.
    if fetch(root, &mut s).is_ok() && s.behind > 0 {
        let came = bring_in(root, &s)?;
        commits = came.commits;
        said.push(came.line);
    }
    run(root, &["push", &name, &format!("HEAD:refs/heads/{}", s.branch)])?;
    said.push(format!("Published to {name}."));
    after_push(root, paths);
    Ok(Pulled {
        commits,
        line: said.join(" "),
    })
}

/// Ask the plugins' `publish.before` gates; a refusal stops the push.
pub fn before_push(root: &Path, paths: &[String]) -> Result<(), String> {
    use lorewright_core::hook::{self, HookCx};
    let mut cx = HookCx::new(crate::BEFORE);
    cx.root = Some(root);
    cx.files = paths;
    hook::gate(&cx).map_err(|r| format!("not published: {r}"))
}

/// Tell the plugins' `publish.done` hooks; their edits are one undoable change (not pushed).
pub fn after_push(root: &Path, paths: &[String]) {
    use lorewright_core::hook::{self, HookCx};
    if !hook::listening(crate::DONE) {
        return;
    }
    let Ok(vault) = lorewright_core::Vault::open(root) else {
        return;
    };
    let schema = lorewright_core::Schema::load(&root.join(".types")).ok();
    let mut ops = lorewright_core::ops::Ops::new(&vault, schema.as_ref(), "after publishing");
    let mut cx = HookCx::new(crate::DONE);
    cx.root = Some(root);
    cx.vault = Some(&vault);
    cx.schema = schema.as_ref();
    cx.files = paths;
    if hook::event(&cx, &mut ops) {
        let plan = ops.plan();
        if !plan.is_empty() {
            let _ = plan.commit(lorewright_core::Gate::Block, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(dir: &Path, args: &[&str]) {
        assert!(git(dir).args(args).output().unwrap().status.success(), "{args:?}");
    }

    #[test]
    fn parses_status() {
        let z = " M a.md\0?? new file.md\0R  new.md\0old.md\0 D gone.md\0";
        let c = parse_changes(z);
        assert_eq!(c.len(), 4);
        assert_eq!(c[1].path, "new file.md");
        assert_eq!(c[2].path, "new.md");
        assert_eq!(c[3].word(), "deleted");
    }

    #[test]
    fn reads_how_far_a_branch_is_from_the_one_it_follows() {
        let tip = |line: &str| {
            let t = parse_tip(line);
            (t.branch, t.upstream.unwrap_or_default(), t.apart)
        };
        let s = String::from;
        let on = |apart| (s("main"), s("origin/main"), apart);
        assert_eq!(tip("main...origin/main"), on(Some((0, 0))));
        assert_eq!(tip("main...origin/main [ahead 2]"), on(Some((2, 0))));
        assert_eq!(tip("main...origin/main [ahead 1, behind 3]"), on(Some((1, 3))));
        assert_eq!(tip("main...origin/main [gone]"), on(None));
        assert_eq!(tip("main...origin/main [different]"), on(None));
        assert_eq!(tip("a.b/c"), (s("a.b/c"), s(""), None));
        assert_eq!(tip("No commits yet on main"), (s("main"), s(""), None));
        assert_eq!(tip("HEAD (no branch)"), (s("HEAD"), s(""), None));
    }

    #[test]
    fn publishes_only_what_is_picked() {
        let tmp = std::env::temp_dir().join(format!("lw-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (hub, a) = (tmp.join("hub.git"), tmp.join("a"));
        std::fs::create_dir_all(&a).unwrap();
        sh(
            &tmp,
            &["init", "-q", "--bare", "-b", "main", hub.to_str().unwrap()],
        );
        sh(&a, &["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "t"), ("user.email", "t@example.com")] {
            sh(&a, &["config", k, v]);
        }
        sh(&a, &["remote", "add", "origin", hub.to_str().unwrap()]);
        std::fs::write(a.join("keep.md"), "x").unwrap();
        std::fs::write(a.join("old.md"), "x").unwrap();
        sh(&a, &["add", "."]);
        sh(&a, &["commit", "-qm", "start"]);
        sh(&a, &["push", "-q", "origin", "main"]);

        // A picked edit and deletion, and an unpicked deletion that must stay uncommitted.
        std::fs::write(a.join("keep.md"), "y").unwrap();
        std::fs::write(a.join("new.md"), "n").unwrap();
        std::fs::remove_file(a.join("old.md")).unwrap();
        let s = status(&a).unwrap();
        assert_eq!(s.changes.len(), 3);
        publish(&a, &["keep.md".into(), "new.md".into()], "edits").unwrap();
        let s = status(&a).unwrap();
        assert_eq!(s.ahead, 0);
        assert_eq!(
            s.changes,
            vec![Change {
                code: " D".into(),
                path: "old.md".into()
            }]
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn names_that_are_never_published() {
        for p in [
            ".sync-backup-2026-12-21/vault.bundle",
            "docs/.sync-backup/A.md",
            "docs/A.md.orig",
            "docs/A_BACKUP_1234.md",
            "maps/world.json.tmp",
            "docs/Thumbs.db",
            "docs/sub/DESKTOP.INI",
            "docs/~$Notes.docx",
        ] {
            assert!(never_published(p), "{p}");
        }
        for p in [
            "docs/A.md",
            "docs/Backup plans.md",
            "docs/Original.md",
            ".lorewright/sync.toml",
        ] {
            assert!(!never_published(p), "{p}");
        }
    }

    #[test]
    fn backups_never_show_and_the_exclude_block_is_kept_once() {
        let tmp = std::env::temp_dir().join(format!("lw-git-ex-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".sync-backup-2026-12-21")).unwrap();
        sh(&tmp, &["init", "-q", "-b", "main"]);
        let exclude = tmp.join(".git/info/exclude");
        std::fs::write(&exclude, "# mine\nscratch/\n").unwrap();
        std::fs::write(tmp.join(".sync-backup-2026-12-21/x.bundle"), "b").unwrap();
        std::fs::write(tmp.join("Thumbs.db"), "t").unwrap();
        std::fs::write(tmp.join("A.md"), "a").unwrap();
        let s = status(&tmp).unwrap();
        assert_eq!(s.changes.len(), 1);
        assert_eq!(s.changes[0].path, "A.md");
        // git itself now passes over them too.
        let plain = run(&tmp, &["status", "--porcelain", "--untracked-files=all"]).unwrap();
        assert!(
            !plain.contains("sync-backup") && !plain.contains("Thumbs"),
            "{plain}"
        );
        let once = std::fs::read_to_string(&exclude).unwrap();
        assert!(once.starts_with("# mine\nscratch/\n"));
        status(&tmp).unwrap();
        assert_eq!(std::fs::read_to_string(&exclude).unwrap(), once);
        assert_eq!(once.matches(EXCLUDE_START).count(), 1);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_vault_in_a_sub_folder_sees_and_commits_its_own_files() {
        let tmp = std::env::temp_dir().join(format!("lw-git-sub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (repo, vault) = (tmp.join("repo"), tmp.join("repo").join("lore"));
        std::fs::create_dir_all(vault.join("docs")).unwrap();
        sh(&repo, &["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "t"), ("user.email", "t@example.com")] {
            sh(&repo, &["config", k, v]);
        }
        std::fs::write(repo.join("outside.txt"), "o").unwrap();
        std::fs::write(vault.join("docs").join("A b.md"), "a").unwrap();
        let s = status(&vault).unwrap();
        // Paths from the vault's root, and nothing from outside it.
        assert_eq!(s.changes.len(), 1);
        assert_eq!(s.changes[0].path, "docs/A b.md");
        commit(&vault, &["docs/A b.md".into()], "add").unwrap();
        assert!(status(&vault).unwrap().changes.is_empty());
        let top = status(&repo).unwrap();
        assert_eq!(top.changes.len(), 1, "outside.txt stays uncommitted");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
