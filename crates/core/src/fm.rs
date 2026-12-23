//! Editing frontmatter in place: change one field and leave every other byte of the note alone.
//!
//! Values are written the way the vault writes them: links quoted (`"[[Name]]"`), an empty scalar
//! as `''`, an empty list as `[]`, and lists one item per line (`  - "[[Name]]"`).

use crate::note::{links, scalar, split_frontmatter};

/// A field value, as the vault writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Scalar(String),
    List(Vec<String>),
}

/// Quote a scalar the way the vault does: links in double quotes, anything YAML would misread in
/// single quotes, plain words bare.
pub fn quote(v: &str) -> String {
    let v = v.trim();
    if v.is_empty() {
        return "''".into();
    }
    if v.starts_with("[[") {
        return format!("\"{}\"", v.replace('"', "\\\""));
    }
    let risky = v.contains(": ")
        || v.contains(" #")
        || v.starts_with([
            '[', '{', '&', '*', '!', '|', '>', '%', '@', '`', '\'', '"', '-', '?', '#',
        ])
        || v.ends_with(':')
        || matches!(
            v.to_lowercase().as_str(),
            "yes" | "no" | "true" | "false" | "null" | "~" | "on" | "off"
        )
        || v.chars().all(|c| c.is_ascii_digit() || c == '-' || c == '.');
    if risky {
        format!("'{}'", v.replace('\'', "''"))
    } else {
        v.to_string()
    }
}

/// `Name` or `[[Name]]` or `[[Name|shown]]` → `[[Name]]`-style link text (keeps a display part).
pub fn as_link(v: &str) -> String {
    let v = scalar(v.trim());
    if v.starts_with("[[") {
        v.to_string()
    } else {
        format!("[[{v}]]")
    }
}

fn render(key: &str, value: &Value) -> String {
    match value {
        Value::Scalar(s) => format!("{key}: {}", quote(s)),
        Value::List(items) if items.is_empty() => format!("{key}: []"),
        Value::List(items) => {
            let mut out = format!("{key}:");
            for i in items {
                out.push_str("\n  - ");
                out.push_str(&quote(i));
            }
            out
        }
    }
}

/// The items of a list field (inline `[a, b]` or a block list), unquoted. A scalar is one item.
pub fn list_items(raw: &str) -> Vec<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw == "[]" || raw == "''" || raw == "\"\"" {
        return Vec::new();
    }
    if raw.starts_with('[') && !raw.starts_with("[[") {
        // Inline list: split on commas outside [[...]].
        let inner = &raw[1..raw.len().saturating_sub(1)];
        let mut items = Vec::new();
        let mut depth = 0;
        let mut cur = String::new();
        for c in inner.chars() {
            match c {
                '[' => depth += 1,
                ']' => depth -= 1,
                ',' if depth == 0 => {
                    items.push(cur.trim().to_string());
                    cur.clear();
                    continue;
                }
                _ => {}
            }
            cur.push(c);
        }
        items.push(cur.trim().to_string());
        return items
            .into_iter()
            .map(|s| scalar(&s).to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
    if raw.contains('\n') || raw.starts_with('-') {
        return raw
            .lines()
            .map(|l| l.trim())
            .filter_map(|l| l.strip_prefix('-'))
            .map(|l| scalar(l.trim()).to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
    vec![scalar(raw).to_string()]
}

/// A field's raw text without its YAML comments, and with quotes that hold an escaped one written the
/// other way: `'What''s left'` is `"What's left"`. So what reads a value need know nothing of either.
pub(crate) fn tidy(raw: &str) -> std::borrow::Cow<'_, str> {
    if matches!(raw.trim(), "null" | "Null" | "NULL" | "~") {
        return String::new().into(); // YAML for nothing
    }
    let block = raw.starts_with(['|', '>']);
    if block || !(raw.contains('#') || raw.contains("''") || raw.contains("\\\"")) {
        return raw.into();
    }
    let mut out: Vec<String> = Vec::new();
    for line in raw.split('\n') {
        if line.trim_start().starts_with("# ") {
            continue;
        }
        let line = match comment_start(line) {
            // `#river` is more likely a tag that wants quotes.
            Some(i) if line[i..].starts_with("# ") => line[..i].trim_end(),
            _ => line,
        };
        out.push(requoted(line));
    }
    out.join("\n").into()
}

/// `line` with each quoted part that holds an escaped quote put in the other kind of quotes, where it
/// has none of those.
fn requoted(line: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for (from, to) in quoted(line) {
        let inner = &line[from + 1..to - 1];
        let plain = match line.as_bytes()[from] {
            b'\'' => inner.replace("''", "'"),
            _ => inner.replace("\\\"", "\""),
        };
        let other = if line.as_bytes()[from] == b'\'' { '"' } else { '\'' };
        if plain != inner && !plain.contains([other, '\\']) {
            out.push_str(&line[at..from]);
            out.push(other);
            out.push_str(&plain);
            out.push(other);
            at = to;
        }
    }
    out + &line[at..]
}

/// Where the quoted parts of a line are, quotes included. A quote opens one only where a value may
/// start: the apostrophe in `Lion's Rest` is a letter like any other.
fn quoted(line: &str) -> Vec<(usize, usize)> {
    let b = line.as_bytes();
    let mut out = Vec::new();
    let (mut i, mut fresh) = (0, true);
    while i < b.len() {
        let q = b[i];
        if !(fresh && matches!(q, b'"' | b'\'')) {
            fresh = match q {
                b' ' | b'\t' => fresh || matches!(b.get(i.wrapping_sub(1)), Some(b'-' | b':' | b',')),
                b'[' | b'{' | b',' => true,
                _ => false,
            };
            i += 1;
            continue;
        }
        let from = i;
        i += 1;
        while i < b.len() && b[i] != q {
            i += if q == b'"' && b[i] == b'\\' { 2 } else { 1 };
            // `''` is a quote inside single quotes.
            while q == b'\'' && b[i.min(b.len())..].starts_with(b"''") {
                i += 2;
            }
        }
        if i >= b.len() {
            break; // never closed: no quote
        }
        i += 1;
        out.push((from, i));
        fresh = false;
    }
    out
}

/// The note's frontmatter as (key, raw value) in order, using the same rules as the parser.
fn field_spans(fm: &str) -> Vec<(String, usize, usize)> {
    // (key, start line, end line exclusive)
    let lines: Vec<&str> = fm.split('\n').collect();
    let mut spans: Vec<(String, usize, usize)> = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        let starts_key = !line.starts_with(char::is_whitespace) && !line.starts_with('-') && !line.is_empty();
        if starts_key && let Some(colon) = line.find(':') {
            let key = line[..colon].trim().to_string();
            if !key.is_empty() && !key.starts_with('#') {
                if let Some(last) = spans.last_mut() {
                    last.2 = n;
                }
                spans.push((key, n, lines.len()));
            }
        }
    }
    // A blank line after the last field belongs to none, nor does a comment before the next.
    let fields = spans.len();
    for (k, span) in spans.iter_mut().enumerate() {
        let stays = |l: &str| l.starts_with('#') || (k + 1 == fields && l.trim().is_empty());
        while span.2 > span.1 + 1 && stays(lines[span.2 - 1]) {
            span.2 -= 1;
        }
    }
    spans
}

/// Where a ` # comment` starts, outside any quotes.
fn comment_start(v: &str) -> Option<usize> {
    let quoted = quoted(v);
    let bare = |i: &usize| !quoted.iter().any(|(a, b)| (a..b).contains(&i));
    let starts = |i: &usize| *i == 0 || v[..*i].ends_with(char::is_whitespace);
    let mut marks = v.match_indices('#').map(|(i, _)| i);
    marks.find(|i| bare(i) && starts(i))
}

/// Whether the text is written with Windows line ends (CRLF).
fn crlf(text: &str) -> bool {
    text.contains("\r\n")
}

/// An edit written for `\n` line ends, on text that may have CRLF ones: they come back as they were.
fn keeping_line_ends(text: &str, edit: impl Fn(&str) -> String) -> String {
    if !crlf(text) {
        return edit(text);
    }
    edit(&text.replace("\r\n", "\n")).replace('\n', "\r\n")
}

/// The raw value of `key`, if the note has it.
pub fn get(text: &str, key: &str) -> Option<String> {
    if crlf(text) {
        return get(&text.replace("\r\n", "\n"), key);
    }
    let (fm, _) = split_frontmatter(text);
    let fm = fm?;
    let lines: Vec<&str> = fm.split('\n').collect();
    let (_, a, b) = field_spans(fm).into_iter().find(|(k, _, _)| k == key)?;
    let first = lines[a];
    let mut v = first[first.find(':').unwrap() + 1..].to_string();
    // Drop an end-of-line comment on the key line.
    if let Some(i) = comment_start(&v) {
        v.truncate(i);
    }
    let mut out = v.trim().to_string();
    for l in &lines[a + 1..b] {
        out.push('\n');
        out.push_str(l);
    }
    if let std::borrow::Cow::Owned(tidy) = tidy(&out) {
        out = tidy;
    }
    Some(out)
}

/// Set `key` to `value`, replacing it where it stands or adding it at the end of the frontmatter.
/// Creates the frontmatter if the note has none.
pub fn set(text: &str, key: &str, value: &Value) -> String {
    keeping_line_ends(text, |t| set_lf(t, key, value))
}

fn set_lf(text: &str, key: &str, value: &Value) -> String {
    let line = render(key, value);
    let (fm, body) = split_frontmatter(text);
    let Some(fm) = fm else {
        return format!("---\n{line}\n---\n{body}");
    };
    let mut lines: Vec<String> = fm.split('\n').map(str::to_string).collect();
    match field_spans(fm).into_iter().find(|(k, _, _)| k == key) {
        Some((_, a, b)) => {
            lines.splice(a..b, line.split('\n').map(str::to_string));
        }
        None => {
            // Before `created:`/`updated:` if they close the block, else at the end.
            let spans = field_spans(fm);
            let at = spans
                .iter()
                .find(|(k, _, _)| k == "created" || k == "updated")
                .map(|(_, a, _)| *a)
                .unwrap_or_else(|| {
                    let mut n = lines.len();
                    while n > 0 && lines[n - 1].trim().is_empty() {
                        n -= 1;
                    }
                    n
                });
            lines.splice(at..at, line.split('\n').map(str::to_string));
        }
    }
    format!("---\n{}\n---{body}", lines.join("\n"))
}

/// Remove `key` entirely.
pub fn unset(text: &str, key: &str) -> String {
    keeping_line_ends(text, |t| unset_lf(t, key))
}

fn unset_lf(text: &str, key: &str) -> String {
    let (Some(fm), body) = split_frontmatter(text) else {
        return text.to_string();
    };
    let mut lines: Vec<String> = fm.split('\n').map(str::to_string).collect();
    if let Some((_, a, b)) = field_spans(fm).into_iter().find(|(k, _, _)| k == key) {
        lines.drain(a..b);
        return format!("---\n{}\n---{body}", lines.join("\n"));
    }
    text.to_string()
}

/// Same name? Compares link targets (`[[A|x]]` = `A` = `[[a]]`), else the plain text.
pub fn same_item(a: &str, b: &str) -> bool {
    let key = |s: &str| {
        let s = scalar(s.trim());
        links(s)
            .first()
            .cloned()
            .unwrap_or_else(|| s.to_string())
            .to_lowercase()
    };
    key(a) == key(b)
}

/// Add `item` to the list `key` if it isn't there yet. Returns None when nothing changed.
pub fn add_item(text: &str, key: &str, item: &str) -> Option<String> {
    let mut items = get(text, key).map(|r| list_items(&r)).unwrap_or_default();
    if items.iter().any(|i| same_item(i, item)) {
        return None;
    }
    items.push(item.to_string());
    Some(set(text, key, &Value::List(items)))
}

/// Remove `item` from the list `key`. Returns None when it wasn't there.
pub fn remove_item(text: &str, key: &str, item: &str) -> Option<String> {
    let items = get(text, key).map(|r| list_items(&r)).unwrap_or_default();
    let kept: Vec<String> = items.iter().filter(|i| !same_item(i, item)).cloned().collect();
    if kept.len() == items.len() {
        return None;
    }
    Some(set(text, key, &Value::List(kept)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "---\ncomponents: [settlement]\nprovince: \"[[Vasir]]\"   # a comment\nleadership:\n  - \"[[A]]\"\n  - \"[[B|b]]\"\nsize: town\ncreated: '2023-01-01'\nupdated: '2023-01-01'\n---\n# Body\n";

    #[test]
    fn windows_line_ends_are_kept() {
        let crlf = NOTE.replace('\n', "\r\n");
        let same = |out: String, lf: String| assert_eq!(out, lf.replace('\n', "\r\n"));
        let one = Value::Scalar("city".into());
        // A field it has, a new one, a list, and one taken out.
        same(set(&crlf, "size", &one), set(NOTE, "size", &one));
        same(set(&crlf, "kind", &one), set(NOTE, "kind", &one));
        same(
            add_item(&crlf, "leadership", "[[C]]").unwrap(),
            add_item(NOTE, "leadership", "[[C]]").unwrap(),
        );
        same(unset(&crlf, "leadership"), unset(NOTE, "leadership"));
        assert_eq!(get(&crlf, "leadership"), get(NOTE, "leadership"));
        // No frontmatter yet.
        assert_eq!(
            set("Text.\r\n", "size", &one),
            "---\r\nsize: city\r\n---\r\nText.\r\n"
        );
    }

    #[test]
    fn a_comment_is_no_part_of_a_field() {
        let text = "---\ncomponents: [module]\n# see: \"[[Vel]]\"\nowner: Lion's Rest # since 'spring'\nlist:\n  # the first\n  - a # one\n  - 'b # not one'\n# for the next\nsize: town\nnotes: |\n  # kept\n---\n";
        let n = crate::note::Note::parse("A.md".into(), text);
        assert_eq!(n.traits, ["module"]);
        assert_eq!(n.value("owner"), Some("Lion's Rest"));
        assert_eq!(n.values("list"), ["a", "b # not one"]);
        assert_eq!(n.field("notes"), Some("|\n  # kept"));
        assert_eq!(get(text, "owner").unwrap(), "Lion's Rest");
        // Setting a field leaves the comment for the next one.
        let out = set(text, "list", &Value::List(vec!["c".into()]));
        assert!(out.contains("list:\n  - c\n# for the next\nsize: town"), "{out}");
    }

    #[test]
    fn an_escaped_quote_is_read_as_one() {
        let text =
            "---\na: '[[What''s Left]]'\nb: \"The \\\"Old\\\" Mill\"\nc: ''\nd: ['[[It''s]]', x]\n---\n";
        let n = crate::note::Note::parse("A.md".into(), text);
        assert_eq!(links(n.field("a").unwrap()), ["What's Left"]);
        assert_eq!(n.value("b"), Some("The \"Old\" Mill"));
        assert_eq!(n.field("c"), Some("''"));
        assert_eq!(n.values("d"), ["[[It's]]", "x"]);
        let empty = crate::note::Note::parse("B.md".into(), "---\na: null\nb: ~\nc: 'null'\n---\n");
        assert_eq!(
            ["a", "b", "c"].map(|k| empty.value(k)),
            [None, None, Some("null")]
        );
        // What is written comes back as it was given.
        let given = Value::Scalar("Who's there: Vel".into());
        assert_eq!(
            scalar(&get(&set(text, "e", &given), "e").unwrap()),
            "Who's there: Vel"
        );
    }

    #[test]
    fn reads_fields() {
        assert_eq!(get(NOTE, "province").unwrap(), "\"[[Vasir]]\"");
        assert_eq!(
            list_items(&get(NOTE, "leadership").unwrap()),
            vec!["[[A]]", "[[B|b]]"]
        );
        assert_eq!(list_items("[region, feature]"), vec!["region", "feature"]);
        assert_eq!(list_items("[\"[[A]]\", \"[[B]]\"]"), vec!["[[A]]", "[[B]]"]);
        assert_eq!(list_items("[]"), Vec::<String>::new());
    }

    #[test]
    fn set_replaces_in_place_and_keeps_the_rest() {
        let out = set(NOTE, "size", &Value::Scalar("city".into()));
        assert_eq!(out, NOTE.replace("size: town", "size: city"));
        let out = set(NOTE, "leadership", &Value::List(vec!["[[C]]".into()]));
        assert!(out.contains("leadership:\n  - \"[[C]]\"\nsize: town"));
        let out = set(NOTE, "climate", &Value::Scalar("arid: hot".into()));
        assert!(out.contains("size: town\nclimate: 'arid: hot'\ncreated:"));
        assert!(out.ends_with("---\n# Body\n"));
    }

    #[test]
    fn list_add_remove() {
        let out = add_item(NOTE, "leadership", "[[C]]").unwrap();
        assert!(out.contains("  - \"[[B|b]]\"\n  - \"[[C]]\"\n"));
        assert!(add_item(NOTE, "leadership", "[[b]]").is_none());
        let out = remove_item(NOTE, "leadership", "B").unwrap();
        assert!(out.contains("leadership:\n  - \"[[A]]\"\nsize"));
        let out = add_item("---\nhouses: []\n---\n", "houses", "[[H]]").unwrap();
        assert_eq!(out, "---\nhouses:\n  - \"[[H]]\"\n---\n");
    }

    #[test]
    fn no_frontmatter() {
        assert_eq!(
            set("# X\n", "status", &Value::Scalar("draft".into())),
            "---\nstatus: draft\n---\n# X\n"
        );
    }
}
