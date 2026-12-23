//! What to do when a file changed both here and elsewhere.
//!
//! Git puts changes together line by line, and a paragraph of a note is one line. So what git gives up
//! on is looked at again by the word ([`lorewright_core::merge`]), and only what is left needs somebody
//! to choose. Until they have, nothing in the vault changes: git works the merge out beside it, and
//! once every clash is settled ([`Met::finish`]) the result comes in as a commit like any other.
//!
//! Both versions stay in git's history, and `settled.json` in its folder says what was chosen, so that
//! one can choose again.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, PoisonError};

use lorewright_core::merge::{self, Pick};
use lorewright_sync_api::{Choice, Clash, Clashing, Settled, Side};
use serde::{Deserialize, Serialize};

use crate::git::{Status, answer, finish, git, in_git, prefix, run, run_with};

/// How many settled clashes are remembered.
const KEPT: usize = 30;
/// Git's mode for an ordinary file, and for one that is a program.
const FILES: [&str; 2] = ["100644", "100755"];

/// A version of a file as git keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Blob {
    mode: String,
    oid: String,
}

impl Blob {
    /// Not a link or another repository.
    fn is_file(&self) -> bool {
        FILES.contains(&self.mode.as_str())
    }
}

/// A file git couldn't merge: how it was before both changed it, and the two versions. None where there
/// was no such file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Three {
    /// From the top of the repository, which the vault may be a folder of.
    path: String,
    base: Option<Blob>,
    mine: Option<Blob>,
    theirs: Option<Blob>,
}

/// What becomes of a file.
enum Put {
    Blob(Blob),
    Text(String, String),
    Gone,
}

struct Unmerged {
    three: Three,
    /// None when it takes nobody to settle it; then `put` says how.
    clash: Option<Clash>,
    put: Put,
}

/// A merge git worked out, beside the vault.
pub struct Met {
    head: String,
    theirs: String,
    /// The files that merged, as an index of git's. Removed with this.
    index: Option<PathBuf>,
    files: Vec<Unmerged>,
}

impl Drop for Met {
    fn drop(&mut self) {
        if let Some(index) = &self.index {
            let _ = std::fs::remove_file(index);
        }
    }
}

/// Whether somebody is in the middle of a merge of their own.
pub fn merging(root: &Path) -> bool {
    in_git(root, "MERGE_HEAD").is_ok_and(|p| p.exists())
}

/// The commits to merge: what is committed here, and what `theirs` names.
fn both(root: &Path, theirs: &str) -> Result<(String, String), String> {
    let theirs = format!("{theirs}^{{commit}}");
    let said = run(root, &["rev-parse", "HEAD^{commit}", &theirs])?;
    let (head, theirs) = said.trim().split_once('\n').ok_or("git named no commits")?;
    Ok((head.trim().into(), theirs.trim().into()))
}

/// What clashed when a vault was last looked at. It is the same for the same two commits, and working
/// it out again takes git a while.
static KNOWN: Mutex<BTreeMap<PathBuf, (String, Option<Clashing>)>> = Mutex::new(BTreeMap::new());

fn between(head: &str, theirs: &str) -> String {
    format!("{head}..{theirs}")
}

/// What waits for somebody to choose before `theirs` can come in. An older git can't say without
/// touching the vault: it is asked when changes are brought in.
pub fn waiting(root: &Path, theirs: &str) -> Option<Clashing> {
    let (head, theirs) = both(root, theirs).ok()?;
    let known = KNOWN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(root)
        .cloned();
    match known.filter(|(of, _)| *of == between(&head, &theirs)) {
        Some((_, found)) => found,
        None => beside(root, &head, &theirs).ok()??.clashing(),
    }
}

/// Merge `theirs` into what is committed here, without touching the vault.
pub fn meet(root: &Path, theirs: &str) -> Result<Met, String> {
    let (head, theirs) = both(root, theirs)?;
    match beside(root, &head, &theirs)? {
        Some(met) => Ok(met),
        None => in_place(root, head, theirs),
    }
}

/// [`meet`] by git 2.38 or newer, which needs no files for it. None from an older one.
fn beside(root: &Path, head: &str, theirs: &str) -> Result<Option<Met>, String> {
    let out = git(root)
        .args(["merge-tree", "--write-tree", "--no-messages", "-z", head, theirs])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !matches!(out.status.code(), Some(0 | 1)) {
        return Ok(None);
    }
    let said = String::from_utf8_lossy(&out.stdout);
    let (tree, unmerged) = said.split_once('\0').unwrap_or((&said, ""));
    let mut met = Met {
        head: head.into(),
        theirs: theirs.into(),
        index: None,
        files: Vec::new(),
    };
    let unmerged = threes(unmerged);
    if !unmerged.is_empty() {
        let index = new_index(root)?;
        met.index = Some(index.clone());
        with_index(root, &index, &["read-tree", tree.trim()], None)?;
    }
    met.look_at(root, unmerged)?;
    Ok(Some(met))
}

/// [`meet`] by an older git, which merges in the vault itself: that is taken back at once.
fn in_place(root: &Path, head: String, theirs: String) -> Result<Met, String> {
    if merging(root) {
        return Err("A merge is half done in git.".into());
    }
    let merged = run(root, &["merge", "--no-commit", "--no-ff", &theirs]);
    let unmerged =
        threes(&run(root, &["ls-files", "--full-name", "-u", "-z", "--", ":/"]).unwrap_or_default());
    let index = new_index(root).and_then(|to| {
        let copied = std::fs::copy(in_git(root, "index")?, &to);
        copied.map(|_| to).map_err(|e| e.to_string())
    });
    let _ = run(root, &["merge", "--abort"]);
    let mut met = Met {
        head,
        theirs,
        index: Some(index?),
        files: Vec::new(),
    };
    if unmerged.is_empty() {
        // Files with changes that aren't committed are in the way, or the like.
        merged?;
    }
    met.look_at(root, unmerged)?;
    Ok(met)
}

fn new_index(root: &Path) -> Result<PathBuf, String> {
    let dir = in_git(root, "lorewright")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // Not `canonicalize`: on Windows that starts with `\\?\`, and git can't write to such a path.
    let dir = std::path::absolute(dir).map_err(|e| e.to_string())?;
    Ok(dir.join(format!("index-{}-{n}", std::process::id())))
}

fn with_index(root: &Path, index: &Path, args: &[&str], input: Option<&[u8]>) -> Result<String, String> {
    let mut cmd = git(root);
    cmd.env("GIT_INDEX_FILE", index);
    finish(cmd, args, input)
}

/// Git's list of what didn't merge: `<mode> <oid> <stage>\t<path>`, up to three for a path.
fn threes(z: &str) -> Vec<Three> {
    let mut out: Vec<Three> = Vec::new();
    for line in z.split('\0') {
        let Some((of, path)) = line.split_once('\t') else {
            continue;
        };
        let of: Vec<&str> = of.split(' ').collect();
        let [mode, oid, stage] = of[..] else { continue };
        let at = out.iter().position(|t| t.path == path).unwrap_or_else(|| {
            out.push(Three {
                path: path.into(),
                ..Three::default()
            });
            out.len() - 1
        });
        let blob = Some(Blob {
            mode: mode.into(),
            oid: oid.into(),
        });
        match stage {
            "1" => out[at].base = blob,
            "2" => out[at].mine = blob,
            _ => out[at].theirs = blob,
        }
    }
    out
}

impl Three {
    /// The file from the vault's root.
    fn file(&self, prefix: &str) -> String {
        match self.path.strip_prefix(prefix) {
            Some(inside) => inside.into(),
            None => "../".repeat(prefix.matches('/').count()) + &self.path,
        }
    }

    fn id(&self) -> String {
        let of = |b: &Option<Blob>| {
            b.as_ref()
                .map_or("gone", |b| b.oid.get(..12).unwrap_or(&b.oid))
                .to_string()
        };
        format!("{}-{}", of(&self.mine), of(&self.theirs))
    }

    /// What there is to choose between, without who and when.
    fn clash(&self, texts: &Texts, prefix: &str) -> Result<Clash, String> {
        let read = |b: &Option<Blob>| b.as_ref().map_or(Ok(None), |b| texts.of(b));
        let (base, mine, theirs) = (read(&self.base)?, read(&self.mine)?, read(&self.theirs)?);
        let side = |b: &Option<Blob>, text: &Option<String>| Side {
            change: match (&self.base, b) {
                (_, None) => "deleted",
                (None, _) => "new",
                _ => "changed",
            }
            .into(),
            text: text.clone(),
            ..Side::default()
        };
        let pieces = match (&mine, &theirs) {
            (Some(m), Some(t)) if self.path.ends_with(".md") && (self.base.is_none() || base.is_some()) => {
                pieces(base.as_deref().unwrap_or_default(), m, t)
            }
            _ => Vec::new(),
        };
        Ok(Clash {
            file: self.file(prefix),
            id: self.id(),
            mine: side(&self.mine, &mine),
            theirs: side(&self.theirs, &theirs),
            pieces,
        })
    }
}

/// [`merge::pieces`] whatever the line ends: the result has mine.
fn pieces(base: &str, mine: &str, theirs: &str) -> Vec<merge::Piece> {
    let plain = |t: &str| t.replace("\r\n", "\n");
    let mut out = merge::pieces(&plain(base), &plain(mine), &plain(theirs));
    if mine.contains("\r\n") {
        for p in &mut out {
            let back = |t: &mut String| *t = t.replace('\n', "\r\n");
            back(&mut p.text);
            if let Some(s) = &mut p.spot {
                [&mut s.base, &mut s.mine, &mut s.theirs]
                    .into_iter()
                    .for_each(back);
                s.both.iter_mut().for_each(back);
            }
        }
    }
    out
}

/// The versions of some files as git keeps them, read in one go: starting git is slow on Windows.
struct Texts(BTreeMap<String, Vec<u8>>);

impl Texts {
    fn read(root: &Path, of: &[Three]) -> Result<Texts, String> {
        let blobs = of.iter().flat_map(|t| [&t.base, &t.mine, &t.theirs]).flatten();
        let ids: BTreeSet<&str> = (blobs.filter(|b| b.is_file())).map(|b| b.oid.as_str()).collect();
        let mut texts = BTreeMap::new();
        if ids.is_empty() {
            return Ok(Texts(texts));
        }
        let ask: String = ids.iter().map(|id| format!("{id}\n")).collect();
        let out = answer(git(root), &["cat-file", "--batch"], ask.into_bytes())?;
        // `<id> blob <size>`, then that many bytes and a line end; `<id> missing` where there is none.
        let mut rest = &out[..];
        while let Some(end) = rest.iter().position(|b| *b == b'\n') {
            let head = String::from_utf8_lossy(&rest[..end]).into_owned();
            rest = &rest[end + 1..];
            let mut words = head.split(' ');
            let (id, size) = (words.next(), words.nth(1).and_then(|n| n.parse::<usize>().ok()));
            if let (Some(id), Some(size)) = (id, size) {
                let text = rest.get(..size).ok_or("git stopped halfway through a file")?;
                texts.insert(id.to_string(), text.to_vec());
                rest = rest.get(size + 1..).unwrap_or_default();
            }
        }
        Ok(Texts(texts))
    }

    /// A file's text; None when it isn't text.
    fn of(&self, blob: &Blob) -> Result<Option<String>, String> {
        if !blob.is_file() {
            return Ok(None);
        }
        let text = self.0.get(&blob.oid);
        let text = text.ok_or_else(|| format!("git can't read {}", blob.oid))?;
        Ok(String::from_utf8(text.clone()).ok().filter(|t| !t.contains('\0')))
    }
}

impl Met {
    /// Sort out what can be without asking anybody.
    fn look_at(&mut self, root: &Path, unmerged: Vec<Three>) -> Result<(), String> {
        let prefix = prefix(root)?;
        let texts = Texts::read(root, &unmerged)?;
        for three in unmerged {
            let (clash, put) = match (&three.mine, &three.theirs) {
                (None, None) => (None, Put::Gone),
                // The same file moved to two places: it is in both then.
                (Some(b), None) | (None, Some(b)) if three.base.is_none() => (None, Put::Blob(b.clone())),
                _ => {
                    let clash = three.clash(&texts, &prefix)?;
                    match merge::compose(&clash.pieces, &[]).filter(|_| !clash.pieces.is_empty()) {
                        Some(text) => (None, Put::Text(three.mode(), text)),
                        None => (Some(clash), Put::Gone),
                    }
                }
            };
            self.files.push(Unmerged { three, clash, put });
        }
        let known = (between(&self.head, &self.theirs), self.clashing());
        KNOWN
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(root.to_path_buf(), known);
        Ok(())
    }

    /// Git merged it all by itself.
    pub fn is_clean(&self) -> bool {
        self.files.is_empty()
    }

    fn open(&self) -> impl Iterator<Item = &Clash> {
        self.files.iter().filter_map(|f| f.clash.as_ref())
    }

    /// That somebody has to choose, if they do.
    pub fn clashing(&self) -> Option<Clashing> {
        let files: Vec<String> = self.open().map(|c| c.file.clone()).collect();
        (!files.is_empty()).then(|| Clashing {
            files,
            between: between(&self.head, &self.theirs),
        })
    }

    /// Everything somebody has to choose, with who changed it last on each side.
    pub fn clashes(&self, root: &Path) -> Vec<Clash> {
        let mine = Lately::read(root, &self.theirs, &self.head);
        let theirs = Lately::read(root, &self.head, &self.theirs);
        let open = self
            .files
            .iter()
            .filter_map(|f| Some((&f.three, f.clash.clone()?)));
        open.map(|(three, mut c)| {
            for (side, lately) in [(&mut c.mine, &mine), (&mut c.theirs, &theirs)] {
                (side.who, side.when) = lately.changed(&three.path);
            }
            c
        })
        .collect()
    }

    /// Whether `choices` settle everything, or why not.
    pub fn settled_by(&self, choices: &[Choice]) -> Result<(), String> {
        for c in self.open() {
            let Some(choice) = choices.iter().find(|x| x.file == c.file) else {
                return Err(format!(
                    "{} still needs a choice, so nothing was changed.",
                    c.file
                ));
            };
            if choice.id != c.id {
                return Err(format!(
                    "{} changed since you chose, so nothing was changed. Look at it again.",
                    c.file
                ));
            }
            if !c.takes(&choice.picks) {
                let n = c.choices();
                return Err(format!("{} needs {n} choice(s) that it can take.", c.file));
            }
        }
        Ok(())
    }

    /// Commit the merge with these choices, and bring it into the vault. Git refuses, and nothing
    /// changes, when a file it brings in has changes that aren't committed.
    pub fn finish(&self, root: &Path, message: &str, choices: &[Choice]) -> Result<(), String> {
        self.settled_by(choices)?;
        let index = self.index.as_deref().ok_or("there is nothing to settle")?;
        let mut lines = Vec::new();
        let mut settled = Vec::new();
        for f in &self.files {
            // Whatever is there under this name goes first.
            lines.extend(format!("0 {}\t{}\0", "0".repeat(self.head.len()), f.three.path).bytes());
            let mut picked = None;
            if let Some(c) = &f.clash {
                let picks = &choices
                    .iter()
                    .find(|x| x.file == c.file)
                    .ok_or("no choice")?
                    .picks;
                settled.push(Record {
                    three: f.three.clone(),
                    picks: picks.clone(),
                    when: String::new(),
                });
                picked = Some(f.three.with(c, picks)?);
            }
            let blob = match picked.as_ref().unwrap_or(&f.put) {
                Put::Gone => continue,
                Put::Blob(b) => b.clone(),
                Put::Text(mode, text) => Blob {
                    mode: mode.clone(),
                    oid: run_with(root, &["hash-object", "-w", "--stdin"], Some(text.as_bytes()))?
                        .trim()
                        .into(),
                },
            };
            lines.extend(format!("{} {}\t{}\0", blob.mode, blob.oid, f.three.path).bytes());
        }
        with_index(root, index, &["update-index", "-z", "--index-info"], Some(&lines))?;
        let tree = with_index(root, index, &["write-tree"], None)?;
        let args = [
            "commit-tree",
            tree.trim(),
            "-p",
            &self.head,
            "-p",
            &self.theirs,
            "-m",
            message,
        ];
        let made = run(root, &args)?;
        run(root, &["merge", "--ff-only", made.trim()])?;
        remember(root, settled);
        Ok(())
    }
}

/// Who changed what on one side since the two parted, newest first.
struct Lately(Vec<((String, String), Vec<String>)>);

impl Lately {
    fn read(root: &Path, other: &str, tip: &str) -> Lately {
        let args = [
            "log",
            // Of a merge, only what it changed itself.
            "-c",
            "--name-only",
            "--format=%x1e%an%x1f%ad",
            "--date=format:%Y-%m-%d %H:%M",
            &between(other, tip),
        ];
        let said = run(root, &args).unwrap_or_default();
        let one = |c: &str| {
            let (by, files) = c.split_once('\n').unwrap_or((c, ""));
            let (who, when) = by.split_once('\u{1f}')?;
            Some((
                (who.into(), when.into()),
                files.lines().map(String::from).collect(),
            ))
        };
        Lately(said.split('\u{1e}').filter_map(one).collect())
    }

    /// Who changed this file last, and when. One that was moved has another name on one side: then it
    /// is the newest change of all.
    fn changed(&self, path: &str) -> (String, String) {
        let by = self.0.iter().find(|(_, files)| files.iter().any(|f| f == path));
        by.or(self.0.first())
            .map(|(by, _)| by.clone())
            .unwrap_or_default()
    }
}

impl Three {
    fn mode(&self) -> String {
        let of = self.mine.as_ref().or(self.theirs.as_ref());
        of.map_or(FILES[0].into(), |b| b.mode.clone())
    }

    fn with(&self, clash: &Clash, picks: &[Pick]) -> Result<Put, String> {
        // One side for all of it is that very file, to the last byte... unless parts of the other's are in too.
        if !clash.pieces.is_empty() {
            let text = clash.text(picks).ok_or("the choices don't fit")?;
            return Ok(Put::Text(self.mode(), text));
        }
        let side = match picks {
            [Pick::Mine] => &self.mine,
            _ => &self.theirs,
        };
        Ok(side.clone().map_or(Put::Gone, Put::Blob))
    }
}

/// Names the files somebody has to choose for, if there are any.
pub fn said(met: &Met) -> Option<String> {
    Some(met.clashing()?.files.join(", "))
}

/// Files with changes here that aren't committed, and that changed elsewhere too.
pub fn unpublished(root: &Path, s: &Status, theirs: &str) -> Vec<String> {
    if s.changes.is_empty() {
        return Vec::new();
    }
    let range = format!("HEAD...{theirs}");
    let there = run(root, &["diff", "--name-only", "--relative", "-z", &range]).unwrap_or_default();
    let there: Vec<&str> = there.split('\0').collect();
    let here = s.changes.iter().map(|c| c.path.clone());
    here.filter(|f| there.contains(&f.as_str())).collect()
}

/// A settled clash, as it is remembered.
#[derive(Clone, Serialize, Deserialize)]
struct Record {
    #[serde(flatten)]
    three: Three,
    picks: Vec<Pick>,
    when: String,
}

const SETTLED: &str = "lorewright/settled.json";

fn records(root: &Path) -> Vec<Record> {
    let text = in_git(root, SETTLED)
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok());
    text.and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// The merge is made by now, so not being able to write this down is no failure.
fn remember(root: &Path, mut new: Vec<Record>) {
    if new.is_empty() {
        return;
    }
    let when = run(
        root,
        &["log", "-1", "--format=%ad", "--date=format:%Y-%m-%d %H:%M"],
    )
    .unwrap_or_default();
    for r in &mut new {
        r.when = when.trim().into();
    }
    new.extend(records(root));
    new.truncate(KEPT);
    if let (Ok(at), Ok(json)) = (in_git(root, SETTLED), serde_json::to_string_pretty(&new)) {
        let half = at.with_extension("json.half");
        let _ = std::fs::write(&half, json).and_then(|()| std::fs::rename(&half, &at));
    }
}

/// The clashes settled here lately, newest first.
pub fn settled(root: &Path) -> Vec<Settled> {
    let records = records(root);
    let threes: Vec<Three> = records.iter().map(|r| r.three.clone()).collect();
    let (Ok(prefix), Ok(texts)) = (prefix(root), Texts::read(root, &threes)) else {
        return Vec::new();
    };
    let one = |r: Record| {
        Some(Settled {
            clash: r.three.clash(&texts, &prefix).ok()?,
            picks: r.picks,
            when: r.when,
        })
    };
    records.into_iter().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{git, live, round};
    use lorewright_sync_api::{Report, Settle};

    const NOTE: &str = "---\nruler: Ana\n---\n# Kell\n\nThe river floods in spring.\n\n## Trade\n\nWool.\n";

    /// Two computers with the same vault, and what lies between them.
    struct Two {
        _tmp: tempfile::TempDir,
        here: PathBuf,
        there: PathBuf,
    }

    impl Two {
        fn new() -> Two {
            let tmp = tempfile::tempdir().unwrap();
            let top = tmp.path().to_path_buf();
            sh(&top, &["init", "-q", "--bare", "-b", "main", "hub.git"]);
            let clone = |name: &str| {
                sh(&top, &["clone", "-q", "hub.git", name]);
                let d = top.join(name);
                for (k, v) in [("user.name", name), ("user.email", "t@example.com")] {
                    sh(&d, &["config", k, v]);
                }
                d
            };
            let here = clone("here");
            sh(&here, &["checkout", "-qb", "main"]);
            for (file, text) in [
                ("Kell.md", NOTE),
                ("Ash.md", "A hill.\n"),
                ("maps/w.json", "{\n\"x\": 1\n}\n"),
            ] {
                put(&here, file, text.as_bytes());
            }
            put(&here, "pic.png", b"\0one");
            sh(&here, &["add", "."]);
            sh(&here, &["commit", "-qm", "Start"]);
            sh(&here, &["push", "-qu", "origin", "main"]);
            let there = clone("there");
            Two {
                _tmp: tmp,
                here,
                there,
            }
        }

        /// Commit everything on both sides, and publish the other's.
        fn commit(&self) {
            for d in [&self.here, &self.there] {
                sh(d, &["add", "-A"]);
                sh(d, &["commit", "-qm", "Edits", "--allow-empty"]);
            }
            sh(&self.there, &["push", "-q", "origin", "main"]);
            sh(&self.here, &["fetch", "-q"]);
        }

        fn has(&self, file: &str) -> String {
            read(&self.here, file)
        }

        /// The vault is as it was, and git has nothing half done.
        fn untouched(&self, at: &str) {
            assert_eq!(sh(&self.here, &["rev-parse", "HEAD"]), at);
            assert_eq!(sh(&self.here, &["status", "--porcelain"]), "");
            assert!(!merging(&self.here));
        }

        fn settle(&self, picks: &[(&str, &[Pick])]) -> Result<Report, String> {
            let open = live::clashes(&self.here).unwrap().files;
            let choice = |(file, picks): &(&str, &[Pick])| Choice {
                file: file.to_string(),
                id: open.iter().find(|c| c.file == *file).unwrap().id.clone(),
                picks: picks.to_vec(),
            };
            let choices = picks.iter().map(choice).collect();
            live::settle(&self.here, &Settle { choices })
        }
    }

    /// A file's text, whichever line ends this machine's git gives it.
    fn read(d: &Path, file: &str) -> String {
        std::fs::read_to_string(d.join(file))
            .unwrap()
            .replace("\r\n", "\n")
    }

    fn put(d: &Path, file: &str, text: &[u8]) {
        let at = d.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }

    fn sh(d: &Path, args: &[&str]) -> String {
        run(d, args)
            .unwrap_or_else(|e| panic!("{args:?}: {e}"))
            .trim()
            .to_string()
    }

    /// The same file changed in different words is put together without asking.
    #[test]
    fn one_paragraph_changed_in_two_places_comes_together() {
        let two = Two::new();
        put(
            &two.here,
            "Kell.md",
            NOTE.replace("river", "wide river").as_bytes(),
        );
        put(&two.there, "Kell.md", NOTE.replace("spring", "autumn").as_bytes());
        two.commit();
        let done = git::pull(&two.here).unwrap();
        assert_eq!(done.commits, 1);
        assert_eq!(
            two.has("Kell.md"),
            NOTE.replace("river floods in spring", "wide river floods in autumn")
        );
        two.untouched(&sh(&two.here, &["rev-parse", "HEAD"]));
        assert_eq!(sh(&two.here, &["log", "-1", "--format=%p"]).split(' ').count(), 2);
        assert!(settled(&two.here).is_empty(), "nobody was asked");
    }

    fn clashing() -> Two {
        let two = Two::new();
        let (h, t) = (&two.here, &two.there);
        put(
            h,
            "Kell.md",
            NOTE.replace("Ana", "Bo").replace("Wool", "Salt").as_bytes(),
        );
        put(
            t,
            "Kell.md",
            NOTE.replace("Ana", "Cy")
                .replace("Wool", "Fish")
                .replace("# Kell", "# The Kell")
                .as_bytes(),
        );
        put(h, "Ash.md", b"A high hill.\n");
        std::fs::remove_file(t.join("Ash.md")).unwrap();
        put(h, "maps/w.json", b"{\n\"x\": 2\n}\n");
        put(t, "maps/w.json", b"{\n\"x\": 3\n}\n");
        put(h, "pic.png", b"\0two");
        put(t, "pic.png", b"\0three");
        two.commit();
        two
    }

    /// Both ways of asking git find the same, and leave the vault alone.
    #[test]
    fn finds_what_somebody_has_to_choose_and_changes_nothing() {
        let two = clashing();
        let at = sh(&two.here, &["rev-parse", "HEAD"]);
        // Something not committed, in a file that isn't part of it.
        put(&two.here, "New.md", b"Mine.\n");
        let (head, theirs) = both(&two.here, "origin/main").unwrap();
        let ways = [
            beside(&two.here, &head, &theirs).unwrap().unwrap(),
            in_place(&two.here, head, theirs).unwrap(),
        ];
        std::fs::remove_file(two.here.join("New.md")).unwrap();
        two.untouched(&at);
        let [new, old] = ways.map(|met| met.clashes(&two.here));
        assert_eq!(new, old);
        let files: Vec<_> = new
            .iter()
            .map(|c| (c.file.as_str(), c.choices(), c.theirs.change.as_str()))
            .collect();
        assert_eq!(
            files,
            [
                ("Ash.md", 1, "deleted"),
                ("Kell.md", 2, "changed"),
                ("maps/w.json", 1, "changed"),
                ("pic.png", 1, "changed")
            ]
        );
        assert_eq!(
            (new[1].mine.who.as_str(), new[1].theirs.who.as_str()),
            ("here", "there")
        );
        assert!(new[3].mine.text.is_none() && new[2].mine.text.is_some());
        // Bringing it in says so, and changes nothing either.
        let why = git::pull(&two.here).unwrap_err();
        assert!(
            why.starts_with("Ash.md, Kell.md, maps/w.json, pic.png changed both here"),
            "{why}"
        );
        two.untouched(&at);
        assert_eq!(
            std::fs::read_dir(two.here.join(".git/lorewright"))
                .unwrap()
                .count(),
            0,
            "nothing left behind"
        );
    }

    #[test]
    fn settles_each_as_chosen_and_sends_it() {
        let two = clashing();
        let at = sh(&two.here, &["rev-parse", "HEAD"]);
        let (mine, theirs, both) = (Pick::Mine, Pick::Theirs, Pick::Both);
        for (picks, why) in [
            (vec![("Kell.md", &[mine, both][..])], "still needs a choice"),
            (
                vec![
                    ("Kell.md", &[both, both][..]),
                    ("Ash.md", &[mine]),
                    ("maps/w.json", &[mine]),
                    ("pic.png", &[mine]),
                ],
                "needs 2 choice(s)",
            ),
        ] {
            let said = two.settle(&picks).unwrap_err();
            assert!(said.contains(why), "{said}");
            two.untouched(&at);
        }
        let picks: [(&str, &[Pick]); 4] = [
            ("Kell.md", &[theirs, both]),
            ("Ash.md", &[mine]),
            ("maps/w.json", &[theirs]),
            ("pic.png", &[theirs]),
        ];
        let report = two.settle(&picks).unwrap();
        assert_eq!(
            (report.settled, report.pulled, report.pushed),
            (4, 1, 2),
            "{report:?}"
        );
        assert_eq!(
            two.has("Kell.md"),
            NOTE.replace("Ana", "Cy")
                .replace("Wool.", "Salt.\n\nFish.")
                .replace("# Kell", "# The Kell")
        );
        assert_eq!(two.has("Ash.md"), "A high hill.\n");
        assert_eq!(two.has("maps/w.json"), "{\n\"x\": 3\n}\n");
        assert_eq!(std::fs::read(two.here.join("pic.png")).unwrap(), b"\0three");
        assert_eq!(sh(&two.here, &["status", "--porcelain"]), "");
        assert_eq!(
            sh(&two.here, &["rev-parse", "origin/main"]),
            sh(&two.here, &["rev-parse", "HEAD"])
        );
        assert_eq!(sh(&two.here, &["rev-parse", &report.safety_ref.unwrap()]), at);
        // The other computer gets it without being asked anything.
        git::pull(&two.there).unwrap();
        assert_eq!(read(&two.there, "Kell.md"), two.has("Kell.md"));
        // Both versions are still known, to choose again.
        let known = live::clashes(&two.here).unwrap();
        assert!(known.files.is_empty());
        let kell = known.settled.iter().find(|s| s.clash.file == "Kell.md").unwrap();
        assert_eq!(kell.picks, [theirs, both]);
        assert_eq!(kell.clash.text(&kell.picks), Some(two.has("Kell.md")));
        assert!(kell.clash.text(&[mine, mine]).unwrap().contains("ruler: Bo"));
    }

    /// What was chosen for one text never lands on another.
    #[test]
    fn a_choice_holds_only_for_what_was_shown() {
        let two = Two::new();
        put(&two.here, "Ash.md", b"A low hill.\n");
        put(&two.there, "Ash.md", b"A steep hill.\n");
        two.commit();
        let open = live::clashes(&two.here).unwrap().files.remove(0);
        let ask = Settle {
            choices: vec![Choice {
                file: open.file,
                id: open.id,
                picks: vec![Pick::Theirs],
            }],
        };
        // Changed outside Lorewright, and not committed.
        put(&two.here, "Ash.md", b"A very low hill.\n");
        let why = live::settle(&two.here, &ask).unwrap_err();
        assert!(why.contains("made outside Lorewright"), "{why}");
        assert_eq!(two.has("Ash.md"), "A very low hill.\n");
        // Changed in Lorewright: kept, and looked at again.
        live::wrote(&two.here, ["Ash.md".to_string()]);
        let why = live::settle(&two.here, &ask).unwrap_err();
        assert!(why.contains("changed since you chose"), "{why}");
        assert_eq!(two.has("Ash.md"), "A very low hill.\n");
        let report = two.settle(&[("Ash.md", &[Pick::Mine])]).unwrap();
        assert_eq!((report.settled, report.pushed), (1, 3));
        assert_eq!(two.has("Ash.md"), "A very low hill.\n");
    }

    #[test]
    fn a_note_moved_on_one_side_or_both_loses_nothing() {
        let two = Two::new();
        std::fs::rename(two.here.join("Kell.md"), two.here.join("River.md")).unwrap();
        put(&two.there, "Kell.md", NOTE.replace("Wool", "Fish").as_bytes());
        std::fs::rename(two.here.join("Ash.md"), two.here.join("Ash Hill.md")).unwrap();
        std::fs::rename(two.there.join("Ash.md"), two.there.join("The Ash.md")).unwrap();
        two.commit();
        git::pull(&two.here).unwrap();
        assert_eq!(two.has("River.md"), NOTE.replace("Wool", "Fish"));
        assert!(!two.here.join("Kell.md").exists() && !two.here.join("Ash.md").exists());
        // Two new names for one note: it is there by both.
        assert_eq!(
            (two.has("Ash Hill.md"), two.has("The Ash.md")),
            ("A hill.\n".into(), "A hill.\n".into())
        );
        two.untouched(&sh(&two.here, &["rev-parse", "HEAD"]));
    }

    #[test]
    fn a_merge_of_the_users_own_is_left_alone() {
        let two = clashing();
        let _ = run(&two.here, &["merge", "origin/main"]);
        put(&two.here, "Kell.md", b"Half way.\n");
        for why in [
            git::pull(&two.here).unwrap_err(),
            live::settle(&two.here, &Settle::default()).unwrap_err(),
            live::clashes(&two.here)
                .map(|_| ())
                .err()
                .unwrap_or("half done".into()),
        ] {
            assert!(why.contains("half done"), "{why}");
        }
        let _ = round::sync_once(&two.here, &round::Round::default(), &|_| 0);
        assert!(merging(&two.here));
        assert_eq!(two.has("Kell.md"), "Half way.\n");
    }

    #[test]
    fn a_vault_in_a_folder_of_the_repository_names_its_files_from_its_own_root() {
        let three = Three {
            path: "lore/docs/Kell.md".into(),
            ..Three::default()
        };
        assert_eq!(three.file("lore/"), "docs/Kell.md");
        assert_eq!(three.file("other/vault/"), "../../lore/docs/Kell.md");
        assert_eq!(three.file(""), "lore/docs/Kell.md");
    }

    #[test]
    fn windows_line_ends_are_no_change() {
        let all = pieces("a b\r\nc\r\n", "x b\r\nc\r\n", "a b\nd\n");
        assert_eq!(merge::compose(&all, &[]).as_deref(), Some("x b\r\nd\r\n"));
    }
}
