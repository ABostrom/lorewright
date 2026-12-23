//! A vault on disk: every note under `docs/`, and every attachment file name in the repo.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::note::{Note, folded};

/// Files at the top of a repository that tell AI agents how to work in it. `lorewright agents --write`
/// writes two of them, and in a vault with no `docs/` they lie among the notes without being any.
const FOR_AGENTS: &[&str] = &["AGENTS.md", "CLAUDE.md", "GEMINI.md"];

#[derive(Clone)]
pub struct Vault {
    pub root: PathBuf,
    pub docs: PathBuf,
    pub notes: Vec<Note>,
    by_stem: HashMap<String, Vec<usize>>,
    files: BTreeSet<String>,
    attachments: HashMap<String, PathBuf>,
    /// Files, notes included, as a planned change would leave them: see [`Vault::read_file`].
    planned: HashMap<String, Option<String>>,
    /// Where a sandbox gets the text of a note it can't reach as a file.
    elsewhere: Option<fn(&str) -> Option<String>>,
    stamp: u64,
}

/// A number no other state of a vault has had.
fn new_stamp() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    File,
    Note(usize),
}

/// The settings folder another Markdown app keeps in a vault. Lorewright never reads what is in it and
/// never writes there; it only looks whether the folder is there.
pub const OTHER_APP: &str = ".obsidian";

/// Hidden folders never hold notes: [`OTHER_APP`] is another app's, `.trash` what was deleted, `.claude`
/// and `.agents` an agent's skills.
fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// Says where a vault's notes are, when it has a `docs/` that isn't the place: `notes = "."`.
pub const WHERE_NOTES_ARE: &str = ".lorewright/vault.toml";

/// Where the notes of the vault at `root` are: its `docs/`, or `root` itself. Many a vault made
/// elsewhere has a `docs` folder that is one of many, or holds the website made from it.
pub fn docs_of(root: &Path) -> PathBuf {
    let docs = root.join("docs");
    if docs.is_dir() && notes_in_docs(root, &docs) {
        docs
    } else {
        root.to_path_buf()
    }
}

fn notes_in_docs(root: &Path, docs: &Path) -> bool {
    let said = std::fs::read_to_string(root.join(WHERE_NOTES_ARE)).ok();
    let said = said.and_then(|t| t.parse::<toml::Table>().ok());
    if let Some(said) = said.as_ref().and_then(|t| t.get("notes")?.as_str()) {
        return !matches!(said, "." | "./" | "");
    }
    // A vault with traits and no word on it has its notes in docs/, as every one did at first.
    if root.join(".types").is_dir() {
        return true;
    }
    // Another app keeps its own folder at the top of a vault. Only whether it is there is looked at.
    if root.join(OTHER_APP).is_dir() && !docs.join(OTHER_APP).is_dir() {
        return false;
    }
    let is_note = |e: &walkdir::DirEntry| e.path().extension().is_some_and(|x| x == "md");
    let mut files = shown_files(docs).peekable();
    files.peek().is_none() || files.any(|e| is_note(&e)) || !shown_files(root).any(|e| is_note(&e))
}

/// The files under a folder, but for those in hidden folders.
fn shown_files(folder: &Path) -> impl Iterator<Item = walkdir::DirEntry> {
    WalkDir::new(folder)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0 || !e.file_type().is_dir() || !is_hidden(&e.file_name().to_string_lossy())
        })
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
}

/// The notes by name. Where some share one, a note at the top of the vault comes first,
/// and the rest go by their paths: a vault being changed must answer as it will once it is read again.
fn by_name(notes: &[Note]) -> HashMap<String, Vec<usize>> {
    let mut out: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, n) in notes.iter().enumerate() {
        out.entry(folded(&n.stem)).or_default().push(i);
    }
    for same in out.values_mut().filter(|same| same.len() > 1) {
        let place = |i: usize| (notes[i].rel.contains('/'), notes[i].rel.split('/'));
        same.sort_by(|&a, &b| {
            let ((a_low, a), (b_low, b)) = (place(a), place(b));
            a_low.cmp(&b_low).then_with(|| a.cmp(b))
        });
    }
    out
}

impl Vault {
    /// A vault with no notes, for code that must hand one over when there is none to read.
    pub fn empty() -> Self {
        Vault {
            root: PathBuf::new(),
            docs: PathBuf::new(),
            notes: Vec::new(),
            by_stem: HashMap::new(),
            files: BTreeSet::new(),
            attachments: HashMap::new(),
            planned: HashMap::new(),
            elsewhere: None,
            stamp: new_stamp(),
        }
    }

    /// Changes whenever the vault's content does through these methods, and is the same in a copy
    /// that hasn't changed since: whoever keeps something worked out from a vault can tell by it.
    pub fn stamp(&self) -> u64 {
        self.stamp
    }

    /// A vault from its parts, for a plugin's sandbox, which is handed the notes rather than
    /// reading them. `files` are every file's path from `root`, `/`-separated, as
    /// [`Vault::files`] lists them.
    pub fn assemble(root: PathBuf, docs: PathBuf, notes: Vec<Note>, files: Vec<String>) -> Self {
        let mut v = Vault {
            root,
            docs,
            notes,
            ..Vault::empty()
        };
        v.index_names();
        v.set_files(files);
        v
    }

    /// Every file an attachment link can reach, by path from the vault's root: one per file name.
    pub fn files(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .attachments
            .values()
            .map(|p| {
                let rel = p.strip_prefix(&self.root).unwrap_or(p);
                rel.components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .collect();
        out.sort();
        out
    }

    /// Replace the list of files, as [`Vault::files`] gives it.
    pub fn set_files(&mut self, files: Vec<String>) {
        self.stamp = new_stamp();
        self.files.clear();
        self.attachments.clear();
        for f in files {
            let name = folded(f.rsplit('/').next().unwrap_or(&f));
            self.attachments
                .entry(name.clone())
                .or_insert_with(|| self.root.join(&f));
            self.files.insert(name);
        }
    }

    /// A file was just made at `path`: links reach it without reading the whole vault again.
    pub fn add_file(&mut self, path: &Path) {
        if let Some(name) = path.file_name() {
            let name = folded(&name.to_string_lossy());
            self.attachments
                .entry(name.clone())
                .or_insert_with(|| path.to_path_buf());
            self.files.insert(name);
            self.stamp = new_stamp();
        }
    }

    fn index_names(&mut self) {
        self.stamp = new_stamp();
        self.by_stem = by_name(&self.notes);
    }

    /// Where a file is on disk, by its path from docs/; `../maps/world.json` is beside docs/.
    pub fn path_of(&self, rel: &str) -> PathBuf {
        match (rel.strip_prefix("../"), self.docs.parent()) {
            (Some(beside), Some(up)) => up.join(beside),
            _ => self.docs.join(rel),
        }
    }

    /// `root` is the repo; notes live in `root/docs` when that exists, else in `root` itself.
    pub fn open(root: &Path) -> std::io::Result<Self> {
        let docs = docs_of(root);
        let mut paths = Vec::new();
        // In the order of their names and not the disk's: which of two notes with one name comes first
        // must not hang on the computer.
        let walker = WalkDir::new(&docs)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                match e.file_type().is_dir() {
                    true => e.depth() == 0 || !is_hidden(&name),
                    false => docs != root || e.depth() > 1 || !FOR_AGENTS.contains(&name.as_ref()),
                }
            });
        for entry in walker.filter_map(Result::ok) {
            let p = entry.path();
            if entry.file_type().is_file() && p.extension().is_some_and(|x| x == "md") {
                paths.push(p.to_path_buf());
            }
        }
        let notes = load_all(&docs, &paths)?;
        let by_stem = by_name(&notes);
        // Attachments resolve anywhere in the repo (images/ sits beside docs/).
        let mut files = BTreeSet::new();
        let mut attachments = HashMap::new();
        let walker = WalkDir::new(root).sort_by_file_name();
        let walker = walker.into_iter().filter_entry(|e| {
            if !e.file_type().is_dir() || e.depth() == 0 {
                return true;
            }
            let n = e.file_name().to_string_lossy();
            !(is_hidden(&n) || n == "node_modules" || n == "__pycache__")
        });
        for entry in walker.filter_map(Result::ok) {
            if entry.file_type().is_file() {
                let name = folded(&entry.file_name().to_string_lossy());
                attachments
                    .entry(name.clone())
                    .or_insert_with(|| entry.path().to_path_buf());
                files.insert(name);
            }
        }
        Ok(Vault {
            root: root.to_path_buf(),
            docs,
            notes,
            by_stem,
            files,
            attachments,
            planned: HashMap::new(),
            elsewhere: None,
            stamp: new_stamp(),
        })
    }

    /// The text of a file, by its path from docs/ (`../maps/world.json`): as the
    /// change being checked would leave it, else as it is on disk. Checker rules that read such
    /// files use this, so a change is judged by its own result.
    pub fn read_file(&self, rel: &str) -> Option<String> {
        match self.planned.get(rel) {
            Some(text) => text.clone(),
            // As a transaction reads it: a stray byte that isn't UTF-8 doesn't lose the file.
            None => std::fs::read(self.path_of(rel))
                .ok()
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .or_else(|| self.elsewhere?(rel)),
        }
    }

    /// Ask `text` for a file that [`Vault::read_file`] doesn't find: in a sandbox, where not every note
    /// is there as a file.
    pub fn or_read_from(&mut self, text: fn(&str) -> Option<String>) {
        self.elsewhere = Some(text);
    }

    /// The files [`Vault::read_file`] answers for without the disk, with their text.
    pub fn planned_texts(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        self.planned.iter().map(|(rel, t)| (rel.as_str(), t.as_deref()))
    }

    /// Hold files' text for [`Vault::read_file`], in place of what was held before.
    pub fn set_planned(&mut self, files: impl IntoIterator<Item = (String, Option<String>)>) {
        self.planned = files.into_iter().collect();
        self.stamp = new_stamp();
    }

    /// Files that aren't notes and that the change being checked writes (true) or deletes (false).
    pub fn planned_files(&self) -> impl Iterator<Item = (&str, bool)> {
        self.planned
            .iter()
            .filter(|(rel, _)| !rel.ends_with(".md"))
            .map(|(rel, t)| (rel.as_str(), t.is_some()))
    }

    /// Hold a planned change's other files, for [`Vault::read_file`].
    pub(crate) fn plan_files<'t>(&mut self, edits: impl IntoIterator<Item = (&'t str, Option<&'t str>)>) {
        for (rel, text) in edits {
            self.planned.insert(rel.to_string(), text.map(str::to_string));
        }
        self.stamp = new_stamp();
    }

    /// Notes sharing a name (case-insensitive), the one a bare link finds first.
    pub fn name_groups(&self) -> impl Iterator<Item = &Vec<usize>> {
        self.by_stem.values()
    }

    /// The notes of this name, the one a bare link finds first.
    pub(crate) fn named(&self, name: &str) -> impl Iterator<Item = &Note> {
        let hits = self.by_stem.get(&folded(name));
        hits.into_iter().flatten().map(|&i| &self.notes[i])
    }

    /// Resolve a link target: an attachment by file name, else a note by name,
    /// narrowed by any path given.
    pub fn resolve(&self, target: &str) -> Option<Target> {
        let base = target.rsplit(['/', '\\']).next().unwrap_or(target);
        let key = folded(base);
        // A dot in the name is not always an extension: `[[v1.2.0]]` or `[[Dr. Vel]]` name notes.
        // An attachment by that file name wins; otherwise look for a note.
        if key.rfind('.').is_some_and(|i| i > 0 && &key[i..] != ".md") && self.files.contains(&key) {
            return Some(Target::File);
        }
        // `[[Docker.md]]` is the note Docker or, where there is none, the one in `Docker.md.md`.
        let bare = key.strip_suffix(".md").filter(|k| self.by_stem.contains_key(*k));
        let short = bare.is_some();
        let hits = self.by_stem.get(bare.unwrap_or(&key))?;
        // From no note in particular, `../` can only be left out: see [`Vault::resolve_from`].
        let mut target = target;
        while let Some(rest) = target.strip_prefix("../").or_else(|| target.strip_prefix("./")) {
            target = rest;
        }
        if base.len() == target.len() {
            return hits.first().copied().map(Target::Note);
        }
        let want = folded(&target.replace('\\', "/"));
        let want = want.strip_suffix(".md").filter(|_| short).unwrap_or(&want);
        hits.iter()
            .copied()
            .find(|&i| {
                let rel = folded(&self.notes[i].rel);
                let rest = rel.strip_suffix(".md").unwrap_or(&rel).strip_suffix(want);
                rest.is_some_and(|r| r.is_empty() || r.ends_with('/') || want.starts_with('/'))
            })
            .map(Target::Note)
    }

    /// [`resolve`](Self::resolve) for a link in note `i`: `[[../Hills/Oak]]` starts from its folder, and
    /// where notes share a name, one in that folder or below it is the one meant.
    pub fn resolve_from(&self, i: usize, target: &str) -> Option<Target> {
        let to = self.resolve(target);
        let relative = target.starts_with("./") || target.starts_with("../");
        if !relative || to == Some(Target::File) {
            return match to {
                Some(Target::Note(j)) if !target.contains(['/', '\\']) => {
                    Some(Target::Note(self.nearest(i, j)))
                }
                _ => to,
            };
        }
        let at = self.at_path(i, crate::note::stem_of(target), target);
        at.map(Target::Note)
    }

    /// The note that a bare link in note `i` means, of those with the name of `first`: one at the top of the
    /// vault, then one in the folder of note `i` or below it, then `first`.
    fn nearest(&self, i: usize, first: usize) -> usize {
        let Some((folder, _)) = self.notes[i].rel.rsplit_once('/') else {
            return first;
        };
        if !self.notes[first].rel.contains('/') {
            return first;
        }
        let same = self.by_stem.get(&folded(&self.notes[first].stem));
        let below = |j: usize| {
            self.notes[j]
                .rel
                .strip_prefix(folder)
                .is_some_and(|r| r.starts_with('/'))
        };
        let mut near: Vec<usize> = same
            .into_iter()
            .flatten()
            .copied()
            .filter(|&j| below(j))
            .collect();
        near.sort_by_key(|&j| self.notes[j].rel.matches('/').count());
        near.first().copied().unwrap_or(first)
    }

    /// Notes a frontmatter field links to.
    pub fn linked(&self, note: usize, field: &str) -> Vec<usize> {
        let raw = self.notes[note].field(field).unwrap_or("");
        crate::note::links(raw)
            .iter()
            .filter_map(|t| match self.resolve_from(note, t) {
                Some(Target::Note(i)) => Some(i),
                _ => None,
            })
            .collect()
    }

    /// Where an attachment (image, pdf...) linked by file name lives on disk.
    pub fn attachment(&self, target: &str) -> Option<&Path> {
        let t = target.replace('\\', "/");
        let base = folded(t.rsplit('/').next().unwrap_or(&t));
        self.attachments.get(&base).map(PathBuf::as_path)
    }

    /// Replace, add (`Some`) or remove (`None`) the note at `rel` in memory only. Used to see what the
    /// vault would look like after a transaction, before anything is written.
    pub fn put(&mut self, rel: &str, text: Option<&str>) {
        self.put_many([(rel, text)]);
    }

    /// [`put`](Self::put) for many notes at once: the name index is rebuilt once, not per note,
    /// so a bulk edit of a thousand notes stays linear.
    pub fn put_many<'t>(&mut self, edits: impl IntoIterator<Item = (&'t str, Option<&'t str>)>) {
        let mut at: HashMap<String, usize> = self
            .notes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.rel.clone(), i))
            .collect();
        let mut gone = BTreeSet::new();
        for (rel, text) in edits {
            // Transactions can carry other files (a map's json); only notes are notes.
            if !rel.ends_with(".md") {
                continue;
            }
            match (at.get(rel).copied(), text) {
                (Some(i), Some(t)) => {
                    self.notes[i] = Note::parse(rel.to_string(), &t.replace("\r\n", "\n"));
                    gone.remove(&i);
                }
                (None, Some(t)) => {
                    at.insert(rel.to_string(), self.notes.len());
                    self.notes
                        .push(Note::parse(rel.to_string(), &t.replace("\r\n", "\n")));
                }
                (Some(i), None) => {
                    gone.insert(i);
                    at.remove(rel);
                }
                (None, None) => {}
            }
        }
        for i in gone.into_iter().rev() {
            self.notes.remove(i);
        }
        self.index_names();
    }

    /// Take in notes as another copy of this vault has them, and drop the ones it no longer has.
    pub fn sync(&mut self, notes: Vec<Note>, gone: &[String]) {
        if notes.is_empty() && gone.is_empty() {
            return;
        }
        if !gone.is_empty() {
            let gone: std::collections::HashSet<&str> = gone.iter().map(String::as_str).collect();
            self.notes.retain(|n| !gone.contains(n.rel.as_str()));
        }
        let at: HashMap<String, usize> = self
            .notes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.rel.clone(), i))
            .collect();
        for n in notes {
            match at.get(&n.rel) {
                Some(&i) => self.notes[i] = n,
                None => self.notes.push(n),
            }
        }
        self.index_names();
    }

    /// Re-read one note from disk after it was saved.
    pub fn reload(&mut self, i: usize) -> std::io::Result<()> {
        let path = self.docs.join(&self.notes[i].rel);
        let fresh = Note::load(&self.docs, &path)?;
        self.notes[i] = fresh;
        self.stamp = new_stamp();
        Ok(())
    }

    /// The index of the note with this vault-relative path.
    pub fn index_of(&self, rel: &str) -> Option<usize> {
        let file = rel.rsplit('/').next().unwrap_or(rel);
        let stem = folded(file.strip_suffix(".md").unwrap_or(file));
        let hits = self.by_stem.get(&stem)?;
        hits.iter().copied().find(|&i| self.notes[i].rel == rel)
    }

    /// What a note's text links to that isn't there, each once: its `[[links]]`, then its Markdown links,
    /// but not ones to files outside the notes' folder. Where a Markdown link's path is wrong and there is a
    /// note of that name elsewhere, it is the path (`../R/Bell`), and otherwise the name.
    pub fn unwritten(&self, note: &Note) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut add = |t: String| {
            if seen.insert(t.to_lowercase()) {
                out.push(t);
            }
        };
        let named = crate::note::wikilinks(&note.body).into_iter();
        let me = self.index_of(&note.rel);
        let found = |t: &str| me.map_or_else(|| self.resolve(t), |i| self.resolve_from(i, t));
        named.filter(|t| found(t).is_none()).for_each(&mut add);
        for l in crate::mdlink::md_links(&note.body) {
            if crate::mdlink::leads_out(&note.rel, &l.path) {
                continue;
            }
            if !self.by_stem.contains_key(&folded(&l.name)) {
                let bare = crate::mdlink::without_md(&l.path).len() == l.path.len();
                if !(bare && self.is_other_file(&l.path)) {
                    add(l.name);
                }
            } else if me.is_some_and(|i| self.led_to(i, &l).is_none()) {
                add(crate::mdlink::without_md(&l.path).to_string());
            }
        }
        out
    }

    /// Whether a path without an extension is a file (`LICENSE`) or a folder.
    fn is_other_file(&self, path: &str) -> bool {
        let name = folded(path.rsplit('/').next().unwrap_or(path));
        let folder = |rel: &str| folded(rel).split('/').rev().skip(1).any(|f| f == name);
        self.files.contains(&name) || self.notes.iter().any(|n| folder(&n.rel))
    }

    /// Hand `with` each note that note `i` links to, in its frontmatter and then its text, once for
    /// every link.
    pub fn each_linked(&self, i: usize, mut with: impl FnMut(usize)) {
        let n = &self.notes[i];
        let texts = n.meta.iter().map(|(_, v)| v.as_str()).chain([n.body.as_str()]);
        for text in texts {
            self.each_linked_in(i, text, &mut with);
        }
    }

    /// Hand `with` each note that a piece of note `i`'s text links to, once for every link.
    pub fn each_linked_in(&self, i: usize, text: &str, mut with: impl FnMut(usize)) {
        crate::note::each_wikilink(text, |t| {
            if let Some(Target::Note(j)) = self.resolve_from(i, t) {
                with(j);
            }
        });
        for l in crate::mdlink::md_links(text) {
            if let Some(j) = self.led_to(i, &l) {
                with(j);
            }
        }
    }

    /// The note that a Markdown link in note `i` leads to. A bare name is found wherever the note is, one
    /// in this folder first. A path has to be right, from this folder or, without `./` or `../`, from the
    /// notes' folder or any below it. It may name the notes' own folder: `../docs/Y/Bell.md`.
    pub fn led_to(&self, i: usize, link: &crate::mdlink::MdLink) -> Option<usize> {
        self.at_path(i, &link.name, &link.path)
    }

    fn at_path(&self, i: usize, name: &str, path: &str) -> Option<usize> {
        let hits = self.by_stem.get(&folded(name))?;
        let path = folded(&path.replace('\\', "/"));
        let path = crate::mdlink::without_md(&path);
        let rel = |j: usize| folded(crate::mdlink::without_md(&self.notes[j].rel));
        let at = |path: &str| hits.iter().copied().find(|&j| rel(j) == path);
        let home = match self.docs == self.root {
            true => None,
            false => self.docs.file_name().map(|n| folded(&n.to_string_lossy())),
        };
        let below_home = |path: &str| {
            let rest = path.strip_prefix(home.as_deref()?)?.strip_prefix('/')?;
            Some(rest.to_string())
        };

        let here = folded(&self.notes[i].rel);
        let mut folder: Vec<&str> = here.split('/').collect();
        folder.pop();
        let mut above = 0;
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." if folder.pop().is_none() => above += 1,
                ".." => {}
                p => folder.push(p),
            }
        }
        let from_here = folder.join("/");
        let relative = match above {
            0 => at(&from_here),
            1 => below_home(&from_here).and_then(|p| at(&p)),
            _ => None,
        };
        if path.starts_with('.') || (relative.is_some() && !path.starts_with('/')) {
            return relative;
        }
        let top = path.trim_start_matches('/');
        let from_top = at(top).or_else(|| below_home(top).and_then(|p| at(&p)));
        if from_top.is_some() || path.starts_with('/') {
            return from_top;
        }
        if !top.contains('/') {
            return hits.first().map(|&first| self.nearest(i, first));
        }
        let end = format!("/{top}");
        hits.iter().copied().find(|&j| rel(j).ends_with(&end))
    }

    /// Notes whose frontmatter or body links to note `i`.
    pub fn backlinks(&self, i: usize) -> Vec<usize> {
        (0..self.notes.len())
            .filter(|&j| {
                let mut hit = false;
                if j != i {
                    self.each_linked(j, |to| hit |= to == i);
                }
                hit
            })
            .collect()
    }

    /// For each note, whether any other note links to it: [`Vault::backlinks`] for all of them, in
    /// one pass.
    pub fn linked_to(&self) -> Vec<bool> {
        let mut out = vec![false; self.notes.len()];
        for i in 0..self.notes.len() {
            self.each_linked(i, |to| out[to] |= to != i);
        }
        out
    }
}

/// The notes at `paths`, in that order. A big vault is read by several threads: every command starts
/// here, so this is most of what a short one costs.
fn load_all(docs: &Path, paths: &[PathBuf]) -> std::io::Result<Vec<Note>> {
    let threads = match std::thread::available_parallelism() {
        Ok(n) if !cfg!(target_family = "wasm") => n.get().min(8).min(paths.len() / 250),
        _ => 1,
    };
    if threads < 2 {
        return paths.iter().map(|p| Note::load(docs, p)).collect();
    }
    let read = |part: &[PathBuf]| -> std::io::Result<Vec<Note>> {
        part.iter().map(|p| Note::load(docs, p)).collect()
    };
    let parts: Vec<std::io::Result<Vec<Note>>> = std::thread::scope(|s| {
        let parts = paths.chunks(paths.len().div_ceil(threads));
        let running: Vec<_> = parts.map(|part| s.spawn(move || read(part))).collect();
        let done = running.into_iter().map(|t| t.join());
        done.map(|r| r.unwrap_or_else(|why| std::panic::resume_unwind(why)))
            .collect()
    });
    let mut notes = Vec::with_capacity(paths.len());
    for part in parts {
        notes.extend(part?);
    }
    Ok(notes)
}

/// Why `name` can't be a note's name, if it can't: it must work as a file name on Windows,
/// macOS and Linux (the vault moves between them) and inside a `[[link]]`. Other Markdown
/// apps refuse the same characters.
pub fn name_problem(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some("a note needs a name".into());
    }
    let mut bad: Vec<String> = Vec::new();
    for c in name.chars() {
        let shown = if c.is_control() {
            "a tab or control character".to_string()
        } else if matches!(
            c,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '^' | '[' | ']'
        ) {
            c.to_string()
        } else {
            continue;
        };
        if !bad.contains(&shown) {
            bad.push(shown);
        }
    }
    if !bad.is_empty() {
        return Some(format!(
            "a note name can't hold {} (file names and links can't)",
            bad.join(" ")
        ));
    }
    // The checker asks for straight quotes in names, and `Lark’s Rest` would sit beside
    // `Lark's Rest` as a second note for the same place.
    if name.contains(['’', '‘', 'ʼ']) {
        let straight: String = name
            .chars()
            .map(|c| {
                if matches!(c, '’' | '‘' | 'ʼ') {
                    '\''
                } else {
                    c
                }
            })
            .collect();
        return Some(format!("use a straight apostrophe in note names: {straight}"));
    }
    if name.starts_with('.') {
        return Some("a note name can't start with '.' (the file would be hidden)".into());
    }
    if name.ends_with('.') {
        return Some("a note name can't end with '.' (Windows drops it)".into());
    }
    let base = name.split('.').next().unwrap_or(name).trim().to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((base.starts_with("COM") || base.starts_with("LPT"))
            && base.len() == 4
            && base.as_bytes()[3].is_ascii_digit());
    if reserved {
        return Some(format!("'{name}' is a name Windows keeps for itself"));
    }
    None
}

#[cfg(test)]
mod name_tests {
    use super::name_problem;

    #[test]
    fn names_that_work_as_files_and_links() {
        for ok in [
            "Lark's Rest",
            "Ulbert - Second Son",
            "Distant Harbours – A Survey",
            "Con Artist",
            "COM",
        ] {
            assert_eq!(name_problem(ok), None, "{ok}");
        }
        for bad in [
            "",
            "Bad/Name",
            "What?",
            "Tab\tName",
            "A|B",
            "[[X]]",
            "Name#1",
            "Time: Lost",
            "CON",
            "com1",
            "Nul.txt",
            ".hidden",
            "Trailing.",
            "Lark’s Rest",
        ] {
            assert!(name_problem(bad).is_some(), "{bad:?}");
        }
    }
}

/// The name in `names` nearest to `want`, for "did you mean" hints: the same letters and digits
/// (ignoring case, spaces and punctuation), else at most a couple of letters off.
pub fn closest<'a>(want: &str, names: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let names = Names::new(names);
    let near = names.close(want, 1);
    near.first().map(|&i| names.0[i].name.to_string())
}

/// Names ready to be compared with many misspelt ones ([`Names::close`]).
pub struct Names<'a>(Vec<Known<'a>>);

struct Known<'a> {
    name: &'a str,
    /// Its letters and digits, all small.
    letters: Vec<char>,
    marks: u64,
}

pub(crate) fn letters(s: &str) -> Vec<char> {
    let kept = s.chars().filter(|c| c.is_alphanumeric());
    kept.flat_map(char::to_lowercase).collect()
}

/// Which letters are there, one bit for each (some share one). Changing a letter changes two bits at
/// most, which tells most names apart without comparing them.
fn marks(letters: &[char]) -> u64 {
    letters.iter().fold(0, |m, c| m | 1 << (*c as u32 % 64))
}

impl<'a> Names<'a> {
    pub fn new(names: impl IntoIterator<Item = &'a str>) -> Self {
        let known = names.into_iter().map(|name| {
            let letters = letters(name);
            let marks = marks(&letters);
            Known { name, letters, marks }
        });
        Names(known.collect())
    }

    /// Up to `most` names that `want` may be a slip for, by their place in the list, nearest first. Of
    /// two as near, the earlier one is first.
    pub fn close(&self, want: &str, most: usize) -> Vec<usize> {
        let w = letters(want);
        if w.is_empty() {
            return Vec::new();
        }
        let (m, allowed) = (marks(&w), (w.len() / 4).clamp(1, 3));
        let want = Pattern::new(&w);
        let mut near: Vec<(usize, usize)> = Vec::new();
        for (i, k) in self.0.iter().enumerate() {
            if k.letters.len().abs_diff(w.len()) > allowed
                || (k.marks ^ m).count_ones() as usize > 2 * allowed
            {
                continue;
            }
            if let Some(d) = want.within(&k.letters, allowed) {
                near.push((d, i));
            }
        }
        near.sort_unstable();
        near.into_iter().take(most).map(|(_, i)| i).collect()
    }
}

/// A name to compare with many others. Its letters are the bits of a number, so that a whole column of the
/// table [`edit_distance`] fills in is worked out at once (Hyyrö's bit-parallel method, 2003).
struct Pattern<'a> {
    letters: &'a [char],
    /// Where each letter stands in the name, a bit for each place.
    ascii: [u64; 128],
    others: Vec<(char, u64)>,
}

impl<'a> Pattern<'a> {
    fn new(letters: &'a [char]) -> Self {
        let (mut ascii, mut others) = ([0; 128], Vec::<(char, u64)>::new());
        for (i, &c) in letters.iter().enumerate().take(64) {
            let bit = 1 << i;
            if c.is_ascii() {
                ascii[c as usize] |= bit;
            } else if let Some((_, places)) = others.iter_mut().find(|(o, _)| *o == c) {
                *places |= bit;
            } else {
                others.push((c, bit));
            }
        }
        Pattern {
            letters,
            ascii,
            others,
        }
    }

    fn places(&self, c: char) -> u64 {
        match self.ascii.get(c as usize) {
            Some(places) => *places,
            None => self.others.iter().find(|(o, _)| *o == c).map_or(0, |(_, p)| *p),
        }
    }

    /// The [`edit_distance`] to `other`, where it is `most` or less.
    fn within(&self, other: &[char], most: usize) -> Option<usize> {
        let len = self.letters.len();
        if len == 0 || len > 64 {
            return Some(edit_distance(other, self.letters)).filter(|d| *d <= most);
        }
        let last = 1u64 << (len - 1);
        // Where the column goes up or down by one from one row to the next.
        let (mut up, mut down) = (!0u64, 0u64);
        let (mut same, mut before) = (0u64, 0u64);
        let mut d = len;
        for (i, &c) in other.iter().enumerate() {
            let here = self.places(c);
            let swapped = ((!same & here) << 1) & before;
            same = ((here & up).wrapping_add(up) ^ up) | here | down | swapped;
            let (right_up, right_down) = (down | !(same | up), same & up);
            d += usize::from(right_up & last != 0);
            d -= usize::from(right_down & last != 0);
            // Each letter left can bring it down by one at most.
            if d > most + (other.len() - i - 1) {
                return None;
            }
            let right_up = (right_up << 1) | 1;
            up = (right_down << 1) | !(same | right_up);
            down = right_up & same;
            before = here;
        }
        (d <= most).then_some(d)
    }
}

pub(crate) fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut before: Vec<usize> = Vec::new();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != cb);
            let mut least = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
            // Two letters the wrong way round are one slip.
            if i > 0 && j > 0 && *ca == b[j - 1] && a[i - 1] == *cb {
                least = least.min(before[j - 1] + 1);
            }
            cur.push(least);
        }
        before = std::mem::replace(&mut prev, cur);
    }
    prev[b.len()]
}

impl Vault {
    /// How a link is best written to lead to note `i`: its name, or its path where a link by the name leads to
    /// another.
    pub fn link_to(&self, i: usize) -> String {
        let n = &self.notes[i];
        match self.resolve(&n.stem) == Some(Target::Note(i)) {
            true => n.stem.clone(),
            false => crate::mdlink::without_md(&n.rel).to_string(),
        }
    }

    /// The note name nearest to `name`, for "did you mean" hints.
    pub fn suggest(&self, name: &str) -> Option<String> {
        closest(name, self.notes.iter().map(|n| n.stem.as_str()))
    }
}

#[cfg(test)]
mod closest_tests {
    use super::{Pattern, closest, edit_distance};

    #[test]
    fn the_quick_distance_is_the_plain_one() {
        // Every pair of words of up to five letters out of three, one of them not ASCII.
        let mut words: Vec<Vec<char>> = vec![Vec::new()];
        let mut from = 0;
        for _ in 0..5 {
            let to = words.len();
            for i in from..to {
                for c in ['a', 'b', 'é'] {
                    words.push(words[i].iter().copied().chain([c]).collect());
                }
            }
            from = to;
        }
        // And at the most letters a number has bits for, and past it.
        let slips = |len: usize| {
            let long: Vec<char> = ('a'..='z').cycle().take(len).collect();
            let (mut swapped, mut short, mut wrong) = (long.clone(), long.clone(), long.clone());
            swapped.swap(len - 2, len - 1);
            short.remove(0);
            wrong[len - 1] = 'é';
            [long, swapped, short, wrong]
        };
        let long: Vec<Vec<char>> = [63, 64, 65].into_iter().flat_map(slips).collect();
        for set in [&words, &long] {
            for a in set {
                let pattern = Pattern::new(a);
                for b in set {
                    let plain = edit_distance(b, a);
                    for most in 0..4 {
                        let want = (plain <= most).then_some(plain);
                        assert_eq!(pattern.within(b, most), want, "{a:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn did_you_mean() {
        let names = ["Lark's Rest", "Larkford", "Kester Marlow"];
        assert_eq!(closest("larks rest", names).as_deref(), Some("Lark's Rest"));
        assert_eq!(closest("Kester Marlo", names).as_deref(), Some("Kester Marlow"));
        assert_eq!(closest("Zzzz", names), None);
        assert_eq!(
            closest("provnce", ["province", "continent"]).as_deref(),
            Some("province")
        );
    }
}

#[cfg(test)]
mod resolve_tests {
    use super::{Target, Vault};

    #[test]
    fn a_markdown_link_reads_its_folders_where_two_notes_share_a_name() {
        let d = tempfile::tempdir().unwrap();
        for (rel, text) in [
            ("A/Vel.md", ""),
            ("B/Vel.md", ""),
            ("AB/Vel.md", ""),
            ("One.md", "[x](B/Vel.md)"),
            ("B/Near.md", "[x](Vel.md) and [y](../A/Vel.md)"),
            ("Two.md", "[[B/Vel]]"),
            ("Lost.md", "[x](docs/elsewhere/Near.md)"),
            (
                "Paths.md",
                "[a](Near) [b](../docs/B/Near.md) [c](D/Deep) [d](/docs/One.md) [e](One) [f](./Near) [g](https://x.org/Near)",
            ),
            ("C/D/Deep.md", "[a](../../B/Near) [b](One.md) [c](../One.md)"),
        ] {
            let p = d.path().join("docs").join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let v = Vault::open(d.path()).unwrap();
        let to = |rel: &str| {
            let mut out: Vec<&str> = Vec::new();
            v.each_linked(v.index_of(rel).unwrap(), |j| out.push(&v.notes[j].rel));
            out
        };
        assert_eq!(to("One.md"), ["B/Vel.md"]);
        assert_eq!(to("B/Near.md"), ["B/Vel.md", "A/Vel.md"]);
        assert_eq!(to("Two.md"), ["B/Vel.md"]);
        // A path has to be right.
        assert_eq!(to("Lost.md"), [""; 0]);
        assert_eq!(
            v.unwritten(&v.notes[v.index_of("Lost.md").unwrap()]),
            ["docs/elsewhere/Near"]
        );
        assert_eq!(
            to("Paths.md"),
            ["B/Near.md", "B/Near.md", "C/D/Deep.md", "One.md", "One.md"]
        );
        assert_eq!(to("C/D/Deep.md"), ["B/Near.md", "One.md"]);
    }

    #[test]
    fn accents_are_the_same_however_they_are_written() {
        let (one, two) = ("S\u{f6}nke", "So\u{308}nke");
        let mut v = Vault::empty();
        let (mac, pc) = (format!("Hills/{two}.md"), format!("Hills/{one}rn.md"));
        let links = format!("[[{one}]] [[Hills/{one}]] [x]({one}.md) [[{two}rn]] [y](Hills/{two}rn)");
        v.put_many([
            (mac.as_str(), Some("")),
            (pc.as_str(), Some("")),
            ("One.md", Some(&links)),
        ]);
        let mut out = Vec::new();
        v.each_linked(v.index_of("One.md").unwrap(), |j| {
            out.push(v.notes[j].rel.clone())
        });
        assert_eq!(out.iter().collect::<Vec<_>>(), [&mac, &mac, &pc, &mac, &pc]);
        v.set_files(vec![format!("{two}.png")]);
        assert_eq!(v.resolve(&format!("{one}.png")), Some(Target::File));
        assert!(crate::mdlink::is_heading(one, two));
    }

    #[test]
    fn the_note_at_the_top_comes_first() {
        let mut v = Vault::empty();
        v.put_many([
            ("A/README.md", Some("")),
            ("README.md", Some("")),
            ("B/One.md", Some("")),
        ]);
        let at = |v: &Vault, t: &str| match v.resolve(t) {
            Some(Target::Note(i)) => v.notes[i].rel.clone(),
            other => panic!("{t}: {other:?}"),
        };
        assert_eq!(at(&v, "README"), "README.md");
        assert_eq!(at(&v, "A/README"), "A/README.md");
        v.put("README.md", None);
        assert_eq!(at(&v, "README"), "A/README.md");
        // However it came to be there.
        v.put("A/B/README.md", Some(""));
        assert_eq!(at(&v, "README"), "A/B/README.md");
    }

    #[test]
    fn a_shared_name_means_the_one_nearby() {
        let mut v = Vault::empty();
        v.put_many([
            ("Publish/Safety.md", Some("")),
            ("Sync/More/Safety.md", Some("")),
            ("Sync/Safety.md", Some("")),
            ("Syncing/One.md", Some("[[Safety]] [x](Safety)")),
            (
                "Sync/One.md",
                Some("[[Safety#Keys]] [x](Safety) [[Publish/Safety]]"),
            ),
        ]);
        let to = |v: &Vault, rel: &str| {
            let mut out = Vec::new();
            v.each_linked(v.index_of(rel).unwrap(), |j| out.push(v.notes[j].rel.clone()));
            out
        };
        assert_eq!(
            to(&v, "Sync/One.md"),
            ["Sync/Safety.md", "Publish/Safety.md", "Sync/Safety.md"]
        );
        assert_eq!(
            to(&v, "Syncing/One.md"),
            ["Publish/Safety.md", "Publish/Safety.md"]
        );
        v.put("Sync/Safety.md", None);
        assert_eq!(to(&v, "Sync/One.md")[0], "Sync/More/Safety.md");
        v.put("Safety.md", Some(""));
        assert_eq!(to(&v, "Sync/One.md")[0], "Safety.md");
    }

    #[test]
    fn a_wikilink_may_start_from_its_own_folder() {
        let mut v = Vault::empty();
        v.put_many([
            ("Hills/Oak.md", Some("")),
            ("Vales/Oak.md", Some("")),
            (
                "Vales/One.md",
                Some("[[../Hills/Oak]] [[./Oak]] [[../Oak]] [[../Hills/Oak.md]] [[../Sea/Oak]]"),
            ),
        ]);
        let i = v.index_of("Vales/One.md").unwrap();
        let mut out = Vec::new();
        v.each_linked(i, |j| out.push(v.notes[j].rel.as_str()));
        assert_eq!(out, ["Hills/Oak.md", "Vales/Oak.md", "Hills/Oak.md"]);
        assert_eq!(v.unwritten(&v.notes[i]), ["../Oak", "../Sea/Oak"]);
        // Without the note it is in, the rest of the path has to do.
        assert_eq!(v.resolve("../Hills/Oak"), v.resolve("Hills/Oak"));
    }

    #[test]
    fn a_name_may_end_in_md() {
        let mut v = Vault::empty();
        v.put_many([
            ("A/Docker.md.md", Some("")),
            ("Docker.md", Some("")),
            ("Plan.md.md", Some("")),
            (
                "One.md",
                Some("[[Docker]] [[Docker.md]] [x](Docker.md) [y](Docker) [z](A/Docker.md.md) [[Plan.md]]"),
            ),
        ]);
        let mut out = Vec::new();
        v.each_linked(v.index_of("One.md").unwrap(), |j| {
            out.push(v.notes[j].rel.as_str())
        });
        let real = "Docker.md";
        assert_eq!(out, [real, real, "Plan.md.md", real, real, "A/Docker.md.md"]);
    }

    #[test]
    fn a_link_to_a_file_or_folder_is_no_missing_note() {
        let mut v = Vault::empty();
        v.put_many([
            ("Guide/Start.md", Some("")),
            (
                "One.md",
                Some("[a](LICENSE) [b](Guide) [c](Nowhere) [d](../README) [e](../x/Start.md) [f](x/Start)"),
            ),
        ]);
        v.set_files(vec!["LICENSE".into()]);
        assert_eq!(
            v.unwritten(&v.notes[v.index_of("One.md").unwrap()]),
            ["Nowhere", "x/Start"]
        );
    }

    #[test]
    fn a_docs_folder_is_the_notes_only_when_it_is_meant_to_be() {
        let notes = |files: &[&str]| {
            let d = tempfile::tempdir().unwrap();
            for rel in files {
                let p = d.path().join(rel);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(
                    p,
                    if rel.ends_with("vault.toml") {
                        "notes = \".\""
                    } else {
                        ""
                    },
                )
                .unwrap();
            }
            Vault::open(d.path()).unwrap().notes.len()
        };
        let settings = format!("{}/app.json", super::OTHER_APP);
        assert_eq!(notes(&["docs/A.md", "README.md", "src/b.md"]), 1);
        assert_eq!(
            notes(&["docs/index.html", "Soup.md", "Mains/Pie.md"]),
            2,
            "a website"
        );
        assert_eq!(notes(&["docs/A.md", "B.md", &settings]), 2, "one folder of many");
        assert_eq!(notes(&["docs/A.md", "B.md", &format!("docs/{settings}")]), 1);
        assert_eq!(notes(&["docs/A.md", "B.md", &settings, ".types/x.toml"]), 1);
        assert_eq!(
            notes(&["docs/A.md", "B.md", ".types/x.toml", ".lorewright/vault.toml"]),
            2
        );
        assert_eq!(notes(&["docs/map.png", "README.md", ".types/x.toml"]), 0);
    }

    #[test]
    fn what_is_there_for_agents_is_not_a_note() {
        let notes = |files: &[&str]| {
            let d = tempfile::tempdir().unwrap();
            for f in files {
                let p = d.path().join(f);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, "# Text\n").unwrap();
            }
            let vault = Vault::open(d.path()).unwrap();
            let mut names: Vec<String> = vault.notes.iter().map(|n| n.rel.clone()).collect();
            names.sort();
            names
        };
        let flat = [
            "AGENTS.md",
            "CLAUDE.md",
            ".claude/skills/lorewright/SKILL.md",
            ".agents/skills/lorewright/SKILL.md",
            "Index.md",
            "People/GEMINI.md",
        ];
        assert_eq!(notes(&flat), ["Index.md", "People/GEMINI.md"]);
        // With the notes in a folder of their own, a note there may have any name.
        assert_eq!(notes(&["AGENTS.md", "docs/AGENTS.md"]), ["AGENTS.md"]);
    }

    #[test]
    fn a_dot_in_a_note_name_is_not_an_extension() {
        let mut v = Vault::empty();
        v.put_many([
            ("Releases/v1.2.0.md", Some("# v1.2.0\n")),
            ("People/Dr. Vel.md", Some("# Dr. Vel\n")),
        ]);
        assert!(matches!(v.resolve("v1.2.0"), Some(Target::Note(_))));
        assert!(matches!(v.resolve("V1.2.0"), Some(Target::Note(_))));
        assert!(matches!(v.resolve("Dr. Vel"), Some(Target::Note(_))));
        assert!(v.resolve("map.png").is_none());
    }
}
