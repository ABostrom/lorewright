//! Keeping a vault in step with its git remote: what changed, pull, and publish (commit + push).
//! Plain git, for any host; GitHub's own parts are in [`crate::github`]. Runs the user's own
//! `git`, so their usual sign-in (credential manager, gh) is used.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

/// One changed file, as `git status` reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// Two-letter status: index then worktree (`" M"`, `"??"`, `" D"`, `"R "`...).
    pub code: String,
    pub path: String,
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

fn git(root: &Path) -> Command {
    let mut c = Command::new("git");
    c.arg("-C").arg(root).env("GIT_TERMINAL_PROMPT", "0");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        c.creation_flags(0x0800_0000); // no console window
    }
    c
}

pub(crate) fn run(root: &Path, args: &[&str]) -> Result<String, String> {
    run_with(root, args, None)
}

fn run_with(root: &Path, args: &[&str], input: Option<&[u8]>) -> Result<String, String> {
    let mut cmd = git(root);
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

/// Whether the folder is in a git repository.
pub fn is_repo(root: &Path) -> bool {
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
pub fn publish_remote(root: &Path) -> Option<(String, String)> {
    let remotes = remotes(root);
    let named = crate::sync::Settings::load(root).remote;
    let upstream = run(root, &["rev-parse", "--abbrev-ref", "@{upstream}"])
        .ok()
        .and_then(|s| s.trim().split('/').next().map(str::to_string));
    let by_name = |want: &str| remotes.iter().find(|(n, _)| n == want);
    named
        .as_deref()
        .and_then(by_name)
        .or_else(|| crate::github::pick(&remotes))
        .or_else(|| upstream.as_deref().and_then(by_name))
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

/// What has changed, and how far this branch is from the remote's (without fetching).
pub fn status(root: &Path) -> Result<Status, String> {
    // A repository with no commits yet still has a branch name (rev-parse can't name it).
    let branch = run(root, &["rev-parse", "--abbrev-ref", "HEAD"])
        .or_else(|_| run(root, &["symbolic-ref", "--short", "HEAD"]))?
        .trim()
        .to_string();
    // Porcelain paths run from the repository's top; a vault in a sub-folder of one wants them
    // from its own root (they go back to git as pathspecs, which run from there), and only its own.
    let prefix = run(root, &["rev-parse", "--show-prefix"])?.trim().to_string();
    let changes = parse_changes(&run(
        root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--",
            ".",
        ],
    )?)
    .into_iter()
    .filter_map(|c| {
        Some(Change {
            path: c.path.strip_prefix(prefix.as_str())?.to_string(),
            ..c
        })
    })
    .collect();
    let remote = publish_remote(root);
    let (mut ahead, mut behind) = (0, 0);
    if let Some((name, _)) = &remote {
        let range = format!("HEAD...{name}/{branch}");
        if let Ok(s) = run(root, &["rev-list", "--left-right", "--count", &range]) {
            let mut n = s.split_whitespace().map(|x| x.parse().unwrap_or(0));
            ahead = n.next().unwrap_or(0);
            behind = n.next().unwrap_or(0);
        } else if run(root, &["rev-parse", "HEAD"]).is_ok() {
            // The remote has no such branch yet: everything here is new to it.
            ahead = run(root, &["rev-list", "--count", "HEAD"])
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0);
        }
    }
    Ok(Status {
        branch,
        remote,
        ahead,
        behind,
        changes,
    })
}

/// Fetch the remote's copy of this branch.
pub fn fetch(root: &Path) -> Result<(), String> {
    let s = status(root)?;
    let (name, _) = s.remote.ok_or("this vault has no remote to fetch from")?;
    run(root, &["fetch", &name, &s.branch]).map(|_| ())
}

/// Bring in what the remote has: fast-forward when possible, otherwise merge. Local edits that
/// aren't committed stay as they are; git refuses (and nothing changes) if the merge would touch them.
pub fn pull(root: &Path) -> Result<String, String> {
    fetch(root)?;
    let s = status(root)?;
    let (name, _) = s.remote.clone().ok_or("no remote")?;
    if s.behind == 0 {
        return Ok("Already up to date.".into());
    }
    let theirs = format!("{name}/{}", s.branch);
    if run(root, &["merge", "--ff-only", &theirs]).is_ok() {
        return Ok(format!("Brought in {} change(s).", s.behind));
    }
    match run(root, &["merge", "--no-edit", &theirs]) {
        Ok(_) => Ok(format!("Merged {} change(s) from {name}.", s.behind)),
        Err(e) => {
            // Name the files both sides changed, before the merge is undone.
            let both: Vec<String> = run(root, &["diff", "--name-only", "--diff-filter=U"])
                .unwrap_or_default()
                .lines()
                .map(str::to_string)
                .collect();
            let _ = run(root, &["merge", "--abort"]);
            if both.is_empty() {
                Err(format!("Couldn't merge cleanly, so nothing was changed. {e}"))
            } else {
                Err(format!(
                    "{} changed both here and on {name}, so nothing was changed. Settle {} in git \
                     (or GitHub Desktop) and sync again.",
                    both.join(", "),
                    if both.len() == 1 { "it" } else { "them" }
                ))
            }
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
/// bring in the remote's changes and push. With no paths, pushes what is already committed.
pub fn publish(root: &Path, paths: &[String], message: &str) -> Result<String, String> {
    before_push(root, paths)?;
    let mut said = Vec::new();
    if !paths.is_empty() {
        commit(root, paths, message)?;
        said.push(format!("Committed {} file(s).", paths.len()));
    }
    let s = status(root)?;
    let (name, _) = s.remote.clone().ok_or("this vault has no remote to publish to")?;
    // The remote may have moved on (another computer, a cloud edit): take that in first.
    if fetch(root).is_ok() && status(root)?.behind > 0 {
        said.push(pull(root)?);
    }
    run(root, &["push", &name, &format!("HEAD:refs/heads/{}", s.branch)])?;
    said.push(format!("Published to {name}."));
    after_push(root, paths);
    Ok(said.join(" "))
}

/// Ask the plugins' `publish.before` gates; a refusal stops the push.
pub fn before_push(root: &Path, paths: &[String]) -> Result<(), String> {
    use lorewright_core::hook::{self, HookCx};
    let cx = HookCx {
        root: Some(root),
        files: paths,
        ..HookCx::new(hook::PUBLISH_BEFORE)
    };
    hook::gate(&cx).map_err(|r| format!("not published: {r}"))
}

/// Tell the plugins' `publish.done` hooks; their edits are one undoable change (not pushed).
pub fn after_push(root: &Path, paths: &[String]) {
    use lorewright_core::hook::{self, HookCx};
    if !hook::listening(hook::PUBLISHED) {
        return;
    }
    let Ok(vault) = lorewright_core::Vault::open(root) else {
        return;
    };
    let schema = lorewright_core::Schema::load(&root.join(".types")).ok();
    let mut ops = lorewright_core::ops::Ops::new(&vault, schema.as_ref(), "after publishing");
    let cx = HookCx {
        root: Some(root),
        vault: Some(&vault),
        schema: schema.as_ref(),
        files: paths,
        ..HookCx::new(hook::PUBLISHED)
    };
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
