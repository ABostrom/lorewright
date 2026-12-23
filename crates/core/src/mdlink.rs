//! Markdown links between notes: `[beta](Beta.md)`, `[part](../Guides/Beta.md#second-part)`. Vaults
//! that began as a folder of docs on GitHub are full of them.
//!
//! Like `[[Beta]]`, one names its note by file name: the folders in its path are for whoever reads
//! the files elsewhere, but they must be right: see [`crate::Vault::led_to`]. The `.md` may be left out,
//! as Obsidian allows (`[laws](Three%20laws)`). Links to web addresses and other files aren't between
//! notes.

use std::ops::Range;

use crate::note::blank_code;

/// A Markdown link to a note, as it stands in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MdLink {
    /// The whole link, from its `[` (or the `!` before it) to its `)`.
    pub range: Range<usize>,
    /// The words shown.
    pub text: Range<usize>,
    /// The path as written, without its anchor.
    pub dest: Range<usize>,
    /// The path, with `%20` and the like read.
    pub path: String,
    /// The note's name.
    pub name: String,
    /// What follows the `#`: a heading as GitHub writes it (`second-part`).
    pub anchor: Option<String>,
}

/// The Markdown links to notes in `text`, outside code.
pub fn md_links(text: &str) -> Vec<MdLink> {
    links(text, false)
}

/// The Markdown links to notes, or those to other files beside them (`![](img/a.png)`), outside code.
fn links(text: &str, files: bool) -> Vec<MdLink> {
    if !text.contains("](") {
        return Vec::new();
    }
    if !crate::note::may_have_code(text) {
        return scan(text, files);
    }
    // The same text, byte for byte, but for the code: what is found there is found here. Code in what
    // a link shows is no more than that: ``[`wheel`](Mill.md)`` is a link.
    scan(&blank_code(text), files)
}

/// The links in a text with no code in it.
fn scan(text: &str, files: bool) -> Vec<MdLink> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(off) = text[from..].find("](") {
        let close = from + off;
        from = close + 2;
        let (Some((dest, end)), Some(open)) = (destination(text, close + 2), opening(text, close)) else {
            continue;
        };
        let written = &text[dest.clone()];
        let (path, anchor) = match written.split_once('#') {
            Some((p, a)) => (p, Some(decode(a)).filter(|a| !a.is_empty())),
            None => (written, None),
        };
        let dest = dest.start..dest.start + path.len();
        let path = decode(path);
        let name = match note_name(&path) {
            Some(name) if !files => name,
            // One without an extension may be a file as well as a note: `[terms](LICENSE)`.
            _ if files
                && !path.is_empty()
                && !has_md(&path)
                && !path.contains(':')
                && !path.starts_with('/') =>
            {
                ""
            }
            _ => continue,
        };
        let start = open - usize::from(text[..open].ends_with('!'));
        out.push(MdLink {
            range: start..end,
            text: open + 1..close,
            dest,
            name: name.to_string(),
            path,
            anchor,
        });
        from = end;
    }
    out
}

/// The `[` that the `]` at `close` ends, within its paragraph.
fn opening(text: &str, close: usize) -> Option<usize> {
    let b = text.as_bytes();
    let mut depth = 0;
    for i in (0..close).rev() {
        match b[i] {
            b']' => depth += 1,
            b'[' if depth > 0 => depth -= 1,
            b'[' => return (i == 0 || b[i - 1] != b'\\').then_some(i),
            b'\n' if text[..i].trim_end_matches([' ', '\t']).ends_with('\n') => return None,
            _ => {}
        }
    }
    None
}

/// Where the address after `](` stands, and the end of the link past its `)`. It may be in `<...>`
/// and have a `"title"` after it.
fn destination(text: &str, at: usize) -> Option<(Range<usize>, usize)> {
    let line = &text[at..at + text[at..].find('\n').unwrap_or(text.len() - at)];
    let start = line.len() - line.trim_start().len();
    let (dest, mut rest) = if line[start..].starts_with('<') {
        let end = start + line[start..].find('>')?;
        (start + 1..end, end + 1)
    } else {
        let mut depth = 0;
        let end = line[start..]
            .char_indices()
            .find(|&(_, c)| match c {
                '(' => {
                    depth += 1;
                    false
                }
                ')' if depth > 0 => {
                    depth -= 1;
                    false
                }
                c => c == ')' || c.is_whitespace(),
            })
            .map(|(i, _)| start + i)?;
        (start..end, end)
    };
    let after = line[rest..].trim_start();
    if let Some(q @ ('"' | '\'')) = after.chars().next() {
        let title = line.len() - after.len() + 1;
        rest = title + line[title..].find(q)? + 1;
    }
    let after = line[rest..].trim_start();
    after
        .starts_with(')')
        .then(|| (at + dest.start..at + dest.end, at + line.len() - after.len() + 1))
}

/// The name of the note a path leads to, if it is a path to one: not a web address.
fn note_name(path: &str) -> Option<&str> {
    if path.contains(':') || path.starts_with("//") {
        return None;
    }
    let name = without_md(path).rsplit(['/', '\\']).next()?.trim();
    // Without its `.md` it may be a page of a site (`/about`), a folder or another kind of file.
    let is_note = has_md(path)
        || !path.starts_with(['/', '\\'])
            && !path.to_ascii_lowercase().starts_with("www.")
            && !matches!(name, "." | "..")
            && !is_file_name(name)
            && crate::vault::name_problem(name).is_none();
    (is_note && !name.is_empty()).then_some(name)
}

/// Whether a path ends in `.md`, in any case.
fn has_md(path: &str) -> bool {
    without_md(path).len() < path.len()
}

/// A path without the `.md` it may end in.
pub fn without_md(path: &str) -> &str {
    let stem = path.len().checked_sub(3).filter(|&i| path.is_char_boundary(i));
    match stem {
        Some(i) if path[i..].eq_ignore_ascii_case(".md") => &path[..i],
        _ => path,
    }
}

/// Whether a name ends as a file's does: `map.png`, and not `Dr. Vel` or `v1.2`.
fn is_file_name(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        (1..=8).contains(&ext.len())
            && ext.bytes().all(|b| b.is_ascii_alphanumeric())
            && ext.bytes().any(|b| b.is_ascii_alphabetic())
    })
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |k: usize| b.get(k).and_then(|&c| (c as char).to_digit(16));
        if b[i] == b'%'
            && let (Some(hi), Some(lo)) = (hex(i + 1), hex(i + 2))
        {
            out.push((hi * 16 + lo) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A name as part of an address, which spaces and brackets would end.
fn encode(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            ' ' | '(' | ')' | '<' | '>' | '%' | '#' | '?' => out.push_str(&format!("%{:02X}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Whether the path of a link in the note at `rel` leads out of the notes' folder (`../README.md`
/// at its top). One from the root of a site or repository (`/docs/Beta.md`) may, so it counts.
pub fn leads_out(rel: &str, path: &str) -> bool {
    if path.starts_with('/') {
        return true;
    }
    let mut depth = rel.matches('/').count();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." if depth == 0 => return true,
            ".." => depth -= 1,
            _ => depth += 1,
        }
    }
    false
}

/// `text` with its links to the note `old` leading to `new`, a note in the same folder. None when
/// it has no such link.
pub fn renamed(text: &str, old: &str, new: &str) -> Option<String> {
    relinked(text, new, |l| {
        crate::note::folded(&l.name) == crate::note::folded(old)
    })
}

/// The same for the links that `ours` picks out.
pub(crate) fn relinked(text: &str, new: &str, ours: impl Fn(&MdLink) -> bool) -> Option<String> {
    let mut out = String::new();
    let mut at = 0;
    for l in md_links(text) {
        if !ours(&l) {
            continue;
        }
        let dest = &text[l.dest.clone()];
        let folder = dest.rfind(['/', '\\']).map_or(0, |i| i + 1);
        let angled = text[..l.dest.start].ends_with('<');
        out.push_str(&text[at..l.dest.start + folder]);
        out.push_str(&if angled { new.to_string() } else { encode(new) });
        at = l.dest.start + without_md(dest).len(); // its own `.md` stays
        if at == l.dest.end && note_name(new).is_none_or(|n| n != new) {
            out.push_str(".md"); // `[x](notes.txt)` would be a link to a file
        }
    }
    (at > 0).then(|| out + &text[at..])
}

/// `text` with the whole path of its links to notes as `path` gives it for a link; one it gives none for
/// stays. None when nothing changes.
pub(crate) fn repathed(text: &str, path: impl Fn(&MdLink) -> Option<String>) -> Option<String> {
    rewritten(text, md_links(text), path)
}

fn rewritten(text: &str, links: Vec<MdLink>, path: impl Fn(&MdLink) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    let mut at = 0;
    for l in links {
        let Some(new) = path(&l).filter(|new| *new != l.path) else {
            continue;
        };
        let angled = text[..l.dest.start].ends_with('<');
        out.push_str(&text[at..l.dest.start]);
        out.push_str(&if angled { new } else { encode(&new) });
        at = l.dest.end;
    }
    (at > 0).then(|| out + &text[at..])
}

/// `text`, of a note that moves from `from` to `to`, with its links to pictures and other files leading
/// where they led. `is_file` says whether there is one at a path from the notes' folder.
pub(crate) fn files_kept(text: &str, from: &str, to: &str, is_file: impl Fn(&str) -> bool) -> Option<String> {
    let path = |l: &MdLink| {
        let mut at: Vec<&str> = from.split('/').collect();
        at.pop();
        for part in l.path.split('/') {
            match part {
                "" | "." => {}
                ".." if at.last().is_some_and(|p| *p != "..") => _ = at.pop(),
                p => at.push(p),
            }
        }
        let file = at.join("/");
        is_file(&file).then(|| between(to, &file))
    };
    rewritten(text, links(text, true), path)
}

/// The path from the note at `from` to the one at `to`, both from the notes' folder.
pub(crate) fn between(from: &str, to: &str) -> String {
    let mut dir: Vec<&str> = from.split('/').collect();
    dir.pop();
    let to: Vec<&str> = to.split('/').collect();
    let same = (dir.iter().zip(&to[..to.len() - 1]))
        .take_while(|(a, b)| a == b)
        .count();
    "../".repeat(dir.len() - same) + &to[same..].join("/")
}

/// `text` with its Markdown links to notes written as `[[wikilinks]]`. `heading` gives the heading
/// a link's anchor stands for, by note name and anchor; without one the anchor stays as it is.
/// A link around an image, or with brackets in its words, can't be written that way and stays.
pub fn to_wikilinks(text: &str, heading: impl Fn(&str, &str) -> Option<String>) -> String {
    as_wikilinks(text, |l| {
        Some(match &l.anchor {
            Some(a) => format!("{}#{}", l.name, heading(&l.name, a).unwrap_or_else(|| a.clone())),
            None => l.name.clone(),
        })
    })
}

/// The same for the links that `to` gives a target for, by name or by path; the others stay.
pub fn as_wikilinks(text: &str, to: impl Fn(&MdLink) -> Option<String>) -> String {
    let mut out = String::new();
    let mut at = 0;
    for l in md_links(text) {
        let shown = text[l.text.clone()].replace("\\|", "|");
        let shown = shown.trim();
        if shown.contains(['[', ']', '|', '\n']) {
            continue;
        }
        let Some(target) = to(&l) else { continue };
        out.push_str(&text[at..l.range.start]);
        // An embed isn't a link: `![x](Beta.md)` shows nothing on GitHub, so its `!` goes.
        let row = in_table(text, &l.range);
        out.push_str(&match shown {
            // A path reads as the name at its end.
            "" if target.contains('/') => format!("[[{target}|{}]]", l.name),
            s if s.is_empty() || s == target => format!("[[{target}]]"),
            s if row => format!("[[{target}\\|{s}]]"),
            s => format!("[[{target}|{s}]]"),
        });
        at = l.range.end;
    }
    out + &text[at..]
}

/// A heading as an address has it: `Second part` is `second-part`.
fn slug(heading: &str) -> String {
    let words = crate::note::plain_links(heading).to_lowercase();
    let kept = words
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'));
    kept.map(|c| if c == ' ' { '-' } else { c }).collect()
}

/// `text` with the links that `to` picks out leading to the path and heading it gives; a part that is
/// None stays as it is written.
pub(crate) fn led_anew(
    text: &str,
    to: impl Fn(&MdLink) -> Option<(Option<String>, Option<String>)>,
) -> String {
    let mut out = String::new();
    let mut at = 0;
    for l in md_links(text) {
        let Some((path, heading)) = to(&l) else { continue };
        if let Some(path) = path {
            let angled = text[..l.dest.start].ends_with('<');
            out.push_str(&text[at..l.dest.start]);
            out.push_str(&if angled { path } else { encode(&path) });
            at = l.dest.end;
        }
        if let Some(heading) = heading.filter(|_| l.anchor.is_some()) {
            let from = l.dest.end + 1; // past the `#`
            let len = text[from..].find([')', '>', ' ', '\n']).unwrap_or(0);
            out.push_str(&text[at..from]);
            out.push_str(&slug(&heading));
            at = from + len;
        }
    }
    out + &text[at..]
}

/// `text` with the links that `ours` picks out gone, and the words they showed left.
pub(crate) fn unlinked(text: &str, ours: impl Fn(&MdLink) -> bool) -> String {
    let mut out = String::new();
    let mut at = 0;
    for l in md_links(text).iter().filter(|l| ours(l)) {
        out.push_str(&text[at..l.range.start]);
        out.push_str(&text[l.text.clone()]);
        at = l.range.end;
    }
    out + &text[at..]
}

/// Whether the rest of the link's line has a `|`: in a table row, the link's own must be escaped.
/// Escaping it elsewhere does no harm.
pub(crate) fn in_table(text: &str, link: &Range<usize>) -> bool {
    let start = text[..link.start].rfind('\n').map_or(0, |i| i + 1);
    let end = text[link.end..].find('\n').map_or(text.len(), |i| link.end + i);
    text[start..link.start].contains('|') || text[link.end..end].contains('|')
}

/// Whether a link's `#anchor` stands for this heading. Obsidian writes the heading's words and
/// GitHub a slug of them (`second-part`, with `-1` for a second one alike), so only letters and
/// digits are compared.
pub fn is_heading(anchor: &str, heading: &str) -> bool {
    let fold = |s: &str| -> String {
        let s = crate::note::folded(s);
        s.chars().filter(|c| c.is_alphanumeric()).collect()
    };
    let (want, plain) = (fold(anchor), crate::note::plain_links(heading));
    let is = |want: &str| want == fold(heading) || want == fold(&plain);
    if want.is_empty() {
        return anchor.trim() == heading.trim();
    }
    is(&want)
        || anchor
            .rsplit_once('-')
            .is_some_and(|(a, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && is(&fold(a)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        md_links(text).into_iter().map(|l| l.name).collect()
    }

    #[test]
    fn finds_links_to_notes_only() {
        assert_eq!(
            names("[a](Beta.md) [b](../x/My%20Note.md#top \"Title\") [c](<Big One.md>) [d](A(1).MD)"),
            ["Beta", "My Note", "Big One", "A(1)"]
        );
        assert_eq!(
            names("[a](https://x.org/B.md) [b](pic.png) [c](#top) [d](B.md"),
            [""; 0]
        );
        assert_eq!(
            names("[a](AWS) [b](<Big One>) [c](../x/Three%20laws#top \"T\") [d](Dr.%20Vel) [e](v1.2)"),
            ["AWS", "Big One", "Three laws", "Dr. Vel", "v1.2"]
        );
        assert_eq!(
            names(
                "[a](https://x.org/B) [b](mailto:B) [c](www.x.org/B) [d](/about) [e](x/) [f](..) [g](a.tar.gz) [h](p?q=1) [i](//x/B) [j]()"
            ),
            [""; 0]
        );
        assert_eq!(
            names("`[a](B.md)`\n```\n[a](B.md)\n```\n[a](C.md) \\[a](D.md)"),
            ["C"]
        );
        assert_eq!(
            names("[`a`](B.md) [the `a` and `b`](C.md)\n[a\n```\nx\n\n```\n](D.md)"),
            ["B", "C"]
        );
        let l = &md_links("see `x` ![b [c]](d/Beta.md#second-part)")[0];
        assert_eq!((l.range.start, l.path.as_str()), (8, "d/Beta.md"));
        assert_eq!(l.anchor.as_deref(), Some("second-part"));
    }

    #[test]
    fn renames_keep_the_rest_of_the_link() {
        let code = renamed("[`a`](Beta.md) `[a](Beta.md)`", "Beta", "New");
        assert_eq!(code.unwrap(), "[`a`](New.md) `[a](Beta.md)`");
        let t = "[a](../x/Beta.md#p) `[a](Beta.md)` [b](<Beta.md> \"t\") [c](Other.md)";
        assert_eq!(
            renamed(t, "beta", "New (1)").unwrap(),
            "[a](../x/New%20%281%29.md#p) `[a](Beta.md)` [b](<New (1).md> \"t\") [c](Other.md)"
        );
        assert_eq!(renamed("[c](Other.md)", "Beta", "B"), None);
        assert_eq!(
            renamed("[a](x/Beta#p) [b](<Beta>)", "Beta", "New one").unwrap(),
            "[a](x/New%20one#p) [b](<New one>)"
        );
        assert_eq!(renamed("[a](Beta)", "Beta", "a.txt").unwrap(), "[a](a.txt.md)");
    }

    #[test]
    fn writes_wikilinks() {
        let heading = |n: &str, a: &str| (n == "Beta" && a == "second-part").then(|| "Second part".into());
        let to = |t: &str| to_wikilinks(t, heading);
        assert_eq!(
            to("[beta](Beta.md), [Beta](x/Beta.md)"),
            "[[Beta|beta]], [[Beta]]"
        );
        assert_eq!(to("[p](Beta.md#second-part)"), "[[Beta#Second part|p]]");
        assert_eq!(to("[p](Beta.md#other)"), "[[Beta#other|p]]");
        assert_eq!(to("| [p](Beta.md) | x |"), "| [[Beta\\|p]] | x |");
        for same in [
            "`[p](Beta.md)`",
            "[![x](a.png)](Beta.md)",
            "[p](https://x.org/a.md)",
        ] {
            assert_eq!(to(same), same);
        }
    }

    #[test]
    fn anchors_match_headings_either_way() {
        for a in [
            "Second part: why?",
            "second part why",
            "second-part-why",
            "second-part-why-1",
        ] {
            assert!(is_heading(a, "Second part: why?"), "{a}");
        }
        assert!(is_heading(
            "the-peaks-at-dawn",
            "The [[Elder Peaks|Peaks]] at dawn"
        ));
        assert!(is_heading("step-2", "Step 2"));
        assert!(!is_heading("second", "Second part"));
    }

    #[test]
    fn knows_when_a_path_leaves_the_notes() {
        assert!(leads_out("A.md", "../README.md"));
        assert!(leads_out("x/A.md", "../../README.md"));
        assert!(!leads_out("x/A.md", "../y/B.md"));
        assert!(!leads_out("A.md", "x/../B.md"));
    }
}
