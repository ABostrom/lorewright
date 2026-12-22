//! A note's history, read from git: every version of it, what changed between two, the notes
//! deleted along the way, and what changed since a day. Nothing here writes.

use std::collections::BTreeSet;
use std::path::Path;

use lorewright_core::vault::Vault;
use lorewright_sync_api::{Changed, Deleted, Version, notes_folder};

use crate::git::run;

/// The folder of the repository this vault sits in, from its top (`""` or `lore/`).
fn prefix(root: &Path) -> Result<String, String> {
    Ok(run(root, &["rev-parse", "--show-prefix"])?.trim().to_string())
}

/// A path git printed (from the repository's top) as a path from the vault's root, if inside it.
fn from_top(prefix: &str, path: &str) -> Option<String> {
    path.strip_prefix(prefix).map(str::to_string)
}

/// Is this path (from the vault's root) a note: Markdown inside the notes folder?
fn is_note(docs: &str, path: &str) -> bool {
    path.ends_with(".md") && path.starts_with(docs)
}

const SEP: char = '\u{1f}';
const FORMAT: &str = "--format=\u{1e}%H\u{1f}%h\u{1f}%ad\u{1f}%an\u{1f}%s";

/// Every commit that touched the file at `path` (from the vault's root), newest first, following
/// it back through moves.
pub fn versions(root: &Path, path: &str) -> Result<Vec<Version>, String> {
    let prefix = prefix(root)?;
    let out = run(
        root,
        &[
            "log",
            "--follow",
            "--date=short",
            "--name-only",
            FORMAT,
            "--",
            path,
        ],
    )?;
    let mut list = Vec::new();
    for rec in out.split('\u{1e}').filter(|r| !r.trim().is_empty()) {
        let mut lines = rec.lines();
        let head: Vec<&str> = lines.next().unwrap_or("").split(SEP).collect();
        if head.len() < 5 {
            continue;
        }
        let file = lines.map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
        list.push(Version {
            n: list.len() + 1,
            sha: head[0].into(),
            short: head[1].into(),
            date: head[2].into(),
            author: head[3].into(),
            subject: head[4].into(),
            path: from_top(&prefix, file).unwrap_or_else(|| path.to_string()),
        });
    }
    Ok(list)
}

/// The file's text at a commit, with Windows line ends made plain.
pub fn text_at(root: &Path, sha: &str, path: &str) -> Result<String, String> {
    if sha.starts_with('-') {
        return Err(format!("'{sha}' isn't a commit"));
    }
    let t = run(root, &["show", &format!("{sha}:./{path}")])?;
    Ok(t.replace("\r\n", "\n"))
}

/// Pick a version by what a person typed: its number in [`versions`] (`1` is the newest), or a
/// commit, tag or other git name.
pub fn pick<'a>(list: &'a [Version], root: &Path, which: &str) -> Result<&'a Version, String> {
    if let Ok(n) = which.parse::<usize>()
        && n >= 1
        && n <= list.len()
        && which.len() < 4
    {
        return Ok(&list[n - 1]);
    }
    let sha = run(
        root,
        &["rev-parse", "--verify", "--quiet", &format!("{which}^{{commit}}")],
    )
    .map_err(|_| format!("no version '{which}' (a number from `versions`, or a commit)"))?;
    let sha = sha.trim();
    // The version current at that commit: the newest one it already has in its past.
    list.iter()
        .find(|v| v.sha == sha || run(root, &["merge-base", "--is-ancestor", &v.sha, sha]).is_ok())
        .ok_or_else(|| format!("the note didn't exist yet at '{which}'"))
}

/// Notes deleted in the history and not in the vault now, newest first. A note that was moved
/// (or deleted and made again) is still there by its name, so it isn't listed.
pub fn deleted(root: &Path, vault: &Vault) -> Result<Vec<Deleted>, String> {
    let prefix = prefix(root)?;
    let docs = notes_folder(vault);
    let out = run(
        root,
        &[
            "log",
            "--diff-filter=D",
            "--no-renames",
            "--date=short",
            "--name-only",
            FORMAT,
            "--",
            ".",
        ],
    )?;
    let mut seen = BTreeSet::new();
    let mut list = Vec::new();
    for rec in out.split('\u{1e}').filter(|r| !r.trim().is_empty()) {
        let mut lines = rec.lines();
        let head: Vec<&str> = lines.next().unwrap_or("").split(SEP).collect();
        if head.len() < 5 {
            continue;
        }
        for file in lines.map(str::trim) {
            let Some(path) = from_top(&prefix, file).filter(|p| is_note(&docs, p)) else {
                continue;
            };
            let name = path
                .rsplit('/')
                .next()
                .unwrap_or(&path)
                .trim_end_matches(".md")
                .to_string();
            let here = matches!(
                vault.resolve(&name),
                Some(lorewright_core::vault::Target::Note(_))
            );
            if here || !seen.insert(name.to_lowercase()) {
                continue;
            }
            list.push(Deleted {
                name,
                path,
                sha: head[0].into(),
                date: head[2].into(),
                subject: head[4].into(),
            });
        }
    }
    Ok(list)
}

/// The commit to compare against for "since `when`": a day (`2026-12-01`, or anything git's
/// `--before` takes, like `3 days ago`) gives the last commit before it; anything else is a commit,
/// tag or branch.
pub fn base(root: &Path, when: &str) -> Result<String, String> {
    if let Ok(s) = run(
        root,
        &["rev-parse", "--verify", "--quiet", &format!("{when}^{{commit}}")],
    ) {
        return Ok(s.trim().to_string());
    }
    let s = run(root, &["rev-list", "-1", &format!("--before={when}"), "HEAD"])?;
    let s = s.trim();
    if s.is_empty() {
        // Nothing that old: everything is new since then.
        return Ok(String::new());
    }
    Ok(s.to_string())
}

/// The vault's notes that changed since `when` ([`base`]), unsaved edits included.
pub fn since(root: &Path, vault: &Vault, when: &str) -> Result<Vec<Changed>, String> {
    let prefix = prefix(root)?;
    let docs = notes_folder(vault);
    let base = base(root, when)?;
    // With no base (a day before the first commit), compare against git's empty tree.
    let from = if base.is_empty() {
        "4b825dc642cb6eb9a060e54bf8d69288fbee4904".to_string()
    } else {
        base
    };
    let out = run(root, &["diff", "--name-status", "-z", "-M", &from, "--", "."])?;
    let mut list = Vec::new();
    let mut it = out.split('\0').filter(|s| !s.is_empty());
    while let Some(code) = it.next() {
        let (change, from, path) = match code.chars().next() {
            Some('R') => {
                let old = it.next().unwrap_or("");
                ("moved", Some(old), it.next().unwrap_or(""))
            }
            Some('A') => ("new", None, it.next().unwrap_or("")),
            Some('D') => ("deleted", None, it.next().unwrap_or("")),
            _ => ("changed", None, it.next().unwrap_or("")),
        };
        let Some(path) = from_top(&prefix, path).filter(|p| is_note(&docs, p)) else {
            continue;
        };
        list.push(Changed {
            change: change.into(),
            path,
            from: from.and_then(|f| from_top(&prefix, f)),
        });
    }
    // Notes not yet known to git count as new.
    if let Ok(z) = run(
        root,
        &["ls-files", "-z", "--others", "--exclude-standard", "--", "."],
    ) {
        for f in z.split('\0').filter(|f| is_note(&docs, f)) {
            list.push(Changed {
                change: "new".into(),
                path: f.to_string(),
                from: None,
            });
        }
    }
    list.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(dir: &Path, args: &[&str]) {
        let ok = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_COMMITTER_DATE", "2026-12-01T10:00:00")
            .env("GIT_AUTHOR_DATE", "2026-12-01T10:00:00")
            .output()
            .unwrap();
        assert!(
            ok.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&ok.stderr)
        );
    }

    fn repo(name: &str) -> std::path::PathBuf {
        let tmp = std::env::temp_dir().join(format!("lw-hist-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("docs/Places")).unwrap();
        sh(&tmp, &["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "t"), ("user.email", "t@example.com")] {
            sh(&tmp, &["config", k, v]);
        }
        tmp
    }

    fn commit(dir: &Path, msg: &str) {
        sh(dir, &["add", "-A"]);
        sh(dir, &["commit", "-qm", msg]);
    }

    #[test]
    fn lists_versions_through_a_move() {
        let r = repo("moves");
        let a = "docs/Places/Millford.md";
        std::fs::write(r.join(a), "---\nsize: village\n---\nA ford.\n").unwrap();
        commit(&r, "add Millford");
        std::fs::write(
            r.join(a),
            "---\nsize: town\nriver: \"[[Kell]]\"\n---\nA ford.\nA mill.\n",
        )
        .unwrap();
        commit(&r, "Millford grows");
        std::fs::create_dir_all(r.join("docs/Towns")).unwrap();
        std::fs::rename(r.join(a), r.join("docs/Towns/Millford.md")).unwrap();
        commit(&r, "move it");

        let v = versions(&r, "docs/Towns/Millford.md").unwrap();
        let subjects: Vec<_> = v.iter().map(|v| v.subject.as_str()).collect();
        assert_eq!(subjects, ["move it", "Millford grows", "add Millford"]);
        assert_eq!(v[0].n, 1);
        assert_eq!(v[2].path, a, "the old path is kept for older versions");
        assert_eq!(v[0].date, "2026-12-01");

        let old = text_at(&r, &v[2].sha, &v[2].path).unwrap();
        let new = text_at(&r, &v[0].sha, &v[0].path).unwrap();
        assert!(old.contains("size: village") && new.contains("A mill."));

        assert_eq!(pick(&v, &r, "2").unwrap().subject, "Millford grows");
        assert_eq!(pick(&v, &r, &v[1].short).unwrap().subject, "Millford grows");
        assert!(pick(&v, &r, "nonsense").is_err());
        // A moved note isn't a deleted one.
        let vault = Vault::open(&r).unwrap();
        assert!(deleted(&r, &vault).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn finds_deleted_notes_and_changes_since() {
        let r = repo("gone");
        std::fs::write(r.join("docs/Places/Gone.md"), "gone").unwrap();
        std::fs::write(r.join("docs/Places/Stays.md"), "stays").unwrap();
        commit(&r, "start");
        let start = run(&r, &["rev-parse", "HEAD"]).unwrap().trim().to_string();
        std::fs::remove_file(r.join("docs/Places/Gone.md")).unwrap();
        commit(&r, "drop Gone");
        std::fs::write(r.join("docs/Places/Stays.md"), "stays, changed").unwrap();
        std::fs::write(r.join("docs/Places/Fresh.md"), "fresh").unwrap();

        let vault = Vault::open(&r).unwrap();
        let d = deleted(&r, &vault).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].name, "Gone");
        assert_eq!(d[0].subject, "drop Gone");

        let s = since(&r, &vault, &start).unwrap();
        let got: Vec<_> = s.iter().map(|c| (c.change.as_str(), c.path.as_str())).collect();
        assert_eq!(
            got,
            [
                ("new", "docs/Places/Fresh.md"),
                ("deleted", "docs/Places/Gone.md"),
                ("changed", "docs/Places/Stays.md"),
            ]
        );
        // A day before anything: every note is new.
        let s = since(&r, &vault, "2000-01-01").unwrap();
        assert!(s.iter().all(|c| c.change == "new"), "{s:?}");

        // The commit before the one that deleted it still has it.
        let text = text_at(&r, &format!("{}^", d[0].sha), &d[0].path).unwrap();
        assert_eq!(text, "gone");
        let _ = std::fs::remove_dir_all(&r);
    }
}
