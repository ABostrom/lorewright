//! What each reader may read of a note, by how far they are trusted. Plugins say which lines of a
//! body are hidden from whom, as data; the core cuts them. The site, handouts and exports all ask
//! here, so a secret is kept the same way everywhere, and a plugin (or an extension) can add a kind
//! of secret without any of them knowing its markup.
//!
//! [`blocks`] finds a body's callouts and sections the way Obsidian reads them (inside quotes, not
//! inside code), so a plugin only says which ones are secret.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

/// How far a reader is trusted, least first. What is hidden from one level is hidden from every
/// level before it too. Who they are is the vault's business: in a game, `Shared` is the players and
/// `Full` the GM.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Trust {
    /// Anyone: the public site, a public export.
    Public,
    /// The people the vault is shared with: handouts.
    Shared,
    /// Its keeper: everything.
    Full,
}

/// The levels' old name, with the game table's words for two of them, for the plugin host and the
/// extension API 0.1. The 2.0 plugin API drops these.
pub type Audience = Trust;

#[allow(non_upper_case_globals)]
impl Trust {
    pub const Players: Trust = Trust::Shared;
    pub const Gm: Trust = Trust::Full;
}

/// Lines of a body (0-based, `split('\n')`, end excluded) readers at a level of trust, and every
/// level below it, mustn't read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hidden {
    pub lines: Range<usize>,
    pub from: Trust,
}

/// A plugin's say on what to hide. Data only: it never edits the text.
pub trait Hider: Send + Sync {
    fn hidden(&self, body: &str) -> Vec<Hidden>;
}

/// Every installed hider's ranges for one body, in the order the hiders gave them.
pub fn hidden(body: &str) -> Vec<Hidden> {
    let now = crate::snapshot::current();
    now.hiders.iter().flat_map(|h| h.hidden(body)).collect()
}

/// The body without the lines hidden from readers trusted this far.
pub fn cut(body: &str, trust: Trust) -> String {
    cut_with(body, trust, &hidden(body))
}

/// The body without the lines `hidden` keeps from readers trusted this far.
pub fn cut_with(body: &str, trust: Trust, hidden: &[Hidden]) -> String {
    let ranges: Vec<&Range<usize>> = hidden
        .iter()
        .filter(|h| trust <= h.from)
        .map(|h| &h.lines)
        .collect();
    if ranges.is_empty() {
        return body.to_string();
    }
    body.split('\n')
        .enumerate()
        .filter(|(i, _)| !ranges.iter().any(|r| r.contains(i)))
        .map(|(_, l)| l)
        .collect::<Vec<_>>()
        .join("\n")
}

static CALLOUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\[!(\w+)\][-+]?\s*(.*)$").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})\s+(.*?)\s*#*\s*$").unwrap());
static FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*([A-Za-z_]+)::\s*(.*)$").unwrap());

/// What a [`Block`] is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockKind {
    /// `> [!kind] Title`: the kind lower-cased.
    Callout { kind: String, title: String },
    /// `## Title`, running to the next heading as big.
    Section { level: usize, title: String },
}

/// A callout or section in a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    /// Its lines, the first (the callout's or heading's own line) included.
    pub lines: Range<usize>,
    /// How deeply its first line is quoted: 1 for a callout at the top, 0 for a top-level section.
    pub depth: usize,
}

impl Block {
    /// Its title, either kind.
    pub fn title(&self) -> &str {
        match &self.kind {
            BlockKind::Callout { title, .. } | BlockKind::Section { title, .. } => title,
        }
    }

    /// The callout's kind (`truth`), or `None` for a section.
    pub fn callout(&self) -> Option<&str> {
        match &self.kind {
            BlockKind::Callout { kind, .. } => Some(kind),
            BlockKind::Section { .. } => None,
        }
    }

    /// The callout's own `key:: value` lines (not those of callouts inside it): line, key, value.
    pub fn fields(&self, body: &str) -> Vec<(usize, String, String)> {
        if self.callout().is_none() {
            return Vec::new();
        }
        body.split('\n')
            .enumerate()
            .skip(self.lines.start + 1)
            .take(self.lines.len().saturating_sub(1))
            .filter_map(|(i, l)| {
                let (d, inner) = unquote(l);
                let c = FIELD.captures(inner).filter(|_| d == self.depth)?;
                Some((i, c[1].to_string(), c[2].trim().to_string()))
            })
            .collect()
    }
}

/// How deeply a line is quoted (`> > x` is 2), and its text inside the quotes.
pub fn unquote(line: &str) -> (usize, &str) {
    let mut depth = 0;
    let mut rest = line;
    loop {
        let t = rest.trim_start();
        match t.strip_prefix('>') {
            Some(r) => {
                depth += 1;
                rest = r;
            }
            None => return (depth, if depth == 0 { line } else { t }),
        }
    }
}

/// Every callout and section in a body, at any depth of quoting, outside fenced code, in order.
/// A callout runs while lines stay quoted at least as deep; a section runs to the next heading as
/// big at the same depth, or to where the quote it sits in ends.
pub fn blocks(body: &str) -> Vec<Block> {
    let lines: Vec<&str> = body.split('\n').collect();
    let mut out = Vec::new();
    let mut fenced = false;
    for (i, l) in lines.iter().enumerate() {
        let (depth, inner) = unquote(l);
        let t = inner.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if depth > 0
            && let Some(c) = CALLOUT.captures(inner)
        {
            let mut end = i + 1;
            while end < lines.len() && unquote(lines[end]).0 >= depth {
                end += 1;
            }
            out.push(Block {
                kind: BlockKind::Callout {
                    kind: c[1].to_lowercase(),
                    title: c[2].trim().to_string(),
                },
                lines: i..end,
                depth,
            });
        } else if let Some(h) = HEADING.captures(inner) {
            let level = h[1].len();
            let mut end = i + 1;
            while end < lines.len() {
                let (d, text) = unquote(lines[end]);
                if d < depth || (d == depth && HEADING.captures(text).is_some_and(|h2| h2[1].len() <= level))
                {
                    break;
                }
                end += 1;
            }
            out.push(Block {
                kind: BlockKind::Section {
                    level,
                    title: h[2].to_string(),
                },
                lines: i..end,
                depth,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_callouts_and_sections_at_any_depth_outside_code() {
        let md = "# T\n> [!note] A\n> a\n> > [!truth] B\n> > b\n> after\n\n```\n> [!truth] code\n```\n## S\ntext\n### Sub\nmore\n## Next\nx";
        let b = blocks(md);
        let names: Vec<(&str, Range<usize>)> = b.iter().map(|b| (b.title(), b.lines.clone())).collect();
        assert_eq!(
            names,
            vec![
                ("T", 0..16),
                ("A", 1..6),
                ("B", 3..5),
                ("S", 10..14),
                ("Sub", 12..14),
                ("Next", 14..16)
            ]
        );
        assert_eq!(b[2].callout(), Some("truth"));
    }

    #[test]
    fn fields_are_the_callouts_own() {
        let md = "> [!claim] C\n> truth:: false\n> > [!note] inner\n> > x:: y\n> told_by:: [[A]] (lie)";
        let b = &blocks(md)[0];
        let f: Vec<(usize, String)> = b.fields(md).into_iter().map(|(i, k, _)| (i, k)).collect();
        assert_eq!(f, vec![(1, "truth".into()), (4, "told_by".into())]);
    }

    #[test]
    fn cut_drops_only_the_lines_kept_from_that_level() {
        let h = vec![
            Hidden {
                lines: 1..2,
                from: Trust::Public,
            },
            Hidden {
                lines: 2..3,
                from: Trust::Shared,
            },
        ];
        assert_eq!(cut_with("a\nb\nc\nd", Trust::Public, &h), "a\nd");
        assert_eq!(cut_with("a\nb\nc\nd", Trust::Shared, &h), "a\nb\nd");
        assert_eq!(cut_with("a\nb\nc\nd", Trust::Full, &h), "a\nb\nc\nd");
    }
}
