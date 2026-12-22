//! Obsidian's footnotes: `[^label]` with `[^label]: words` elsewhere, and `^[inline ones]`. The app's
//! preview numbers and lists a whole note's itself; from here it has the inline ones, the words for a
//! hover card, and the numbers for a note drawn a piece at a time. The website does it all from here.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::note::{blank_code, map_outside_code};

static REFERENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\^([^\]\[\s]+)\]").unwrap());
/// Where a footnote is written: `[^label]: its words`, also in a quote.
static WRITTEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^[ >]*\[\^([^\]\[\s]+)\]:[ \t]*").unwrap());

/// Whether a line starts a footnote's words.
pub fn is_written(line: &str) -> bool {
    WRITTEN.is_match(line)
}

/// `^[words]` as a reference, with the words written as a footnote at the end. Its label is made
/// from its words, so it is the same in a note and in a piece of it.
pub fn gather(md: &str) -> String {
    if !md.contains("^[") {
        return md.to_string();
    }
    let seen = blank_code(md);
    let mut out = String::with_capacity(md.len() + 32);
    let mut written = String::new();
    let mut done = 0;
    while let Some(at) = seen[done..].find("^[").map(|i| done + i) {
        let words = at + 2;
        let Some(len) = closing(&seen[words..]) else {
            out.push_str(&md[done..words]);
            done = words;
            continue;
        };
        let text = md[words..words + len].replace('\n', " ");
        let mut hash = DefaultHasher::new();
        text.hash(&mut hash);
        let label = format!("inline-{:x}", hash.finish());
        out.push_str(&md[done..at]);
        out.push_str(&format!("[^{label}]"));
        let line = format!("\n\n[^{label}]: {text}");
        if !written.contains(&line) {
            written.push_str(&line);
        }
        done = words + len + 1;
    }
    out.push_str(&md[done..]);
    out + &written
}

/// Where the `]` that ends a footnote's words is, which may hold links; None if the paragraph ends
/// first.
fn closing(text: &str) -> Option<usize> {
    let mut deep = 0;
    let paragraph = &text[..text.find("\n\n").unwrap_or(text.len())];
    for (at, c) in paragraph.char_indices() {
        match c {
            '[' => deep += 1,
            ']' if deep == 0 => return (at > 0).then_some(at),
            ']' => deep -= 1,
            _ => {}
        }
    }
    None
}

/// Markdown without its footnote references.
pub fn without(md: &str) -> String {
    REFERENCE.replace_all(md, "").into_owned()
}

/// Each line of a body with its code blanked: where it starts, its text, and whether it is part of a
/// footnote's words, which run to the first line after a gap that isn't indented.
fn lines(seen: &str) -> Vec<(usize, &str, bool)> {
    let (mut at, mut inside, mut gap) = (0, false, false);
    let line = |line| {
        let (start, blank) = (at, str::trim(line).is_empty());
        at += line.len();
        if WRITTEN.is_match(line) {
            inside = true;
        } else if gap && !blank && !line.starts_with("    ") && !line.starts_with('\t') {
            inside = false;
        }
        gap = blank;
        (start, line, inside)
    };
    seen.split_inclusive('\n').map(line).collect()
}

/// Markdown without the words of its footnotes, for listing them elsewhere.
pub fn cut(md: &str) -> String {
    let seen = blank_code(md);
    let kept = lines(&seen).into_iter().filter(|(_, _, inside)| !inside);
    kept.map(|(at, line, _)| &md[at..at + line.len()]).collect()
}

/// A note's footnotes, in the order they are first referred to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Footnotes {
    /// Each one's label, in lower case, and its words.
    all: Vec<(String, String)>,
}

impl Footnotes {
    /// The footnotes of a whole body, inline ones included.
    pub fn of(body: &str) -> Footnotes {
        if !body.contains("[^") && !body.contains("^[") {
            return Footnotes::default();
        }
        let body = gather(body);
        let seen = blank_code(&body);
        let mut written: Vec<(String, String)> = Vec::new();
        // Those in the text come first, then those only another footnote refers to.
        let (mut text, mut inside) = (Vec::new(), Vec::new());
        for (at, line, in_one) in lines(&seen) {
            let own = &body[at..at + line.len()];
            let mut from = 0;
            if let Some(c) = WRITTEN.captures(line) {
                from = c[0].len();
                written.push((c[1].to_lowercase(), own[from..].trim().to_string()));
            } else if in_one && let Some((_, words)) = written.last_mut() {
                words.push('\n');
                words.push_str(own.trim());
            }
            let to = if in_one { &mut inside } else { &mut text };
            to.extend(
                REFERENCE
                    .captures_iter(&line[from..])
                    .map(|c| c[1].to_lowercase()),
            );
        }
        for (_, words) in &mut written {
            words.truncate(words.trim_end().len());
        }
        let mut all: Vec<(String, String)> = Vec::new();
        for label in text.into_iter().chain(inside) {
            if all.iter().all(|(l, _)| *l != label)
                && let Some(one) = written.iter().find(|(l, _)| *l == label)
            {
                all.push(one.clone());
            }
        }
        Footnotes { all }
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// The words of the footnote numbered `n`, from 1.
    pub fn text(&self, n: usize) -> Option<&str> {
        self.all.get(n.checked_sub(1)?).map(|(_, words)| words.as_str())
    }

    /// The words of each, in order.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.all.iter().map(|(_, words)| words.as_str())
    }

    /// The words of the footnote a reference's link (`#fn-2`) goes to.
    pub fn of_link(&self, url: &str) -> Option<(usize, &str)> {
        let n = url.strip_prefix("#fn-")?.parse().ok()?;
        Some((n, self.text(n)?))
    }

    /// A piece of the body on its own, with this numbering: each reference as its raised number,
    /// linked to `#fn-<number>`, and a footnote's words after its number.
    pub fn raise(&self, piece: &str) -> String {
        self.raise_as(piece, &|n| format!("<sup>[{n}](#fn-{n})</sup>"))
    }

    /// [`Footnotes::raise`], with a reference to footnote `n` written as `number` has it.
    pub fn raise_as(&self, piece: &str, number: &dyn Fn(usize) -> String) -> String {
        if self.is_empty() {
            return piece.to_string();
        }
        let gathered = gather(piece);
        // The words of its inline footnotes were added at the end; the piece had none there.
        let added = gathered.find("\n\n[^inline-").filter(|_| piece.contains("^["));
        let piece = &gathered[..added.unwrap_or(gathered.len())];
        let place = |c: &Captures| self.all.iter().position(|(l, _)| *l == c[1].to_lowercase());
        map_outside_code(
            piece,
            |prose| {
                let s = WRITTEN.replace_all(prose, |c: &Captures| match place(c) {
                    Some(n) => {
                        let label = format!("[^{}]:", &c[1]);
                        c[0].trim_end().replace(&label, &format!("<sup>{}</sup> ", n + 1))
                    }
                    None => c[0].to_string(),
                });
                let raised = |c: &Captures| match place(c) {
                    Some(n) => number(n + 1),
                    None => c[0].to_string(),
                };
                REFERENCE.replace_all(&s, raised).into_owned()
            },
            str::to_string,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_footnotes_join_the_others() {
        let md = gather("One^[See [[Ash]].] two `^[code]` ^[ open");
        let (text, words) = md.split_once("\n\n").unwrap();
        let label = words.strip_suffix(": See [[Ash]].").unwrap();
        assert_eq!(text, format!("One{label} two `^[code]` ^[ open"));
        assert_eq!(gather("plain[^1]"), "plain[^1]");
    }

    #[test]
    fn numbered_by_their_first_reference() {
        let body = "B[^b], `[^c]` a[^A], b[^b], none[^x], in^[line].\n\n[^a]: First\nand on.[^z]\n[^b]: Second.\n[^c]: Never.\n\n[^z]: Last.";
        let f = Footnotes::of(body);
        let words: Vec<_> = (1..=5).map(|n| f.text(n)).collect();
        assert_eq!(
            words,
            [
                Some("Second."),
                Some("First\nand on.[^z]"),
                Some("line"),
                Some("Last."),
                None
            ]
        );
        assert_eq!(f.of_link("#fn-1"), Some((1, "Second.")));
        assert_eq!(f.of_link("#fnref-1"), None);
        assert_eq!(
            f.raise("a[^A] none[^x] in^[line]."),
            "a<sup>[2](#fn-2)</sup> none[^x] in<sup>[3](#fn-3)</sup>."
        );
        assert_eq!(f.raise("[^b]: Second."), "<sup>1</sup> Second.");
    }

    #[test]
    fn a_footnote_may_have_paragraphs() {
        let body = "A[^1].\n\n[^1]: One\nmore.\n\n    Two.\n\nAfter `[^1]: x`.";
        assert_eq!(Footnotes::of(body).text(1), Some("One\nmore.\n\nTwo."));
        assert_eq!(cut(body), "A[^1].\n\nAfter `[^1]: x`.");
    }
}
