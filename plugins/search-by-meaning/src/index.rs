//! The notes cut into passages, each with what it means, and the search through them. It is made in
//! memory from the notes as they are, so there is no file to keep in step with them.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

use lorewright_plugin_kit::core::note::prose_lines;
use lorewright_plugin_kit::core::{Note, Vault};

use crate::model::{Model, alike, to_length_one, words};

/// A passage ends at the first paragraph or heading after this many words, or at a heading after a few.
const PASSAGE: usize = 80;
const SHORT: usize = 25;
/// How much a passage that has every word asked for gains over one that only means the same.
const SAME_WORDS: f32 = 0.6;
/// Words of a question that say nothing of what it is about.
const EMPTY: &[&str] = &[
    "a", "about", "an", "and", "are", "as", "at", "be", "by", "did", "do", "does", "for", "from", "had",
    "has", "have", "he", "her", "his", "how", "in", "is", "it", "its", "note", "of", "on", "or", "she",
    "that", "the", "their", "them", "they", "thing", "this", "to", "was", "were", "what", "when", "where",
    "which", "who", "whose", "why", "with", "you",
];

#[derive(Default)]
pub struct Index {
    notes: HashMap<String, Entry>,
    /// In how many passages each word is.
    common: HashMap<u64, usize>,
    passages: usize,
}

struct Entry {
    /// Of the text the passages were made from.
    hash: u64,
    passages: Vec<Passage>,
}

struct Passage {
    text: String,
    /// The heading each line of the text is under.
    under: Vec<String>,
    meaning: Vec<f32>,
    /// Its words, sorted.
    words: Vec<u64>,
}

/// A note, and the passage of it that fits best.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub path: String,
    pub name: String,
    /// The sentence that fits best, and what comes after it.
    pub text: String,
    /// The heading it is under, empty when there is none.
    pub heading: String,
    pub score: f32,
}

impl Index {
    /// Read the notes that are new or have changed, for `time` at most. True once it has them all.
    pub fn update(&mut self, model: &Model, vault: &Vault, time: Duration) -> bool {
        let start = Instant::now();
        for note in &vault.notes {
            let hash = hash_of(note);
            if self.notes.get(&note.rel).is_some_and(|e| e.hash == hash) {
                continue;
            }
            if start.elapsed() > time {
                return false;
            }
            self.forget(&note.rel);
            let passages = passages(model, note);
            for word in passages.iter().flat_map(|p| &p.words) {
                *self.common.entry(*word).or_default() += 1;
            }
            self.passages += passages.len();
            self.notes.insert(note.rel.clone(), Entry { hash, passages });
        }
        if self.notes.len() > vault.notes.len() {
            let here: HashSet<&str> = vault.notes.iter().map(|n| n.rel.as_str()).collect();
            let gone = self.notes.keys().filter(|k| !here.contains(k.as_str()));
            for path in gone.cloned().collect::<Vec<_>>() {
                self.forget(&path);
            }
        }
        true
    }

    /// How many notes it has read.
    pub fn notes_read(&self) -> usize {
        self.notes.len()
    }

    fn forget(&mut self, path: &str) {
        let Some(old) = self.notes.remove(path) else {
            return;
        };
        self.passages -= old.passages.len();
        for word in old.passages.iter().flat_map(|p| &p.words) {
            if let Some(n) = self.common.get_mut(word) {
                *n -= 1;
            }
        }
    }

    /// The notes nearest in meaning to `query`, the nearest first. Words the note has too count for
    /// more, the rare ones most: no model knows the names of a made-up world.
    pub fn search(&self, model: &Model, vault: &Vault, query: &str, most: usize) -> Vec<Hit> {
        let meaning = model.meaning(query);
        let mut asked: Vec<(u64, f32)> = (words(query).iter())
            .filter(|w| is_word(w) && !EMPTY.contains(&w.as_str()))
            .map(|w| {
                let word = key(w);
                (word, self.rarity(word))
            })
            .collect();
        asked.sort_by_key(|w| w.0);
        asked.dedup_by_key(|w| w.0);
        let all: f32 = asked.iter().map(|w| w.1).sum();
        let score = |p: &Passage| {
            let has = |w: &&(u64, f32)| p.words.binary_search(&w.0).is_ok();
            let same: f32 = asked.iter().filter(has).map(|w| w.1).sum();
            alike(&p.meaning, &meaning) + if all > 0. { SAME_WORDS * same / all } else { 0. }
        };
        self.nearest(model, vault, &meaning, score, None, most)
    }

    /// The notes most like one of them; none when it has no text to compare.
    pub fn like(&self, model: &Model, vault: &Vault, path: &str, most: usize) -> Vec<Hit> {
        let entry = self.notes.get(path);
        let Some(entry) = entry.filter(|e| e.passages.iter().any(|p| !p.text.is_empty())) else {
            return Vec::new();
        };
        let mut meaning = vec![0.; model.dims];
        for p in &entry.passages {
            meaning.iter_mut().zip(&p.meaning).for_each(|(m, x)| *m += x);
        }
        to_length_one(&mut meaning);
        let score = |p: &Passage| alike(&p.meaning, &meaning);
        self.nearest(model, vault, &meaning, score, Some(path), most)
    }

    fn nearest(
        &self,
        model: &Model,
        vault: &Vault,
        meaning: &[f32],
        score: impl Fn(&Passage) -> f32,
        but: Option<&str>,
        most: usize,
    ) -> Vec<Hit> {
        let notes = vault.notes.iter().filter(|n| but != Some(n.rel.as_str()));
        let best = notes.filter_map(|n| {
            let passages = &self.notes.get(&n.rel)?.passages;
            let best = passages.iter().map(|p| (score(p), p));
            best.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(s, p)| (s, p, n))
        });
        let mut best: Vec<_> = best.filter(|b| b.0 > 0.).collect();
        best.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.2.rel.cmp(&b.2.rel)));
        best.truncate(most);
        let hits = best.into_iter().map(|(score, p, n)| {
            let from = best_sentence(model, &p.text, meaning);
            let line = p.text[..from].matches('\n').count();
            Hit {
                path: n.rel.clone(),
                name: n.stem.clone(),
                text: p.text[from..].split_whitespace().collect::<Vec<_>>().join(" "),
                heading: p.under.get(line).cloned().unwrap_or_default(),
                score,
            }
        });
        hits.collect()
    }

    /// 0 for a word in every passage, more the fewer have it.
    fn rarity(&self, word: u64) -> f32 {
        let with = self.common.get(&word).copied().unwrap_or(0) as f32;
        ((self.passages as f32 + 1.) / (with + 1.)).ln()
    }
}

fn passages(model: &Model, note: &Note) -> Vec<Passage> {
    let mut names = vec![note.stem.clone()];
    names.extend(note.values("aliases").into_iter().filter(|a| *a != note.stem));
    let mut out = Vec::new();
    let (mut text, mut under) = (String::new(), Vec::new());
    let mut in_block = false;
    for line in prose_lines(&note.body) {
        let t = line.text.trim();
        // Lorewright's own blocks, such as the map: `%% map: start %%` to `%% map: end %%`.
        if t.starts_with("%%") {
            in_block = !in_block && t.ends_with("start %%");
            continue;
        }
        if in_block {
            continue;
        }
        let is_heading = line.heading.is_some_and(|h| t.starts_with('#') && t.ends_with(h));
        let long = text.split_whitespace().count();
        if long >= PASSAGE || is_heading && long >= SHORT {
            out.push((std::mem::take(&mut text), std::mem::take(&mut under)));
        }
        let said = plain(t);
        if !is_heading && !said.is_empty() {
            text.push_str(&said);
            text.push('\n');
            under.push(plain(line.heading.unwrap_or_default()));
        }
    }
    // A note with no text still has a name to find.
    if !text.is_empty() || out.is_empty() {
        out.push((text, under));
    }
    let names = names.join(". ");
    let made = out.into_iter().map(|(text, under)| {
        let mut headings = under.clone();
        headings.dedup();
        // Each with the note's name, or a passage that says "she" would be about nobody.
        let whole = format!("{names}. {}. {text}", headings.join(". "));
        let mut found: Vec<u64> = words(&whole)
            .iter()
            .filter(|w| is_word(w))
            .map(|w| key(w))
            .collect();
        found.sort();
        found.dedup();
        Passage {
            meaning: model.meaning(&whole),
            words: found,
            text,
            under,
        }
    });
    made.collect()
}

/// A line without its Markdown: links as they read, no pictures, bullets or emphasis.
fn plain(line: &str) -> String {
    let line = line.trim_start_matches(['#', '>', '-', '*', '+', ' ', '|']);
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("[[") {
        let Some(end) = rest[at..].find("]]") else { break };
        let link = &rest[at + 2..at + end];
        let picture = rest[..at].ends_with('!');
        out.push_str(rest[..at].trim_end_matches('!'));
        if !picture {
            out.push_str(
                link.rsplit(['|', '/'])
                    .next()
                    .unwrap_or(link)
                    .trim_end_matches('\\'),
            );
        }
        rest = &rest[at + end + 2..];
    }
    out.push_str(rest);
    out.retain(|c| !matches!(c, '*' | '_' | '`' | '|'));
    let kept = out.trim();
    if kept.chars().any(char::is_alphanumeric) {
        kept.into()
    } else {
        String::new()
    }
}

/// Where the sentence starts that is nearest to what was asked.
fn best_sentence(model: &Model, text: &str, meaning: &[f32]) -> usize {
    let ends = text.char_indices().filter(|(i, c)| {
        *c == '\n' || matches!(c, '.' | '!' | '?') && text[i + 1..].starts_with([' ', '\n'])
    });
    let mut starts = vec![0];
    starts.extend(ends.map(|(i, _)| i + 1).filter(|i| *i < text.len()));
    let sentence = |k: usize| &text[starts[k]..starts.get(k + 1).copied().unwrap_or(text.len())];
    let near = |k: &usize| alike(&model.meaning(sentence(*k)), meaning);
    let best = (0..starts.len()).max_by(|a, b| near(a).total_cmp(&near(b)));
    starts[best.unwrap_or(0)]
}

fn is_word(w: &str) -> bool {
    w.len() > 1 && w.starts_with(char::is_alphanumeric)
}

/// A word without the endings that seldom change what it means, so that `guards` finds `guarded`.
fn stem(word: &str) -> &str {
    for end in ["ings", "ing", "ers", "er", "ed", "es", "s", "e"] {
        if let Some(short) = word.strip_suffix(end)
            && short.chars().count() >= 3
            && !(end == "s" && short.ends_with('s'))
        {
            return short;
        }
    }
    word
}

fn key(word: &str) -> u64 {
    hash(stem(word))
}

fn hash_of(note: &Note) -> u64 {
    hash((&note.stem, note.values("aliases"), &note.body))
}

fn hash(of: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    of.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_reads_as_it_shows() {
        assert_eq!(
            plain("- **[[Races/Orc|orcs]]** of [[Ashgatar]]"),
            "orcs of Ashgatar"
        );
        assert_eq!(plain("> ![[map.png]] by `hand`"), "by hand");
        assert_eq!(plain("|---|---|"), "");
    }

    #[test]
    fn endings_do_not_matter() {
        for (a, b) in [("guards", "guarded"), ("forge", "forging"), ("castles", "castle")] {
            assert_eq!(stem(a), stem(b));
        }
        assert_eq!(stem("glass"), "glass");
        assert_eq!(stem("red"), "red");
    }
}
