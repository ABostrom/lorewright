//! The changes the panel and the commands make: new stories, scenes and threads, and what a scene's
//! context goes without.

use lorewright_core::fm::{self, as_link};
use lorewright_core::note::{Heading, folded, headings};
use lorewright_core::ops::Ops;
use lorewright_plugin::config;

use crate::lore::named;
use crate::read::{CHAPTERS, Chapter, SCENE, STORY, Story, THREAD, linked_scenes};

/// Where new stories go in a vault that has none and doesn't say.
const FOLDER: &str = "Stories";

/// A new note, with only what is given in its fields; kept off the website as the settings say.
fn note(
    ops: &mut Ops,
    what: &str,
    name: &str,
    folder: &str,
    fields: &[(&str, Vec<String>)],
) -> Result<String, String> {
    let typed = ops.schema().is_some_and(|s| s.traits.contains_key(what));
    let traits = if typed { vec![what.to_string()] } else { Vec::new() };
    let rel = ops.create(&traits, name, folder, &[])?;
    if !typed {
        ops.add(&rel, "components", &[what.into()])?;
    }
    for (field, values) in fields.iter().filter(|(_, v)| !v.is_empty()) {
        ops.set(&rel, field, values.iter().map(String::as_str).collect::<Vec<_>>())?;
    }
    if config::of(crate::ID).flag("private") {
        ops.set(&rel, "publish", ["false"])?;
    }
    Ok(rel)
}

pub fn new_story(ops: &mut Ops, name: &str) -> Result<String, String> {
    let set = config::of(crate::ID).text("folder").unwrap_or_default();
    let folder = match set.trim() {
        "" => match ops.usual_folder(STORY) {
            f if f.is_empty() => FOLDER.to_string(),
            f => f,
        },
        f => f.to_string(),
    };
    let rel = note(ops, STORY, name, &format!("{folder}/{}", name.trim()), &[])?;
    let title = ops.note(&rel)?.stem;
    ops.set_body(
        &rel,
        &format!("# {title}\n\n## Premise\n\n## Voice\n\n## {CHAPTERS}\n"),
    )?;
    Ok(rel)
}

/// The folder for a story's scenes or threads: one of that name beside the story's note.
fn beside(story: &str, what: &str) -> String {
    match story.rsplit_once('/') {
        Some((folder, _)) => format!("{folder}/{what}"),
        None => what.to_string(),
    }
}

/// Where a new scene is listed.
pub enum Listed<'a> {
    Nowhere,
    /// At the end of the chapter with this place in the story, from 0.
    Chapter(usize),
    /// In a chapter that is added for it.
    New(&'a str),
}

pub fn new_scene(ops: &mut Ops, story: &Story, name: &str, to: Listed) -> Result<String, String> {
    let home = ops.vault().notes[story.index].clone();
    let link = vec![as_link(&home.stem)];
    let rel = note(ops, SCENE, name, &beside(&home.rel, "Scenes"), &[("story", link)])?;
    let link = as_link(&ops.note(&rel)?.stem);
    let body = match to {
        Listed::Nowhere => return Ok(rel),
        Listed::Chapter(at) => with_scene(&home.body, at, &link),
        Listed::New(title) => with_scene(&with_chapter(&home.body, title), story.chapters.len(), &link),
    };
    ops.set_body(&home.rel, &body)?;
    Ok(rel)
}

pub fn new_chapter(ops: &mut Ops, story: &Story, title: &str) -> Result<(), String> {
    let home = ops.vault().notes[story.index].clone();
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if story.chapters.iter().any(|c| folded(&c.title) == folded(&title)) {
        return Err(format!("there is a chapter called '{title}' already"));
    }
    ops.set_body(&home.rel, &with_chapter(&home.body, &title))
}

pub fn new_thread(ops: &mut Ops, story: &Story, name: &str) -> Result<String, String> {
    let home = ops.vault().notes[story.index].clone();
    let link = vec![as_link(&home.stem)];
    let rel = note(
        ops,
        THREAD,
        name,
        &beside(&home.rel, "Threads"),
        &[("story", link)],
    )?;
    let link = as_link(&ops.note(&rel)?.stem);
    order_threads(ops, story, &story.threads, Some(link))?;
    Ok(rel)
}

/// Keep the story's threads in this order, with perhaps a new one after them.
pub fn order_threads(
    ops: &mut Ops,
    story: &Story,
    threads: &[usize],
    new: Option<String>,
) -> Result<(), String> {
    let vault = ops.vault();
    let home = &vault.notes[story.index];
    // A vault with a `story` of its own may have no such field: its threads stay as they are found.
    let has = |s: &lorewright_core::Schema| s.field(&home.traits, "threads").is_some();
    if ops.schema().is_some_and(|s| !has(s)) {
        return match new {
            Some(_) => Ok(()),
            None => Err(format!(
                "{} has no `threads` field to keep an order in",
                home.stem
            )),
        };
    }
    let links = threads.iter().map(|t| as_link(&vault.link_to(*t)));
    ops.set(&home.rel, "threads", links.chain(new).collect::<Vec<_>>())
}

/// Where a story's text has its chapters: the level of their headings, and for each the lines after its
/// heading, up to the next. None without the heading they are under.
struct Places {
    size: usize,
    heads: Vec<usize>,
    chapters: Vec<std::ops::Range<usize>>,
    end: usize,
}

fn places(body: &str) -> Option<Places> {
    // A heading in a comment is no chapter.
    let read = blank_comments(body);
    let heads = headings(&read);
    let top = (heads.iter()).position(|h| h.title().trim().eq_ignore_ascii_case(CHAPTERS))?;
    let level = heads[top].level;
    let after = &heads[top + 1..];
    let mine = after.iter().take_while(|h| h.level > level);
    let size = mine.clone().next().map_or(level + 1, |h| h.level);
    let end = (after.iter().find(|h| h.level <= level)).map_or(body.lines().count(), |h| h.line);
    let own: Vec<_> = mine.filter(|h| h.level <= size).collect();
    let to = |i: usize| own.get(i + 1).map_or(end, |h: &&Heading| h.line);
    let chapters = (own.iter().enumerate()).map(|(i, h)| h.line + h.lines..to(i));
    Some(Places {
        size,
        heads: own.iter().map(|h| h.line).collect(),
        chapters: chapters.collect(),
        end,
    })
}

/// `new` as a paragraph of its own before line `at`.
fn put(body: &str, at: usize, new: &str) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let (before, after) = lines.split_at(at.min(lines.len()));
    let (before, after) = (before.join("\n"), after.join("\n"));
    let parts = [before.trim_end(), new, after.trim()];
    let some: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    some.join("\n\n") + "\n"
}

/// A story's text with one more chapter at the end of them.
fn with_chapter(body: &str, title: &str) -> String {
    match places(body) {
        Some(p) => put(
            body,
            p.end,
            &format!("{} {}", "#".repeat(p.size.min(6)), title.trim()),
        ),
        None => put(
            body,
            usize::MAX,
            &format!("## {CHAPTERS}\n\n### {}", title.trim()),
        ),
    }
}

/// A story's text with a scene at the end of a chapter.
fn with_scene(body: &str, chapter: usize, link: &str) -> String {
    with_item(body, chapter, &format!("- {link}"))
}

fn with_item(body: &str, chapter: usize, item: &str) -> String {
    let Some(at) = places(body).and_then(|p| p.chapters.into_iter().nth(chapter)) else {
        return put(body, usize::MAX, item);
    };
    let mut lines: Vec<&str> = body.lines().collect();
    // Straight after the last one listed, or else under what the chapter says.
    let read = blank_comments(body);
    let read: Vec<&str> = read.lines().collect();
    let listed = |k: &usize| read.get(*k).is_some_and(|l| fm::bullet(l).is_some());
    match at.clone().rev().find(listed) {
        Some(k) => {
            lines.insert(k + 1, item);
            lines.join("\n") + "\n"
        }
        None => put(body, at.end, item),
    }
}

/// Where a scene goes when it is moved.
#[derive(Clone, Copy)]
pub enum To {
    /// Out of every chapter.
    Nowhere,
    /// The end of the chapter with this place in the story, from 0.
    End(usize),
    /// Before another scene, by its place in the vault.
    Before(usize),
}

pub fn move_scene(ops: &mut Ops, story: &Story, scene: usize, to: To) -> Result<(), String> {
    let vault = ops.vault();
    if matches!(to, To::Before(b) if b == scene) {
        return Ok(());
    }
    let home = &vault.notes[story.index];
    let name = &vault.notes[scene].stem;
    // The line that lists a scene, and those further in that are part of it.
    let find = |body: &str, scene: usize| -> Result<Option<std::ops::Range<usize>>, String> {
        let read = blank_comments(body);
        let lines: Vec<&str> = read.lines().collect();
        let inside = places(body).map(|p| p.chapters).unwrap_or_default();
        for k in inside.into_iter().flatten() {
            let line = lines[k];
            let listed = linked_scenes(vault, story.index, line);
            if fm::bullet(line).is_none() || !listed.contains(&scene) {
                continue;
            }
            if listed.len() > 1 {
                return Err(format!(
                    "a line of {} lists {name} with others: put them on lines of their own first",
                    home.stem
                ));
            }
            let depth = |l: &str| l.len() - l.trim_start().len();
            let more = lines[k + 1..].iter();
            let more = more.take_while(|l| !l.trim().is_empty() && depth(l) > depth(line));
            return Ok(Some(k..k + 1 + more.count()));
        }
        Ok(None)
    };
    let mut body = home.body.clone();
    let mut item = format!("- {}", as_link(&vault.link_to(scene)));
    let mut first = true;
    while let Some(at) = find(&body, scene)? {
        let mut lines: Vec<&str> = body.lines().collect();
        let taken: Vec<&str> = lines.drain(at).collect();
        if std::mem::take(&mut first) {
            item = taken.join("\n");
        }
        body = lines.join("\n") + "\n";
    }
    body = match to {
        To::Nowhere => body,
        To::End(chapter) => with_item(&body, chapter, &item),
        To::Before(other) => {
            let at = find(&body, other)?.ok_or("that scene is in no chapter")?;
            let mut lines: Vec<&str> = body.lines().collect();
            lines.insert(at.start, &item);
            lines.join("\n") + "\n"
        }
    };
    if body.trim_end() != home.body.trim_end() {
        ops.set_body(&home.rel, &body)?;
    }
    Ok(())
}

/// Give a chapter another name.
pub fn rename_chapter(ops: &mut Ops, story: &Story, chapter: usize, title: &str) -> Result<(), String> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let same = |(i, c): (usize, &Chapter)| i != chapter && folded(&c.title) == folded(&title);
    if story.chapters.iter().enumerate().any(same) {
        return Err(format!("there is a chapter called '{title}' already"));
    }
    edit_chapters(ops, story, |lines, p| {
        let (from, to) = (p.heads[chapter], p.chapters[chapter].start);
        let new = format!("{} {title}", "#".repeat(p.size.min(6)));
        lines.splice(from..to, [new]);
    })
}

/// Take a chapter's heading and its list out of the story. Its scenes stay, in no chapter.
pub fn remove_chapter(ops: &mut Ops, story: &Story, chapter: usize) -> Result<(), String> {
    edit_chapters(ops, story, |lines, p| {
        lines.drain(p.heads[chapter]..p.chapters[chapter].end);
    })
}

/// Swap a chapter, with its scenes, and the one after it.
pub fn swap_chapters(ops: &mut Ops, story: &Story, first: usize) -> Result<(), String> {
    if first + 1 >= story.chapters.len() {
        return Err("there is no chapter after that one".into());
    }
    edit_chapters(ops, story, |lines, p| {
        let (a, b, end) = (p.heads[first], p.heads[first + 1], p.chapters[first + 1].end);
        // The last chapter may end the note with no empty line under it.
        if lines[end - 1].trim() != "" {
            lines.insert(end, String::new());
            lines[a..=end].rotate_left(b - a);
        } else {
            lines[a..end].rotate_left(b - a);
        }
    })
}

fn edit_chapters(
    ops: &mut Ops,
    story: &Story,
    f: impl FnOnce(&mut Vec<String>, Places),
) -> Result<(), String> {
    let home = ops.vault().notes[story.index].clone();
    let places = places(&home.body).filter(|p| p.heads.len() == story.chapters.len());
    let places = places.ok_or("the story has no such chapter")?;
    let mut lines: Vec<String> = home.body.lines().map(str::to_string).collect();
    f(&mut lines, places);
    ops.set_body(&home.rel, &(lines.join("\n").trim_end().to_string() + "\n"))
}

/// Make a thread the scene's main one, in place of the one that was; with none, it has no threads. One it
/// was part of already only changes places.
pub fn main_thread(ops: &mut Ops, scene: usize, thread: Option<usize>) -> Result<(), String> {
    let vault = ops.vault();
    let rel = vault.notes[scene].rel.clone();
    let mut all = vault.linked(scene, "threads");
    let Some(thread) = thread else {
        return ops.clear(&rel, "threads");
    };
    match all.iter().position(|t| *t == thread) {
        Some(0) => return Ok(()),
        Some(at) => {
            all.remove(at);
            all.insert(0, thread);
        }
        None if all.is_empty() => all.push(thread),
        None => all[0] = thread,
    }
    let links: Vec<String> = all.iter().map(|t| as_link(&vault.link_to(*t))).collect();
    ops.set(&rel, "threads", links)
}

/// A text with its `%% comments %%` taken out, and as many lines as it had.
fn blank_comments(body: &str) -> String {
    let parts: Vec<&str> = body.split("%%").collect();
    let last = parts.len() - 1;
    let mut out = String::new();
    for (i, part) in parts.into_iter().enumerate() {
        match i % 2 {
            // One without an end is only text.
            1 if i == last => out.push_str(&format!("%%{part}")),
            1 => out.extend(part.chars().filter(|c| *c == '\n')),
            _ => out.push_str(part),
        }
    }
    out
}

/// Have a scene's context go without something, or have it again. `what` is as `leave_out` has it.
pub fn leave_out(ops: &mut Ops, scene: usize, what: &str, out: bool) -> Result<(), String> {
    let vault = ops.vault();
    let rel = vault.notes[scene].rel.clone();
    let wanted = named(vault, scene, what);
    let same = |v: &String| match &wanted {
        Some(w) => named(vault, scene, v).as_ref() == Some(w),
        None => folded(v.trim()) == folded(what),
    };
    let mut all = vault.notes[scene].values("leave_out");
    all.retain(|v| !v.trim().is_empty() && !same(v));
    if out {
        all.push(what.to_string());
    }
    // As a whole: adding to a list takes two headings of one note for the same link.
    match all.is_empty() {
        true => ops.clear(&rel, "leave_out"),
        false => ops.set(&rel, "leave_out", all),
    }
}

/// Add a note to a scene's lore.
pub fn add_lore(ops: &mut Ops, scene: usize, note: usize) -> Result<(), String> {
    let vault = ops.vault();
    let link = as_link(&vault.link_to(note));
    ops.add(&vault.notes[scene].rel, "lore", &[link])
}
