//! Renderers: a plugin turns a fenced code block of its own language into Markdown, so the
//! editor's preview, the website, exports and handouts all draw it the same way.
//!
//! ````markdown
//! ```dice
//! d4
//! Wolves
//! Bandits
//! ```
//! ````
//!
//! A renderer answers with Markdown (a table, a list, a callout), never HTML, so every place
//! that shows notes can draw it. A block whose renderer fails is left as it was, and the trouble
//! is reported under `lorewright hooks`.

use std::sync::Arc;

use crate::Vault;
use crate::visibility::Trust;

/// One code-block language a plugin draws.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Renderer {
    /// The word after the opening fence: `dice`, `chart`.
    pub lang: &'static str,
    /// One line for `lorewright plugins`.
    pub about: &'static str,
    /// The language and the block's text (without the fences) to Markdown.
    pub run: &'static (dyn Fn(&str, &str) -> Result<String, String> + Sync),
}

impl Renderer {
    pub const fn new(
        lang: &'static str,
        about: &'static str,
        run: &'static (dyn Fn(&str, &str) -> Result<String, String> + Sync),
    ) -> Renderer {
        Renderer { lang, about, run }
    }
}

/// A code-block language that is a view of the vault: a table of notes, a board. The app shows the
/// plugin's own panel in its place, which can be edited; everything else that shows notes has it
/// drawn once, as Markdown.
#[derive(Clone)]
#[non_exhaustive]
pub struct LiveBlock {
    /// The word after the opening fence: `table`.
    pub lang: &'static str,
    pub draw: DrawLive,
}

/// The vault as the reader may see it, who they are, the note the block is in and the block's text,
/// to Markdown. Nothing at all when there is nothing to show.
pub type DrawLive = Arc<dyn Fn(&Vault, Trust, Option<usize>, &str) -> Result<String, String> + Send + Sync>;

impl LiveBlock {
    pub fn new(lang: &'static str, draw: DrawLive) -> LiveBlock {
        LiveBlock { lang, draw }
    }
}

/// The languages that are views of the vault now, as the plugins that are on have them.
pub fn live_blocks() -> Vec<LiveBlock> {
    let now = crate::snapshot::current();
    now.live_blocks.iter().map(|(_, b)| b.clone()).collect()
}

/// Whether any plugin may change what [`prepare`] is given (so it isn't just a copy).
pub fn draws(md: &str) -> bool {
    crate::hook::listening(crate::hook::RENDER_BODY)
        || ((md.contains("```") || md.contains("~~~")) && !crate::snapshot::current().renderers.is_empty())
}

/// The installed renderers, with the plugin each came from.
pub fn renderers() -> Vec<(&'static str, Renderer)> {
    crate::snapshot::current().renderers.clone()
}

/// `line` with the quote marks of `depth` quotes, and up to `indent` spaces after them, taken off. None
/// where it isn't so deeply quoted.
fn within(line: &str, depth: usize, indent: usize) -> Option<&str> {
    let mut rest = line;
    for _ in 0..depth {
        rest = rest.trim_start().strip_prefix('>')?;
        rest = rest.strip_prefix(' ').unwrap_or(rest);
    }
    let blank = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    Some(&rest[blank.min(indent)..])
}

/// The Markdown with every code block that has a renderer drawn by it, in a quote, a callout or a list too.
pub fn expand(md: &str) -> String {
    let list = renderers();
    if list.is_empty() || !(md.contains("```") || md.contains("~~~")) {
        return md.to_string();
    }
    let lines: Vec<&str> = md.split('\n').collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let (depth, inner) = crate::visibility::unquote(line);
        let trimmed = inner.trim_start();
        // What the block's every line starts with: the marks of the quotes it is in, and its indent.
        let lead = &line[..line.len() - trimmed.len()];
        let indent = inner.len() - trimmed.len();
        let fence: String = trimmed.chars().take_while(|c| *c == '`' || *c == '~').collect();
        let lang = trimmed[fence.len()..].split_whitespace().next().unwrap_or("");
        let found = (fence.len() >= 3
            && (fence.chars().all(|c| c == '`') || fence.chars().all(|c| c == '~')))
        .then(|| list.iter().find(|(_, r)| r.lang.eq_ignore_ascii_case(lang)))
        .flatten();
        let Some((plugin, r)) = found else {
            out.push(line.to_string());
            i += 1;
            continue;
        };
        // Find the closing fence.
        let mut code = Vec::new();
        let end = lines[i + 1..].iter().position(|l| {
            let Some(l) = within(l, depth, indent) else {
                return true;
            };
            code.push(l);
            let t = l.trim();
            t.starts_with(&fence) && t.chars().all(|c| c == fence.chars().next().unwrap_or('`'))
        });
        // One whose quote ends before it does is not closed.
        let closed = end.filter(|&n| code.len() == n + 1);
        let Some(end) = closed.map(|n| i + 1 + n) else {
            out.push(line.to_string());
            i += 1;
            continue;
        };
        code.pop();
        let code = code.join("\n");
        let drawn = crate::crash::catch(|| (r.run)(lang, &code));
        match drawn {
            Ok(Ok(text)) if lead.is_empty() => out.push(text),
            Ok(Ok(text)) => out.extend(text.split('\n').map(|l| format!("{lead}{l}"))),
            Ok(Err(e)) => {
                crate::hook::note_trouble("render", plugin, format!("{lang} block: {e}"));
                out.extend(lines[i..=end].iter().map(|l| l.to_string()));
            }
            Err(_) => {
                crate::hook::note_trouble("render", plugin, format!("{lang} block: crashed"));
                out.extend(lines[i..=end].iter().map(|l| l.to_string()));
            }
        }
        i = end + 1;
    }
    out.join("\n")
}

/// How a callout whose `key:: value` lines matter is shown as a card: the value of one field beside its
/// title, and the others as rows under its text. Data only, from the plugin the callout is of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Card {
    /// The field shown beside the title: `truth`.
    pub mark: &'static str,
    /// Each value of it, the words for it, and the colour of its dot (`danger`, `success`, `warning`,
    /// or `muted` for a ring).
    pub marks: &'static [(&'static str, &'static str, &'static str)],
    /// The value it has when it isn't written; empty for none.
    pub unwritten: &'static str,
    /// A yes or no field, the word put after the mark when it is yes, and what it is when it isn't
    /// written: `("secret", "secret", true)`.
    pub flag: (&'static str, &'static str, bool),
    /// Rows worth words of their own: a field, the word in brackets after an item of it (or none), and the
    /// words. `("told_by", "lie", "Lie told by")` puts `told_by:: [[Edda]] (lie)` under "Lie told by".
    pub rows: &'static [(&'static str, &'static str, &'static str)],
}

impl Card {
    pub const fn new(
        mark: &'static str,
        marks: &'static [(&'static str, &'static str, &'static str)],
    ) -> Card {
        Card {
            mark,
            marks,
            unwritten: "",
            flag: ("", "", false),
            rows: &[],
        }
    }

    pub const fn unwritten(mut self, value: &'static str) -> Self {
        self.unwritten = value;
        self
    }

    pub const fn flag(mut self, field: &'static str, word: &'static str, unwritten: bool) -> Self {
        self.flag = (field, word, unwritten);
        self
    }

    pub const fn rows(mut self, rows: &'static [(&'static str, &'static str, &'static str)]) -> Self {
        self.rows = rows;
        self
    }

    fn row(&self, key: &str, word: &str) -> Option<&'static str> {
        let same = |k: &str, w: &str| k.eq_ignore_ascii_case(key) && w.eq_ignore_ascii_case(word);
        self.rows.iter().find(|(k, w, _)| same(k, w)).map(|r| r.2)
    }
}

/// A line [`cards`] writes, as [`fact`] reads it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact<'a> {
    /// What stands beside the title. `written` is false for one the callout's kind gives it: a reader
    /// kept from the callout's fields mustn't be shown that.
    Mark {
        words: &'a str,
        colour: &'a str,
        written: bool,
    },
    /// A row under the text; the value is Markdown.
    Row { label: &'a str, value: &'a str },
}

/// They open and part the lines of [`cards`]: private characters, so nothing a note says is taken for one.
const MARK: char = '\u{F8E0}';
const ROW: char = '\u{F8E1}';
const PART: char = '\u{F8E2}';

/// The fact a line holds, without its quote marks.
pub fn fact(line: &str) -> Option<Fact<'_>> {
    let line = line.trim();
    if let Some(row) = line.strip_prefix(ROW) {
        let (label, value) = row.split_once(PART)?;
        return Some(Fact::Row { label, value });
    }
    let mut parts = line.strip_prefix(MARK)?.split(PART);
    let (colour, written, words) = (parts.next()?, parts.next()?, parts.next()?);
    Some(Fact::Mark {
        words,
        colour,
        written: written == "written",
    })
}

/// How a kind of callout is shown, if its plugin says.
pub fn card(kind: &str) -> Option<Card> {
    let now = crate::snapshot::current();
    now.cards
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(kind))
        .map(|c| c.1)
}

/// The top-level callouts shown as cards ([`card`]), with their fields as lines [`fact`] reads: the mark
/// just under the title, the rows last. Only for showing, as [`fields_in_words`], which does the rest.
pub fn cards(md: &str) -> String {
    match crate::snapshot::current().cards.is_empty() {
        true => md.to_string(),
        false => cards_by(md, &card),
    }
}

fn cards_by(md: &str, card: &dyn Fn(&str) -> Option<Card>) -> String {
    if !md.contains("[!") {
        return md.to_string();
    }
    let written: Vec<&str> = md.split('\n').collect();
    let code = in_code(&written);
    let mut lines: Vec<Option<String>> = written.iter().map(|l| Some(l.to_string())).collect();
    for block in crate::visibility::blocks(md) {
        let start = block.lines.start;
        let top = block.depth == 1
            && written[start].starts_with('>')
            && (start == 0 || crate::visibility::unquote(written[start - 1]).0 == 0);
        let Some(look) = block.callout().filter(|_| top).and_then(card) else {
            continue;
        };
        let mut mark = (look.unwritten.to_string(), false);
        let mut flag = look.flag.2;
        let mut rows: Vec<(String, Vec<String>)> = Vec::new();
        for (i, key, value) in block.fields(md) {
            if !is_field(written[i], code[i], &key, &value) {
                continue;
            }
            lines[i] = None;
            if key.eq_ignore_ascii_case(look.mark) {
                mark = (value, true);
                continue;
            }
            if key.eq_ignore_ascii_case(look.flag.0) {
                flag = matches!(value.to_lowercase().as_str(), "true" | "yes");
                continue;
            }
            for item in items(&value) {
                let bare = |(said, word): (&str, &str)| {
                    look.row(&key, word).map(|l| (l.to_string(), said.to_string()))
                };
                let (label, said) = (bracketed(item).and_then(bare))
                    .or_else(|| look.row(&key, "").map(|l| (l.to_string(), item.to_string())))
                    .unwrap_or_else(|| (label(&key), item.to_string()));
                match rows.iter_mut().find(|r| r.0 == label) {
                    Some(row) => row.1.push(said),
                    None => rows.push((label, vec![said])),
                }
            }
        }
        // Those with words of their own in the order the card gives them, then the rest as written.
        rows.sort_by_key(|r| look.rows.iter().position(|l| l.2 == r.0).unwrap_or(usize::MAX));
        let (value, own) = mark;
        if !value.is_empty() {
            let known = look.marks.iter().find(|m| m.0.eq_ignore_ascii_case(&value));
            let (words, colour) = known.map_or((value.as_str(), "muted"), |m| (m.1, m.2));
            let flag = if flag {
                format!(", {}", look.flag.1)
            } else {
                String::new()
            };
            let how = if own { "written" } else { "implied" };
            let title = lines[start].take().unwrap_or_default();
            lines[start] = Some(format!("{title}\n> {MARK}{colour}{PART}{how}{PART}{words}{flag}"));
        }
        let last = block.lines.end - 1;
        let end = lines[last].take();
        let rows = rows
            .iter()
            .map(|(l, v)| format!("> {ROW}{l}{PART}{}", v.join(", ")));
        let all: Vec<String> = end.into_iter().chain(rows).collect();
        lines[last] = (!all.is_empty()).then(|| all.join("\n"));
    }
    lines.into_iter().flatten().collect::<Vec<_>>().join("\n")
}

/// A field's value cut at its commas, but not those in a link or in brackets.
fn items(value: &str) -> Vec<&str> {
    let (mut out, mut from, mut deep) = (Vec::new(), 0, 0usize);
    for (i, c) in value.char_indices() {
        match c {
            '[' | '(' => deep += 1,
            ']' | ')' => deep = deep.saturating_sub(1),
            ',' if deep == 0 => {
                out.push(&value[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&value[from..]);
    out.into_iter().map(str::trim).filter(|s| !s.is_empty()).collect()
}

/// `[[Edda]] (lie)` as `[[Edda]]` and `lie`.
fn bracketed(item: &str) -> Option<(&str, &str)> {
    let (said, word) = item.strip_suffix(')')?.rsplit_once('(')?;
    Some((said.trim(), word.trim()))
}

/// Which lines are fenced code, in a quote too.
fn in_code(lines: &[&str]) -> Vec<bool> {
    let mut fenced = false;
    lines
        .iter()
        .map(|l| {
            let words = crate::visibility::unquote(l).1.trim_start();
            let fence = words.starts_with("```") || words.starts_with("~~~");
            fenced ^= fence;
            fenced || fence
        })
        .collect()
}

/// `Vec::new` in prose is not a field, nor is one in code.
fn is_field(line: &str, code: bool, key: &str, value: &str) -> bool {
    !code && (value.is_empty() || line.contains(&format!("{key}:: ")))
}

/// The `key:: value` lines of every callout as one line of words, apart from the callout's own text:
/// `truth:: false` and `told_by:: [[Edda]] (lie)` read "Truth: false · Told by: [[Edda]] (lie)".
/// Only for showing, after what the reader mustn't see has been cut: that looks for the lines as written.
pub fn fields_in_words(md: &str) -> String {
    if !(md.contains("[!") && md.contains("::")) {
        return md.to_string();
    }
    let written: Vec<&str> = md.split('\n').collect();
    let mut lines: Vec<Option<String>> = written.iter().map(|l| Some(l.to_string())).collect();
    let code = in_code(&written);
    for block in crate::visibility::blocks(md) {
        let mut fields = block.fields(md);
        fields.retain(|(i, key, value)| is_field(written[*i], code[*i], key, value));
        let Some(&(first, ..)) = fields.first() else {
            continue;
        };
        let quotes = {
            let line = written[first];
            line[..line.len() - crate::visibility::unquote(line).1.len()]
                .trim_end()
                .to_string()
        };
        let words: Vec<String> = fields
            .iter()
            .filter(|(_, _, value)| !value.is_empty())
            .map(|(_, key, value)| format!("{}: {value}", label(key)))
            .collect();
        for (i, ..) in &fields {
            lines[*i] = None;
        }
        if words.is_empty() {
            continue;
        }
        // A paragraph of its own, whatever stands above and below it.
        let above = if first == block.lines.start + 1 {
            String::new()
        } else {
            format!("{quotes}\n")
        };
        lines[first] = Some(format!("{above}{quotes} {}\n{quotes}", words.join(" · ")));
    }
    lines.into_iter().flatten().collect::<Vec<_>>().join("\n")
}

/// A field's key as a heading says it: `told_by` is "Told by".
fn label(key: &str) -> String {
    let words = key.replace('_', " ");
    let mut c = words.chars();
    c.next()
        .map(|first| first.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// A body's Markdown as plugins want it shown: the `render.body` pipeline, then renderers.
/// The website, exports and the editor's preview all start here.
pub fn prepare(md: &str) -> String {
    let piped = if crate::hook::listening(crate::hook::RENDER_BODY) {
        crate::hook::pipeline(
            &crate::hook::HookCx::new(crate::hook::RENDER_BODY),
            md.to_string(),
        )
    } else {
        md.to_string()
    };
    // A Markdown link to a note opens the note, as `[[Note]]` does.
    let piped = crate::mdlink::to_wikilinks(&piped, |_, _| None);
    expand(&piped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{Snapshot, pin};

    fn shout(_: &str, code: &str) -> Result<String, String> {
        if code.contains("bad") {
            return Err("can't".into());
        }
        Ok(format!("**{}**", code.to_uppercase()))
    }

    #[test]
    fn a_callouts_fields_read_as_words() {
        let md = "> [!claim] The gate was rotten ^rot\n> truth:: false\n> told_by:: [[Edda]] (lie)\n> seen_by::\n> They say so.\n\nx:: y";
        assert_eq!(
            fields_in_words(md),
            "> [!claim] The gate was rotten ^rot\n> Truth: false · Told by: [[Edda]] (lie)\n>\n> They say so.\n\nx:: y"
        );
        // Under the callout's text, and in a callout inside another.
        assert_eq!(
            fields_in_words("> [!note] A\n> Words.\n> > [!claim] B\n> > truth:: open\n> about:: [[C]]"),
            "> [!note] A\n> Words.\n> > [!claim] B\n> > Truth: open\n> >\n>\n> About: [[C]]\n>"
        );
        // Code and paths in prose are left alone.
        for md in [
            "> [!tip] A\n> Vec::new makes one",
            "> [!tip] A\n> ```\n> truth:: false\n> ```",
            "> truth:: false",
        ] {
            assert_eq!(fields_in_words(md), md);
        }
    }

    #[test]
    fn a_callout_of_a_plugins_is_a_card() {
        let look = Card::new(
            "truth",
            &[("false", "False", "danger"), ("true", "True", "success")],
        )
        .rows(&[("told_by", "lie", "Lie told by"), ("told_by", "", "Told by")]);
        let of = |kind: &str| match kind {
            "claim" => Some(look),
            "truth" => Some(look.unwritten("true").flag("secret", "secret", true)),
            _ => None,
        };
        let shown = cards_by(
            "> [!claim] Rot\n> seen_by:: Hob\n> truth:: false\n> told_by:: [[Edda|Edda, the elder]], [[Tib]] (Lie), [[Una]] (lie)\n> They say so.\n\n\
             > [!truth] Paid\n\n> [!note] A\n> x:: y",
            &of,
        );
        let facts: Vec<Option<Fact>> = shown.lines().map(|l| fact(l.trim_start_matches("> "))).collect();
        let mark = |words, colour, written| {
            Some(Fact::Mark {
                words,
                colour,
                written,
            })
        };
        let row = |label, value| Some(Fact::Row { label, value });
        assert_eq!(
            facts,
            [
                None,
                mark("False", "danger", true),
                None,
                row("Lie told by", "[[Tib]], [[Una]]"),
                row("Told by", "[[Edda|Edda, the elder]]"),
                row("Seen by", "Hob"),
                None,
                None,
                mark("True, secret", "success", false),
                None,
                None,
                None,
            ]
        );
        let open = cards_by("> [!truth] Paid\n> secret:: false", &of);
        assert_eq!(
            open.lines().nth(1).and_then(|l| fact(&l[2..])),
            mark("True", "success", false)
        );
        // One in another callout is left for the words, and code is left alone.
        for md in [
            "> [!note] A\n> > [!claim] B\n> > truth:: false",
            "> [!claim] A\n> ```\n> truth:: false\n> ```",
        ] {
            assert_eq!(cards_by(md, &of), md);
        }
    }

    #[test]
    fn draws_its_blocks_and_leaves_the_rest() {
        let renderer = |plugin, run| (plugin, Renderer::new("shouttest", "", run));
        let installed = Snapshot {
            // A language given twice keeps the first.
            renderers: vec![
                renderer("t", &shout),
                renderer("late", &|_, _| Err("never asked".into())),
            ],
            ..Default::default()
        };
        let _pinned = pin(installed.settled());
        assert!(draws("```shouttest\nhi\n```") && !draws("plain"));
        let md =
            "a\n```shouttest\nhi\nthere\n```\n```rust\nfn x\n```\n~~~shouttest\nbad\n~~~\n```shouttest\nopen";
        assert_eq!(
            expand(md),
            "a\n**HI\nTHERE**\n```rust\nfn x\n```\n~~~shouttest\nbad\n~~~\n```shouttest\nopen"
        );
        // Inside a callout or a list it stays there.
        let md = "> [!note]\n> ```shouttest\n> hi\n> > you\n> ```\n- a\n  ```shouttest\n  b\n    c\n  ```";
        assert_eq!(expand(md), "> [!note]\n> **HI\n> > YOU**\n- a\n  **B\n    C**");
        let open = "> ```shouttest\n> hi\n\n```";
        assert_eq!(expand(open), open);
    }
}
