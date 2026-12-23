//! Places in the text that say a note's name with one mistake: a letter missing, extra or wrong, two
//! letters swapped, or a space or an apostrophe left out or put in.
//!
//! What looks like a mistake is often another word, so a place is left out when:
//! - it is the name of another note, or part of a longer one;
//! - the changed word is in another note's name, or is written in small letters somewhere in the vault
//!   (or, in a script without capitals, often);
//! - the change is to a number, to the first letter of a word, or only adds or takes an ending: a plural `s`,
//!   or any last letter of a name of one word.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::note::folded;
use crate::search::{AllNames, Mention, mentions_at, names_of, plain};
use crate::vault::{Vault, edit_distance, letters};

/// Fewer letters than this and a name is one letter away from too many words.
const LEAST: usize = 5;

/// How many times a word without capitals is written before it is taken for a word of its own.
const OFTEN: usize = 3;

/// The words of a text, by where they are in it. An underscore is no part of one: `_Kester_` is Kester.
fn words(text: &str) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let in_word = |c: char| match c.is_ascii() {
        true => c.is_ascii_alphanumeric(),
        false => c.is_alphanumeric() || is_combining_mark(c),
    };
    for (i, c) in text.char_indices().filter(|(_, c)| in_word(*c)) {
        let end = i + c.len_utf8();
        match out.last_mut() {
            Some(w) if w.end == i => w.end = end,
            // An emoji may have a mark of its own.
            _ if is_combining_mark(c) => {}
            _ => out.push(i..end),
        }
    }
    out
}

/// A name to look for, word by word.
struct Name {
    /// Its first letter, as [`bare`] gives it. No slip is in the first letter.
    first: char,
    letters: Vec<char>,
    words: Vec<Word>,
}

struct Word {
    letters: Vec<char>,
    capital: bool,
}

fn word(s: &str) -> Word {
    Word {
        letters: letters(&folded(s)),
        capital: s.chars().next().is_some_and(char::is_uppercase),
    }
}

/// A place that may be a slip, and the word of it to make sure of.
struct Slip {
    note: usize,
    at: Range<usize>,
    word: Option<String>,
}

/// A letter in small and without its accent.
fn bare(c: char) -> char {
    match c.is_ascii() {
        true => c.to_ascii_lowercase(),
        false => c.to_lowercase().nfd().next().unwrap_or(c),
    }
}

/// Whether `said` is the word `name` with one mistake.
fn one_slip(name: &Word, said: &Word) -> bool {
    let (a, b) = (&name.letters, &said.letters);
    if a.len().abs_diff(b.len()) > 1 || (name.capital && !said.capital) {
        return false;
    }
    let same_start = matches!((a.first(), b.first()), (Some(a), Some(b)) if bare(*a) == bare(*b));
    let plural = |a: &[char], b: &[char]| b.strip_prefix(a).is_some_and(|rest| rest == ['s']);
    same_start
        && !plural(a, b)
        && !plural(b, a)
        && !a.iter().chain(b).any(|c| c.is_numeric())
        && edit_distance(a, b) == 1
}

impl Name {
    fn new(s: &str) -> Option<Name> {
        let words: Vec<Word> = words(s).into_iter().map(|w| word(&s[w])).collect();
        let letters: Vec<char> = words.iter().flat_map(|w| w.letters.clone()).collect();
        let first = bare(*letters.first()?);
        (letters.len() >= LEAST).then_some(Name {
            first,
            letters,
            words,
        })
    }

    /// Whether the words of `text` from the `k`th on are this name with one mistake, and then where they
    /// end and which of them is changed, if one is.
    fn said_at(&self, text: &str, all: &[Range<usize>], k: usize) -> Option<(usize, Option<usize>)> {
        // Most words are told apart by this alone.
        if text[all[k].start..].chars().next().map(bare) != Some(self.first) {
            return None;
        }
        let n = self.words.len();
        // Words of one name have a space, an apostrophe or a hyphen between them.
        let joined = |n: usize| {
            let run = all.get(k..k + n)?;
            let near = |gap: &str| gap.chars().all(|c| c.is_whitespace() || "'’-".contains(c));
            let near = run.windows(2).all(|w| near(&text[w[0].end..w[1].start]));
            near.then_some(run)
        };
        if let Some(run) = joined(n) {
            let mut changed = None;
            let right = run.iter().zip(&self.words).enumerate().all(|(at, (r, name))| {
                let said = &text[r.clone()];
                if said.len().abs_diff(name.letters.len()) > 1 && said.is_ascii() {
                    return false;
                }
                let said = word(said);
                said.letters == name.letters
                    || (changed.replace(at).is_none() && name.letters.len() > 2 && one_slip(name, &said))
            });
            // The right letters with other marks between them are another way to write it: `Lark-s Rest`.
            let ending = |at: usize| {
                let (name, said) = (&self.words[at].letters, word(&text[run[at].clone()]).letters);
                n == 1 && (said.starts_with(name) || name.starts_with(&said))
            };
            if right && changed.is_some_and(|at| !ending(at)) {
                return Some((k + n, changed));
            }
        }
        // The same letters, with a space or a mark in another place.
        for n in [n - 1, n + 1].into_iter().filter(|n| *n > 0) {
            let Some(run) = joined(n) else { continue };
            let long = run.iter().map(|r| r.len()).sum::<usize>();
            if long < self.letters.len() || run.iter().any(|r| text[r.clone()].chars().nth(1).is_none()) {
                continue;
            }
            let said: Vec<Word> = run.iter().map(|r| word(&text[r.clone()])).collect();
            let capital = said[0].capital || !self.words[0].capital;
            if capital && said.iter().flat_map(|w| &w.letters).eq(&self.letters) {
                return Some((k + n, None));
            }
        }
        None
    }
}

/// The places where other notes say the name of note `i`, or another name it goes by, with one mistake, one
/// a line.
pub fn misspelt_mentions(vault: &Vault, all: &AllNames, i: usize) -> Vec<Mention> {
    let names: Vec<Name> = names_of(vault, i).iter().filter_map(|n| Name::new(n)).collect();
    if names.is_empty() {
        return Vec::new();
    }
    let mut slips: Vec<Slip> = Vec::new();
    for (j, n) in vault.notes.iter().enumerate().filter(|(j, _)| *j != i) {
        let text = plain(&n.body);
        let words = words(&text);
        let mut found: Vec<Slip> = Vec::new();
        for k in 0..words.len() {
            let said = names.iter().find_map(|name| name.said_at(&text, &words, k));
            if let Some((end, changed)) = said {
                found.push(Slip {
                    note: j,
                    at: words[k].start..words[end - 1].end,
                    word: changed.map(|c| folded(&text[words[k + c].clone()])),
                });
            }
        }
        if !found.is_empty() {
            let right = all.places(&text);
            found.retain(|s| {
                // Said right after all, or the name of another note.
                let holds = |r: &Range<usize>| r.start <= s.at.start && s.at.end <= r.end;
                let own = |r: &Range<usize>| s.at.start <= r.start && r.end <= s.at.end;
                !right.iter().any(|(note, r)| holds(r) || (*note == i && own(r)))
            });
            slips.extend(found);
        }
    }
    let real = real_words(vault, all, &slips);
    slips.retain(|s| s.word.as_ref().is_none_or(|w| !real.contains(w)));

    let mut out = Vec::new();
    for note in slips.chunk_by(|a, b| a.note == b.note) {
        let places: Vec<(usize, usize)> = note.iter().map(|s| (s.at.start, s.at.end)).collect();
        out.extend(mentions_at(vault, note[0].note, &places));
    }
    out
}

/// Which of the changed words are words of their own: part of a note's name, or written in small letters
/// somewhere.
fn real_words(vault: &Vault, all: &AllNames, slips: &[Slip]) -> HashSet<String> {
    let asked: HashSet<&str> = slips.iter().filter_map(|s| s.word.as_deref()).collect();
    let mut out = HashSet::new();
    if asked.is_empty() {
        return out;
    }
    // In Arabic, say, no letter is small. There a word that is used often is one.
    let mut used: HashMap<String, usize> = HashMap::new();
    let mut add = |text: &str, of_a_name: bool| {
        for w in words(text) {
            let (w, first) = (&text[w.clone()], text[w].chars().next());
            if !of_a_name && first.is_some_and(char::is_uppercase) {
                continue;
            }
            let w = folded(w);
            if !asked.contains(w.as_str()) {
                continue;
            }
            let times = used.entry(w.clone()).or_default();
            *times += 1;
            if of_a_name || first.is_some_and(char::is_lowercase) || *times >= OFTEN {
                out.insert(w);
            }
        }
    };
    all.each().for_each(|name| add(name, true));
    vault.notes.iter().for_each(|n| add(&n.body, false));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(name: &str, others: &[&str], text: &str) -> Vec<String> {
        let mut v = Vault::empty();
        let paths: Vec<String> = others.iter().map(|o| format!("{o}.md")).collect();
        let own = format!("{name}.md");
        let mut notes = vec![(own.as_str(), Some("")), ("Log.md", Some(text))];
        notes.extend(paths.iter().map(|p| (p.as_str(), Some(""))));
        v.put_many(notes);
        let found = misspelt_mentions(&v, &AllNames::of(&v), v.index_of(&own).unwrap());
        found.into_iter().map(|m| m.said).collect()
    }

    #[test]
    fn one_mistake_is_found() {
        let text = "Kesetr Marlow came.\nKster Marlow came.\nKesster Marlow came.\nKestar Marlow's boat.\n\
                    KesterMarlow came.\nKester Marlwo came.\nKester\nMarrlow came.\n";
        assert_eq!(
            said("Kester Marlow", &[], text),
            [
                "Kesetr Marlow",
                "Kster Marlow",
                "Kesster Marlow",
                "Kestar Marlow",
                "KesterMarlow",
                "Kester Marlwo",
                "Kester Marrlow"
            ]
        );
        assert_eq!(
            said("Lark's Rest", &[], "At Larks Rest.\nAt Lark’s Rset."),
            ["Larks Rest", "Lark’s Rset"]
        );
        assert_eq!(said("Élodie", &[], "Then Elodie left."), ["Elodie"]);
        assert_eq!(said("Marlow", &[], "_Marolw_ left."), ["Marolw"]);
        assert_eq!(said("Kester Marlow", &[], "Kester Marlo left."), ["Kester Marlo"]);
    }

    #[test]
    fn the_right_name_two_mistakes_and_links_are_not() {
        let text = "Kester Marlow came.\nKestre Marlwo came.\nKester. Marlwo came.\n[[Kestre Marlow]]\n\
                    `Kestre Marlow`x\nHe saw a Kester Marlow's hat.\n";
        assert_eq!(said("Kester Marlow", &[], text), ["Kestre Marlow"]);
        assert_eq!(said("Kester Marlow", &[], "```\nKestre Marlow\n```\n"), [""; 0]);
    }

    #[test]
    fn another_word_is_not_a_mistake() {
        // Another note's name, a word of one, and the start of a longer one.
        assert_eq!(
            said("Kester Marlow", &["Kester Marlowe"], "Kester Marlowe came."),
            [""; 0]
        );
        assert_eq!(said("Old Mull", &["Big Mill"], "By the Old Mill."), [""; 0]);
        assert_eq!(said("Stone", &["Stove Lane"], "Down Stove Lane."), [""; 0]);
        // A word that is written small elsewhere.
        assert_eq!(said("Stone", &[], "Store it.\n\nThe store is shut."), [""; 0]);
        assert_eq!(said("Stone", &[], "Stome is old."), ["Stome"]);
        // In letters without capitals, one that is used often.
        assert_eq!(said("القوالب", &[], "القالب"), ["القالب"]);
        assert_eq!(said("القوالب", &[], "القالب\n\nالقالب\n\nالقالب"), [""; 0]);
        // A plural, a number, another first letter, a short name.
        assert_eq!(said("Tidewarden", &[], "Two Tidewardens."), [""; 0]);
        assert_eq!(said("Karte", &[], "Die Karten."), [""; 0]);
        // Another way to write it.
        assert_eq!(
            said("daily-notes", &[], "All daily notes. Two _daily_ notes."),
            [""; 0]
        );
        assert_eq!(said("Chapter 11", &[], "See Chapter 12."), [""; 0]);
        assert_eq!(said("Marlow", &[], "In Harlow."), [""; 0]);
        assert_eq!(said("Vel", &[], "Val came."), [""; 0]);
    }
}
