//! A note on disk: its name, frontmatter (kept as raw text per key) and body.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)%%.*?%%").unwrap());
static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!?\[\[([^\[\]|]*)(?:\|([^\[\]]*))?\]\]").unwrap());

/// The opening of a note's body (or of one of its sections): its first prose paragraph, with
/// `%% comments %%` gone and lists, tables, quotes and embeds before it passed over. Long
/// openings are cut at a word, about 420 characters in.
pub fn opening(body: &str, heading: Option<&str>) -> String {
    let body = COMMENT.replace_all(body, "");
    let heads = headings(&body);
    let mut start = 0;
    if let Some(h) = heading {
        let want = folded(h.trim());
        let named = |h: &&Heading| {
            let text = folded(h.title().trim_end_matches('#').trim_end());
            text.replace("[[", "").replace("]]", "") == want
        };
        start = (heads.iter().find(named)).map_or(usize::MAX, |h| h.line + h.lines);
    }
    let mut para = Vec::new();
    for (k, l) in body.lines().enumerate().skip(start) {
        let t = l.trim();
        let title = t.starts_with('#') || heads.iter().any(|h| h.has(k));
        if title && !para.is_empty() {
            break;
        }
        let not_prose =
            t.starts_with("- ") || t.starts_with("* ") || t.starts_with('|') || t.starts_with('>');
        if t.is_empty() || title || t.starts_with("![[") || not_prose {
            if !para.is_empty() {
                break;
            }
            continue;
        }
        para.push(t.to_string());
    }
    shorten(&para.join(" "), 420)
}

/// `text` cut at a word to at most about `max` characters, with `…` when cut.
pub fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max).collect();
    if let Some(cut) = out.rfind(' ') {
        out.truncate(cut);
    }
    out.push('…');
    out
}

/// `[shown](Note.md)` -> `shown`.
fn plain_md_links(text: &str) -> std::borrow::Cow<'_, str> {
    let found = crate::mdlink::md_links(text);
    if found.is_empty() {
        return text.into();
    }
    let (mut out, mut at) = (String::new(), 0);
    for l in found {
        out.push_str(&text[at..l.range.start]);
        out.push_str(&text[l.text]);
        at = l.range.end;
    }
    (out + &text[at..]).into()
}

/// `[[Note|shown]]` -> `shown`, `[[Note]]` -> `Note`: links as plain words.
pub fn plain_links(text: &str) -> String {
    let text = plain_md_links(text);
    LINK.replace_all(&text, |c: &regex::Captures| match c.get(2) {
        Some(shown) => shown.as_str().to_string(),
        None => c[1].split('#').next().unwrap_or("").to_string(),
    })
    .into_owned()
}

/// The key a line of YAML starts with, without its quotes, and where the colon after it is.
pub(crate) fn key_at(line: &str) -> Option<(&str, usize)> {
    let Some(q) = line.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
        let colon = line.find(':')?;
        return Some((line[..colon].trim(), colon));
    };
    let end = 1 + line[1..].find(q)?;
    let after = line[end + 1..].trim_start();
    let colon = line.len() - after.len();
    after.starts_with(':').then(|| (line[1..end].trim(), colon))
}

/// A frontmatter line that starts a field, as its key and what follows the colon: `size: town`. By
/// hand rather than with a regex where it can be, since every line of every note's frontmatter comes through here.
pub(crate) fn key_line(line: &str) -> Option<(&str, &str)> {
    if line.starts_with(['"', '\'']) {
        let (key, colon) = key_at(line)?;
        return (!key.is_empty()).then(|| (key, line[colon + 1..].trim()));
    }
    let (key, rest) = line.split_once(':')?;
    static WORDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w -]*$").unwrap());
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b' ');
    let good = key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && (key.bytes().all(plain) || (!key.is_ascii() && WORDS.is_match(key)));
    good.then(|| (key.trim(), rest.trim()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Path relative to the docs root, with `/` separators.
    pub rel: String,
    /// File name without `.md`: the note's name, unique across the vault.
    pub stem: String,
    pub has_frontmatter: bool,
    /// Frontmatter keys in file order, each with its raw value text (scalars and lists alike).
    pub meta: Vec<(String, String)>,
    /// What it is, from the `components` field: `settlement`, `character`.
    pub traits: Vec<String>,
    /// The line of the file, from 1, that `body` starts on: with frontmatter, its closing `---`,
    /// whose line break is the body's first character.
    pub body_line: usize,
    pub body: String,
}

impl Note {
    pub fn load(root: &Path, path: &Path) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        Ok(Self::parse(rel_path(root, path), &text))
    }

    pub fn parse(rel: String, text: &str) -> Self {
        let (fm, body) = split_frontmatter(text);
        let meta = fm.map(parse_meta).unwrap_or_default();
        let before = &text[..text.len() - body.len()];
        let line = before.matches('\n').count() + 1;
        Self::from_parts(rel, fm.is_some(), meta, line, body.to_string())
    }

    /// A note from what [`Note::parse`] finds in its text: how a plugin's sandbox is sent one.
    pub fn from_parts(
        rel: String,
        has_frontmatter: bool,
        meta: Vec<(String, String)>,
        body_line: usize,
        body: String,
    ) -> Self {
        let stem = stem_of(&rel).to_string();
        let traits = meta
            .iter()
            .find(|(k, _)| k == "components")
            .map(|(_, v)| parse_components(v))
            .unwrap_or_default();
        Note {
            rel,
            stem,
            has_frontmatter,
            meta,
            traits,
            body_line,
            body,
        }
    }

    /// A field as it is written: `"[[Edda]]"`, `[a, b]`.
    pub fn field(&self, key: &str) -> Option<&str> {
        self.meta.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// A field's one value, without its quotes; None when it is missing or empty.
    pub fn value(&self, key: &str) -> Option<&str> {
        self.field(key).map(scalar).filter(|v| !v.is_empty())
    }

    /// A field's values: a list's items, or its one value.
    pub fn values(&self, key: &str) -> Vec<String> {
        self.field(key).map(crate::fm::list_items).unwrap_or_default()
    }

    /// Whether it has this trait, in any case.
    pub fn is_a(&self, kind: &str) -> bool {
        self.traits.iter().any(|t| t.eq_ignore_ascii_case(kind))
    }

    /// The note's tags, as Obsidian reads them: the `tags:` field (a list, or one value with
    /// commas or spaces) and `#tag` words in the body. Without the `#`, in first-seen spelling,
    /// each once whatever its case.
    pub fn tags(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut push = |t: &str| {
            let t = t.trim().trim_start_matches('#').trim_end_matches('/');
            if is_tag(t) && !out.iter().any(|o| o.eq_ignore_ascii_case(t)) {
                out.push(t.to_string());
            }
        };
        if let Some(raw) = self.field("tags").or_else(|| self.field("tag")) {
            for item in crate::fm::list_items(raw) {
                for t in scalar(&item).split([',', ' ']) {
                    push(t);
                }
            }
        }
        for t in body_tags(&self.body) {
            push(t);
        }
        out
    }
}

/// A tag has letters, digits, `_`, `-` and `/`, and at least one character that isn't a digit
/// (`#1984` is a number, not a tag).
fn is_tag(t: &str) -> bool {
    !t.is_empty()
        && t.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '/'))
        && t.chars().any(|c| !c.is_ascii_digit())
        && !t.starts_with('/')
}

/// `#tag` words in a body: a `#` at the start of a line or after a space or `(`, outside code
/// blocks and inline code. `# Heading` (a space after the `#`) and `[[Note#Heading]]` are not tags.
fn body_tags(body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut fenced = false;
    for line in body.split('\n') {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let b = line.as_bytes();
        let mut in_code = false;
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'`' => in_code = !in_code,
                b'#' if !in_code && (i == 0 || matches!(b[i - 1], b' ' | b'\t' | b'(')) => {
                    let start = i + 1;
                    let end = line[start..]
                        .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '/')))
                        .map_or(line.len(), |e| start + e);
                    let tag = line[start..end].trim_end_matches('/');
                    if is_tag(tag) {
                        out.push(tag);
                    }
                    i = end.max(start);
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
    }
    out
}

/// A name as names are compared: in small letters, and with each accented letter as one character. A Mac
/// may write `ö` in a file's name as an `o` and its dots.
pub fn folded(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    match s.is_ascii() {
        true => s.to_ascii_lowercase(),
        false => s.nfc().collect::<String>().to_lowercase(),
    }
}

/// The name of the note at a path: `Docker` at `Tools/Docker.md`, and `Docker.md` at `Docker.md.md`.
pub fn stem_of(rel: &str) -> &str {
    let file = rel.rsplit('/').next().unwrap_or(rel);
    file.strip_suffix(".md").unwrap_or(file)
}

fn rel_path(root: &Path, path: &Path) -> String {
    let rel: PathBuf = path.strip_prefix(root).unwrap_or(path).to_path_buf();
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// The mark that some Windows editors begin a file with. It says how the file is written, and is no
/// part of what is in it.
pub const BYTE_ORDER_MARK: char = '\u{feff}';

/// `---\n...\n---` at the very top, else no frontmatter. Windows line ends (CRLF) count as line ends.
pub fn split_frontmatter(text: &str) -> (Option<&str>, &str) {
    let mark = text.len() - text.trim_start_matches(BYTE_ORDER_MARK).len();
    let open = mark
        + match &text[mark..] {
            t if t.starts_with("---\n") => 4,
            t if t.starts_with("---\r\n") => 5,
            _ => return (None, &text[mark..]),
        };
    // From the opening line's own line break: `---\n---` is empty frontmatter.
    let Some(end) = text[open - 1..].find("\n---").map(|i| i + open - 1) else {
        return (None, &text[mark..]);
    };
    let fm = &text[open.min(end)..end];
    (Some(fm.strip_suffix('\r').unwrap_or(fm)), &text[end + 4..])
}

/// key -> raw value text. A key line starts at column 0; following lines belong to it.
pub(crate) fn parse_meta(fm: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in fm.split('\n') {
        // A comment is no part of the field above it.
        if line.starts_with('#') {
            continue;
        }
        match key_line(line) {
            Some((key, val)) => {
                let val = val.to_string();
                if let Some(slot) = out.iter_mut().find(|(k, _)| k == key) {
                    slot.1 = val;
                } else {
                    out.push((key.to_string(), val));
                }
            }
            None => {
                if let Some(last) = out.last_mut() {
                    last.1.push('\n');
                    last.1.push_str(line);
                }
            }
        }
    }
    for (_, v) in &mut out {
        if let std::borrow::Cow::Owned(tidy) = crate::fm::tidy(v) {
            *v = tidy;
        }
    }
    out
}

pub fn scalar(v: &str) -> &str {
    let v = v.trim();
    let b = v.as_bytes();
    if b.len() >= 2 && (b[0] == b'\'' || b[0] == b'"') && b[b.len() - 1] == b[0] {
        &v[1..v.len() - 1]
    } else {
        v
    }
}

/// `[a, b]`, a block list, or a single name.
pub fn parse_components(raw: &str) -> Vec<String> {
    let raw = raw.trim();
    let items: Vec<&str> = if raw.starts_with('[') {
        raw.trim_matches(|c| c == '[' || c == ']').split(',').collect()
    } else {
        raw.split('\n')
            .map(|l| crate::fm::bullet(l).unwrap_or(l))
            .collect()
    };
    items
        .into_iter()
        .map(|i| scalar(i.trim()).to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Link targets in a piece of text: `[[Target]]`, `[[Target|text]]`, `[[Target#h]]`, `![[embed]]`,
/// then the notes its Markdown links lead to (`[text](Target.md)`, see [`crate::mdlink`]).
///
/// A plain scan rather than a regex: every checker rule reads links, often on several threads
/// at once, and a shared regex makes them queue for its cache.
///
/// Links inside code are examples, not links: fenced blocks (```` ``` ```` or `~~~`) and inline
/// code spans are skipped, as Obsidian does.
pub fn links(text: &str) -> Vec<String> {
    let mut out = wikilinks(text);
    out.extend(crate::mdlink::md_links(text).into_iter().map(|l| l.name));
    out
}

/// Hand `with` the target of each of a text's [`wikilinks`]. For going through a whole vault, where
/// most links are looked at once and a string for each would cost more than the looking.
pub fn each_wikilink(text: &str, mut with: impl FnMut(&str)) {
    each_inner(text, |inner| {
        let t = target_of(inner);
        if !t.is_empty() {
            with(t);
        }
    });
}

/// The target in what stands inside a `[[...]]`.
fn target_of(inner: &str) -> &str {
    let target = inner.split(['|', '#', '^']).next().unwrap_or("");
    // `[[Name\|shown]]` is how a link with display text is written inside a table row.
    target.trim().trim_end_matches('\\').trim()
}

/// The targets of the `[[wikilinks]]` alone.
pub fn wikilinks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    each_wikilink(text, |t| out.push(t.to_string()));
    out
}

/// What stands inside each `[[...]]`, outside code: `Name#Heading|shown`.
pub fn wikilinks_whole(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    each_inner(text, |inner| out.push(inner.to_string()));
    out
}

/// Hand `with` what stands inside each `[[...]]`, outside code.
fn each_inner(text: &str, with: impl FnMut(&str)) {
    if !text.contains("[[") {
        return;
    }
    if may_have_code(text) {
        return scan_links(&without_code(text), with);
    }
    scan_links(text, with)
}

/// Whether [`code_pieces`] could find any code in the text: a quick look.
pub(crate) fn may_have_code(text: &str) -> bool {
    text.contains('`') || text.contains("~~~") || text.contains("\n    ") || text.contains("\n\t")
}

/// The text with every code block and inline code span blanked out (link scanning only).
fn without_code(text: &str) -> String {
    map_outside_code(
        text,
        |s| s.to_string(),
        |s| {
            if s.contains('\n') {
                "\n".repeat(s.matches('\n').count())
            } else {
                " ".into()
            }
        },
    )
}

/// A heading: `## Trade`, or a paragraph underlined with `===` (level 1) or `---` (level 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Heading<'a> {
    /// The line it starts on, counted from 0 in the text given.
    pub line: usize,
    /// How many lines it takes: 1, or for an underlined one its text and the underline.
    pub lines: usize,
    pub level: usize,
    /// Its words as written, without the `#`s or the underline.
    pub text: &'a str,
}

impl Heading<'_> {
    /// Whether line `k` is part of it.
    pub fn has(&self, k: usize) -> bool {
        (self.line..self.line + self.lines).contains(&k)
    }

    /// Its words on one line.
    pub fn title(&self) -> String {
        self.text.lines().map(str::trim).collect::<Vec<_>>().join(" ")
    }
}

/// Every heading of a body, in order. Those in fenced code, lists and quotes are no headings of the note.
pub fn headings(body: &str) -> Vec<Heading<'_>> {
    let mut out = Vec::new();
    let mut fence: Option<&str> = None;
    // The paragraph being read: the line and the byte it starts at.
    let mut para: Option<(usize, usize)> = None;
    // In a list, a quote or a table, until the next empty line.
    let mut inside = false;
    let mut end = 0;
    for (k, piece) in body.split_inclusive('\n').enumerate() {
        let start = end;
        end += piece.len();
        let line = piece.trim_end_matches(['\n', '\r']);
        let t = line.trim_start();
        if let Some(f) = fence {
            if t.starts_with(f) {
                fence = None;
            }
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = Some(&t[..3]);
            (para, inside) = (None, false);
            continue;
        }
        let after = line.trim_start_matches('#');
        let hashes = line.len() - after.len();
        if t.is_empty() {
            (para, inside) = (None, false);
        } else if (1..=6).contains(&hashes) && after.starts_with(' ') {
            (para, inside) = (None, false);
            out.push(Heading {
                line: k,
                lines: 1,
                level: hashes,
                text: after.trim(),
            });
        } else if let Some((first, from)) = para {
            if let Some(level) = underline(line) {
                para = None;
                out.push(Heading {
                    line: first,
                    lines: k + 1 - first,
                    level,
                    text: body[from..start].trim(),
                });
            } else if no_paragraph(t) {
                (para, inside) = (None, true);
            }
        } else if !inside {
            inside = no_paragraph(t);
            if !inside && !line.starts_with([' ', '\t']) && underline(line).is_none() {
                para = Some((k, start));
            }
        }
    }
    out
}

/// The level of a heading underlined with this line. One dash is a list being started.
fn underline(line: &str) -> Option<usize> {
    let marks = line.trim_end();
    let all = |c: char| marks.len() > 1 && marks.chars().all(|x| x == c);
    match () {
        () if all('=') => Some(1),
        () if all('-') => Some(2),
        () => None,
    }
}

/// Whether a line starts something other than a paragraph: a quote, a table, a comment, a tag or a list.
fn no_paragraph(t: &str) -> bool {
    let number = t.trim_start_matches(|c: char| c.is_ascii_digit());
    let numbered = number.len() < t.len() && (number.starts_with(". ") || number.starts_with(") "));
    numbered || t.starts_with(['>', '|', '<']) || ["%%", "- ", "* ", "+ "].iter().any(|m| t.starts_with(m))
}

/// A line of a note's body, with the heading it is under. See [`prose_lines`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProseLine<'a> {
    /// Counted from 1, in the text given.
    pub number: usize,
    pub text: &'a str,
    /// The nearest heading above, without its `#`s; a heading is its own.
    pub heading: Option<&'a str>,
    /// Whether the line is a heading, or the line under one.
    pub is_heading: bool,
}

/// A body's lines outside fenced code, each with its heading. What a plugin that looks for something in
/// a note's prose goes through: `for l in prose_lines(&note.body)`.
pub fn prose_lines(body: &str) -> impl Iterator<Item = ProseLine<'_>> {
    let mut heads = headings(body).into_iter().peekable();
    let mut fence = None;
    let mut now: Option<Heading> = None;
    body.lines().enumerate().filter_map(move |(i, text)| {
        let t = text.trim_start();
        match fence {
            Some(f) => {
                if t.starts_with(f) {
                    fence = None;
                }
                return None;
            }
            None if t.starts_with("```") || t.starts_with("~~~") => {
                fence = Some(&t[..3]);
                return None;
            }
            None => {}
        }
        if let Some(h) = heads.next_if(|h| h.line <= i) {
            now = Some(h);
        }
        Some(ProseLine {
            number: i + 1,
            text,
            heading: now.and_then(|h| h.text.lines().next()),
            is_heading: now.is_some_and(|h| h.has(i)),
        })
    })
}

/// The text cut into pieces that alternate between prose and code, in order: `(piece, is_code)`.
/// Code is a fenced block (```` ``` ```` or `~~~`, fence lines included), lines indented by four
/// spaces or a tab after a blank one, or an inline span (a run of n backticks up to the next run of
/// exactly n on the same line). Joined, the pieces are the
/// text again.
pub fn code_pieces(text: &str) -> Vec<(&str, bool)> {
    let mut out: Vec<(&str, bool)> = Vec::new();
    let mut start = 0; // start of the current prose piece
    let mut fence: Option<(usize, &str)> = None; // where a fenced block began, and its fence
    let mut at = 0;
    let mut indented = Indented::default();
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        if fence.is_none() && indented.is_code(line) {
            if start < at {
                out.push((&text[start..at], false));
            }
            at += line.len();
            out.push((&text[at - line.len()..at], true));
            start = at;
            continue;
        }
        if let Some((from, f)) = fence {
            if t.starts_with(f) {
                out.push((&text[from..at + line.len()], true));
                fence = None;
                start = at + line.len();
            }
            at += line.len();
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            if start < at {
                out.push((&text[start..at], false));
            }
            fence = Some((at, &t[..3]));
            at += line.len();
            continue;
        }
        // Inline code: a run of n backticks opens a span that only the next run of n closes.
        let b = line.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] != b'`' {
                i += 1;
                continue;
            }
            let run = b[i..].iter().take_while(|&&c| c == b'`').count();
            let ticks = &line[i..i + run];
            let after = i + run;
            let mut j = after;
            let close = loop {
                match line[j..].find(ticks) {
                    Some(off) => {
                        let k = j + off;
                        let n = b[k..].iter().take_while(|&&c| c == b'`').count();
                        if n == run {
                            break Some(k);
                        }
                        j = k + n;
                    }
                    None => break None,
                }
            };
            match close {
                Some(k) => {
                    if start < at + i {
                        out.push((&text[start..at + i], false));
                    }
                    out.push((&text[at + i..at + k + run], true));
                    i = k + run;
                    start = at + i;
                }
                None => i = after,
            }
        }
        at += line.len();
    }
    if let Some((from, _)) = fence {
        // An unclosed fence runs to the end, as Markdown reads it.
        out.push((&text[from..], true));
    } else if start < text.len() {
        out.push((&text[start..], false));
    }
    out
}

/// Tells the lines of indented code blocks from others, going down a text. Under a list item or a
/// footnote an indented line is more of it, however deep, so nothing there counts as code.
#[derive(Default)]
struct Indented {
    /// The line above was blank, or code, with text somewhere above that.
    may_start: bool,
    /// Something came before.
    begun: bool,
    /// Under a list item or a footnote.
    in_item: bool,
}

impl Indented {
    fn is_code(&mut self, line: &str) -> bool {
        if line.trim().is_empty() {
            self.may_start = self.begun;
            return false;
        }
        let deep = line.starts_with("    ") || line.trim_start_matches(' ').starts_with('\t');
        if deep && self.may_start && !self.in_item {
            return true;
        }
        let t = line.trim_start();
        let number = t.trim_start_matches(|c: char| c.is_ascii_digit());
        let item = |s: &str, marks: &[char]| {
            let rest = s.strip_prefix(marks);
            rest.is_some_and(|r| r.trim_end().is_empty() || r.starts_with([' ', '\t']))
        };
        if item(t, &['-', '*', '+'])
            || (number.len() < t.len() && item(number, &['.', ')']))
            || t.starts_with("[^")
        {
            self.in_item = true;
        } else if self.may_start && !line.starts_with([' ', '\t']) {
            self.in_item = false;
        }
        self.begun = true;
        self.may_start = t.starts_with('#');
        false
    }
}

/// The text with `prose` applied to every piece outside code and `code` to every piece of code
/// (see [`code_pieces`]). Wikilinks and embeds in code are examples, not links: renderers use
/// this to leave them as written.
pub fn map_outside_code(
    text: &str,
    mut prose: impl FnMut(&str) -> String,
    mut code: impl FnMut(&str) -> String,
) -> String {
    if !may_have_code(text) {
        return prose(text);
    }
    let mut out = String::with_capacity(text.len());
    for (piece, is_code) in code_pieces(text) {
        out.push_str(&if is_code { code(piece) } else { prose(piece) });
    }
    out
}

/// The text with every byte of code a space (line ends stay), so that what is looked for in it is
/// never found in code, and is at the same place in `text`.
pub fn blank_code(text: &str) -> String {
    map_outside_code(text, str::to_string, |code| {
        let blank = |b| if b == b'\n' { '\n' } else { ' ' };
        code.bytes().map(blank).collect()
    })
}

/// The text with every Obsidian `==highlight==` between `open` and `close` instead. Code, links,
/// tags and addresses are left alone, and a highlight never runs on into another block or cell.
pub fn highlights(text: &str, open: &str, close: &str) -> String {
    if !text.contains("==") {
        return text.to_string();
    }
    let seen = blank_code(text);
    // Code counts as words here, so this looks at the text itself.
    let b = text.as_bytes();
    // A `==` opens before a word and closes after one.
    let opens = |at: usize| b.get(at + 2).is_some_and(|c| !c.is_ascii_whitespace());
    let closes = |at: usize| at > 0 && !b[at - 1].is_ascii_whitespace();
    let mut out = String::with_capacity(text.len() + 16);
    let mut done = 0;
    let mut from = None;
    for at in highlight_marks(&seen) {
        match from {
            Some(start) if closes(at) && in_one_block(&seen, start, at) => {
                out.push_str(&text[done..start]);
                out.push_str(open);
                out.push_str(&text[start + 2..at]);
                out.push_str(close);
                done = at + 2;
                from = None;
            }
            _ => from = opens(at).then_some(at),
        }
    }
    out.push_str(&text[done..]);
    out
}

/// Where each `==` that could open or close a highlight is, in text with its code blanked.
fn highlight_marks(text: &str) -> Vec<usize> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let rest = &b[i..];
        // To just past `end`, if it comes on this line.
        let past = |end: &str| {
            let line = text[i..].split('\n').next().unwrap_or("");
            line.find(end).map(|at| at + end.len())
        };
        let step = match b[i] {
            b'\\' => Some(2),
            b'[' if rest.starts_with(b"[[") => past("]]"),
            b']' if rest.starts_with(b"](") => past(")"),
            b'<' if rest.get(1).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'/') => past(">"),
            b'h' if rest.starts_with(b"http://") || rest.starts_with(b"https://") => {
                let word = text[i..].split_whitespace().next().unwrap_or("");
                Some(word.strip_suffix("==").unwrap_or(word).len())
            }
            b'=' => {
                let run = rest.iter().take_while(|c| **c == b'=').count();
                if run == 2 {
                    out.push(i);
                }
                Some(run)
            }
            _ => None,
        };
        i += step.unwrap_or(1);
    }
    out
}

/// Whether the text between two marks is words of one paragraph, list item, heading or table cell.
fn in_one_block(text: &str, start: usize, end: usize) -> bool {
    let inside = &text[start + 2..end];
    let line = text[..start].rfind('\n').map_or(0, |n| n + 1);
    let cell = text[line..].trim_start().starts_with('|');
    if inside.is_empty() || cell && inside.replace("\\|", "").contains('|') {
        return false;
    }
    inside.split('\n').skip(1).all(|l| {
        let l = l.trim_start();
        let item = l.starts_with(['-', '*', '+']) && l[1..].starts_with(' ');
        !(l.is_empty()
            || item
            || l.starts_with(['#', '>', '|'])
            || l.starts_with(|c: char| c.is_ascii_digit()))
    })
}

fn scan_links(text: &str, mut with: impl FnMut(&str)) {
    let b = text.as_bytes();
    let mut i = 0;
    while let Some(off) = text[i..].find("[[") {
        let start = i + off + 2;
        // The link runs to the first bracket; it must be `]]` with no `[` or `]` inside.
        match b[start..].iter().position(|&c| c == b'[' || c == b']') {
            Some(p) if b[start + p] == b']' && b.get(start + p + 1) == Some(&b']') => {
                with(&text[start..start + p]);
                i = start + p + 2;
            }
            Some(_) => i = i + off + 1,
            None => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_in_an_indented_code_block_is_no_link() {
        for (text, want) in [
            (
                "Text.\n\n    [[A]]\n    [[B]]\n\n    [[C]]\n\nThen [[D]].\n",
                vec!["D"],
            ),
            ("# Head\n\t[x](A.md)\n[[B]]", vec!["B"]),
            // Text that runs on, a list's own paragraph, a footnote's, and a field's list.
            ("Text\n    [[A]]", vec!["A"]),
            ("- one\n\n    [[A]]\n\n        [[B]]\n", vec!["A", "B"]),
            ("1. one\n\n    [[A]]\n\nEnd.\n\n    [[B]]\n", vec!["A"]),
            ("[^1]: one\n\n    [[A]]", vec!["A"]),
            ("\n    - \"[[A]]\"", vec!["A"]),
        ] {
            assert_eq!(links(text), want, "{text:?}");
            let whole: String = code_pieces(text).iter().map(|p| p.0).collect();
            assert_eq!(whole, text);
        }
    }

    #[test]
    fn highlights_are_marked_outside_code_and_links() {
        for (from, to) in [
            ("a ==b c== d", "a {b c} d"),
            ("==**bold** and `x == y`== end", "{**bold** and `x == y`} end"),
            ("==one== ==two==", "{one} {two}"),
            ("==[[Ash|the ash]]==", "{[[Ash|the ash]]}"),
            ("over ==two\nlines==", "over {two\nlines}"),
            ("==é==", "{é}"),
            ("==https://a.b/?c==", "{https://a.b/?c}"),
        ] {
            assert_eq!(highlights(from, "{", "}"), to);
        }
        for same in [
            "a == b == c",
            "`==code==`",
            "```\n==code==\n```",
            "==not\n\nhere==",
            "==not\n- here==",
            "| ==a | b== |",
            "Title\n=====\n",
            r"\==no\==",
            "[a](x?b==) and [c](y==)",
            "https://a.b/?c==d and https://a.b/?c==d",
            "====",
        ] {
            assert_eq!(highlights(same, "{", "}"), same);
        }
    }

    #[test]
    fn underlined_text_is_a_heading() {
        let body = "Ash\n===\nOne.\n\n## Trade\nWool\n\nThe\nland \n-----  \nHills.\n\n---\n\n- a\n---\n> q\n---\n| a |\n---\n\n```\nx\n---\n```\ntext\n-\n\n---\n===\n\nEnd\n==";
        let got: Vec<_> = headings(body)
            .iter()
            .map(|h| (h.line, h.lines, h.level, h.title()))
            .collect();
        let want = [
            (0, 2, 1, "Ash"),
            (4, 1, 2, "Trade"),
            (7, 3, 2, "The land"),
            (31, 2, 1, "End"),
        ];
        assert_eq!(got, want.map(|(a, b, c, d)| (a, b, c, d.to_string())));
        assert_eq!(headings(&body.replace('\n', "\r\n")).len(), 4);
        assert_eq!(opening(body, None), "One.");
        assert_eq!(opening(body, Some("The land")), "Hills.");
        assert_eq!(opening(body, Some("Sea")), "");
        let under: Vec<_> = prose_lines(body)
            .take(4)
            .map(|l| (l.heading, l.is_heading))
            .collect();
        assert_eq!(
            under,
            [
                (Some("Ash"), true),
                (Some("Ash"), true),
                (Some("Ash"), false),
                (Some("Ash"), false)
            ]
        );
    }

    #[test]
    fn prose_lines_know_their_heading_and_leave_code_out() {
        let body = "Top\n## Traps\nMind it\n~~~\n# not a heading\n```\n~~~\n#tag\n### Deeper\nlast";
        let got: Vec<_> = (prose_lines(body))
            .map(|l| (l.number, l.text, l.heading.unwrap_or("-")))
            .collect();
        let want = [
            (1, "Top", "-"),
            (2, "## Traps", "Traps"),
            (3, "Mind it", "Traps"),
            (8, "#tag", "Traps"),
            (9, "### Deeper", "Deeper"),
            (10, "last", "Deeper"),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn frontmatter_with_windows_line_ends() {
        assert_eq!(
            split_frontmatter("---\r\na: 1\r\nb: 2\r\n---\r\n# T\r\n"),
            (Some("a: 1\r\nb: 2"), "\r\n# T\r\n")
        );
        assert_eq!(split_frontmatter("---\r\n---\r\nx"), (Some(""), "\r\nx"));
        assert_eq!(split_frontmatter("---\n---\nx"), (Some(""), "\nx"));
        assert_eq!(
            split_frontmatter("---\r\nnever closed"),
            (None, "---\r\nnever closed")
        );
    }

    #[test]
    fn values_come_without_quotes() {
        let n = Note::parse(
            "Millford.md".into(),
            "---\ncomponents: [Settlement]\nprovince: \"[[Southmarch]]\"\ntags:\n  - old\n  - \"dry\"\nmood: ''\nseats: []\n---\n",
        );
        assert_eq!(n.value("province"), Some("[[Southmarch]]"));
        assert_eq!(n.values("province"), ["[[Southmarch]]"]);
        assert_eq!(n.values("tags"), ["old", "dry"]);
        assert_eq!(n.value("mood"), None);
        assert!(n.values("seats").is_empty() && n.values("nowhere").is_empty());
        assert!(n.is_a("settlement") && !n.is_a("region"));
    }

    #[test]
    fn code_pieces_join_back() {
        let t = "a `b` c\n```\nx `y`\n```\nd `` e`f `` g ` h\n~~~\nunclosed";
        let p = code_pieces(t);
        assert_eq!(p.iter().map(|(s, _)| *s).collect::<String>(), t);
        let code: Vec<&str> = p.iter().filter(|(_, c)| *c).map(|(s, _)| *s).collect();
        assert_eq!(
            code,
            vec!["`b`", "```\nx `y`\n```\n", "`` e`f ``", "~~~\nunclosed"]
        );
    }

    #[test]
    fn links_in_code_are_examples() {
        let body = "See [[A]] and `[[B]]`.\n```\n[[C]]\n```\n~~~md\n[[D]]\n~~~\n`` `[[E]]` `` then [[F]]\nUnclosed ` [[G]]\n";
        assert_eq!(links(body), vec!["A", "F", "G"]);
    }

    #[test]
    fn empty_frontmatter() {
        let n = Note::parse("A.md".into(), "---\n---\nText [[B]].\n");
        assert!(n.meta.is_empty());
        assert_eq!(n.body.trim(), "Text [[B]].");
    }

    #[test]
    fn tags_from_field_and_body() {
        let n = Note::parse(
            "A.md".into(),
            "---\ntags: [race, '#elemental', Race]\n---\n# Heading\nSee [[B#Part]] and #lore/old, (#x) \
             not#this, #1984 or `#code`.\n```\n#fenced\n```\n#last-one\n",
        );
        assert_eq!(n.tags(), ["race", "elemental", "lore/old", "x", "last-one"]);
        let n = Note::parse("B.md".into(), "---\ntags: one, two\n---\n");
        assert_eq!(n.tags(), ["one", "two"]);
    }

    #[test]
    fn parses_frontmatter_and_links() {
        let n = Note::parse(
            "Cities/Zelford.md".into(),
            "---\ncomponents: [settlement]\nprovince: \"[[Varne]]\"\nleadership:\n  - \"[[A]]\"\n  - \"[[B|b]]\"\n---\nBody [[Varne#Borders]] ![[map.jpg]]\n",
        );
        assert_eq!(n.stem, "Zelford");
        assert_eq!(n.traits, vec!["settlement"]);
        assert_eq!(links(n.field("leadership").unwrap()), vec!["A", "B"]);
        assert_eq!(links(&n.body), vec!["Varne", "map.jpg"]);
        assert_eq!(links("| [[Ulbert\\|Old Lark]] |"), vec!["Ulbert"]);
    }

    #[test]
    fn components_in_every_shape() {
        assert_eq!(parse_components("[region, feature]"), vec!["region", "feature"]);
        assert_eq!(
            parse_components("\n  - region\n  - 'feature'"),
            vec!["region", "feature"]
        );
        assert_eq!(parse_components("character"), vec!["character"]);
    }
}

#[cfg(test)]
mod scan {
    /// The scanner finds what the old link regex found (checked across a whole vault when it
    /// replaced it), including the odd cases.
    #[test]
    fn scan_matches_the_old_regex() {
        let re = regex::Regex::new(r"!?\[\[([^\[\]|#^]*)(?:[#^][^\[\]|]*)?(?:\|[^\[\]]*)?\]\]").unwrap();
        for s in [
            "[[[x]]",
            "[[a|b]] [[c#d|e]] ![[f.png]] [[g^h]]",
            "[[ ]] [[x",
            "]] [[y]]]",
            "[[a[b]] [[c]]",
            "| [[U\\|Old]] |",
        ] {
            let old: Vec<String> = re
                .captures_iter(s)
                .map(|c| c[1].trim().trim_end_matches('\\').trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            assert_eq!(old, super::links(s), "{s}");
        }
    }
}

#[cfg(test)]
mod openings {
    use super::{opening, plain_links, shorten};

    #[test]
    fn opening_skips_the_map_block_and_lists() {
        let body = "%% map: start %%\n![[x map.jpg]]\n%% map: end %%\n\n# Alderley\n\n- a list\n\nThe [[Old Port|port]] city.\nStill the same paragraph.\n\nSecond paragraph.";
        assert_eq!(
            opening(body, None),
            "The [[Old Port|port]] city. Still the same paragraph."
        );
        assert_eq!(
            plain_links(&opening(body, None)),
            "The port city. Still the same paragraph."
        );
    }

    #[test]
    fn opening_of_a_section() {
        let body = "Intro.\n\n## History\n\nLong ago.\n";
        assert_eq!(opening(body, Some("history")), "Long ago.");
    }

    #[test]
    fn shorten_cuts_at_a_word() {
        assert_eq!(shorten("one two three", 20), "one two three");
        assert_eq!(shorten("one two three", 9), "one two…");
    }
}
