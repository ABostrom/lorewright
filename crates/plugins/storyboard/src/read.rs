//! A story as its notes have it: the chapters and scenes in reading order, the threads, and a scene's prose.

use lorewright_core::note::{folded, headings, links, plain_links};
use lorewright_core::vault::Target;
use lorewright_core::visibility::{Trust, without_comments, without_comments_for};
use lorewright_core::{Note, Vault};

pub const STORY: &str = "story";
pub const THREAD: &str = "story-thread";
pub const SCENE: &str = "story-scene";

/// The heading in a story's note that its chapters are under, each a smaller heading.
pub const CHAPTERS: &str = "Chapters";
/// The heading that says how the prose is to sound.
pub const VOICE: &str = "Voice";

pub struct Chapter {
    pub title: String,
    pub scenes: Vec<usize>,
}

/// Notes are by their index in the vault.
pub struct Story {
    pub index: usize,
    pub chapters: Vec<Chapter>,
    /// Scenes of the story that no chapter lists.
    pub loose: Vec<usize>,
    pub threads: Vec<usize>,
}

/// The stories, by name.
pub fn stories(vault: &Vault) -> Vec<usize> {
    let mut all = of_trait(vault, STORY);
    all.sort_by_key(|i| folded(&vault.notes[*i].stem));
    all
}

fn of_trait(vault: &Vault, what: &str) -> Vec<usize> {
    (0..vault.notes.len())
        .filter(|i| vault.notes[*i].is_a(what))
        .collect()
}

/// Every scene that a line of the story's note links to, in order.
pub fn linked_scenes(vault: &Vault, story: usize, line: &str) -> Vec<usize> {
    let to = links(line).into_iter();
    let notes = to.filter_map(|t| match vault.resolve_from(story, &t) {
        Some(Target::Note(i)) => Some(i),
        _ => None,
    });
    notes.filter(|i| vault.notes[*i].is_a(SCENE)).collect()
}

impl Story {
    pub fn read(vault: &Vault, index: usize) -> Story {
        let body = without_comments(&vault.notes[index].body);
        let heads = headings(&body);
        let mut chapters: Vec<Chapter> = Vec::new();
        // The level of the Chapters heading, while under it, and how big the chapters' own are.
        let (mut under, mut size) = (None, None);
        for (k, line) in body.lines().enumerate() {
            if let Some(h) = heads.iter().find(|h| h.has(k)) {
                if h.line != k {
                    continue;
                }
                let title = h.title();
                if under.is_some_and(|level| h.level > level) {
                    if h.level <= *size.get_or_insert(h.level) {
                        chapters.push(Chapter {
                            title: plain_links(&title),
                            scenes: Vec::new(),
                        });
                    }
                } else {
                    under = title.trim().eq_ignore_ascii_case(CHAPTERS).then_some(h.level);
                    size = None;
                }
            } else if under.is_some()
                && let Some(chapter) = chapters.last_mut()
                && lorewright_core::fm::bullet(line).is_some()
            {
                chapter.scenes.extend(linked_scenes(vault, index, line));
            }
        }
        // A scene listed twice is where it is listed first.
        let mut seen = std::collections::HashSet::new();
        for c in &mut chapters {
            c.scenes.retain(|s| seen.insert(*s));
        }
        let own = |what| {
            let all = of_trait(vault, what).into_iter();
            all.filter(|i| vault.linked(*i, "story").contains(&index))
                .collect::<Vec<_>>()
        };
        let mut loose = own(SCENE);
        loose.retain(|s| !seen.contains(s));
        // In the story's own order, and then the rest.
        let mut threads = vault.linked(index, "threads");
        threads.retain(|t| vault.notes[*t].is_a(THREAD));
        for t in own(THREAD) {
            if !threads.contains(&t) {
                threads.push(t);
            }
        }
        for scene in chapters.iter().flat_map(|c| &c.scenes).chain(&loose) {
            for t in vault.linked(*scene, "threads") {
                if vault.notes[t].is_a(THREAD) && !threads.contains(&t) {
                    threads.push(t);
                }
            }
        }
        Story {
            index,
            chapters,
            loose,
            threads,
        }
    }

    /// The story a scene or a thread is in: the one its `story` names, or else one that lists it.
    pub fn of(vault: &Vault, note: usize) -> Option<Story> {
        let named = vault.linked(note, "story").into_iter();
        if let Some(i) = named.into_iter().find(|i| vault.notes[*i].is_a(STORY)) {
            return Some(Story::read(vault, i));
        }
        let mut all = stories(vault).into_iter().map(|i| Story::read(vault, i));
        all.find(|s| s.threads.contains(&note) || s.placed().any(|(_, _, x)| x == note))
    }

    /// The scenes in reading order, with the chapter's number and their own in it, from 1.
    pub fn placed(&self) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        let chapters = self.chapters.iter().enumerate();
        chapters.flat_map(|(c, chapter)| {
            let scenes = chapter.scenes.iter().enumerate();
            scenes.map(move |(s, i)| (c + 1, s + 1, *i))
        })
    }

    /// The chapter and the place in it of a scene, from 1; none while no chapter lists it.
    pub fn place(&self, scene: usize) -> Option<(usize, usize)> {
        self.placed().find(|p| p.2 == scene).map(|(c, s, _)| (c, s))
    }

    /// Every scene: those in chapters in order, then the others.
    pub fn scenes(&self) -> Vec<usize> {
        self.placed()
            .map(|p| p.2)
            .chain(self.loose.iter().copied())
            .collect()
    }

    /// A scene's number and name: `4.1 The Ninth Gate`.
    pub fn name(&self, vault: &Vault, scene: usize) -> String {
        let name = &vault.notes[scene].stem;
        match self.place(scene) {
            Some((c, s)) => format!("{c}.{s} {name}"),
            None => name.clone(),
        }
    }

    /// The chapter called this, or with this number.
    pub fn chapter(&self, wanted: &str) -> Result<usize, String> {
        let same = |c: &Chapter| folded(c.title.trim()) == folded(wanted.trim());
        let by_name = self.chapters.iter().position(same);
        let by_number = || wanted.trim().parse().ok().and_then(|n: usize| n.checked_sub(1));
        by_name
            .or_else(|| by_number().filter(|n| *n < self.chapters.len()))
            .ok_or_else(|| {
                let all: Vec<&str> = self.chapters.iter().map(|c| c.title.as_str()).collect();
                match all.is_empty() {
                    true => format!("no chapter called '{wanted}': the story has none yet"),
                    false => format!("no chapter called '{wanted}': there is {}", all.join(", ")),
                }
            })
    }
}

/// The text under a heading of a note, with what is under smaller ones in it; empty if it has none.
pub fn under(body: &str, heading: &str) -> String {
    let body = without_comments_for(body, Trust::Public);
    let heads = headings(&body);
    let Some(at) = heads.iter().position(|h| h.title().eq_ignore_ascii_case(heading)) else {
        return String::new();
    };
    let h = &heads[at];
    let end = heads[at + 1..].iter().find(|x| x.level <= h.level);
    let from = h.line + h.lines;
    let lines = body.lines().skip(from);
    let some = lines.take(end.map_or(usize::MAX, |e| e.line - from));
    plain_links(some.collect::<Vec<_>>().join("\n").trim())
}

/// A scene's prose: its text without comments, links or a heading that only repeats its name.
pub fn prose(note: &Note) -> String {
    let body = without_comments_for(&note.body, Trust::Public);
    let first = headings(&body).into_iter().next();
    let repeats = first
        .filter(|h| h.level == 1 && folded(&h.title()) == folded(&note.stem))
        .filter(|h| body.lines().take(h.line).all(|l| l.trim().is_empty()));
    let from = repeats.map_or(0, |h| h.line + h.lines);
    let text: Vec<&str> = body.lines().skip(from).collect();
    plain_links(text.join("\n").trim())
}

pub fn words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|w| w.contains(char::is_alphanumeric))
        .count()
}

/// A field's values as plain words, without the empty ones.
pub fn said(note: &Note, field: &str) -> Vec<String> {
    let all = note.values(field).into_iter().map(|v| plain_links(&v));
    all.map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .collect()
}

/// The whole story in order, ready to read: the title, the chapters, and the scenes with a break between
/// them. Scenes with nothing written are passed over, and named beside it.
pub fn full_text(vault: &Vault, story: &Story) -> (String, Vec<usize>) {
    let mut out = format!("# {}\n", vault.notes[story.index].stem);
    let mut empty = Vec::new();
    for chapter in &story.chapters {
        let mut texts = Vec::new();
        for s in &chapter.scenes {
            match prose(&vault.notes[*s]) {
                t if t.is_empty() => empty.push(*s),
                t => texts.push(t),
            }
        }
        if !texts.is_empty() {
            out.push_str(&format!(
                "\n## {}\n\n{}\n",
                chapter.title,
                texts.join("\n\n* * *\n\n")
            ));
        }
    }
    (out, empty)
}

/// What the scenes leave open, with the scene each is from.
pub fn to_settle(vault: &Vault, story: &Story) -> Vec<(usize, String)> {
    let scenes = story.scenes().into_iter();
    scenes
        .flat_map(|s| {
            said(&vault.notes[s], "to_settle")
                .into_iter()
                .map(move |t| (s, t))
        })
        .collect()
}
