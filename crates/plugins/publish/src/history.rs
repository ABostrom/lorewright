//! A note's history, read from git: every version of it, what changed between two, the notes
//! deleted along the way, and what changed since a day. Nothing here writes; bringing a version
//! back is an ordinary change ([`restore`]) that goes through the vault's transactions, so it can
//! be previewed, checked and undone like any other.

use std::collections::BTreeSet;
use std::path::Path;

use lorewright_core::note::{Note, split_frontmatter};
use lorewright_core::ops::Ops;
use lorewright_core::vault::Vault;

use crate::git::run;

/// One commit that touched a note.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Version {
    /// 1 for the newest, counting back.
    pub n: usize,
    pub sha: String,
    pub short: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub author: String,
    pub subject: String,
    /// The note's path then (from the vault's root): it differs if the note was moved since.
    pub path: String,
}

/// A note that was deleted and is not back.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Deleted {
    /// Its name.
    pub name: String,
    /// Its path when it went (from the vault's root).
    pub path: String,
    /// The commit that deleted it.
    pub sha: String,
    pub date: String,
    pub subject: String,
}

/// A note changed since some point, and how.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Changed {
    /// `new`, `changed`, `deleted` or `moved`.
    pub change: &'static str,
    /// Path from the vault's root (the new one, for a move).
    pub path: String,
    /// The old path, for a move.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

/// One field that differs between two versions.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct FieldChange {
    pub field: String,
    /// `None` where the field wasn't there.
    pub before: Option<String>,
    pub after: Option<String>,
}

/// What differs between two versions of a note: its fields one by one, and its text as a diff.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Comparison {
    pub fields: Vec<FieldChange>,
    /// A unified diff of the body (no frontmatter); empty when the body is the same.
    pub body: String,
}

impl Comparison {
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.body.is_empty()
    }
}

/// The folder of the repository this vault sits in, from its top (`""` or `lore/`).
fn prefix(root: &Path) -> Result<String, String> {
    Ok(run(root, &["rev-parse", "--show-prefix"])?.trim().to_string())
}

/// A path git printed (from the repository's top) as a path from the vault's root, if inside it.
fn from_top(prefix: &str, path: &str) -> Option<String> {
    path.strip_prefix(prefix).map(str::to_string)
}

/// The notes folder from the vault's root, ending in `/` (`docs/`), or `""` if it is the root.
fn docs_dir(vault: &Vault) -> String {
    let docs = vault
        .docs
        .strip_prefix(&vault.root)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let docs = docs.trim_end_matches('/');
    if docs.is_empty() {
        String::new()
    } else {
        format!("{docs}/")
    }
}

/// A note's path from the vault's root (`docs/Places/Millford.md`).
pub fn note_path(vault: &Vault, i: usize) -> String {
    format!("{}{}", docs_dir(vault), vault.notes[i].rel)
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

fn meta_lines(text: &str) -> Vec<(String, String)> {
    Note::parse(String::new(), text).meta
}

/// Compare two texts of one note: fields in the order the newer has them (then any it dropped),
/// and the body as a unified diff.
pub fn compare(before: &str, after: &str) -> Comparison {
    let (a, b) = (meta_lines(before), meta_lines(after));
    let mut fields = Vec::new();
    for (k, v) in &b {
        let old = a.iter().find(|(x, _)| x == k).map(|(_, v)| v.trim().to_string());
        let new = Some(v.trim().to_string());
        if old != new {
            fields.push(FieldChange {
                field: k.clone(),
                before: old,
                after: new,
            });
        }
    }
    for (k, v) in &a {
        if !b.iter().any(|(x, _)| x == k) {
            fields.push(FieldChange {
                field: k.clone(),
                before: Some(v.trim().to_string()),
                after: None,
            });
        }
    }
    let body = |t: &str| split_frontmatter(t).1.to_string();
    let (x, y) = (body(before), body(after));
    let body = if x == y {
        String::new()
    } else {
        similar::TextDiff::from_lines(&x, &y)
            .unified_diff()
            .context_radius(2)
            .to_string()
    };
    Comparison { fields, body }
}

/// Notes deleted in the history and not in the vault now, newest first. A note that was moved
/// (or deleted and made again) is still there by its name, so it isn't listed.
pub fn deleted(root: &Path, vault: &Vault) -> Result<Vec<Deleted>, String> {
    let prefix = prefix(root)?;
    let docs = docs_dir(vault);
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
    let docs = docs_dir(vault);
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
            change,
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
                change: "new",
                path: f.to_string(),
                from: None,
            });
        }
    }
    list.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(list)
}

/// The path, from the docs folder, of a path from the vault's root.
pub fn docs_rel(vault: &Vault, path: &str) -> Result<String, String> {
    path.strip_prefix(docs_dir(vault).as_str())
        .map(str::to_string)
        .ok_or_else(|| format!("{path} is outside the notes folder"))
}

/// Put an old text back as a change on `ops`: over the note at `path` (from the vault's root) if it
/// is there, or as the file again if it was deleted. Returns a line saying what was done.
pub fn restore(ops: &mut Ops, path: &str, text: &str, what: &str) -> Result<String, String> {
    let rel = docs_rel(ops.vault(), path)?;
    let name = rel
        .rsplit('/')
        .next()
        .unwrap_or(&rel)
        .trim_end_matches(".md")
        .to_string();
    let now = ops.tx_mut().read(&rel);
    if now.as_deref().map(|t| t.replace("\r\n", "\n")) == Some(text.to_string()) {
        return Ok(format!("{name} is already as it was {what}"));
    }
    let back = now.is_none();
    ops.tx_mut().write(&rel, text.to_string());
    Ok(if back {
        format!("{name}: brought back as it was {what}")
    } else {
        format!("{name}: put back as it was {what}")
    })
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
    fn lists_versions_through_a_move_and_compares_them() {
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
        let c = compare(&old, &new);
        assert_eq!(
            c.fields,
            vec![
                FieldChange {
                    field: "size".into(),
                    before: Some("village".into()),
                    after: Some("town".into())
                },
                FieldChange {
                    field: "river".into(),
                    before: None,
                    after: Some("\"[[Kell]]\"".into())
                },
            ]
        );
        assert!(c.body.contains("+A mill."), "{}", c.body);
        assert!(compare(&new, &new).is_empty());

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
        let got: Vec<_> = s.iter().map(|c| (c.change, c.path.as_str())).collect();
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

        // Bring the deleted note back as a change.
        let mut ops = Ops::new(&vault, None, "restore");
        let text = text_at(&r, &format!("{}^", d[0].sha), &d[0].path).unwrap();
        let line = restore(&mut ops, &d[0].path, &text, "on 2026-12-01").unwrap();
        assert!(line.contains("brought back"), "{line}");
        let plan = ops.plan();
        assert_eq!(plan.edits.len(), 1);
        assert_eq!(plan.edits[0].after.as_deref(), Some("gone"));
        let _ = std::fs::remove_dir_all(&r);
    }
}
