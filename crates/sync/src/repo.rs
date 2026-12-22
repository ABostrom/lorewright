//! The code repository a vault documents, read through git: the contract `lorewright.repo`, and what
//! extensions have as the `repo` capability. It never reads what is in a file.
//!
//! The repository is the git repository holding the vault, unless the vault's
//! `.lorewright/repo.toml` names another folder (`root = "../.."`, relative to the vault): for a
//! wiki kept as its own repository inside the code it describes.

use std::path::{Path, PathBuf};
use std::process::Command;

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    // The repository's own config can run programs (fsmonitor, hooks, filters): switch off what
    // a read-only query could set off, and skip the system-wide config.
    cmd.arg("-C")
        .arg(root)
        .args(["-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null"])
        // Names with accents as they are, not in octal.
        .args(["-c", "core.quotePath=false"])
        .args(args);
    cmd.env("GIT_CONFIG_NOSYSTEM", "1");
    // Paths are paths: no `*` or `:(magic)` from a plugin's argument.
    cmd.env("GIT_LITERAL_PATHSPECS", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd
        .output()
        .map_err(|e| format!("can't run git (is it installed?): {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.first().copied().unwrap_or(""),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn lines(s: String) -> Vec<String> {
    s.lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

/// The repository root for a vault.
pub fn root(vault: &Path) -> Result<PathBuf, String> {
    #[derive(serde::Deserialize)]
    struct RepoFile {
        root: PathBuf,
    }
    let file = vault.join(".lorewright").join("repo.toml");
    let start = match std::fs::read_to_string(&file) {
        Ok(text) => {
            let r: RepoFile = toml::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
            vault.join(r.root)
        }
        Err(_) => vault.to_path_buf(),
    };
    let top = git(&start, &["rev-parse", "--show-toplevel"])
        .map_err(|_| format!("{} isn't in a git repository", start.display()))?;
    let top = PathBuf::from(top.trim());
    // A repository at the home folder or above it would let a plugin read far more than a
    // project: refuse it.
    if let Some(home) = dirs::home_dir()
        && home.starts_with(&top)
    {
        return Err(format!(
            "{} holds the home folder: point .lorewright/repo.toml at a project's repository",
            top.display()
        ));
    }
    Ok(top)
}

/// A revision a plugin passed: a hash, branch or tag, never an option.
fn safe_rev(rev: &str) -> Result<&str, String> {
    let ok = !rev.is_empty()
        && !rev.starts_with('-')
        && rev
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._/^~-".contains(c));
    if ok {
        Ok(rev)
    } else {
        Err(format!("'{rev}' isn't a commit name"))
    }
}

pub fn head(root: &Path) -> Result<String, String> {
    Ok(git(root, &["rev-parse", "HEAD"])?.trim().to_string())
}

/// The commit a revision names, in full.
pub fn commit(root: &Path, rev: &str) -> Option<String> {
    let commit = format!("{}^{{commit}}", safe_rev(rev).ok()?);
    let sha = git(root, &["rev-parse", "--verify", "--quiet", &commit]).ok()?;
    Some(sha.trim().to_string())
}

pub fn has_commit(root: &Path, rev: &str) -> bool {
    commit(root, rev).is_some()
}

/// Files under a folder of the repository: tracked, plus new ones not ignored.
pub fn files(root: &Path, prefix: &str) -> Result<Vec<String>, String> {
    let p = prefix.trim_matches('/');
    if p.split('/').any(|s| s == "..") || prefix.starts_with('/') || prefix.contains('\\') {
        return Err(format!("'{prefix}' isn't a folder inside the repository"));
    }
    let mut args = vec![
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "--deduplicate",
        "--",
    ];
    if !p.is_empty() {
        args.push(p);
    }
    Ok(lines(git(root, &args)?))
}

/// Files that differ between `rev` and HEAD.
pub fn changed_since(root: &Path, rev: &str) -> Result<Vec<String>, String> {
    let r = safe_rev(rev)?;
    if !has_commit(root, r) {
        return Err(format!("no commit '{rev}' in the repository"));
    }
    // Files whose content differs between `rev` and HEAD: one tree comparison, fast even on
    // big repositories (walking every commit's file list took minutes on a 240,000-file one).
    let mut out = lines(git(
        root,
        &["diff", "--name-only", "--no-renames", r, "HEAD", "--"],
    )?);
    out.sort();
    out.dedup();
    Ok(out)
}
