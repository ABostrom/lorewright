//! A note's Markdown cut into the pieces Live mode draws one by one: each heading, paragraph, list
//! item, table, quote and code block. Kept free of UI types so it can be tested.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The frontmatter, `---` lines and all.
    Fields,
    Heading(u8),
    /// One list item, without the items nested in it, and how deep it is nested.
    Item(usize),
    /// `%% ... %%` and nothing else.
    Comment,
    /// Anything else: a paragraph, a quote or callout, a table, code, a rule.
    Text,
}

/// Whole lines of a note that are drawn together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub lines: Range<usize>,
    /// The same lines as bytes, without the last line break.
    pub bytes: Range<usize>,
    pub kind: Kind,
}

/// `text` as blocks, in order. Blank lines between blocks belong to none.
pub fn split(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for l in &lines {
        starts.push(at);
        at += l.len() + 1;
    }
    let mut out = Vec::new();
    // How far each open list level is indented, outermost first.
    let mut levels: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].trim().is_empty() {
            i += 1;
            continue;
        }
        let (kind, end) = block_at(&lines, i, &mut levels);
        if !matches!(kind, Kind::Item(_)) {
            levels.clear();
        }
        out.push(Block {
            lines: i..end,
            bytes: starts[i]..starts[end - 1] + lines[end - 1].len(),
            kind,
        });
        i = end;
    }
    out
}

/// The block that starts on line `i`, which isn't blank, and the line after it.
fn block_at(lines: &[&str], i: usize, levels: &mut Vec<usize>) -> (Kind, usize) {
    let line = lines[i];
    if i == 0
        && line.trim_end() == "---"
        && let Some(end) = lines[1..].iter().position(|l| l.trim_end() == "---")
    {
        return (Kind::Fields, end + 2);
    }
    if line.trim_start().starts_with("%%") {
        let end = comment_end(lines, i);
        let whole = lines[end - 1].trim_end();
        let alone = whole.ends_with("%%") && (end > i + 1 || line.matches("%%").count() == 2);
        return (if alone { Kind::Comment } else { Kind::Text }, end);
    }
    if let Some(indent) = item_indent(line) {
        // Out to the level this item sits at, then one deeper if it's further in.
        while levels.last().is_some_and(|&l| indent < l) {
            levels.pop();
        }
        if levels.last().is_none_or(|&l| indent > l + 1) {
            levels.push(indent);
        }
        return (Kind::Item(levels.len() - 1), item_end(lines, i, indent));
    }
    if let Some(level) = heading_level(line) {
        return (Kind::Heading(level), i + 1);
    }
    if fence(line).is_some() {
        return (Kind::Text, fence_end(lines, i));
    }
    if is_rule(line) {
        return (Kind::Text, i + 1);
    }
    let quoted = is_quote(line);
    let mut end = formula_end(lines, i).unwrap_or_else(|| comment_end(lines, i));
    while end < lines.len() && !lines[end].trim().is_empty() {
        let l = lines[end];
        // `---` under a paragraph makes it a heading, so it stays with it.
        let starts_another = heading_level(l).is_some()
            || fence(l).is_some()
            || is_quote(l) != quoted
            || l.trim_start().starts_with("%%")
            || !quoted && lorewright_core::footnotes::is_written(l)
            || item_indent(l).is_some() && !quoted;
        if starts_another {
            break;
        }
        end = formula_end(lines, end).unwrap_or_else(|| comment_end(lines, end));
    }
    (Kind::Text, end)
}

/// The line after the `$$` formula left open on line `i`, whose lines may look like list items
/// (`- b`).
fn formula_end(lines: &[&str], i: usize) -> Option<usize> {
    let odd = |l: &str| !l.matches("$$").count().is_multiple_of(2);
    let mut rest = lines[i + 1..].iter().take_while(|l| !l.trim().is_empty());
    odd(lines[i])
        .then(|| rest.position(|l| odd(l)))?
        .map(|n| i + n + 2)
}

/// The line after `i`, or after the end of the `%%` comment left open on it.
fn comment_end(lines: &[&str], i: usize) -> usize {
    if lines[i].matches("%%").count().is_multiple_of(2) {
        return i + 1;
    }
    match lines[i + 1..].iter().position(|l| l.contains("%%")) {
        Some(n) => i + n + 2,
        None => i + 1,
    }
}

/// Where the list item on line `i` ends: before the next item, or text that isn't indented past it.
fn item_end(lines: &[&str], i: usize, indent: usize) -> usize {
    let mut end = formula_end(lines, i).unwrap_or(i + 1);
    let mut j = end;
    let mut after_blank = false;
    while j < lines.len() {
        let l = lines[j];
        if l.trim().is_empty() {
            after_blank = true;
            j += 1;
            continue;
        }
        let further = indent_of(l) > indent;
        if item_indent(l).is_some() || (after_blank && !further) {
            break;
        }
        if !further && (heading_level(l).is_some() || fence(l).is_some() || is_quote(l) || is_rule(l)) {
            break;
        }
        j = if fence(l).is_some() {
            fence_end(lines, j)
        } else {
            formula_end(lines, j).unwrap_or(j + 1)
        };
        end = j;
        after_blank = false;
    }
    end
}

/// Columns before the first character (a tab goes to the next fourth).
pub fn indent_of(line: &str) -> usize {
    let mut n = 0;
    for c in line.chars() {
        match c {
            ' ' => n += 1,
            '\t' => n += 4 - n % 4,
            _ => break,
        }
    }
    n
}

/// How far a list item is indented, if the line starts one.
fn item_indent(line: &str) -> Option<usize> {
    let t = line.trim_start();
    let after = match t.strip_prefix(['-', '*', '+']) {
        Some(rest) => rest,
        None => {
            let digits = t.chars().take_while(char::is_ascii_digit).count();
            if !(1..=9).contains(&digits) {
                return None;
            }
            t[digits..].strip_prefix(['.', ')'])?
        }
    };
    ((after.is_empty() || after.starts_with([' ', '\t'])) && !is_rule(line)).then(|| indent_of(line))
}

pub fn heading_level(line: &str) -> Option<u8> {
    let t = line.trim_start();
    let level = t.chars().take_while(|&c| c == '#').count();
    let after = &t[level..];
    ((1..=6).contains(&level) && indent_of(line) < 4 && (after.is_empty() || after.starts_with([' ', '\t'])))
        .then_some(level as u8)
}

fn is_quote(line: &str) -> bool {
    line.trim_start().starts_with('>')
}

fn is_rule(line: &str) -> bool {
    let t: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    t.len() >= 3 && ['-', '*', '_'].iter().any(|&m| t.chars().all(|c| c == m))
}

/// The marks that open a code block on this line.
fn fence(line: &str) -> Option<&str> {
    let t = line.trim_start();
    let mark = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let n = t.chars().take_while(|&c| c == mark).count();
    (n >= 3 && !(mark == '`' && t[n..].contains('`'))).then(|| &t[..n])
}

fn fence_end(lines: &[&str], i: usize) -> usize {
    let open = fence(lines[i]).unwrap_or("```");
    let mark = open.chars().next().unwrap_or('`');
    lines[i + 1..]
        .iter()
        .position(|l| {
            let t = l.trim();
            t.starts_with(open) && t.chars().all(|c| c == mark)
        })
        .map_or(lines.len(), |n| i + n + 2)
}

/// `text` with the indent of its first line taken off every line, so that a nested list item
/// stands on its own.
pub fn dedent(text: &str) -> String {
    let indent = indent_of(text.lines().next().unwrap_or(""));
    if indent == 0 {
        return text.to_string();
    }
    text.split('\n')
        .map(|l| {
            let mut left = indent;
            l.trim_start_matches(|c| {
                let width = if c == '\t' { 4 } else { 1 };
                let take = (c == ' ' || c == '\t') && left > 0;
                left = left.saturating_sub(width);
                take
            })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Byte `at` of [`dedent`]ed `text`, as a byte of `text` itself.
pub fn indented(text: &str, at: usize) -> usize {
    let own = dedent(text);
    let (mut from, mut to) = (0, 0);
    for (line, short) in text.split('\n').zip(own.split('\n')) {
        if at <= from + short.len() {
            return to + line.len() - short.len() + (at - from);
        }
        from += short.len() + 1;
        to += line.len() + 1;
    }
    text.len()
}

/// The place in `source` that a reader sees at byte `at` of `drawn`, the Markdown made from it.
/// The two differ in links, comments and what plugins drew, so go by the words round the place.
pub fn place_in(source: &str, drawn: &str, at: usize) -> usize {
    let at = floor(drawn, at.min(drawn.len()));
    if source == drawn {
        return at;
    }
    // On a footnote's raised number, which the source has only as a label: beside it instead.
    let rest = drawn[at..].split('\n').next().unwrap_or_default();
    if rest.starts_with("](#fn-")
        && let Some(number) = drawn[..at].rfind("<sup>")
    {
        if rest.find("</sup>").map(|n| n + "</sup>".len()) != Some(rest.len()) {
            return place_in(source, drawn, number);
        }
        // The end of the line, which is as far from the last in both.
        let lines = drawn[at..].matches('\n').count();
        let mut ends = source.rmatch_indices('\n').map(|(n, _)| n);
        return match lines {
            0 => source.len(),
            n => ends.nth(n - 1).unwrap_or(source.len()),
        };
    }
    let guess = if drawn.is_empty() {
        0
    } else {
        (at as f64 * source.len() as f64 / drawn.len() as f64) as usize
    };
    let plain = |c: char| !"[]()*_`~=|<>#\\\n".contains(c);
    let before: usize = drawn[..at]
        .chars()
        .rev()
        .take(24)
        .take_while(|&c| plain(c))
        .map(char::len_utf8)
        .sum();
    let after: usize = drawn[at..]
        .chars()
        .take(24)
        .take_while(|&c| plain(c))
        .map(char::len_utf8)
        .sum();
    let words = &drawn[at - before..at + after];
    if words.trim().is_empty() {
        return floor(source, guess.min(source.len()));
    }
    source
        .match_indices(words)
        .map(|(m, _)| m + before)
        .min_by_key(|m| m.abs_diff(guess))
        .unwrap_or_else(|| floor(source, guess.min(source.len())))
}

/// `at`, or the start of the character it is inside.
fn floor(text: &str, mut at: usize) -> usize {
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// How a stretch of Markdown should look where it is being typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Bold,
    Italic,
    Struck,
    Highlighted,
    Code,
    /// A heading's words, except links, which keep their own colour.
    Title,
    /// The marks themselves, and link brackets: there, but faint.
    Mark,
}

/// What bold, italic and the rest cover in `text`, one block of a note, and the marks round them.
pub fn styles(text: &str) -> Vec<(Range<usize>, Style)> {
    use std::sync::LazyLock;

    use regex::Regex;
    // Code first: nothing inside it counts. Longer marks come before shorter ones.
    static SPANS: LazyLock<Vec<(Regex, usize, &'static [Style])>> = LazyLock::new(|| {
        let r = |s: &str| Regex::new(s).unwrap();
        vec![
            (r(r"`([^`\n]+)`"), 1, &[Style::Code]),
            (
                r(r"\*\*\*(\S(?:[^*\n]*[^*\s])?)\*\*\*"),
                3,
                &[Style::Bold, Style::Italic],
            ),
            (r(r"\*\*(\S(?:.*?\S)??)\*\*"), 2, &[Style::Bold]),
            (r(r"\b__(\S(?:.*?\S)??)__\b"), 2, &[Style::Bold]),
            (r(r"~~(\S(?:.*?\S)??)~~"), 2, &[Style::Struck]),
            (r(r"==(\S(?:.*?\S)??)=="), 2, &[Style::Highlighted]),
            (r(r"\*([^*\s](?:[^*\n]*[^*\s])?)\*"), 1, &[Style::Italic]),
            (r(r"\b_([^_\s](?:[^_\n]*[^_\s])?)_\b"), 1, &[Style::Italic]),
        ]
    });
    static HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s{0,3}#{1,6}[ \t]").unwrap());
    static LINK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(!?\[\[)(?:[^\[\]|\n]*\|)?[^\[\]\n]*(\]\])").unwrap());
    let mut out = Vec::new();
    if text.trim_start().starts_with("```") || text.trim_start().starts_with("~~~") {
        return out;
    }
    let mut taken: Vec<Range<usize>> = Vec::new();
    let free =
        |taken: &[Range<usize>], r: &Range<usize>| !taken.iter().any(|t| t.start < r.end && r.start < t.end);
    for (re, n, looks) in SPANS.iter() {
        for c in re.captures_iter(text) {
            let (all, inner) = (c.get(0).unwrap().range(), c.get(1).unwrap().range());
            let marks = [all.start..all.start + n, all.end - n..all.end];
            if !marks.iter().all(|m| free(&taken, m)) {
                continue;
            }
            out.extend(looks.iter().map(|&s| (inner.clone(), s)));
            if looks == &[Style::Code] {
                taken.push(all);
                out.extend(marks.map(|m| (m, Style::Mark)));
            } else {
                taken.extend(marks.clone());
                out.extend(marks.map(|m| (m, Style::Mark)));
            }
        }
    }
    if let Some(m) = HEAD.find(text) {
        let mut at = m.end();
        for l in LINK.find_iter(text) {
            out.push((at..l.start(), Style::Title));
            at = l.end();
        }
        out.push((at..text.len(), Style::Title));
        out.retain(|(r, _)| !r.is_empty());
    }
    let heads = HEAD.find_iter(text).map(|m| m.range());
    let links = LINK
        .captures_iter(text)
        .flat_map(|c| [c.get(1).unwrap().range(), c.get(2).unwrap().range()]);
    for r in heads.chain(links) {
        if free(&taken, &r) {
            out.push((r, Style::Mark));
        }
    }
    out.sort_by_key(|(r, _)| (r.start, r.end));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(text: &str) -> Vec<(Kind, &str)> {
        split(text)
            .into_iter()
            .map(|b| (b.kind, &text[b.bytes]))
            .collect()
    }

    #[test]
    fn a_note_in_blocks() {
        let text = "---\nstatus: draft\n---\n# Ash\nA city.\nOf salt.\n\n> [!info] Old\n> news\n## Trade\n| a | b |\n|---|---|\n| 1 | 2 |\n\n---\n```dice\n\nd4\n```\nend";
        assert_eq!(
            cut(text),
            vec![
                (Kind::Fields, "---\nstatus: draft\n---"),
                (Kind::Heading(1), "# Ash"),
                (Kind::Text, "A city.\nOf salt."),
                (Kind::Text, "> [!info] Old\n> news"),
                (Kind::Heading(2), "## Trade"),
                (Kind::Text, "| a | b |\n|---|---|\n| 1 | 2 |"),
                (Kind::Text, "---"),
                (Kind::Text, "```dice\n\nd4\n```"),
                (Kind::Text, "end"),
            ]
        );
    }

    #[test]
    fn list_items_stand_alone() {
        let text =
            "- one\n  more of one\n    - deep\n\t- also deep\n- two\n\n  still two\n1. first\nlazy\n\nafter";
        assert_eq!(
            cut(text),
            vec![
                (Kind::Item(0), "- one\n  more of one"),
                (Kind::Item(1), "    - deep"),
                (Kind::Item(1), "\t- also deep"),
                (Kind::Item(0), "- two\n\n  still two"),
                (Kind::Item(0), "1. first\nlazy"),
                (Kind::Text, "after"),
            ]
        );
        assert_eq!(dedent("    - deep\n      more"), "- deep\n  more");
        assert_eq!(dedent("\t- deep"), "- deep");
        let nested = "  - a\n    b";
        assert_eq!(indented(nested, dedent(nested).find('b').unwrap()), 10);
        assert_eq!(indented(nested, 0), 2);
    }

    #[test]
    fn a_formula_is_one_block() {
        assert_eq!(
            cut("so\n$$\na\n- b\n# c\n$$\n- x $$\n  - y\n  $$\n- z\n\n$$ open\n- item"),
            vec![
                (Kind::Text, "so\n$$\na\n- b\n# c\n$$"),
                (Kind::Item(0), "- x $$\n  - y\n  $$"),
                (Kind::Item(0), "- z"),
                (Kind::Text, "$$ open"),
                (Kind::Item(0), "- item"),
            ]
        );
    }

    #[test]
    fn comments_and_marks_that_only_look_like_blocks() {
        assert_eq!(
            cut(
                "%% map: start %%\n![[a.png]]\n%% map: end %%\n%% one\n\ntwo %%\n**bold** start\n#tag\n-5 degrees"
            ),
            vec![
                (Kind::Comment, "%% map: start %%"),
                (Kind::Text, "![[a.png]]"),
                (Kind::Comment, "%% map: end %%"),
                (Kind::Comment, "%% one\n\ntwo %%"),
                (Kind::Text, "**bold** start\n#tag\n-5 degrees"),
            ]
        );
        assert_eq!(cut(""), vec![]);
        assert_eq!(cut("\n\n"), vec![]);
        assert_eq!(cut("```\nopen"), vec![(Kind::Text, "```\nopen")]);
    }

    #[test]
    fn every_line_with_text_is_in_one_block() {
        let text = "a\n- b\n\n\n  - c\n> d\ne\n# f\n%% g\nh";
        let blocks = split(text);
        for (i, l) in text.split('\n').enumerate() {
            let n = blocks.iter().filter(|b| b.lines.contains(&i)).count();
            assert_eq!(n, usize::from(!l.trim().is_empty()), "line {i}: {l}");
        }
    }

    #[test]
    fn a_click_finds_its_place_in_the_source() {
        let source = "See [[Lark's Rest|the Rest]] and the **old** road.";
        let drawn = "See [the Rest](lorewright:Lark's%20Rest) and the **old** road.";
        let place = |word: &str| place_in(source, drawn, drawn.find(word).unwrap());
        assert_eq!(place("See"), 0);
        assert_eq!(place("Rest]"), source.find("Rest]]").unwrap());
        assert_eq!(place("old"), source.find("old").unwrap());
        assert_eq!(place("road"), source.find("road").unwrap());
        assert_eq!(place_in(source, drawn, drawn.len()), source.len());
        assert_eq!(place_in("é", "é", 1), 0);

        let source = "Ash.[^a] Oak.[^b]\nElm.";
        let drawn = "Ash.<sup>[1](#fn-1)</sup> Oak.<sup>[2](#fn-2)</sup>\nElm.";
        let place = |n: &str| place_in(source, drawn, drawn.find(n).unwrap());
        assert_eq!(place("](#fn-1"), 4, "beside the label");
        assert_eq!(place("](#fn-2"), 17, "the end of the line");
    }

    #[test]
    fn typed_marks_show_what_they_do() {
        let text = "## A **bold** and *soft* `**code**` [[Ash|x]] 2 * 3 * 4 snake_case_name";
        let (titles, found): (Vec<_>, Vec<_>) = styles(text)
            .into_iter()
            .map(|(r, s)| (&text[r], s))
            .partition(|(_, s)| *s == Style::Title);
        let words: Vec<_> = titles.into_iter().map(|(w, _)| w).collect();
        assert_eq!(
            words,
            ["A **bold** and *soft* `**code**` ", " 2 * 3 * 4 snake_case_name"]
        );
        assert_eq!(
            found,
            vec![
                ("## ", Style::Mark),
                ("**", Style::Mark),
                ("bold", Style::Bold),
                ("**", Style::Mark),
                ("*", Style::Mark),
                ("soft", Style::Italic),
                ("*", Style::Mark),
                ("`", Style::Mark),
                ("**code**", Style::Code),
                ("`", Style::Mark),
                ("[[", Style::Mark),
                ("]]", Style::Mark),
            ]
        );
    }
}
