//! The boards of a vault, what their cards lead to, and keeping the two together: a card names a file by
//! its path, so a note that is renamed or moved is followed.

use std::path::{Path, PathBuf};

use lorewright_core::Vault;
use lorewright_core::check::{Cx, Finding, Level, Rule};
use lorewright_core::hook::HookCx;
use lorewright_core::ops::Ops;
use lorewright_core::vault::{Target, name_problem};
use lorewright_plugin::config;

use crate::canvas::{Board, Kind, Obj};

pub const EXTENSION: &str = ".canvas";
/// Where a new board goes in a vault that has none and doesn't say.
const FOLDER: &str = "Boards";

/// Every board among the notes, by its path from their folder, as the change being checked leaves them.
pub fn boards(vault: &Vault) -> Vec<String> {
    let keep = |p: &Path, folder: bool| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        !(name.starts_with('.') || (folder && name == "node_modules"))
    };
    let under = |folder: &Path| lorewright_core::walk::files(folder, keep).unwrap_or_default();
    let mut found = under(&vault.docs);
    if found.is_empty() {
        // A sandbox has the folders of a vault, but where the notes have none of their own it has no folder
        // that holds them all. What is at the top is in the vault's list of files.
        let listed: Vec<PathBuf> = vault.files().iter().map(|f| vault.root.join(f)).collect();
        let mut tops: Vec<&Path> = (listed.iter())
            .filter_map(|f| f.ancestors().find(|a| a.parent() == Some(&vault.docs)))
            .collect();
        tops.dedup();
        found = tops.iter().flat_map(|t| under(t)).collect();
        found.extend(listed);
        found.sort();
        found.dedup();
    }
    let mut out: Vec<String> = (found.iter())
        .filter_map(|p| p.strip_prefix(&vault.docs).ok())
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .filter(|p| is_board(p))
        .collect();
    for (rel, there) in vault.planned_files() {
        if is_board(rel) {
            out.retain(|r| r != rel);
            if there {
                out.push(rel.into());
            }
        }
    }
    out.sort_by_key(|p| (name(p).to_lowercase(), p.clone()));
    out
}

fn is_board(path: &str) -> bool {
    path.to_lowercase().ends_with(EXTENSION)
}

/// What a board is called: its file, without the folders and the ending.
pub fn name(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.rfind('.').map_or(file, |dot| &file[..dot])
}

/// The path of the board somebody means: by its name, or by its path where two have one name.
pub fn called(vault: &Vault, said: &str) -> Result<String, String> {
    let all = boards(vault);
    let bare = said.trim().trim_end_matches(EXTENSION);
    let mut named = all.iter().filter(|p| {
        let path = p.trim_end_matches(EXTENSION);
        path.eq_ignore_ascii_case(bare) || name(p).eq_ignore_ascii_case(bare)
    });
    match (named.next(), named.next()) {
        (Some(path), None) => Ok(path.clone()),
        (Some(a), Some(b)) => Err(format!("two boards are called '{bare}': say {a} or {b}")),
        _ => {
            let near = lorewright_core::vault::closest(bare, all.iter().map(|p| name(p)));
            Err(match near {
                Some(n) => format!("no board called '{bare}': did you mean {n}?"),
                None => format!("no board called '{bare}'"),
            })
        }
    }
}

pub fn read(vault: &Vault, path: &str) -> Result<(String, Board), String> {
    let text = (vault.read_file(path)).ok_or_else(|| format!("{path} can't be read"))?;
    let board = Board::read(&text).map_err(|why| format!("{path} isn't a board: {why}"))?;
    Ok((text, board))
}

/// What the file of a card is.
#[derive(Clone, Debug, PartialEq)]
pub enum Leads {
    /// A note, by its index.
    Note(usize),
    /// Another file, by its path from the vault's folder.
    File(String),
    Nowhere,
}

/// The path of a file from the notes' folder, for one from the vault's. Another app may have either open.
fn from_notes<'a>(vault: &Vault, path: &'a str) -> &'a str {
    match vault.docs == vault.root {
        true => path,
        false => path.strip_prefix("docs/").unwrap_or(path),
    }
}

/// Where a card's file is now. A note moved behind the board's back is still found by its name.
pub fn leads(vault: &Vault, file: &str) -> Leads {
    if file.is_empty() {
        return Leads::Nowhere;
    }
    if file.to_lowercase().ends_with(".md") {
        if let Some(i) = vault
            .index_of(from_notes(vault, file))
            .or_else(|| vault.index_of(file))
        {
            return Leads::Note(i);
        }
        return match vault.resolve(name(file)) {
            Some(Target::Note(i)) => Leads::Note(i),
            _ => Leads::Nowhere,
        };
    }
    let from_root = |p: &Path| {
        let p = p.strip_prefix(&vault.root).unwrap_or(p);
        Leads::File(p.to_string_lossy().replace('\\', "/"))
    };
    // Its own path first: two folders may each have a `map.png`.
    let own: [PathBuf; 2] = [vault.root.join(file), vault.docs.join(file)];
    if let Some(p) = own.iter().find(|p| p.is_file()) {
        return from_root(p);
    }
    vault.attachment(file).map_or(Leads::Nowhere, from_root)
}

/// Whether cards here name their files from the vault's folder (`docs/People/Edda.md`) or from the
/// notes' (`People/Edda.md`): as this board does already, else as others do. That is the folder
/// another app has open, if one is used; without a clue it is the vault's.
fn with_docs(vault: &Vault, board: &Board) -> bool {
    if vault.docs == vault.root {
        return false;
    }
    let says = |b: &Board| {
        b.cards().find_map(|n| match n.kind() {
            Kind::File(f, _) if f.ends_with(".md") => Some(f.starts_with("docs/")),
            _ => None,
        })
    };
    let others = || {
        (boards(vault).iter())
            .filter_map(|p| read(vault, p).ok())
            .find_map(|(_, b)| says(&b))
    };
    says(board).or_else(others).unwrap_or(true)
}

/// How a card on this board names a note.
pub fn path_for(vault: &Vault, board: &Board, note: &str) -> String {
    match with_docs(vault, board) {
        true => format!("docs/{note}"),
        false => note.into(),
    }
}

/// Where a new board of this name goes, or why it can't.
pub fn new_path(vault: &Vault, said: &str) -> Result<String, String> {
    let said = said.trim();
    let said = said.strip_suffix(EXTENSION).unwrap_or(said).trim();
    if said.is_empty() {
        return Err("A board needs a name.".into());
    }
    if let Some(why) = name_problem(said) {
        return Err(why);
    }
    let there = boards(vault);
    if there.iter().any(|p| name(p).eq_ignore_ascii_case(said)) {
        return Err(format!("There is a board called '{said}' already."));
    }
    let set = config::of(crate::ID).text("folder").unwrap_or_default();
    let folder = match set.trim().trim_matches('/') {
        "" => usual_folder(&there).unwrap_or(FOLDER),
        set => set,
    };
    Ok(match folder {
        "" => format!("{said}{EXTENSION}"),
        folder => format!("{folder}/{said}{EXTENSION}"),
    })
}

/// The folder most boards are in.
fn usual_folder(boards: &[String]) -> Option<&str> {
    let folder = |p: &'_ str| p.rfind('/').unwrap_or(0);
    let folders = boards.iter().map(|p| &p[..folder(p)]);
    let count = |f: &str| boards.iter().filter(|p| &p[..folder(p)] == f).count();
    folders.max_by_key(|f| count(f))
}

/// At `note.renamed` and `note.moved`: the cards of the notes lead to where they went.
pub fn follow(cx: &HookCx, ops: &mut Ops) -> Result<(), String> {
    let pairs: Vec<(&str, &str)> = cx.moved().collect();
    let vault = ops.vault();
    for path in boards(vault) {
        let Some(text) = ops.tx_mut().read(&path) else {
            continue;
        };
        // One that can't be read is left as it is.
        let Ok(mut board) = Board::read(&text) else {
            continue;
        };
        let mut changed = false;
        for n in &mut board.nodes {
            let Some(now) = moved(vault, n, &pairs) else {
                continue;
            };
            n.set("file", now);
            changed = true;
        }
        if changed {
            ops.tx_mut().write(&path, board.write());
            ops.log.push(format!("  {} follows on its board", name(&path)));
        }
    }
    Ok(())
}

/// Give a board another file, and lead the notes that link to it there.
pub fn rename(vault: &Vault, ops: &mut Ops, old: &str, new: &str, text: &str) {
    // The new one last: they may be one file, where only capitals changed.
    ops.tx_mut().delete(old);
    ops.tx_mut().write(new, text);
    let file = |p: &str| p.rsplit('/').next().unwrap_or(p).to_string();
    let (was, now) = (file(old), file(new));
    for n in &vault.notes {
        if !n.body.contains(&was) {
            continue;
        }
        let Some(text) = ops.tx_mut().read(&n.rel) else {
            continue;
        };
        // After the brackets of a link, or the last folder in one.
        let mut out = text.clone();
        for before in ["[[", "/"] {
            for after in ["]]", "|"] {
                out = out.replace(&format!("{before}{was}{after}"), &format!("{before}{now}{after}"));
            }
        }
        if out != text {
            ops.tx_mut().write(&n.rel, out);
        }
    }
}

/// The new path of a card's note, if it is one of those that moved.
fn moved(vault: &Vault, node: &Obj, pairs: &[(&str, &str)]) -> Option<String> {
    let Kind::File(file, _) = node.kind() else {
        return None;
    };
    // `vault` may be from before the change or, in a package, from after it, where the old path is gone. So
    // the path itself is looked for first, and then the note of that name.
    let own = from_notes(vault, file);
    let went = |old: &str| pairs.iter().find(|(from, _)| *from == old);
    let (_, new) = went(own).or_else(|| match leads(vault, file) {
        Leads::Note(i) => went(&vault.notes[i].rel),
        _ => None,
    })?;
    let docs = vault.docs != vault.root && file.starts_with("docs/");
    Some(if docs {
        format!("docs/{new}")
    } else {
        new.to_string()
    })
}

/// Cards whose note moved without the board being told lead to it by its path again, as other apps need.
pub fn mend(vault: &Vault, board: &mut Board) {
    let docs = vault.docs != vault.root;
    for n in &mut board.nodes {
        let Kind::File(file, _) = n.kind() else { continue };
        let Leads::Note(i) = leads(vault, file) else {
            continue;
        };
        let rel = &vault.notes[i].rel;
        let own = from_notes(vault, file);
        if own != rel && file != rel {
            let now = match docs && file.starts_with("docs/") {
                true => format!("docs/{rel}"),
                false => rel.clone(),
            };
            n.set("file", now);
        }
    }
}

/// A card whose file is gone.
pub struct Gone;

impl Rule for Gone {
    fn kind(&self) -> &'static str {
        "card of a missing file"
    }

    fn default_level(&self) -> Level {
        Level::Warning
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        for path in boards(cx.vault) {
            match read(cx.vault, &path) {
                Ok((_, board)) => {
                    let gone = board.cards().filter_map(|n| match n.kind() {
                        Kind::File(f, _) if leads(cx.vault, f) == Leads::Nowhere => Some(f),
                        _ => None,
                    });
                    out.extend(gone.map(|f| {
                        Finding::new(&path, format!("has a card for {f}, which isn't in the vault"))
                    }));
                }
                Err(why) => out.push(Finding::new(&path, why)),
            }
        }
    }
}
