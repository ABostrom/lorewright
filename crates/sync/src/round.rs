//! Sync: keep a vault and its remote copy in step without being asked. One `sync_once` is a whole
//! round: move stale git lock files aside, fetch, bring in what changed elsewhere (after leaving a
//! safety ref to come back to), commit the files the app wrote (saves, renames, moves, undo), and
//! push once the checker is happy. The app runs a round when the vault opens and then every few minutes; `lorewright sync`
//! runs one from the command line.
//!
//! What it will never do: force-push, commit a file it wasn't given (edits made in other programs
//! stay uncommitted until published by hand), delete anything, or leave a half-done merge behind.
//! Backups and leftovers ([`git::NEVER_PUBLISHED`]) never show among the changes at all.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lorewright_sync_api::{Report, SafetyRef};

use crate::git::{self, run};

/// Errors the checker finds in the vault on disk, with the rules installed now: sync's push gate.
pub fn checker_errors(root: &Path) -> usize {
    let Ok(v) = lorewright_core::Vault::open(root) else {
        return 1;
    };
    match lorewright_core::Schema::load(&root.join(".types")) {
        Ok(s) => lorewright_core::check::error_count(&lorewright_core::check(&v, &s)),
        Err(_) => 0,
    }
}

/// What a round asked for.
#[derive(Debug, Clone, Default)]
pub struct Round {
    /// Files to commit (paths from the vault root). Only these: nothing else that has changed.
    pub commit: Vec<String>,
    /// The commit message; made from the file names when empty.
    pub message: String,
    pub push: bool,
}

/// Lock files older than this were left by a git that died, not one still running.
const STALE: Duration = Duration::from_secs(10 * 60);

/// Move stale `.git/*.lock` files to `.git/stale-<time>-<name>` (never deleted), so a crashed git
/// doesn't block every later round.
pub fn move_stale_locks(root: &Path) -> Vec<String> {
    let dir = root.join(".git");
    let mut moved = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return moved;
    };
    let now = SystemTime::now();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.ends_with(".lock") {
            continue;
        }
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age >= STALE);
        if old {
            let to = dir.join(format!("stale-{}-{name}", stamp()));
            if std::fs::rename(e.path(), &to).is_ok() {
                moved.push(name);
            }
        }
    }
    moved
}

fn stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Leave a safety ref where the branch is now, by the time, plus a count when rounds share a second.
/// It never overwrites an earlier round's. None when git can't write one.
pub(crate) fn leave_safety_ref(root: &Path) -> Option<String> {
    let base = format!("refs/lorewright/before-sync/{}", stamp());
    let taken = |n: &str| run(root, &["rev-parse", "--verify", "--quiet", n]).is_ok();
    let names = std::iter::once(base.clone()).chain((1..).map(|i| format!("{base}-{i}")));
    for name in names {
        // The empty last word: only where there is no such ref.
        if run(root, &["update-ref", &name, "HEAD", ""]).is_ok() {
            return Some(name);
        }
        if !taken(&name) {
            return None;
        }
    }
    None
}

/// Safety refs left before changes came in, newest first.
pub fn safety_refs(root: &Path) -> Vec<SafetyRef> {
    run(
        root,
        &[
            "for-each-ref",
            "--sort=-refname",
            "--format=%(refname)%09%(objectname:short)%09%(subject)",
            "refs/lorewright/before-sync/",
        ],
    )
    .unwrap_or_default()
    .lines()
    .filter_map(|l| {
        let mut p = l.split('\t');
        Some(SafetyRef {
            name: p.next()?.to_string(),
            commit: p.next()?.to_string(),
            subject: p.next()?.to_string(),
        })
    })
    .collect()
}

/// Commit the round's files that have changed, and nothing else.
fn commit_saved(root: &Path, round: &Round, s: &git::Status, rep: &mut Report) {
    let changed: Vec<&String> = s.changes.iter().map(|c| &c.path).collect();
    let to_commit: Vec<String> = round
        .commit
        .iter()
        .filter(|p| changed.contains(p))
        .cloned()
        .collect();
    if to_commit.is_empty() {
        return;
    }
    let message = if round.message.trim().is_empty() {
        message_for(&to_commit)
    } else {
        round.message.clone()
    };
    match git::commit(root, &to_commit, &message) {
        Ok(()) => rep.committed = to_commit.len(),
        Err(e) => rep.waiting.push(format!("couldn't save the changes: {e}")),
    }
}

/// One round. Errors only when the vault isn't a repository or has nowhere to sync with; anything
/// else that stops a step is reported in `waiting` and the round goes on as far as it safely can.
/// `errors` counts the checker's errors in the vault as it is on disk; it is asked just before a
/// push (after any changes came in), and a push waits while it finds any.
pub fn sync_once(root: &Path, round: &Round, errors: &dyn Fn(&Path) -> usize) -> Result<Report, String> {
    if !git::is_repo(root) {
        return Err(git::NO_REPO.into());
    }
    let mut rep = Report {
        unlocked: move_stale_locks(root),
        ..Default::default()
    };
    let mut s = git::status(root)?;
    let (remote, _) = s.remote.clone().ok_or("This vault has no remote to sync with.")?;
    if s.branch == "HEAD" {
        return Err("Not on a branch (a detached HEAD): sync waits until one is checked out.".into());
    }

    // 1. Bring in what changed elsewhere. If git won't, because the app's own unsaved-to-git
    //    edits touch the same files, commit those first and try once more (a merge, then).
    let fetched = git::fetch(root, &mut s).is_ok();
    rep.offline = !fetched;
    let mut committed_first = false;
    if fetched && s.behind > 0 {
        let safety = leave_safety_ref(root);
        let behind = s.behind;
        let mut pulled = git::bring_in(root, &s);
        if pulled.is_err() {
            commit_saved(root, round, &s, &mut rep);
            committed_first = true;
            // The same again would only end the same.
            if rep.committed > 0 {
                pulled = git::bring_in(root, &s);
            }
        }
        match pulled {
            Ok(_) => {
                rep.pulled = behind;
                rep.safety_ref = safety;
            }
            Err(e) => {
                // Nothing came in, so there is nothing to go back to: don't pile up refs while
                // a conflict waits.
                if let Some(name) = safety {
                    let _ = run(root, &["update-ref", "-d", &name]);
                }
                rep.waiting.push(format!("couldn't bring changes in: {e}"));
            }
        }
        if rep.pulled > 0 || rep.committed > 0 {
            s = git::status(root)?;
        }
    }

    // 2. Commit what the app wrote, and only that.
    if !committed_first {
        commit_saved(root, round, &s, &mut rep);
        if rep.committed > 0 {
            s = git::status(root)?;
        }
    }

    // 3. Publish: never with checker errors, never when behind (that would need a force), never
    //    forced.
    if round.push && fetched && s.ahead > 0 {
        let found = errors(root);
        if found > 0 {
            rep.waiting
                .push(format!("not published: the checker finds {found} error(s)"));
        } else if s.behind > 0 {
            rep.waiting
                .push("not published: changes elsewhere need bringing in first".into());
        } else {
            let sent = outgoing(root, &remote, &s.branch);
            let push = || run(root, &["push", &remote, &format!("HEAD:refs/heads/{}", s.branch)]);
            match git::before_push(root, &sent).map(|()| push()) {
                Ok(Ok(_)) => {
                    rep.pushed = s.ahead;
                    git::after_push(root, &sent);
                }
                Ok(Err(e)) => rep.waiting.push(format!("not published: {e}")),
                Err(refused) => rep.waiting.push(refused),
            }
        }
    }
    Ok(rep)
}

/// The files the commits about to be pushed change, so the `publish.before` gates and
/// `publish.done` handlers see what goes out. Empty when the branch isn't on the remote yet.
fn outgoing(root: &Path, remote: &str, branch: &str) -> Vec<String> {
    run(
        root,
        &["diff", "--name-only", &format!("{remote}/{branch}"), "HEAD", "--"],
    )
    .map(|o| o.lines().filter(|l| !l.is_empty()).map(String::from).collect())
    .unwrap_or_default()
}

/// "Edit Kelder Range, Eastspur Beck and 3 more" from the files.
pub fn message_for(paths: &[String]) -> String {
    let names: Vec<&str> = paths
        .iter()
        .filter(|p| p.ends_with(".md"))
        .filter_map(|p| p.rsplit('/').next())
        .map(|f| f.trim_end_matches(".md"))
        .collect();
    let map = paths.iter().any(|p| p.starts_with("maps/"));
    match names.len() {
        0 if map => "Map edits".into(),
        0 => "Edits in Lorewright".into(),
        1..=3 => format!("Edit {}", names.join(", ")),
        n => format!("Edit {} and {} more", names[..2].join(", "), n - 2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn sh(dir: &Path, args: &[&str]) -> String {
        let o = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8_lossy(&o.stdout).into_owned()
    }

    /// A file's text, whichever line ends this machine's git gives it.
    fn read(dir: &Path, file: &str) -> String {
        std::fs::read_to_string(dir.join(file))
            .unwrap()
            .replace("\r\n", "\n")
    }

    fn clone(tmp: &Path, hub: &Path, name: &str) -> std::path::PathBuf {
        let d = tmp.join(name);
        sh(tmp, &["clone", "-q", hub.to_str().unwrap(), d.to_str().unwrap()]);
        for (k, v) in [("user.name", "t"), ("user.email", "t@example.com")] {
            sh(&d, &["config", k, v]);
        }
        d
    }

    #[test]
    fn a_round_pulls_commits_only_what_it_was_given_and_pushes() {
        let tmp = std::env::temp_dir().join(format!("lw-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let hub = tmp.join("hub.git");
        sh(
            &tmp,
            &["init", "-q", "--bare", "-b", "main", hub.to_str().unwrap()],
        );
        let seed = clone(&tmp, &hub, "seed");
        std::fs::write(seed.join("a.md"), "a\n").unwrap();
        std::fs::write(seed.join("b.md"), "b\n").unwrap();
        sh(&seed, &["add", "."]);
        sh(&seed, &["commit", "-qm", "start"]);
        sh(&seed, &["push", "-q", "origin", "main"]);

        let pc = clone(&tmp, &hub, "pc");
        let cloud = clone(&tmp, &hub, "cloud");
        // Elsewhere, a change is published.
        std::fs::write(cloud.join("b.md"), "b from the cloud\n").unwrap();
        sh(&cloud, &["commit", "-qam", "cloud edit"]);
        sh(&cloud, &["push", "-q", "origin", "main"]);
        // Here: a note saved in the app, and an edit made elsewhere that must stay uncommitted.
        std::fs::write(pc.join("a.md"), "a saved in the app\n").unwrap();
        std::fs::write(pc.join("notes.md"), "scratch\n").unwrap();
        // A lock left by a git that died long ago.
        let lock = pc.join(".git").join("index.lock");
        std::fs::write(&lock, "").unwrap();
        let old = SystemTime::now() - Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&lock)
            .unwrap()
            .set_modified(old)
            .unwrap();

        let round = Round {
            commit: vec!["a.md".into()],
            push: true,
            ..Default::default()
        };
        let rep = sync_once(&pc, &round, &|_| 0).unwrap();
        assert_eq!(rep.unlocked, vec!["index.lock".to_string()]);
        assert!(!lock.exists());
        assert_eq!(rep.pulled, 1, "{rep:?}");
        assert!(rep.safety_ref.is_some());
        assert_eq!(rep.committed, 1);
        assert_eq!(rep.pushed, 1, "{rep:?}");
        assert_eq!(read(&pc, "b.md"), "b from the cloud\n");
        // The scratch file was never committed.
        assert!(sh(&pc, &["status", "--porcelain"]).contains("notes.md"));
        assert_eq!(safety_refs(&pc).len(), 1);

        // The other side gets it on its next round.
        let rep = sync_once(&cloud, &Round::default(), &|_| 0).unwrap();
        assert_eq!(rep.pulled, 1);
        assert_eq!(read(&cloud, "a.md"), "a saved in the app\n");

        // Checker errors hold a push back; the commit waits for the next round.
        std::fs::write(pc.join("a.md"), "again\n").unwrap();
        let rep = sync_once(
            &pc,
            &Round {
                commit: vec!["a.md".into()],
                push: true,
                ..Default::default()
            },
            &|_| 2,
        )
        .unwrap();
        assert_eq!((rep.committed, rep.pushed), (1, 0));
        assert!(rep.waiting[0].contains("checker"));

        // Both sides edit the same line: nothing is half-merged, the edit stays, nothing is pushed.
        std::fs::write(cloud.join("a.md"), "cloud says\n").unwrap();
        sh(&cloud, &["commit", "-qam", "clash"]);
        sh(&cloud, &["push", "-q", "origin", "main"]);
        let rep = sync_once(
            &pc,
            &Round {
                push: true,
                ..Default::default()
            },
            &|_| 0,
        )
        .unwrap();
        assert_eq!(rep.pulled, 0);
        assert_eq!(rep.pushed, 0);
        assert!(!rep.waiting.is_empty());
        assert!(!pc.join(".git").join("MERGE_HEAD").exists());
        assert_eq!(read(&pc, "a.md"), "again\n");
        // It says which file, and leaves no safety ref behind for a pull that didn't happen.
        assert!(rep.waiting[0].contains("a.md changed both here"), "{rep:?}");
        assert!(rep.safety_ref.is_none());
        assert_eq!(safety_refs(&pc).len(), 1);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// A note saved in the app that the other side also changed (other lines): git won't pull
    /// over the uncommitted edit, so the round commits it first and merges.
    #[test]
    fn a_saved_edit_to_a_file_changed_elsewhere_is_committed_then_merged() {
        let tmp = std::env::temp_dir().join(format!("lw-sync-both-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let hub = tmp.join("hub.git");
        sh(
            &tmp,
            &["init", "-q", "--bare", "-b", "main", hub.to_str().unwrap()],
        );
        let seed = clone(&tmp, &hub, "seed");
        std::fs::write(seed.join("a.md"), "one\ntwo\nthree\nfour\nfive\n").unwrap();
        sh(&seed, &["add", "."]);
        sh(&seed, &["commit", "-qm", "start"]);
        sh(&seed, &["push", "-q", "origin", "main"]);
        let (pc, cloud) = (clone(&tmp, &hub, "pc"), clone(&tmp, &hub, "cloud"));
        std::fs::write(cloud.join("a.md"), "ONE\ntwo\nthree\nfour\nfive\n").unwrap();
        sh(&cloud, &["commit", "-qam", "cloud"]);
        sh(&cloud, &["push", "-q", "origin", "main"]);
        std::fs::write(pc.join("a.md"), "one\ntwo\nthree\nfour\nFIVE\n").unwrap();
        let round = Round {
            commit: vec!["a.md".into()],
            push: true,
            ..Default::default()
        };
        let rep = sync_once(&pc, &round, &|_| 0).unwrap();
        assert_eq!((rep.committed, rep.pulled), (1, 1), "{rep:?}");
        assert!(rep.waiting.is_empty(), "{rep:?}");
        assert!(rep.pushed > 0);
        assert_eq!(read(&pc, "a.md"), "ONE\ntwo\nthree\nfour\nFIVE\n");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Two rounds in the same second get different safety refs, so a failed pull's cleanup can't
    /// delete the ref an earlier round left.
    #[test]
    fn rounds_in_the_same_second_keep_separate_safety_refs() {
        let tmp = std::env::temp_dir().join(format!("lw-sync-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        sh(&tmp, &["init", "-q"]);
        for (k, v) in [("user.name", "t"), ("user.email", "t@example.com")] {
            sh(&tmp, &["config", k, v]);
        }
        sh(&tmp, &["commit", "-q", "--allow-empty", "-m", "start"]);
        let first = leave_safety_ref(&tmp).unwrap();
        let second = leave_safety_ref(&tmp).unwrap();
        assert_ne!(first, second);
        assert!(second.starts_with(&first) || stamp_of(&second) > stamp_of(&first));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    fn stamp_of(r: &str) -> u64 {
        r.rsplit('/')
            .next()
            .unwrap()
            .split('-')
            .next()
            .unwrap()
            .parse()
            .unwrap()
    }

    /// The publish hooks are told which files the outgoing commits change.
    #[test]
    fn outgoing_lists_the_files_about_to_be_pushed() {
        let tmp = std::env::temp_dir().join(format!("lw-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let hub = tmp.join("hub.git");
        sh(
            &tmp,
            &["init", "-q", "--bare", "-b", "main", hub.to_str().unwrap()],
        );
        let pc = clone(&tmp, &hub, "pc");
        std::fs::write(pc.join("a.md"), "a\n").unwrap();
        sh(&pc, &["add", "."]);
        sh(&pc, &["commit", "-qm", "start"]);
        // Not on the remote yet: nothing to compare with.
        assert!(outgoing(&pc, "origin", "main").is_empty());
        sh(&pc, &["push", "-q", "origin", "main"]);
        std::fs::write(pc.join("b.md"), "b\n").unwrap();
        std::fs::write(pc.join("a.md"), "a2\n").unwrap();
        sh(&pc, &["add", "."]);
        sh(&pc, &["commit", "-qm", "more"]);
        assert_eq!(outgoing(&pc, "origin", "main"), ["a.md", "b.md"]);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// A repository just made on GitHub has no branch to fetch, which isn't being offline.
    #[test]
    fn the_first_round_publishes_to_an_empty_remote() {
        let tmp = tempfile::tempdir().unwrap();
        let hub = tmp.path().join("hub.git");
        sh(
            tmp.path(),
            &["init", "-q", "--bare", "-b", "main", hub.to_str().unwrap()],
        );
        let pc = clone(tmp.path(), &hub, "pc");
        std::fs::write(pc.join("a.md"), "a\n").unwrap();
        sh(&pc, &["add", "."]);
        sh(&pc, &["commit", "-qm", "start"]);
        let round = Round {
            push: true,
            ..Default::default()
        };
        let rep = sync_once(&pc, &round, &|_| 0).unwrap();
        assert_eq!((rep.offline, rep.pushed), (false, 1), "{rep:?}");
        std::fs::rename(&hub, tmp.path().join("gone.git")).unwrap();
        assert!(sync_once(&pc, &round, &|_| 0).unwrap().offline);
    }

    #[test]
    fn a_vault_without_git_says_so() {
        let tmp = tempfile::tempdir().unwrap();
        for said in [
            git::status(tmp.path()).map(|_| ()),
            git::pull(tmp.path()).map(|_| ()),
        ] {
            assert_eq!(said.unwrap_err(), git::NO_REPO);
        }
    }
}
