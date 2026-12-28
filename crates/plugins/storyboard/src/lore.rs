//! One note as lore for a scene: its fields and its sections, of which the scene can go without any.

use std::sync::LazyLock;

use lorewright_core::note::{folded, headings, plain_links};
use lorewright_core::vault::Target;
use lorewright_core::visibility::{Trust, blocks, hidden, without_comments_for};
use lorewright_core::{Note, Vault, browse};
use regex::Regex;

use crate::read::words;

/// Fields that describe the file, not what it is about.
const HOUSEKEEPING: [&str; 13] = [
    "components",
    "type",
    "types",
    "template",
    "created",
    "updated",
    "tags",
    "aliases",
    "cssclasses",
    "publish",
    "hidden_fields",
    "status",
    "timelines",
];

/// Part of a note: under a heading, in a callout with a title, or before the first of either.
pub struct Section {
    /// Empty for the note's opening.
    pub title: String,
    /// How deep it is under the others, from 0.
    pub depth: usize,
    /// The section it is in.
    within: Option<usize>,
    pub words: usize,
    /// Kept from the public, or from everybody but the vault's keeper.
    pub hidden: bool,
    /// Whether the scene has it.
    pub on: bool,
}

pub struct Lore {
    pub index: usize,
    pub on: bool,
    pub sections: Vec<Section>,
    pub fields: Vec<(String, String)>,
    /// The lines in order, each with the section it is part of.
    lines: Vec<(usize, String)>,
}

/// What a scene's `leave_out` names.
#[derive(Default)]
pub struct Without {
    /// A note, and the heading in it, folded; none for all of it.
    notes: Vec<(usize, Option<String>)>,
    parts: Vec<String>,
}

impl Without {
    pub fn read(vault: &Vault, scene: usize) -> Without {
        let mut out = Without::default();
        for v in vault.notes[scene].values("leave_out") {
            match named(vault, scene, &v) {
                Some(n) => out.notes.push(n),
                None if v.trim().is_empty() => {}
                None => out.parts.push(folded(v.trim())),
            }
        }
        out
    }

    pub fn part(&self, name: &str) -> bool {
        self.parts.contains(&folded(name))
    }

    fn note(&self, note: usize) -> bool {
        self.notes.iter().any(|(n, h)| *n == note && h.is_none())
    }

    fn section(&self, note: usize, title: &str) -> bool {
        let title = plain(title);
        let same = |h: &Option<String>| h.as_ref() == Some(&title);
        self.notes.iter().any(|(n, h)| *n == note && same(h))
    }
}

/// A heading as a link can name it: one with a `|` or a bracket would end the link.
pub fn in_link(title: &str) -> String {
    let words = title.replace(['|', '[', ']'], " ");
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn plain(title: &str) -> String {
    folded(&in_link(title))
}

/// The note, and the heading in it, that a line of `leave_out` links to.
pub fn named(vault: &Vault, from: usize, value: &str) -> Option<(usize, Option<String>)> {
    let inner = value.trim().strip_prefix("[[")?.strip_suffix("]]")?;
    let target = inner.split('|').next()?;
    let (name, heading) = match target.split_once('#') {
        Some((name, heading)) => (name, Some(plain(heading))),
        None => (target, None),
    };
    match vault.resolve_from(from, name.trim())? {
        Target::Note(i) => Some((i, heading)),
        _ => None,
    }
}

/// A line that is only a picture: nothing to read.
fn is_picture(line: &str) -> bool {
    static PICTURE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^\s*(!\[\[[^\]]*\.(png|jpe?g|webp|gif|svg|avif|bmp)(\|[^\]]*)?\]\]|!\[[^\]]*\]\([^)]*\))\s*$")
            .unwrap()
    });
    line.trim_start().starts_with('!') && PICTURE.is_match(line)
}

fn fields(note: &Note) -> Vec<(String, String)> {
    let kept = |k: &str| {
        let k = k.to_lowercase();
        !HOUSEKEEPING.contains(&k.as_str()) && !k.starts_with("aat-")
    };
    let mut out = Vec::new();
    for (k, _) in note.meta.iter().filter(|(k, _)| kept(k)) {
        let all = note.values(k).into_iter().map(|v| plain_links(&v));
        let all: Vec<String> = all.filter(|v| !v.trim().is_empty()).collect();
        let v = all.join(", ");
        if !v.is_empty() {
            out.push((browse::label(k), v));
        }
    }
    out
}

impl Lore {
    pub fn read(vault: &Vault, index: usize, without: &Without) -> Lore {
        let note = &vault.notes[index];
        let body = without_comments_for(&note.body, Trust::Public);
        let heads = headings(&body);
        let secret: Vec<_> = hidden(&body).into_iter().map(|h| h.lines).collect();
        // Callouts with a title of their own, that are in no other.
        let mut callouts: Vec<(std::ops::Range<usize>, String)> = Vec::new();
        for b in blocks(&body) {
            let apart = callouts.last().is_none_or(|(r, _)| b.lines.start >= r.end);
            if b.callout().is_some() && b.depth == 1 && !b.title().is_empty() && apart {
                callouts.push((b.lines.clone(), plain_links(b.title())));
            }
        }
        let new = |title: String, within: Option<usize>, sections: &[Section]| Section {
            title,
            depth: within.map_or(0, |w| {
                sections[w].depth + usize::from(!sections[w].title.is_empty())
            }),
            within,
            words: 0,
            hidden: false,
            on: true,
        };
        let mut sections = vec![new(String::new(), None, &[])];
        // The headings the line is under, with their levels.
        let mut open: Vec<(usize, usize)> = Vec::new();
        let mut lines = Vec::new();
        for (k, line) in body.lines().enumerate() {
            if let Some(h) = heads.iter().find(|h| h.has(k)) {
                if h.line == k {
                    open.retain(|(level, _)| *level < h.level);
                    let title = plain_links(&h.title());
                    // The note's own name again is no section.
                    if sections.len() == 1 && open.is_empty() && folded(&title) == folded(&note.stem) {
                        continue;
                    }
                    sections.push(new(title, open.last().map(|(_, s)| *s), &sections));
                    open.push((h.level, sections.len() - 1));
                }
                continue;
            }
            let around = open.last().map_or(0, |(_, s)| *s);
            let at = match callouts.iter().find(|(r, _)| r.contains(&k)) {
                Some((r, title)) => {
                    if r.start == k {
                        sections.push(new(title.clone(), Some(around).filter(|a| *a > 0), &sections));
                        let s = sections.last_mut().expect("just added");
                        s.hidden = secret.iter().any(|x| x.contains(&k));
                        continue;
                    }
                    sections.len() - 1
                }
                None => around,
            };
            if is_picture(line) {
                continue;
            }
            let said = match at == around {
                true => line,
                false => line
                    .trim_start()
                    .strip_prefix('>')
                    .map_or(line, |l| l.strip_prefix(' ').unwrap_or(l)),
            };
            let said = plain_links(said);
            sections[at].words += words(&said);
            sections[at].hidden |= !said.trim().is_empty() && secret.iter().any(|x| x.contains(&k));
            lines.push((at, said));
        }
        for i in 0..sections.len() {
            let above = sections[i].within.is_none_or(|w| sections[w].on);
            sections[i].on = above && (i == 0 || !without.section(index, &sections[i].title));
        }
        let mut lore = Lore {
            index,
            on: !without.note(index),
            sections,
            fields: fields(note),
            lines,
        };
        lore.drop_empty();
        lore
    }

    /// A heading with nothing under it, and nothing in what is under it, isn't worth a line.
    fn drop_empty(&mut self) {
        let mut full: Vec<bool> = self.sections.iter().map(|s| s.words > 0).collect();
        for i in (0..self.sections.len()).rev() {
            if let Some(w) = self.sections[i].within.filter(|_| full[i]) {
                full[w] = true;
            }
        }
        let mut now = Vec::new();
        let mut at = 0;
        for f in &full {
            now.push(at);
            at += usize::from(*f);
        }
        self.lines.retain(|(s, _)| full[*s]);
        for (s, _) in &mut self.lines {
            *s = now[*s];
        }
        let old = std::mem::take(&mut self.sections);
        let kept = old.into_iter().zip(&full).filter(|(_, f)| **f);
        self.sections = kept
            .map(|(mut s, _)| {
                s.within = s.within.map(|w| now[w]);
                s
            })
            .collect();
    }

    /// Whether the scene needn't have this section because it has none of what it is in.
    pub fn above_off(&self, section: usize) -> bool {
        self.sections[section]
            .within
            .is_some_and(|w| !self.sections[w].on)
    }

    pub fn field_words(&self) -> usize {
        self.fields.iter().map(|(k, v)| words(k) + words(v)).sum()
    }

    /// Words the scene has of it, and words there are.
    pub fn size(&self) -> (usize, usize) {
        let of = |all: bool| {
            let some = self.sections.iter().filter(|s| all || s.on);
            some.map(|s| s.words).sum::<usize>() + self.field_words()
        };
        (if self.on { of(false) } else { 0 }, of(true))
    }

    /// Have whatever either of the two has: for a chapter, whose scenes each go without other things.
    pub fn join(&mut self, other: &Lore) {
        if !other.on {
            return;
        }
        if !self.on {
            self.on = true;
            for s in &mut self.sections {
                s.on = false;
            }
        }
        for (s, o) in self.sections.iter_mut().zip(&other.sections) {
            s.on |= o.on;
        }
    }

    /// What the scene has of it, as Markdown under a heading of this level.
    pub fn text(&self, name: &str, level: usize) -> String {
        let mut out = format!("{} {name}\n", "#".repeat(level));
        if !self.fields.is_empty() {
            out.push('\n');
            for (k, v) in &self.fields {
                out.push_str(&format!("- {k}: {v}\n"));
            }
        }
        let mut last = usize::MAX;
        // The sections whose headings are written already.
        let mut said = vec![false; self.sections.len()];
        for (s, line) in &self.lines {
            let section = &self.sections[*s];
            if !section.on || (line.trim().is_empty() && out.ends_with("\n\n")) {
                continue;
            }
            if last != *s && !line.trim().is_empty() {
                if !out.ends_with("\n\n") {
                    out.push('\n');
                }
                let mut heads = Vec::new();
                let mut at = Some(*s);
                while let Some(i) = at.filter(|i| !said[*i]) {
                    said[i] = true;
                    heads.push(i);
                    at = self.sections[i].within;
                }
                for i in heads.into_iter().rev() {
                    let h = &self.sections[i];
                    if !h.title.is_empty() {
                        let marks = "#".repeat((level + 1 + h.depth).min(6));
                        out.push_str(&format!("{marks} {}\n\n", h.title));
                    }
                }
                last = *s;
            }
            out.push_str(line);
            out.push('\n');
        }
        out.truncate(out.trim_end().len());
        out.push('\n');
        out
    }
}
