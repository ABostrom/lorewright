//! Search with the best matches first: which notes a query is most about, by the words they share.
//!
//! Notes are scored by BM25, the usual measure for word search: a word counts for more the fewer
//! notes have it, and for less in a long note. Word endings don't matter ("betrayed" finds
//! "betrays"), a word that no note has stands for the ones it begins or is a slip away from, and a
//! word in a note's name counts for more than one in its text.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::ops::Range;

use crate::Vault;
use crate::search::{Hit, fold, names_of, search, snippet, terms};

/// How fast more of the same word stops adding to a note's score, and how much a long note loses.
const K1: f32 = 1.2;
const B: f32 = 0.75;
/// How many times over a word counts in the note's name (or an alias), and in a heading.
const IN_NAME: f32 = 3.0;
const IN_HEADING: f32 = 2.0;
/// What a guess at a word is worth beside the word itself.
const BEGINS: f32 = 0.8;
const SLIP: f32 = 0.6;

/// Words too common in questions to say what one is about.
const COMMON: &[&str] = &[
    "a", "about", "an", "and", "are", "as", "at", "be", "by", "did", "do", "does", "for", "from", "had",
    "has", "have", "he", "her", "his", "how", "i", "in", "is", "it", "its", "of", "on", "or", "she", "that",
    "the", "their", "them", "they", "this", "to", "was", "were", "what", "when", "where", "which", "who",
    "whose", "why", "with", "you",
];

/// Text run together for longer than any word is data: a picture kept in the note, a drawing's code.
/// There can be megabytes of it, and nobody searches for a piece of it by its first letters.
const DATA: usize = 200;

/// `text` without what is data in it.
fn without_data(text: &str) -> std::borrow::Cow<'_, str> {
    let is_data = |w: &str| w.len() > DATA && w.is_ascii();
    if text.len() <= DATA || !text.split(' ').any(is_data) {
        return text.into();
    }
    let words = text.split(' ').filter(|w| !is_data(w));
    words.collect::<Vec<_>>().join(" ").into()
}

/// Hand `with` each of `text`'s words, lowercased and without apostrophes, as [`fold`] has them. The
/// words of a whole vault go through here, so none is a string of its own.
fn each_word(text: &str, mut with: impl FnMut(&str)) {
    let mut word = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            word.push(c.to_ascii_lowercase());
        } else if c.is_alphanumeric() {
            word.extend(c.to_lowercase());
        } else if !matches!(c, '\'' | '’' | '‘' | 'ʼ') && !word.is_empty() {
            with(&word);
            word.clear();
        }
    }
    if !word.is_empty() {
        with(&word);
    }
}

fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    each_word(text, |w| out.push(w.to_string()));
    out
}

/// A word without its ending, so its forms count as one: "cities" and "city", "running" and "run".
/// What's left needn't be a word, only the same for each form.
fn stem(word: &str) -> String {
    let mut s = word;
    for end in ["ings", "ing", "ers", "er", "ed", "es", "s", "e"] {
        if let Some(cut) = word.strip_suffix(end)
            && cut.chars().count() >= 3
            && !(end == "s" && cut.ends_with('s'))
        {
            s = cut;
            break;
        }
    }
    let mut out: Vec<char> = s.chars().collect();
    if let [.., a, b] = out[..]
        && out.len() > 3
        && a == b
        && a.is_alphabetic()
    {
        out.pop();
    }
    if out.len() >= 3
        && let Some(y) = out.last_mut().filter(|c| **c == 'y')
    {
        *y = 'i';
    }
    out.into_iter().collect()
}

/// The words of every note, counted once so that each search is quick. Good for as long as the
/// vault's [`Vault::stamp`] stays the same.
pub struct Index {
    /// Each word as written, and the number of its stem.
    vocabulary: HashMap<String, usize>,
    stems: HashMap<String, usize>,
    /// For each stem, the notes with it and how much it counts for there, in note order.
    postings: Vec<Vec<(usize, f32)>>,
    lengths: Vec<f32>,
    mean: f32,
    fields: bool,
}

/// One word of a query: the notes with it, and what it is worth.
struct Term {
    postings: Vec<(usize, f32)>,
    worth: f32,
    /// The stems it stands for.
    stems: Vec<usize>,
}

impl Index {
    /// `fields`: whether frontmatter counts as well as the text.
    pub fn new(vault: &Vault, fields: bool) -> Self {
        let mut ix = Index {
            vocabulary: HashMap::new(),
            stems: HashMap::new(),
            postings: Vec::new(),
            lengths: Vec::with_capacity(vault.notes.len()),
            mean: 1.0,
            fields,
        };
        for (i, n) in vault.notes.iter().enumerate() {
            let mut length = ix.add(i, &n.stem, IN_NAME);
            for (key, value) in &n.meta {
                if key == "aliases" {
                    length += ix.add(i, value, IN_NAME);
                } else if fields {
                    length += ix.add(i, key, 1.0) + ix.add(i, value, 1.0);
                }
            }
            let mut heads = crate::note::headings(&n.body).into_iter().peekable();
            for (k, line) in n.body.lines().enumerate() {
                while heads.next_if(|h| h.line + h.lines <= k).is_some() {}
                let heading = line.starts_with('#') || heads.peek().is_some_and(|h| h.has(k));
                let by = if heading { IN_HEADING } else { 1.0 };
                length += ix.add(i, line, by);
            }
            ix.lengths.push(length);
        }
        let total: f32 = ix.lengths.iter().sum();
        ix.mean = (total / ix.lengths.len().max(1) as f32).max(1.0);
        ix
    }

    /// Count `text`'s words for note `i`; gives how many there were.
    fn add(&mut self, i: usize, text: &str, by: f32) -> f32 {
        let mut count = 0.0;
        each_word(&without_data(text), |w| {
            count += 1.0;
            let id = match self.vocabulary.get(w) {
                Some(id) => *id,
                None => {
                    let next = self.postings.len();
                    let id = *self.stems.entry(stem(w)).or_insert(next);
                    if id == next {
                        self.postings.push(Vec::new());
                    }
                    self.vocabulary.insert(w.to_string(), id);
                    id
                }
            };
            match self.postings[id].last_mut() {
                Some((note, n)) if *note == i => *n += by,
                _ => self.postings[id].push((i, by)),
            }
        });
        count
    }

    /// What each word of `query` stands for here. A word that no note has is left out.
    fn terms(&self, query: &str) -> Vec<Term> {
        let all = words(query);
        let telling: Vec<&String> = all.iter().filter(|w| !COMMON.contains(&w.as_str())).collect();
        let asked = if telling.is_empty() {
            all.iter().collect()
        } else {
            telling
        };
        let mut out: Vec<Term> = Vec::new();
        for w in asked {
            let (mut stems, worth) = match self.stems.get(&stem(w)) {
                Some(id) => (vec![*id], 1.0),
                None => self.guess(w),
            };
            stems.sort_unstable();
            stems.dedup();
            if stems.is_empty() || out.iter().any(|t| t.stems == stems) {
                continue;
            }
            let mut sum: HashMap<usize, f32> = HashMap::new();
            for (note, n) in stems.iter().flat_map(|s| &self.postings[*s]) {
                *sum.entry(*note).or_default() += n;
            }
            let all = self.lengths.len() as f32;
            let having = sum.len() as f32;
            out.push(Term {
                postings: sum.into_iter().collect(),
                worth: worth * (1.0 + (all - having + 0.5) / (having + 0.5)).ln(),
                stems,
            });
        }
        out
    }

    /// The stems of the words that `word`, which no note has, may mean: those it is the start of,
    /// else those nearest to it in spelling.
    fn guess(&self, word: &str) -> (Vec<usize>, f32) {
        let letters: Vec<char> = word.chars().collect();
        if letters.len() < 3 {
            return (Vec::new(), 0.0);
        }
        let begins: Vec<usize> = (self.vocabulary.iter())
            .filter(|(w, _)| w.starts_with(word) && !COMMON.contains(&w.as_str()))
            .map(|(_, id)| *id)
            .collect();
        if !begins.is_empty() {
            return (begins, BEGINS);
        }
        let mut allowed = match letters.len() {
            0..=3 => return (Vec::new(), 0.0),
            4..=7 => 1,
            _ => 2,
        };
        let mut near = Vec::new();
        for (w, id) in &self.vocabulary {
            if let Some(d) = slips(&letters, w, allowed)
                && !COMMON.contains(&w.as_str())
            {
                if d < allowed {
                    near.clear();
                    allowed = d;
                }
                near.push(*id);
            }
        }
        (near, SLIP)
    }

    fn scores(&self, terms: &[Term]) -> HashMap<usize, f32> {
        let mut out: HashMap<usize, f32> = HashMap::new();
        for t in terms {
            for (note, n) in &t.postings {
                let long = K1 * (1.0 - B + B * self.lengths[*note] / self.mean);
                *out.entry(*note).or_default() += t.worth * n * (K1 + 1.0) / (n + long);
            }
        }
        out
    }
}

/// How many slips (a letter wrong, missing, extra, or two swapped) turn `a` into `b`, when that is
/// at most `most`.
fn slips(a: &[char], b: &str, most: usize) -> Option<usize> {
    // Bytes first: they are at least the letters, and never more than four to one.
    if b.len() + most < a.len() || b.len() > 4 * (a.len() + most) {
        return None;
    }
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > most {
        return None;
    }
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut d = (last[j - 1] + usize::from(a[i - 1] != b[j - 1]))
                .min(last[j] + 1)
                .min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(before[j - 2] + 1);
            }
            row.push(d);
        }
        if row.iter().min().is_some_and(|d| *d > most) {
            return None;
        }
        before = std::mem::replace(&mut last, row);
    }
    Some(last[b.len()]).filter(|d| *d <= most)
}

/// What a search found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Every line holding all the words, as [`search`] finds them: the best note's lines first,
    /// each note's in the order they are written.
    pub lines: Vec<Hit>,
    /// The best of the notes without such a line, best first: the line of each that says most of
    /// what was asked.
    pub close: Vec<Hit>,
}

/// Search `vault` for `query`, best matches first: every line with all its words in the notes that
/// `keep` lets through, and up to `close` other notes that come near it.
pub fn find(vault: &Vault, index: &Index, query: &str, close: usize, keep: &dyn Fn(usize) -> bool) -> Found {
    let mut lines = search(vault, query, usize::MAX);
    lines.retain(|h| keep(h.note));
    let asked = index.terms(query);
    let scores = index.scores(&asked);
    let score = |i: usize| scores.get(&i).copied().unwrap_or(0.0);
    let best = |a: usize, b: usize| score(b).partial_cmp(&score(a)).unwrap_or(Ordering::Equal);

    // A note called what was asked comes before any that only speak of it.
    let name = fold(&terms(query).join(" ")).0;
    let called: Vec<bool> = (0..vault.notes.len())
        .map(|i| names_of(vault, i).iter().any(|n| fold(n).0 == name))
        .collect();
    lines.sort_by(|a, b| {
        (called[b.note].cmp(&called[a.note]))
            .then_with(|| best(a.note, b.note))
            .then(a.note.cmp(&b.note))
            .then(a.line.cmp(&b.line))
    });

    let mut rest: Vec<usize> = scores.keys().copied().filter(|i| keep(*i)).collect();
    if !lines.is_empty() {
        let had: std::collections::HashSet<usize> = lines.iter().map(|h| h.note).collect();
        rest.retain(|i| !had.contains(i));
    }
    rest.sort_by(|a, b| best(*a, *b).then(a.cmp(b)));
    let close = (rest.into_iter())
        .filter_map(|i| index.best_line(vault, i, &asked))
        .take(close)
        .collect();
    Found { lines, close }
}

impl Index {
    /// The line of note `i` that says most of what was asked, the first of equals and rather text
    /// than a heading or a field, cut round the sentence that says most.
    fn best_line(&self, vault: &Vault, i: usize, asked: &[Term]) -> Option<Hit> {
        let n = &vault.notes[i];
        let file = if self.fields {
            vault.read_file(&n.rel)
        } else {
            None
        };
        let (text, first) = match &file {
            Some(text) => (text.as_str(), 1),
            None => (n.body.as_str(), n.body_line),
        };
        let heads = crate::note::headings(&n.body);
        let title = |line: usize| line >= n.body_line && heads.iter().any(|h| h.has(line - n.body_line));
        let mut best: Option<((f32, bool), usize, &str)> = None;
        for (line, l) in (first..).zip(text.lines()) {
            if !l.contains(char::is_alphanumeric) {
                continue;
            }
            let plain = line >= n.body_line && !l.starts_with('#') && !title(line);
            let worth = (self.says(l, asked), plain);
            if best.is_none_or(|(b, ..)| worth > b) {
                best = Some((worth, line, l));
            }
        }
        let (_, line, text) = best?;
        let (mut at, mut most, mut start) = (0, 0.0, 0);
        for s in text.split_inclusive(". ") {
            let worth = self.says(s, asked);
            if worth > most {
                (at, most) = (start, worth);
            }
            start += s.len();
        }
        Some(Hit {
            note: i,
            line,
            text: snippet(text, at),
        })
    }

    /// Where `text` has one of `query`'s words, in any form or as the guess made for it (byte
    /// ranges, in order).
    pub fn marks(&self, text: &str, query: &str) -> Vec<Range<usize>> {
        let asked = self.terms(query);
        let (low, from) = fold(text);
        let mut out = Vec::new();
        let mut start = 0;
        for piece in low.split_inclusive(|c: char| !c.is_alphanumeric()) {
            let word = piece.trim_end_matches(|c: char| !c.is_alphanumeric());
            let end = start + word.len();
            if let Some(id) = self.vocabulary.get(word)
                && asked.iter().any(|t| t.stems.contains(id))
            {
                // To the end of the word's last letter, which may be longer than its lower case.
                let last = from[end - 1];
                let letter = text[last..].chars().next().map_or(0, char::len_utf8);
                out.push(from[start]..last + letter);
            }
            start += piece.len();
        }
        out
    }

    /// How much of what was asked `text` says.
    fn says(&self, text: &str, asked: &[Term]) -> f32 {
        let said: Vec<usize> = (words(text).iter())
            .filter_map(|w| self.vocabulary.get(w).copied())
            .collect();
        (asked.iter())
            .filter(|t| t.stems.iter().any(|s| said.contains(s)))
            .map(|t| t.worth)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault(notes: &[(&str, &str)]) -> Vault {
        let mut v = Vault::empty();
        v.put_many(notes.iter().map(|(rel, text)| (*rel, Some(*text))));
        v
    }

    /// The names a search gives: of the notes with a line, then of the near ones.
    fn names(v: &Vault, query: &str) -> (Vec<String>, Vec<String>) {
        let found = find(v, &Index::new(v, true), query, 10, &|_| true);
        let of = |hits: &[Hit]| hits.iter().map(|h| v.notes[h.note].stem.clone()).collect();
        (of(&found.lines), of(&found.close))
    }

    #[test]
    fn a_word_in_any_form_has_one_stem() {
        for forms in [
            &["city", "cities"][..],
            &["run", "running", "runs", "runner", "runners"],
            &["betray", "betrays", "betrayed", "betraying"],
            &["guard", "guards", "guarded"],
            &["pass", "passes", "passing"],
            &["smith", "smiths"],
        ] {
            for f in forms {
                assert_eq!(stem(f), stem(forms[0]), "{f}");
            }
        }
        // Short words and other alphabets are left whole.
        assert_eq!(stem("red"), "red");
        assert_eq!(stem("été"), "été");
    }

    #[test]
    fn slips_are_counted_up_to_a_limit() {
        let slip = |a: &str, b: &str, most| slips(&a.chars().collect::<Vec<_>>(), b, most);
        assert_eq!(slip("harbour", "harbour", 1), Some(0));
        assert_eq!(slip("harbuor", "harbour", 1), Some(1));
        assert_eq!(slip("harbor", "harbour", 1), Some(1));
        assert_eq!(slip("haarbour", "harbour", 1), Some(1));
        assert_eq!(slip("hrbor", "harbour", 1), None);
        assert_eq!(slip("hrbor", "harbour", 2), Some(2));
        assert_eq!(slip("mere", "mère", 1), Some(1));
    }

    #[test]
    fn the_note_with_more_of_the_words_comes_first() {
        let v = vault(&[
            ("Gate.md", "A gate, and another gate.\n"),
            (
                "Mill.md",
                "The miller sold flour.\nLater he betrayed the reeve at the gate.\n",
            ),
            ("Road.md", "Nothing here.\n"),
        ]);
        assert_eq!(names(&v, "who betrays a reeve").1, ["Mill"]);
        assert_eq!(names(&v, "betraying reeves gate").1, ["Mill", "Gate"]);
        let found = find(&v, &Index::new(&v, false), "betrays reeve", 10, &|_| true);
        assert_eq!(found.close[0].line, 2);
        assert_eq!(found.close[0].text, "Later he betrayed the reeve at the gate.");
        assert!(
            find(&v, &Index::new(&v, true), "reeve", 10, &|i| i == 0)
                .close
                .is_empty()
        );
    }

    #[test]
    fn slips_and_beginnings_find_the_word() {
        let v = vault(&[("Harbour.md", "Boats.\n"), ("Inn.md", "Ale by the lighthouse.\n")]);
        assert_eq!(names(&v, "harbuor").1, ["Harbour"]);
        assert_eq!(names(&v, "lightouse").1, ["Inn"]);
        assert_eq!(names(&v, "lighth").0, ["Inn"]);
        assert!(names(&v, "zeppelin").1.is_empty());
        // Not a slip for "the", which says nothing.
        assert!(names(&v, "thew").1.is_empty());
        assert!(names(&v, "").1.is_empty());
        // Nothing but common words is still a question.
        assert_eq!(names(&v, "the by of").1, ["Inn"]);
    }

    #[test]
    fn marks_fall_on_whole_words_in_any_form() {
        let v = vault(&[("A.md", "He betrays Vey’s reeves.\n")]);
        let ix = Index::new(&v, true);
        let text = "He betrays Vey’s reeves.";
        let said: Vec<&str> = (ix.marks(text, "who betrayed vey's reves").into_iter())
            .map(|r| &text[r])
            .collect();
        assert_eq!(said, ["betrays", "Vey’s", "reeves"]);
        assert!(ix.marks("", "vey").is_empty());
    }

    #[test]
    fn a_name_or_alias_counts_for_more_than_a_mention() {
        let v = vault(&[
            (
                "Diary.md",
                "Vey came to the coast in spring and went home again.\n",
            ),
            (
                "House Vey.md",
                "An old family of the coast, with ships and debts.\n",
            ),
            ("Aldric.md", "---\naliases: [The Grey Vey]\n---\nA lord.\n"),
        ]);
        let near = names(&v, "veys").1;
        assert_eq!(near.last().unwrap(), "Diary", "{near:?}");
    }

    #[test]
    fn exact_lines_all_come_with_the_note_of_that_name_first() {
        let root = std::env::temp_dir().join(format!("lw-rank-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        for (name, text) in [
            (
                "Annals",
                "Far away.\nMillford burned, and later Millford stood.\nMillford again.\n",
            ),
            (
                "Millford",
                "A town on a river, with a mill, a ford and little else to say for itself.\nMillford is old.\n",
            ),
            (
                "Trade",
                "Carts leave for Millford, which is a long way from here by any road.\n",
            ),
            ("Mills", "Every mill has a ford.\n"),
        ] {
            std::fs::write(root.join(format!("docs/{name}.md")), text).unwrap();
        }
        let v = Vault::open(&root).unwrap();
        let ix = Index::new(&v, true);
        let found = find(&v, &ix, "millford", 10, &|_| true);
        let at: Vec<_> = (found.lines.iter())
            .map(|h| (v.notes[h.note].stem.as_str(), h.line))
            .collect();
        assert_eq!(at, [("Millford", 2), ("Annals", 2), ("Annals", 3), ("Trade", 1)]);
        assert!(found.close.is_empty());
        // A phrase is still that phrase, and what only comes near is kept apart.
        let found = find(&v, &ix, "\"mill has a ford\"", 10, &|_| true);
        assert_eq!(found.lines.len(), 1);
        assert_eq!(v.notes[found.lines[0].note].stem, "Mills");
        assert_eq!(v.notes[found.close[0].note].stem, "Millford");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_picture_kept_in_a_note_is_not_words() {
        let picture = "iVBORw0KGgo+AAAA/".repeat(40);
        let text = format!("![x](data:image/png;base64,{picture}) by the mill");
        assert_eq!(words(&without_data(&text)), ["by", "the", "mill"]);
        let river = "川の流れる町".repeat(40);
        assert_eq!(without_data(&river), river);
    }
}
