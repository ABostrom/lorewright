//! Search inside notes: every line holding all the words asked for.
//!
//! Words match anywhere in a line, ignoring case; `"two words"` in quotes must appear together.
//! Lines in the frontmatter count too, so `province: aspen` finds notes by a field's value.

use crate::Vault;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// Index into `vault.notes`.
    pub note: usize,
    /// 1-based line in the note's file (frontmatter included).
    pub line: usize,
    /// The line, trimmed, and cut to about `WIDTH` characters around the first match.
    pub text: String,
}

const WIDTH: usize = 140;

/// The words of a query, lowercased: plain words, and quoted phrases kept whole.
pub fn terms(query: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = query.trim();
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('"') {
            let (phrase, after) = r.split_once('"').unwrap_or((r, ""));
            if !phrase.trim().is_empty() {
                out.push(fold(phrase.trim()).0);
            }
            rest = after.trim_start();
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            out.push(fold(&rest[..end]).0);
            rest = rest[end..].trim_start();
        }
    }
    out
}

/// Every line, in vault order, that holds all of `query`'s terms. Stops after `limit` hits.
///
/// A phrase is also found as a reader sees it: across bold, in a link's shown words, and, when the
/// phrase is all that is asked for, over the end of a line in a paragraph.
pub fn search(vault: &Vault, query: &str, limit: usize) -> Vec<Hit> {
    let terms = terms(query);
    if terms.is_empty() {
        return Vec::new();
    }
    let phrase = terms.iter().any(|t| t.contains(char::is_whitespace));
    let wraps = phrase && terms.len() == 1;
    let mut hits = Vec::new();
    let mut low = String::new();
    // Whether a text may hold the words, before it is gone through line by line. Spaces are left
    // out of both, as frontmatter's aren't kept as they were written.
    // A phrase counts word by word, since what stands between them may not be shown.
    let words = |t: &String| -> Vec<String> {
        let words = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
        let words: Vec<String> = words.map(str::to_string).collect();
        match words.is_empty() || !t.contains(char::is_whitespace) {
            true => vec![t.split_whitespace().collect()],
            false => words,
        }
    };
    let tight: Vec<String> = terms.iter().flat_map(words).collect();
    let mut may = |texts: &mut dyn Iterator<Item = &str>| {
        low.clear();
        texts.for_each(|t| fold_tight(t, &mut low));
        tight.iter().all(|t| low.contains(t.as_str()))
    };
    for (i, n) in vault.notes.iter().enumerate() {
        let look = |number: usize, line: &str| {
            let (low, from) = fold(line);
            let found = terms.iter().all(|t| low.contains(t.as_str()));
            (found || (phrase && marked(line) && holds(&as_read(line), &terms))).then(|| Hit {
                note: i,
                line: number,
                text: snippet(line, low.find(terms[0].as_str()).map_or(0, |b| from[b])),
            })
        };
        // Only its frontmatter needs the file: the text is held as it is written. The file is opened
        // for the few notes whose fields may match, or whose lines aren't all in a field.
        let lines: usize = n.meta.iter().map(|(_, v)| 1 + v.matches('\n').count()).sum();
        let fields = || n.meta.iter().flat_map(|(k, v)| [k.as_str(), ":", v.as_str()]);
        let has = n.has_frontmatter && (lines + 2 != n.body_line || may(&mut fields()));
        // Not `std::fs`: a packaged plugin can't open a note at the top of a vault with no `docs/`.
        if let Some(text) = has.then(|| vault.read_file(&n.rel)).flatten() {
            let lines = text.lines().take(n.body_line - 1).enumerate();
            hits.extend(lines.filter_map(|(k, line)| look(k + 1, line)));
        }
        if may(&mut std::iter::once(n.body.as_str())) {
            let mut lines = n.body.lines().enumerate().peekable();
            while let Some((k, line)) = lines.next() {
                let number = n.body_line + k;
                if let Some(hit) = look(number, line) {
                    hits.push(hit);
                } else if let Some((_, next)) = lines.peek().filter(|_| wraps)
                    && runs_on(line, next)
                    && !holds(&as_read(next), &terms)
                    && holds(&format!("{} {}", as_read(line), as_read(next)), &terms)
                {
                    let both = format!("{} {}", line.trim(), next.trim());
                    hits.push(Hit {
                        note: i,
                        line: number,
                        text: snippet(&both, line.len()),
                    });
                }
            }
        }
        if hits.len() >= limit {
            hits.truncate(limit);
            break;
        }
    }
    hits
}

/// Every line, in vault order, that a regular expression matches, ignoring case unless it says
/// otherwise (`(?-i)`). With `fields`, frontmatter lines too, as they are written.
pub fn search_pattern(vault: &Vault, pattern: &str, fields: bool) -> Result<Vec<Hit>, String> {
    let re = regex::RegexBuilder::new(pattern)
        .case_insensitive(true)
        .build()
        .map_err(|e| format!("'{pattern}' isn't a regular expression: {e}"))?;
    let mut hits = Vec::new();
    for (i, n) in vault.notes.iter().enumerate() {
        let look = |(line, text): (usize, &str)| {
            re.find(text).map(|m| Hit {
                note: i,
                line,
                text: snippet(text, m.start()),
            })
        };
        if fields
            && n.has_frontmatter
            && let Some(text) = vault.read_file(&n.rel)
        {
            hits.extend((1..n.body_line).zip(text.lines()).skip(1).filter_map(look));
        }
        hits.extend((n.body_line..).zip(n.body.lines()).filter_map(look));
    }
    Ok(hits)
}

/// A line as a reader sees it: links as the words they show, and no marks for bold, italics, code
/// or highlights. For looking in, not for showing.
fn as_read(line: &str) -> String {
    let words = crate::note::plain_links(line)
        .replace("**", "")
        .replace("__", "")
        .replace("==", "");
    words.replace(['*', '`'], "").trim().to_string()
}

fn holds(text: &str, terms: &[String]) -> bool {
    let low = fold(text).0;
    terms.iter().all(|t| low.contains(t.as_str()))
}

/// Whether a line has marks that a reader doesn't see.
fn marked(line: &str) -> bool {
    line.contains(['*', '_', '`', '=']) || line.contains("[[") || line.contains("](")
}

/// Whether `next` goes on with the paragraph that `line` is in.
fn runs_on(line: &str, next: &str) -> bool {
    let next = next.trim_start();
    let starts =
        next.starts_with(['#', '>', '|']) || ["- ", "* ", "+ ", "```"].iter().any(|m| next.starts_with(m));
    !line.trim().is_empty() && !next.is_empty() && !starts && !line.starts_with('#')
}

/// Add `s` to `out` as [`fold`] writes it, without its spaces.
fn fold_tight(s: &str, out: &mut String) {
    for c in s.chars() {
        if c.is_ascii() {
            if !c.is_ascii_whitespace() && c != '\'' {
                out.push(c.to_ascii_lowercase());
            }
        } else if !c.is_whitespace() && !matches!(c, '’' | '‘' | 'ʼ') {
            out.extend(c.to_lowercase());
        }
    }
}

/// `s` lowercased without apostrophes, so "doesnt" finds "doesn't" and "larks" finds "Lark's";
/// with, for each byte of the result, the byte in `s` it came from.
pub(crate) fn fold(s: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(s.len());
    let mut from = Vec::with_capacity(s.len());
    for (b, c) in s.char_indices() {
        if matches!(c, '\'' | '’' | '‘' | 'ʼ') {
            continue;
        }
        for l in c.to_lowercase() {
            let before = out.len();
            out.push(l);
            from.extend(std::iter::repeat_n(b, out.len() - before));
        }
    }
    (out, from)
}

/// `line` trimmed and cut to about WIDTH characters, keeping byte offset `at` in view.
pub(crate) fn snippet(line: &str, at: usize) -> String {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let pos = chars.iter().position(|(b, _)| *b >= at).unwrap_or(0);
    if chars.len() <= WIDTH {
        return line.trim().to_string();
    }
    let start = pos.saturating_sub(WIDTH / 3);
    let end = (start + WIDTH).min(chars.len());
    let start = end.saturating_sub(WIDTH);
    let mut s: String = chars[start..end].iter().map(|(_, c)| c).collect();
    s = s.trim().to_string();
    if start > 0 {
        s.insert(0, '…');
    }
    if end < chars.len() {
        s.push('…');
    }
    s
}

/// A snippet as words to read rather than markdown: links show their words (`[[A|b]]` is "b"),
/// table cells are parted by " · ", and bold, italics, list marks and quote marks are dropped. For
/// showing a hit; the hit's own text stays as written, for matching.
pub fn readable(text: &str) -> String {
    let mut s = text.trim().to_string();
    // A table row: its cells, parted.
    if s.trim_start_matches('…').trim_start().starts_with('|') || s.matches('|').count() >= 2 {
        let cells: Vec<String> = split_cells(&s)
            .into_iter()
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty() && !c.chars().all(|ch| matches!(ch, '-' | ':' | '…')))
            .collect();
        if !cells.is_empty() {
            s = cells.join(" · ");
        }
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some(open) = rest.find("[[") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        match after.find("]]") {
            Some(close) => {
                let inner = &after[..close];
                let shown = inner.split_once('|').map_or(inner, |(_, b)| b);
                out.push_str(shown.split('#').next().unwrap_or(shown));
                rest = &after[close + 2..];
            }
            None => {
                out.push_str(after);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    let out = out.replace("**", "").replace("__", "");
    let t = out.trim_start();
    let t = t
        .strip_prefix("> ")
        .or_else(|| t.strip_prefix("- "))
        .or_else(|| t.strip_prefix("* "))
        .unwrap_or(t);
    t.trim().to_string()
}

/// A table row's cells. A `|` inside `[[...]]` (display text) doesn't part cells.
fn split_cells(row: &str) -> Vec<&str> {
    let mut cells = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    let b = row.as_bytes();
    let mut k = 0;
    while k < b.len() {
        if b[k..].starts_with(b"[[") {
            depth += 1;
            k += 2;
            continue;
        }
        if b[k..].starts_with(b"]]") {
            depth = depth.saturating_sub(1);
            k += 2;
            continue;
        }
        if b[k] == b'|' && depth == 0 && (k == 0 || b[k - 1] != b'\\') {
            cells.push(&row[start..k]);
            start = k + 1;
        }
        k += 1;
    }
    cells.push(&row[start..]);
    cells
}

/// A place where a note is named in plain text but not linked: an unlinked mention.
#[derive(Clone, Debug, PartialEq)]
pub struct Mention {
    pub hit: Hit,
    /// The words as written there (the note's name or one of its aliases, in that line's case).
    pub said: String,
}

/// The note's name and aliases, longest first, skipping any too short to mean anything alone.
pub(crate) fn names_of(vault: &Vault, i: usize) -> Vec<String> {
    let n = &vault.notes[i];
    let mut names = vec![n.stem.clone()];
    if let Some(a) = n.field("aliases") {
        for item in a
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .split([',', '\n'])
        {
            let item = item
                .trim()
                .trim_start_matches("- ")
                .trim()
                .trim_matches(['"', '\''])
                .trim();
            if !item.is_empty() && !names.iter().any(|x: &String| x.eq_ignore_ascii_case(item)) {
                names.push(item.to_string());
            }
        }
    }
    names.retain(|s| s.chars().count() >= 3);
    names.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    names
}

/// Every note's names (name and aliases, as [`names_of`] gives them) with their lower-case forms,
/// read once so a pass over many notes doesn't re-read them for each.
pub struct AllNames {
    names: Vec<Vec<(String, String)>>,
    /// Looks for every name at once, in a text [`at_a_glance`] made; and whose each one is.
    finder: Option<aho_corasick::AhoCorasick>,
    whose: Vec<usize>,
}

/// Where a text says one of a note's names.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Said {
    note: usize,
    from: usize,
    to: usize,
}

/// Text as names are looked for in it: small letters, one space between words. With it, where in `text`
/// the letter that each byte comes from starts.
fn at_a_glance(text: &str) -> (String, Vec<usize>) {
    let (mut out, mut at) = (String::with_capacity(text.len()), Vec::with_capacity(text.len()));
    let mut spaced = false;
    for (i, c) in text.char_indices() {
        if c.is_whitespace() {
            if !spaced {
                out.push(' ');
                at.push(i);
            }
            spaced = true;
            continue;
        }
        spaced = false;
        // A letter at a time, so that a sigma is the same one at the end of a word.
        out.extend(c.to_lowercase().map(|c| if c == 'ς' { 'σ' } else { c }));
        at.resize(out.len(), i);
    }
    (out, at)
}

/// Whether the character is part of a word, as `\w` has it.
fn in_word(c: char) -> bool {
    static WORD: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^\w$").expect("word pattern"));
    match c.is_ascii() {
        true => c.is_ascii_alphanumeric() || c == '_',
        false => c.is_alphanumeric() || WORD.is_match(c.encode_utf8(&mut [0; 4])),
    }
}

impl AllNames {
    pub fn of(vault: &Vault) -> Self {
        let names: Vec<Vec<(String, String)>> = (0..vault.notes.len())
            .map(|j| {
                names_of(vault, j)
                    .into_iter()
                    .map(|n| {
                        let low = n.to_lowercase();
                        (n, low)
                    })
                    .collect()
            })
            .collect();
        let each = names.iter().enumerate();
        let (whose, looks): (Vec<usize>, Vec<String>) = each
            .flat_map(|(i, names)| names.iter().map(move |(n, _)| (i, at_a_glance(n.trim()).0)))
            .unzip();
        AllNames {
            names,
            finder: aho_corasick::AhoCorasick::new(&looks).ok(),
            whose,
        }
    }

    /// Every place `text` says a note's name as whole words, first ones first. Names in names too: "Vel"
    /// as well as "Vel Harrow".
    fn said_in(&self, text: &str) -> Vec<Said> {
        let Some(finder) = &self.finder else {
            return Vec::new();
        };
        let (look, at) = at_a_glance(text);
        let mut out: Vec<Said> = finder
            .find_overlapping_iter(&look)
            .filter_map(|m| {
                let (from, last) = (at[m.start()], at[m.end() - 1]);
                let to = last + text[last..].chars().next().map_or(0, char::len_utf8);
                let alone = !text[..from].chars().next_back().is_some_and(in_word)
                    && !text[to..].chars().next().is_some_and(in_word);
                let note = self.whose[m.pattern().as_usize()];
                alone.then_some(Said { note, from, to })
            })
            .collect();
        out.sort_by_key(|s| (s.from, std::cmp::Reverse(s.to), s.note));
        out.dedup();
        out
    }

    /// Every name of every note.
    pub(crate) fn each(&self) -> impl Iterator<Item = &str> {
        self.names.iter().flatten().map(|(n, _)| n.as_str())
    }

    /// The places where `text` says a note's name, and which note.
    pub(crate) fn places(&self, text: &str) -> Vec<(usize, std::ops::Range<usize>)> {
        let said = self.said_in(text).into_iter();
        said.map(|s| (s.note, s.from..s.to)).collect()
    }

    /// Other notes' names and aliases that hold one of note `i`'s names as a whole word: "Vel"
    /// inside "Vel Harrow", "2026-09-21" inside "2026-09-21 Design sync". Words that say the
    /// longer name are about that note, not this one.
    pub fn longer(&self, i: usize) -> Vec<String> {
        let ours = &self.names[i];
        let mut words: Option<Vec<regex::Regex>> = None;
        let mut out: Vec<String> = Vec::new();
        for (j, theirs) in self.names.iter().enumerate() {
            if j == i {
                continue;
            }
            for (other, low) in theirs {
                // Cheap test first: most names hold none of ours at all.
                if !ours
                    .iter()
                    .any(|(_, n)| low.len() > n.len() && low.contains(n.as_str()))
                {
                    continue;
                }
                let words = words.get_or_insert_with(|| {
                    ours.iter()
                        .filter_map(|(n, _)| regex::Regex::new(&format!("(?i){}", whole(n))).ok())
                        .collect()
                });
                if words.iter().any(|w| w.is_match(other))
                    && !ours.iter().any(|(_, n)| n == low)
                    && !out.iter().any(|o| o.eq_ignore_ascii_case(other))
                {
                    out.push(other.clone());
                }
            }
        }
        out.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
        out
    }
}

/// Other notes' names and aliases that hold one of note `i`'s names as a whole word (see
/// [`AllNames::longer`]).
pub fn longer_names(vault: &Vault, i: usize) -> Vec<String> {
    AllNames::of(vault).longer(i)
}

/// A pattern for `name` as a whole word, in any case. One that ends in a mark ("Rook (elder)",
/// "C++") ends there: a letter may not follow on, but neither must one have come before the mark.
fn whole(name: &str) -> String {
    let edge = |c: Option<char>| match c {
        Some(c) if c.is_alphanumeric() || c == '_' => r"\b",
        _ => r"\B",
    };
    let (first, last) = (edge(name.chars().next()), edge(name.chars().last()));
    // Its words may stand on two lines.
    let words: Vec<String> = name.split_whitespace().map(regex::escape).collect();
    format!("{first}{}{last}", words.join(r"\s+"))
}

/// A pattern for any of `names` as whole words, or None when there are none.
fn any_of(names: &[String]) -> Option<regex::Regex> {
    if names.is_empty() {
        return None;
    }
    let alts: Vec<String> = names.iter().map(|n| whole(n)).collect();
    regex::Regex::new(&format!("(?i)(?:{})", alts.join("|"))).ok()
}

/// What stands for each byte of a blanked piece. Not a space: `Lark's [[inn]] Rest` doesn't say Lark's Rest.
const GONE: &str = "\u{1}";

/// `s` with every match of `re` (when there is one) blanked, so positions stay put.
fn blank<'a>(re: Option<&regex::Regex>, s: &'a str) -> std::borrow::Cow<'a, str> {
    match re {
        Some(re) => re.replace_all(s, |c: &regex::Captures| GONE.repeat(c[0].len())),
        None => std::borrow::Cow::Borrowed(s),
    }
}

/// Every line of another note's body that names note `i` (or an alias) as a whole word outside any
/// link. One per line; stops after `limit`.
pub fn unlinked_mentions(vault: &Vault, i: usize, limit: usize) -> Vec<Mention> {
    unlinked_mentions_in(vault, &AllNames::of(vault), i, limit)
}

/// `body` with the lines of its code blocks blanked, in a quote or not. A link there would only spoil the
/// code.
fn without_fences(body: &str) -> std::borrow::Cow<'_, str> {
    if !body.contains("```") && !body.contains("~~~") {
        return body.into();
    }
    let mut out = String::with_capacity(body.len());
    let mut fence: Option<&str> = None;
    for line in body.split_inclusive('\n') {
        let inner = crate::visibility::unquote(line).1.trim_start();
        let opens = inner.starts_with("```") || inner.starts_with("~~~");
        if fence.is_none() && !opens {
            out.push_str(line);
            continue;
        }
        fence = match fence {
            Some(f) => Some(f).filter(|f| !inner.starts_with(f)),
            None => Some(&inner[..3]),
        };
        let text = line.trim_end_matches('\n');
        out.push_str(&GONE.repeat(text.len()));
        out.push_str(&line[text.len()..]);
    }
    out.into()
}

/// A body with its links and code blocks blanked, every byte left standing where it was.
pub(crate) fn plain(body: &str) -> String {
    static LINKS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"!?\[\[[^\]]*\]\]|\[[^\]]*\]\([^)]*\)").expect("link pattern")
    });
    blank(Some(&LINKS), &without_fences(body)).into_owned()
}

/// Where a text is about note `i` in so many words, going by what it says ([`AllNames::said_in`]): not
/// where it says a longer name of another note, one that holds `i`'s ("Vel" in "Vel Harrow").
fn about(said: &[Said], i: usize) -> Vec<(usize, usize)> {
    let mine: Vec<&Said> = said.iter().filter(|s| s.note == i).collect();
    // No name is longer than this many bytes further on.
    let longest = said.iter().map(|s| s.to - s.from).max().unwrap_or(0);
    let mut others: Vec<&Said> = Vec::new();
    for m in &mine {
        let near = said.partition_point(|s| s.from + longest < m.to);
        let holds = |s: &&Said| s.to >= m.to && s.to - s.from > m.to - m.from;
        let near = said[near..].iter().take_while(|s| s.from <= m.from);
        others.extend(
            near.filter(|s| s.note != i)
                .filter(holds)
                .filter(|s| !mine.iter().any(|m| (m.from, m.to) == (s.from, s.to))),
        );
    }
    // First come, and of those the longest: the rest of a sentence isn't cut twice.
    others.sort_by_key(|s| (s.from, std::cmp::Reverse(s.to)));
    let mut taken = 0;
    others.retain(|s| {
        let free = s.from >= taken;
        taken = if free { s.to } else { taken };
        free
    });
    let mut out: Vec<(usize, usize)> = Vec::new();
    for m in mine {
        let cut = others.iter().any(|o| o.from < m.to && m.from < o.to);
        if !cut && out.last().is_none_or(|last| m.from >= last.1) {
            out.push((m.from, m.to));
        }
    }
    out
}

/// As [`unlinked_mentions`], with every note's names read once beforehand ([`AllNames::of`]).
pub fn unlinked_mentions_in(vault: &Vault, all: &AllNames, i: usize, limit: usize) -> Vec<Mention> {
    let Some(re) = any_of(&names_of(vault, i)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (j, n) in vault.notes.iter().enumerate() {
        // Most notes never say the name.
        if j == i || !re.is_match(&n.body) {
            continue;
        }
        let said = all.said_in(&plain(&n.body));
        out.extend(mentions_at(vault, j, &about(&said, i)));
        if out.len() >= limit {
            out.truncate(limit);
            break;
        }
    }
    out
}

/// The [`unlinked_mentions`] of every note, in the notes' order. Each text is read once for all the names,
/// so a big vault takes a second or two and not minutes.
pub fn all_unlinked_mentions(vault: &Vault) -> Vec<Vec<Mention>> {
    let all = AllNames::of(vault);
    let mut out: Vec<Vec<Mention>> = vec![Vec::new(); vault.notes.len()];
    for (j, n) in vault.notes.iter().enumerate() {
        let said = all.said_in(&plain(&n.body));
        let named: std::collections::BTreeSet<usize> = said.iter().map(|s| s.note).collect();
        for i in named.into_iter().filter(|&i| i != j) {
            out[i].extend(mentions_at(vault, j, &about(&said, i)));
        }
    }
    out
}

/// The mentions at these places in the body of note `j`, one a line.
pub(crate) fn mentions_at(vault: &Vault, j: usize, places: &[(usize, usize)]) -> Vec<Mention> {
    let n = &vault.notes[j];
    let mut out = Vec::new();
    if places.is_empty() {
        return out;
    }
    let heads = crate::note::headings(&n.body);
    let mut last = usize::MAX;
    let mut lines = n.body.split('\n').enumerate().peekable();
    let mut start = 0; // of the line `lines` is at
    for &(from, to) in places {
        while let Some((_, l)) = lines.peek()
            && start + l.len() < from
        {
            start += l.len() + 1;
            lines.next();
        }
        let Some(&(k, line)) = lines.peek() else { break };
        // A blank line, or a heading, ends what a name can run on over.
        let said = &n.body[from..to];
        let broken = said.split('\n').skip(1).any(|l| l.trim().is_empty());
        let heading = line.trim_start().starts_with('#') || heads.iter().any(|h| h.has(k));
        if k != last && !heading && !broken {
            last = k;
            out.push(Mention {
                hit: Hit {
                    note: j,
                    line: n.body_line + k,
                    text: snippet(line, from - start),
                },
                said: said.split_whitespace().collect::<Vec<_>>().join(" "),
            });
        }
    }
    out
}

/// `line` with its first unlinked `said` made into a link to `target` (`[[target]]`, or
/// `[[target|said]]` when the words differ from the name). None if it isn't there any more.
pub fn link_in_line(line: &str, said: &str, target: &str) -> Option<String> {
    link_in_line_except(line, said, target, &[])
}

/// As [`link_in_line`], skipping `said` where it is part of one of the `longer` names (from
/// [`longer_names`]).
pub fn link_in_line_except(line: &str, said: &str, target: &str, longer: &[String]) -> Option<String> {
    let links = regex::Regex::new(r"!?\[\[[^\]]*\]\]|\[[^\]]*\]\([^)]*\)").expect("link pattern");
    let plain = links.replace_all(line, |c: &regex::Captures| GONE.repeat(c[0].len()));
    let longer = any_of(longer);
    let plain = blank(longer.as_ref(), &plain);
    let re = regex::Regex::new(&whole(said)).ok()?;
    let m = re.find(&plain)?;
    let link = if said == target {
        format!("[[{target}]]")
    } else if line.trim_start().starts_with('|') {
        // Inside a table row the display bar has to be escaped.
        format!("[[{target}\\|{said}]]")
    } else {
        format!("[[{target}|{said}]]")
    };
    Some(format!("{}{link}{}", &line[..m.start()], &line[m.end()..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_broken_over_two_lines_is_found_and_linked() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("Old Mill.md"), "").unwrap();
        let text = "By the Old\nMill they met.\n\nThe Old\n\nMill.\n";
        std::fs::write(d.path().join("Two.md"), text).unwrap();
        let v = Vault::open(d.path()).unwrap();
        let found = unlinked_mentions(&v, v.index_of("Old Mill.md").unwrap(), 9);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].hit.line, found[0].said.as_str()), (1, "Old Mill"));
        let mut ops = crate::ops::Ops::new(&v, None, "2026-01-01");
        ops.link_mention("Two", 1, "Old Mill", "Old Mill").unwrap();
        assert_eq!(
            ops.text("Two.md").unwrap(),
            text.replacen("Old\nMill", "[[Old Mill]]", 1)
        );
    }

    /// A packaged plugin in a vault with no `docs/` has no file for a note at the top, only
    /// Lorewright to ask. The text is at hand either way.
    #[test]
    fn a_note_with_no_file_here_is_searched_too() {
        let gone = std::env::temp_dir().join("lorewright-search-no-such-folder");
        let text = "---\nrole: opponent\n---\nShe waits.\n";
        let note = |rel: &str| crate::note::Note::parse(rel.into(), text);
        let mut v = Vault::assemble(
            gone.clone(),
            gone,
            vec![note("One.md"), note("sub/Two.md")],
            vec![],
        );
        assert!(search(&v, "opponent", 10).is_empty());
        assert_eq!(search(&v, "waits", 10).len(), 2);
        v.or_read_from(|_| Some("---\nrole: opponent\n---\nShe waits.\n".into()));
        let hits = search(&v, "role: opponent", 10);
        assert_eq!(hits.iter().map(|h| h.line).collect::<Vec<_>>(), [2, 2]);
    }

    /// What frontmatter holds that isn't a field's is still in the file, so it is found.
    #[test]
    fn lines_beside_the_fields_are_searched() {
        let root = std::env::temp_dir().join(format!("lw-search-beside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        let text =
            "---\n# kept by the reeve\nsize:   town\nsize: hamlet\ntags:\n  - salt road\n---\n\nText.\n";
        std::fs::write(root.join("docs/A.md"), text).unwrap();
        std::fs::write(root.join("docs/B.md"), text.replace('\n', "\r\n")).unwrap();
        let v = Vault::open(&root).unwrap();
        let lines = |q: &str| search(&v, q, 10).iter().map(|h| h.line).collect::<Vec<_>>();
        assert_eq!(lines("reeve"), [2, 2]);
        assert_eq!(
            lines("\"size:   town\""),
            [3, 3],
            "a value that a later line replaced"
        );
        assert_eq!(lines("\"- salt road\""), [6, 6]);
        assert_eq!(lines("text"), [9, 9]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn link_in_line_skips_links_and_escapes_tables() {
        assert_eq!(
            link_in_line(
                "see [[Lark's Rest]] and Lark's Rest",
                "Lark's Rest",
                "Lark's Rest"
            )
            .as_deref(),
            Some("see [[Lark's Rest]] and [[Lark's Rest]]")
        );
        assert_eq!(
            link_in_line("| Old Lark | x |", "Old Lark", "Ulbert").as_deref(),
            Some("| [[Ulbert\\|Old Lark]] | x |")
        );
        assert_eq!(link_in_line("[[Vellow]] only", "Vellow", "Vellow"), None);
    }

    #[test]
    fn a_name_that_ends_in_a_mark_is_found() {
        let mut v = Vault::empty();
        v.put_many([
            ("Rook (elder).md", Some("A bird.\n")),
            ("C++.md", Some("A language.\n")),
            (
                "One.md",
                Some("We saw Rook (elder) today, and he wrote C++, he said.\n"),
            ),
            ("Two.md", Some("Rook the elder. C+ and Rook (elder)ly.\n")),
        ]);
        for name in ["Rook (elder)", "C++"] {
            let i = v.index_of(&format!("{name}.md")).unwrap();
            let said = unlinked_mentions(&v, i, 10);
            assert_eq!(said.len(), 1, "{name}");
            assert_eq!(
                (said[0].said.as_str(), said[0].hit.note),
                (name, v.index_of("One.md").unwrap())
            );
        }
        let line = "We saw Rook (elder) today.";
        assert_eq!(
            link_in_line(line, "Rook (elder)", "Rook (elder)").as_deref(),
            Some("We saw [[Rook (elder)]] today.")
        );
    }

    #[test]
    fn mentions_give_the_line_of_the_file() {
        // In memory alone: nothing is read from the disk.
        let mut v = Vault::empty();
        let with = "---\ntitle: Edda\n---\n# Edda\n\n[[Edda]] and Edda left.\n";
        v.put_many([
            ("Edda.md", Some("Text.\n")),
            ("With.md", Some(with)),
            ("Without.md", Some("Saw Edda.\n")),
            ("Empty.md", Some("---\n---\nEdda.\n")),
        ]);
        let said = unlinked_mentions(&v, v.index_of("Edda.md").unwrap(), 10);
        let at: Vec<_> = said
            .iter()
            .map(|m| (v.notes[m.hit.note].stem.as_str(), m.hit.line))
            .collect();
        assert_eq!(at, [("With", 6), ("Without", 1), ("Empty", 3)]);
        assert_eq!(with.lines().nth(5), Some("[[Edda]] and Edda left."));
    }

    #[test]
    fn apostrophes_dont_count() {
        assert_eq!(fold("Lark’s Rest").0, "larks rest");
        let (f, from) = fold("Marlin's DOESN'T");
        assert_eq!(f, "marlins doesnt");
        assert_eq!(from[f.find("doesnt").unwrap()], "Marlin's ".len());
        assert_eq!(terms("doesn't \"Lark's Rest\""), vec!["doesnt", "larks rest"]);
    }

    #[test]
    fn terms_keep_quoted_phrases() {
        assert_eq!(
            terms(r#"Lark "aspen plains"  gate"#),
            vec!["lark", "aspen plains", "gate"]
        );
        assert_eq!(terms("  "), Vec::<String>::new());
    }

    #[test]
    fn a_pattern_finds_lines() {
        let mut v = Vault::empty();
        v.put_many([("A.md", Some("Built in 1204.\nBuilt later.\nMill 12\n"))]);
        let lines = |p: &str| -> Vec<usize> {
            let hits = search_pattern(&v, p, true).unwrap();
            hits.iter().map(|h| h.line).collect()
        };
        assert_eq!(lines(r"\b\d{4}\b"), [1]);
        assert_eq!(lines("^built|12$"), [1, 2, 3]);
        assert_eq!(lines("(?-i)^built"), Vec::<usize>::new());
        assert!(
            search_pattern(&v, "(", true)
                .unwrap_err()
                .starts_with("'(' isn't")
        );
    }

    #[test]
    fn a_phrase_is_found_as_it_is_read() {
        let mut v = Vault::empty();
        v.put_many([
            ("A.md", Some("The iron gate is shut.\n")),
            ("B.md", Some("The **iron** gate is *shut*.\n")),
            (
                "C.md",
                Some("---\nsize: 1\n---\nNorth of the iron\ngate is shut ground.\n"),
            ),
            ("D.md", Some("The [[Mill|iron]] [gate](Gate.md) is `shut`.\n")),
            ("E.md", Some("The gate is iron and is shut.\n")),
            (
                "F.md",
                Some("Made of iron\n\ngate is shut\n- iron\n- gate is shut\n"),
            ),
        ]);
        let found = |q: &str| -> Vec<(char, usize)> {
            let name = |h: &Hit| v.notes[h.note].stem.chars().next().unwrap();
            search(&v, q, 100).iter().map(|h| (name(h), h.line)).collect()
        };
        assert_eq!(
            found("\"iron gate is shut\""),
            [('A', 1), ('B', 1), ('C', 4), ('D', 1)]
        );
        assert_eq!(
            found("\"iron gate\" shut"),
            [('A', 1), ('B', 1), ('D', 1)],
            "lines, when it isn't all"
        );
        assert_eq!(
            search(&v, "\"iron gate is shut\"", 100)[2].text,
            "North of the iron gate is shut ground."
        );
    }

    #[test]
    fn finds_lines_with_every_word() {
        let root = std::env::temp_dir().join(format!("lw-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(
            root.join("docs/A.md"),
            "---\nprovince: \"[[Aspen Plains]]\"\n---\n# A\nThe old gate of the Aspen Plains.\n",
        )
        .unwrap();
        std::fs::write(root.join("docs/B.md"), "# B\nA gate.\n").unwrap();
        let v = Vault::open(&root).unwrap();
        let a = v.index_of("A.md").unwrap();
        let hits = search(&v, "aspen gate", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].note, hits[0].line), (a, 5));
        let hits = search(&v, "province: aspen", 10);
        assert_eq!((hits[0].note, hits[0].line), (a, 2));
        assert_eq!(search(&v, "gate", 1).len(), 1);
        let long = format!("{} needle {}", "x".repeat(300), "y".repeat(300));
        let s = snippet(&long, 301);
        assert!(
            s.contains("needle") && s.starts_with('…') && s.ends_with('…'),
            "{s}"
        );
    }

    #[test]
    fn readable_snippets() {
        assert_eq!(readable("| [[Marlow]] | ✓ | | ✓ |"), "Marlow · ✓ · ✓");
        assert_eq!(readable("|---|:--:|"), "|---|:--:|");
        assert_eq!(
            readable("- **Founded** by [[Ulbert - Second Son|Ulbert]] of [[Pelmoor#Past]]"),
            "Founded by Ulbert of Pelmoor"
        );
        assert_eq!(readable("> said [[A]]"), "said A");
        assert_eq!(readable("plain words"), "plain words");
    }

    #[test]
    fn unlinked_mentions_skip_links_and_headings() {
        let root = std::env::temp_dir().join(format!("lw-mentions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(
            root.join("docs/Lark's Rest.md"),
            "---\naliases: [The Den City]\n---\n# Lark's Rest\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/B.md"),
            "---\nprovince: Lark's Rest\n---\n# Lark's Rest roads\nThe road to [[Lark's Rest]] is long.\nTraders reach lark's rest by noon.\nSome call it the den city.\nLark's [[inn]] Rest. Lark's\n```\n```\nRest\n> ```mermaid\n> A[Lark's Rest]\n> ```\n",
        )
        .unwrap();
        let v = Vault::open(&root).unwrap();
        let a = v.index_of("Lark's Rest.md").unwrap();
        let m = unlinked_mentions(&v, a, 10);
        let lines: Vec<usize> = m.iter().map(|m| m.hit.line).collect();
        assert_eq!(lines, vec![6, 7]);
        assert_eq!(m[0].said, "lark's rest");
        assert_eq!(
            link_in_line("Traders reach lark's rest by noon.", "lark's rest", "Lark's Rest").as_deref(),
            Some("Traders reach [[Lark's Rest|lark's rest]] by noon.")
        );
        assert_eq!(
            link_in_line("See [[Lark's Rest]].", "Lark's Rest", "Lark's Rest"),
            None
        );
    }

    #[test]
    fn reading_every_text_first_finds_the_same_mentions() {
        let d = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("Vel", "---\naliases:\n  - \n---\nVel Harrow knows.\n"),
            (
                "Vel Harrow",
                "---\naliases: [Old Harrow]\n---\nOld\nHarrow, and VEL.\n",
            ),
            ("Οδός", "`Vel` and [[Vel]] on the ΟΔΌΣ, past old  harrow.\n"),
            (
                "Rook (elder)",
                "```\nVel\n```\n> Vel. A rook (elder) too, Vels.\n",
            ),
            ("Inn", "Vel Harrow and Vel's inn; an οδόσ. Rook (elder)\n"),
        ] {
            std::fs::write(d.path().join(format!("{name}.md")), text).unwrap();
        }
        let v = Vault::open(d.path()).unwrap();
        let (names, every) = (AllNames::of(&v), all_unlinked_mentions(&v));
        let mut found = 0;
        for i in 0..v.notes.len() {
            let told = |list: &[Mention]| -> Vec<(usize, usize, String)> {
                (list.iter().map(|m| (m.hit.note, m.hit.line, m.said.clone()))).collect()
            };
            let alone = unlinked_mentions_in(&v, &names, i, usize::MAX);
            assert_eq!(told(&alone), told(&every[i]), "{}", v.notes[i].stem);
            found += alone.len();
        }
        assert!(found >= 8, "{found}");
    }

    #[test]
    fn a_name_inside_a_longer_name_is_not_a_mention() {
        let root = std::env::temp_dir().join(format!("lw-longer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/Vel.md"), "# Vel\n").unwrap();
        std::fs::write(
            root.join("docs/Vel Harrow.md"),
            "---\naliases: [Old Harrow]\n---\n# Vel Harrow\nVel Harrow is a town.\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/B.md"),
            "# B\nThe road to Vel Harrow is long.\nPast vel harrow, then Vel itself.\nOld Harrow says nothing.\n",
        )
        .unwrap();
        let v = Vault::open(&root).unwrap();
        let vel = v.index_of("Vel.md").unwrap();
        assert_eq!(longer_names(&v, vel), vec!["Vel Harrow".to_string()]);
        let m = unlinked_mentions(&v, vel, 10);
        let at: Vec<(String, usize)> = m
            .iter()
            .map(|m| (v.notes[m.hit.note].stem.clone(), m.hit.line))
            .collect();
        assert_eq!(at, vec![("B".to_string(), 3)]);
        assert_eq!(m[0].said, "Vel");
        assert_eq!(
            link_in_line_except(
                "Past vel harrow, then Vel itself.",
                "Vel",
                "Vel",
                &longer_names(&v, vel)
            )
            .as_deref(),
            Some("Past vel harrow, then [[Vel]] itself.")
        );
        // The longer note still finds its own mentions, by name and by alias.
        let harrow = v.index_of("Vel Harrow.md").unwrap();
        let lines: Vec<usize> = unlinked_mentions(&v, harrow, 10)
            .iter()
            .map(|m| m.hit.line)
            .collect();
        assert_eq!(lines, vec![2, 3, 4]);
    }
}
