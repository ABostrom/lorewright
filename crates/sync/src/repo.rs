//! The code repository a vault documents, read through git: the contract `lorewright.repo`. It
//! never reads what is in a file.
//!
//! The repository is the git repository holding the vault, unless the vault's
//! `.lorewright/repo.toml` names another folder (`root = "../.."`, relative to the vault): for a
//! wiki kept as its own repository inside the code it describes.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    git_told(root, args, String::new())
}

/// [`git`], with something to read on its standard input.
fn git_told(root: &Path, args: &[&str], told: String) -> Result<String, String> {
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
    let run = |mut cmd: Command| {
        if told.is_empty() {
            return cmd.output();
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn()?;
        // Written on the side: git answers as it reads, and would wait for us to take the answers.
        let mut to = child.stdin.take().expect("it was piped");
        let writer = std::thread::spawn(move || to.write_all(told.as_bytes()));
        let out = child.wait_with_output();
        // One that stopped reading early says why itself.
        let _ = writer.join();
        out
    };
    let out = run(cmd).map_err(|e| format!("can't run git (is it installed?): {e}"))?;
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

/// The top of the repository `start` is in, as git says it. Every question needs it and starting git is
/// most of what one costs, so it is remembered for as long as the same `.git` is the nearest.
fn top_of(start: &Path) -> Result<PathBuf, String> {
    static KNOWN: Mutex<BTreeMap<PathBuf, (PathBuf, PathBuf)>> = Mutex::new(BTreeMap::new());
    let full = start.canonicalize().unwrap_or_else(|_| start.to_path_buf());
    let nearest = full.ancestors().map(|a| a.join(".git")).find(|g| g.exists());
    let known = || KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((git, top)) = known().get(&full)
        && nearest.as_ref() == Some(git)
    {
        return Ok(top.clone());
    }
    let top = git(start, &["rev-parse", "--show-toplevel"])
        .map_err(|_| format!("{} isn't in a git repository", start.display()))?;
    let top = PathBuf::from(top.trim());
    if let Some(git) = nearest {
        known().insert(full, (git, top.clone()));
    }
    Ok(top)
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
    let top = top_of(&start)?;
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

/// [`commit`] for many revisions, starting git once.
pub fn commits(root: &Path, revs: &[String]) -> Result<Vec<Option<String>>, String> {
    let asked: Vec<&str> = revs.iter().filter_map(|r| safe_rev(r).ok()).collect();
    if asked.is_empty() {
        return Ok(vec![None; revs.len()]);
    }
    let told = asked.iter().map(|r| format!("{r}^{{commit}}\n")).collect();
    let said = git_told(root, &["cat-file", "--batch-check"], told)?;
    // A line for each: `<sha> commit <size>`, or `<name> missing` (or `ambiguous`).
    let sha = |line: &str| match line.split(' ').collect::<Vec<_>>()[..] {
        [sha, "commit", _] => Some(sha.to_string()),
        _ => None,
    };
    let mut lines = said.lines();
    let mut answer = |r: &String| safe_rev(r).ok().and_then(|_| lines.next()).and_then(sha);
    Ok(revs.iter().map(&mut answer).collect())
}

pub fn has_commit(root: &Path, rev: &str) -> bool {
    commit(root, rev).is_some()
}

/// The most text of folder names to give git: Windows takes a command line of 32,000 characters.
const MOST_NAMES: usize = 24_000;

/// Folders (or files) of the repository to look in, those inside another left out. None for all of it.
struct Within<'a>(Option<Vec<&'a str>>);

impl<'a> Within<'a> {
    fn of(folders: &'a [String]) -> Result<Self, String> {
        let mut all = Vec::new();
        for f in folders {
            let p = f.trim_matches('/');
            if p.split('/').any(|s| s == "..") || f.starts_with('/') || f.contains('\\') {
                return Err(format!("'{f}' isn't a folder inside the repository"));
            }
            all.push(p);
        }
        if all.is_empty() || all.contains(&"") {
            return Ok(Within(None));
        }
        all.sort_unstable();
        let mut kept: Vec<&str> = Vec::new();
        for p in all {
            // Not only the one before: `a-b` sorts between `a` and `a/b`.
            if !kept.iter().rev().any(|k| inside(k, p)) {
                kept.push(p);
            }
        }
        Ok(Within(Some(kept)))
    }

    /// Ask git for file names, giving it the folders unless they are too many for a command line:
    /// then it is asked for everything, and the rest is dropped here.
    fn ask(&self, root: &Path, mut args: Vec<&'a str>) -> Result<Vec<String>, String> {
        args.push("--");
        let Some(folders) = &self.0 else {
            return Ok(lines(git(root, &args)?));
        };
        let few = folders.iter().map(|f| f.len() + 3).sum::<usize>() < MOST_NAMES;
        if few {
            args.extend(folders);
        }
        let mut files = lines(git(root, &args)?);
        if !few {
            files.retain(|f| {
                let up = f.match_indices('/').map(|(i, _)| &f[..i]).chain([f.as_str()]);
                up.into_iter().any(|p| folders.binary_search(&p).is_ok())
            });
        }
        Ok(files)
    }
}

/// Whether `path` is `folder` or in it.
fn inside(folder: &str, path: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Files under these folders of the repository (all of it for none): tracked, plus new ones not
/// ignored.
pub fn files(root: &Path, folders: &[String]) -> Result<Vec<String>, String> {
    Within::of(folders)?.ask(
        root,
        vec![
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "--deduplicate",
        ],
    )
}

/// Files that differ between `rev` and HEAD, under these folders (anywhere for none).
pub fn changed_since(root: &Path, rev: &str, folders: &[String]) -> Result<Vec<String>, String> {
    let r = safe_rev(rev)?;
    let within = Within::of(folders)?;
    // Files whose content differs between `rev` and HEAD: one tree comparison, fast even on
    // big repositories (walking every commit's file list took minutes on a 240,000-file one). Given
    // folders, git skips every tree outside them.
    let asked = within.ask(root, vec!["diff", "--name-only", "--no-renames", r, "HEAD"]);
    let mut out = asked.map_err(|why| match has_commit(root, r) {
        true => why,
        false => format!("no commit '{rev}' in the repository"),
    })?;
    out.sort();
    out.dedup();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn within(folders: &[&str]) -> Option<Vec<String>> {
        let all: Vec<String> = folders.iter().map(|f| f.to_string()).collect();
        let kept = Within::of(&all).unwrap().0;
        kept.map(|k| k.into_iter().map(str::to_string).collect())
    }

    #[test]
    fn folders_inside_others_are_left_out() {
        assert_eq!(
            within(&["a/b", "a-b", "a/", "c/d.h", "a"]).unwrap(),
            ["a", "a-b", "c/d.h"]
        );
        assert_eq!(within(&[]), None);
        assert_eq!(within(&["a", ""]), None);
        for bad in ["../x", "/etc", "a\\b"] {
            assert!(Within::of(&[bad.to_string()]).is_err());
        }
    }

    #[test]
    fn many_names_are_told_apart_in_one_go() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        git(root, &["init", "-q"]).unwrap();
        let me = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let first = ["commit", "-q", "--allow-empty", "-m", "One"];
        git(root, &[&me[..], &first[..]].concat()).unwrap();
        git(root, &[&me[..], &["tag", "-a", "v1", "-m", "v1"][..]].concat()).unwrap();
        let sha = head(root).unwrap();
        let names = [
            "deadbeef1",
            &sha[..9],
            "--all",
            "v1",
            "no such",
            "HEAD",
            "HEAD^{tree}",
        ];
        let one = Some(sha.clone());
        let want = [None, one.clone(), None, one.clone(), None, one, None];
        assert_eq!(commits(root, &names.map(String::from)).unwrap(), want);
        assert_eq!(names.map(|n| commit(root, n)), want);
        assert_eq!(commits(root, &[]).unwrap(), []);
        // More than a pipe holds, both ways.
        let many = vec![sha.clone(); 5000];
        assert!(
            commits(root, &many)
                .unwrap()
                .iter()
                .all(|s| s.as_ref() == Some(&sha))
        );
    }

    #[test]
    fn too_many_folders_for_a_command_line_answer_the_same() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        git(root, &["init", "-q"]).unwrap();
        for f in ["a/x.h", "a-b/y.h", "c/d.h", "c/e.h"] {
            std::fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
            std::fs::write(root.join(f), "").unwrap();
        }
        let few: Vec<String> = ["a", "c/d.h"].map(String::from).into();
        let mut many = few.clone();
        many.extend((0..2000).map(|i| format!("none/such/folder/{i}")));
        let listed = files(root, &few).unwrap();
        assert_eq!(listed, ["a/x.h", "c/d.h"]);
        assert_eq!(files(root, &many).unwrap(), listed);
    }
}
