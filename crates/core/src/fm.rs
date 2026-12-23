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
    // A line break in a plain or quoted value reads as a space.
    let one_line = v.trim().replace(['\n', '\r'], " ");
    let v = one_line.as_str();
    if v.is_empty() {
        return "''".into();
    }
    if v.starts_with("[[") {
        return format!("\"{}\"", v.replace('"', "\\\""));
    }
    let risky = v.contains(": ")
        || v.contains(" #")
        || v.starts_with([
            '[', '{', '&', '*', '!', '|', '>', '%', '@', '`', '\'', '"', '-', '?', '#', ',', ']', '}',
        ])
        || v.ends_with(':')
        || matches!(
            v.to_lowercase().as_str(),
            "yes" | "no" | "true" | "false" | "null" | "~" | "on" | "off"
        )
        || v.chars().all(|c| c.is_ascii_digit() || c == '-' || c == '.');
    if risky && !is_plain(v) {
        format!("'{}'", v.replace('\'', "''"))
    } else {
        v.to_string()
    }
}

/// Whether a value is a number, a yes or no, or a date just as YAML writes one. In quotes it would be
/// text, and Obsidian would show a number, a checkbox or a date as words. `007` and `1.10` would come
/// back from YAML as something else, so those are text.
fn is_plain(v: &str) -> bool {
    let whole = |v: &str| v.parse::<i64>().is_ok_and(|n| n.to_string() == v);
    let number = whole(v) || (v.contains('.') && v.parse::<f64>().is_ok_and(|n| n.to_string() == v));
    matches!(v, "true" | "false") || number || is_day(v)
}

/// Whether a value is a day as `2026-12-23`, with no time.
pub fn is_day(v: &str) -> bool {
    let parts: Vec<&str> = v.split('-').collect();
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    let upto = |s: &str, most: u32| s.parse::<u32>().is_ok_and(|n| (1..=most).contains(&n));
    let [y, m, d] = parts[..] else { return false };
    digits(y, 4) && digits(m, 2) && digits(d, 2) && upto(m, 12) && upto(d, 31)
}

/// Whether today's date may go in a field that holds `v`: one with a day in it, or nothing yet. A day with
/// a time (`2024-10-23T17:47`), or one written out in words, is kept by something else in its own way.
pub fn takes_day(v: &str) -> bool {
    let v = scalar(v.trim());
    v.is_empty() || is_day(v)
}

/// What follows the dash of a list's item: `- town`. A dash with no space after it is part of what it
/// stands in, as in `-5`.
pub fn bullet(line: &str) -> Option<&str> {
    let rest = line.trim().strip_prefix('-')?;
    (rest.is_empty() || rest.starts_with([' ', '\t'])).then(|| rest.trim())
}

/// Whether a field's raw text is a list, inline or a line an item, and not one value.
pub fn is_list(raw: &str) -> bool {
    let raw = raw.trim();
    (raw.starts_with('[') && !raw.starts_with("[[")) || raw.contains('\n') || bullet(raw).is_some()
}

/// The fields inside a field, each with its raw text: `address:` over `  city: Leeds`.
pub fn nested(raw: &str) -> Vec<(String, String)> {
    // On the line of the field itself stands a value, if anything.
    let Some(under) = raw.trim_start_matches([' ', '\t']).strip_prefix('\n') else {
        return Vec::new();
    };
    let depth = |l: &str| l.len() - l.trim_start().len();
    let lines = || under.lines().filter(|l| !l.trim().is_empty());
    let Some(first) = lines().next().map(depth).filter(|d| *d > 0) else {
        return Vec::new();
    };
    let text: Vec<&str> = lines().map(|l| &l[first.min(depth(l))..]).collect();
    if bullet(text[0]).is_some() {
        return Vec::new();
    }
    crate::note::parse_meta(&text.join("\n"))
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
        Value::Scalar(s) if s.trim().contains('\n') => {
            let lines = s.trim().lines().map(|l| format!("\n  {}", l.trim_end()));
            format!("{key}: |-{}", lines.collect::<String>())
        }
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
    if let Some((mark, text)) = raw.split_once('\n')
        && mark.starts_with(['|', '>'])
    {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        return vec![lines.join(if mark.starts_with('>') { " " } else { "\n" })];
    }
    if raw.contains('\n') || bullet(raw).is_some() {
        let items: Vec<String> = (raw.lines().filter_map(bullet))
            .map(|l| scalar(l).to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if raw.lines().any(|l| bullet(l).is_some()) {
            return items;
        }
        // Fields inside the field, a line each; or one value that runs on.
        let lines = || raw.lines().map(str::trim).filter(|l| !l.is_empty());
        if lines().next().is_some_and(|l| crate::note::key_line(l).is_some()) {
            return lines().map(str::to_string).collect();
        }
        return vec![scalar(&lines().collect::<Vec<_>>().join(" ")).to_string()];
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
    if block || !(raw.contains('#') || raw.contains("''") || raw.contains("\\\"") || raw.contains("\\\\")) {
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

/// `line` with each quoted part that holds an escaped quote put in the other kind of quotes. Where it has
/// some of those too, a value that is read whole (the field's own, or a list item) keeps its quotes and
/// loses only the escapes: `scalar` takes off the outer pair and looks no further.
fn requoted(line: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    let value = bullet(line).unwrap_or(line.trim());
    let inline = value.starts_with('[');
    for (from, to) in quoted(line) {
        let inner = &line[from + 1..to - 1];
        let plain = match line.as_bytes()[from] {
            b'\'' => inner.replace("''", "'"),
            // `\0` holds the place of a backslash that is one.
            _ => (inner.replace("\\\\", "\0").replace("\\\"", "\"")).replace('\0', "\\"),
        };
        let other = if line.as_bytes()[from] == b'\'' { '"' } else { '\'' };
        if plain == inner {
            continue;
        }
        let quote = if !plain.contains(other) && !(other == '"' && plain.contains('\\')) {
            other
        } else if inline || &line[from..to] == value {
            line[from..].chars().next().unwrap_or(other)
        } else {
            continue; // in a field inside this one, which is read again by itself
        };
        out.push_str(&line[at..from]);
        out.push(quote);
        out.push_str(&plain);
        out.push(quote);
        at = to;
    }
    out + &line[at..]
}

/// Where the quoted parts of a line are, quotes included. A quote opens one only where a value may
/// start: the apostrophe in `Lark's Rest` is a letter like any other.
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
        while i < b.len() {
            // `''` is a quote inside single quotes, `\"` one inside double quotes.
            i += match b[i] {
                b'\'' if q == b'\'' && b.get(i + 1) == Some(&q) => 2,
                b'\\' if q == b'"' => 2,
                c if c == q => break,
                _ => 1,
            };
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
        if starts_key && let Some((key, _)) = crate::note::key_at(line) {
            let key = key.to_string();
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

/// An edit written for `\n` line ends, on text that may have CRLF ones: they come back as they were,
/// line by line where the text has both.
fn keeping_line_ends(text: &str, edit: impl Fn(&str) -> String) -> String {
    if !crlf(text) {
        return edit(text);
    }
    let plain = text.replace("\r\n", "\n");
    let new = edit(&plain);
    let (was, now): (Vec<&str>, Vec<&str>) = (plain.split('\n').collect(), new.split('\n').collect());
    let ends: Vec<&str> = (text
        .split('\n')
        .map(|l| if l.ends_with('\r') { "\r\n" } else { "\n" }))
    .collect();
    let same = was.iter().zip(&now).take_while(|(a, b)| a == b).count();
    let after = was[same..].iter().rev().zip(now[same..].iter().rev());
    let after = after.take_while(|(a, b)| a == b).count();
    let mut out = String::with_capacity(text.len() + 16);
    for (i, line) in now.iter().enumerate() {
        out.push_str(line);
        if i + 1 == now.len() {
            break;
        }
        // Changed lines end as the first line does.
        out.push_str(match i {
            i if i < same => ends[i],
            i if i + after >= now.len() => ends[i + was.len() - now.len()],
            _ => ends[0],
        });
    }
    out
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
    let (_, colon) = crate::note::key_at(first)?;
    let mut v = first[colon + 1..].to_string();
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

/// The lines of a list written an item a line, holding `items` instead: the lines of those that stay are
/// kept as they are, comments too, and new ones go last. None where the change is no such thing.
fn relisted(lines: &[String], items: &[String]) -> Option<Vec<String>> {
    // Read as the note's reader reads it.
    let item = |l: &str| {
        bullet(l)?;
        list_items(&tidy(&format!("\n{l}"))).pop()
    };
    let (_, colon) = crate::note::key_at(lines.first()?)?;
    let own = lines[0][colon + 1..].trim();
    let plain = |l: &String| {
        let l = l.trim();
        l.is_empty() || l.starts_with('#') || item(l).is_some()
    };
    if !(own.is_empty() || own.starts_with('#')) || !lines[1..].iter().all(plain) {
        return None;
    }
    let mut left = items.iter().peekable();
    let mut out = vec![lines[0].clone()];
    let mut end = 1; // after the last item kept
    for l in &lines[1..] {
        match item(l) {
            Some(i) if left.peek() == Some(&&i) => {
                left.next();
                out.push(l.clone());
                end = out.len();
            }
            Some(i) if items.contains(&i) => return None,
            Some(_) => {}
            None => out.push(l.clone()),
        }
    }
    if end == 1 {
        return None;
    }
    let first = lines[1..].iter().find(|l| item(l).is_some())?;
    let indent = &first[..first.len() - first.trim_start().len()];
    let new: Vec<String> = left.map(|i| format!("{indent}- {}", quote(i))).collect();
    out.splice(end..end, new);
    Some(out)
}

/// Whether a field holds more than a value or a list of them: fields of its own, or items that do. To
/// write it as a list or a value would lose what is in it.
pub fn is_structured(raw: &str) -> bool {
    let whole = raw.trim();
    if whole.starts_with(['|', '>']) {
        return false;
    }
    if whole.starts_with('{')
        || (whole.starts_with('[') && list_items(whole).iter().any(|i| i.starts_with('{')))
    {
        return true;
    }
    if !raw.contains('\n') || whole.starts_with('[') {
        return false;
    }
    let map = |l: &str| {
        let after = |colon: usize| l[colon + 1..].is_empty() || l[colon + 1..].starts_with([' ', '\t']);
        !l.starts_with("[[") && crate::note::key_at(l).is_some_and(|(k, colon)| !k.is_empty() && after(colon))
    };
    let lines = || raw.lines().map(str::trim).filter(|l| !l.is_empty());
    let deep =
        |i: &str| i.starts_with('{') || (i.starts_with('[') && !i.starts_with("[[")) || bullet(i).is_some();
    if lines().any(|l| bullet(l).is_some()) {
        return lines().any(|l| bullet(l).is_none_or(|i| map(i) || deep(i)));
    }
    raw.trim_start_matches([' ', '\t']).starts_with('\n') && lines().any(map)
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
            // What was in quotes stays in them: `created: '2023-01-01'` is how that note writes dates.
            let colon = crate::note::key_at(&lines[a]).map_or(0, |(_, colon)| colon);
            let (as_written, had) = (lines[a][..colon].to_string(), lines[a][colon + 1..].trim());
            let line = match value {
                Value::Scalar(s) if is_plain(s.trim()) && had.len() > 2 && had.starts_with(['\'', '"']) => {
                    format!("{key}: {q}{}{q}", s.trim(), q = &had[..1])
                }
                Value::List(items) => match relisted(&lines[a..b], items) {
                    Some(new) => {
                        lines.splice(a..b, new);
                        return format!("---\n{}\n---{body}", lines.join("\n"));
                    }
                    None => line,
                },
                _ => line,
            };
            // The key stays as the note spells it: `"due date":`.
            let line = as_written + &line[key.len()..];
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

    const NOTE: &str = "---\ncomponents: [settlement]\nprovince: \"[[Varne]]\"   # a comment\nleadership:\n  - \"[[A]]\"\n  - \"[[B|b]]\"\nsize: town\ncreated: '2023-01-01'\nupdated: '2023-01-01'\n---\n# Body\n";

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
    fn a_dash_is_a_bullet_only_before_a_space() {
        let text = "---\na: -5\nb: [-3, 4]\nc:\n  - -7\n  - x\nd: -1.5\ncomponents: -odd\n---\n";
        let n = crate::note::Note::parse("A.md".into(), text);
        assert_eq!(n.values("a"), ["-5"]);
        assert_eq!(n.values("b"), ["-3", "4"]);
        assert_eq!(n.values("c"), ["-7", "x"]);
        assert_eq!(n.values("d"), ["-1.5"]);
        assert_eq!(n.traits, ["-odd"]);
        assert!(add_item(text, "a", "6").unwrap().contains("a:\n  - -5\n  - 6"));
    }

    #[test]
    fn a_number_a_yes_and_a_date_are_written_as_what_they_are() {
        for (v, want) in [
            ("42", "42"),
            ("-1.5", "-1.5"),
            ("true", "true"),
            ("2020-01-31", "2020-01-31"),
            ("2020-13-31", "'2020-13-31'"),
            ("007", "'007'"),
            ("1.10", "'1.10'"),
            ("yes", "'yes'"),
            (", x", "', x'"),
            ("-x", "'-x'"),
        ] {
            assert_eq!(quote(v), want);
        }
        // A note that has its dates in quotes keeps them so.
        assert!(set(NOTE, "updated", &Value::Scalar("2024-02-03".into())).contains("updated: '2024-02-03'"));
        assert!(set("---\nn: ''\n---\n", "n", &Value::Scalar("3".into())).contains("n: 3\n"));
    }

    #[test]
    fn values_of_many_lines_are_read() {
        let text = "---\naddress:\n  city: Leeds\n  owner: \"[[Vey]]\"\nnotes: |\n  One.\n  Two.\nlong: this\n  runs on\n---\n";
        let n = crate::note::Note::parse("A.md".into(), text);
        let inner = nested(n.field("address").unwrap());
        assert_eq!(inner[0], ("city".to_string(), "Leeds".to_string()));
        assert_eq!(n.values("notes"), ["One.\nTwo."]);
        assert_eq!(n.values("long"), ["this runs on"]);
        assert!(nested(n.field("long").unwrap()).is_empty());
        assert!(nested("\n  - a: b").is_empty());
    }

    #[test]
    fn a_quoted_key_is_the_same_field() {
        let text = "---\n\"due date\": 2026-01-02\n'a: b':\n  - x\nc: 1\n---\n";
        let n = crate::note::Note::parse("A.md".into(), text);
        assert_eq!(n.value("due date"), Some("2026-01-02"));
        assert_eq!(n.values("a: b"), ["x"]);
        assert_eq!(get(text, "a: b").unwrap().trim(), "- x");
        let out = set(text, "due date", &Value::Scalar("2026-02-02".into()));
        assert_eq!(out, text.replace("01-02", "02-02"));
        let out = add_item(text, "a: b", "y").unwrap();
        assert_eq!(out, text.replace("  - x\n", "  - x\n  - y\n"));
        let out = set(text, "due date", &Value::List(vec!["a".into()]));
        assert!(out.contains("\"due date\":\n  - a\n"), "{out}");
    }

    #[test]
    fn an_escaped_backslash_is_one() {
        let text = "---\na: \"c\\\\d\"\n---\n";
        assert_eq!(
            crate::note::Note::parse("A.md".into(), text).value("a"),
            Some("c\\d")
        );
        assert_eq!(
            add_item(text, "a", "e").unwrap(),
            "---\na:\n  - c\\d\n  - e\n---\n"
        );
    }

    #[test]
    fn a_value_of_many_lines_is_a_block() {
        let out = set(
            "---\na: 1\nb: 2\n---\n",
            "a",
            &Value::Scalar("One: x\nTwo.".into()),
        );
        assert_eq!(out, "---\na: |-\n  One: x\n  Two.\nb: 2\n---\n");
        assert_eq!(
            crate::note::Note::parse("A.md".into(), &out).values("a"),
            ["One: x\nTwo."]
        );
    }

    #[test]
    fn a_list_keeps_its_lines_and_comments() {
        let text = "---\ntags: # what\n    # the first\n    - \"a\" # one\n    - b\n    - 'it''s \"q\"'\n    - \"c\\\\d\"\n    # the last\n    - c\nd: 1\n---\n";
        let out = add_item(&remove_item(text, "tags", "b").unwrap(), "tags", "e").unwrap();
        assert_eq!(
            out,
            text.replace("    - b\n", "").replace("- c\n", "- c\n    - e\n")
        );
    }

    #[test]
    fn fields_inside_fields_are_seen() {
        let holds = |yaml: &str| {
            let n = crate::note::Note::parse("A.md".into(), &format!("---\na:{yaml}\n---\n"));
            is_structured(n.field("a").unwrap())
        };
        for y in [
            "\n  city: Leeds",
            "\n  1st: Leeds",
            "\n  - name: Al\n    age: 3",
            "\n  - long\n    text",
            " {city: Leeds}",
            " [{city: Leeds}]",
            "\n  - - a",
            "\n  - [a, b]",
        ] {
            assert!(holds(y), "{y}");
        }
        for y in [
            "",
            " b: c",
            " [a, b]",
            "\n  - a\n  - \"[[B: c]]\"\n  - [[D]]\n  - \"x: y\"\n  - 12:30",
            " |\n  One: two.",
            " words\n  and more",
            " # none\n  - a",
        ] {
            assert!(!holds(y), "{y}");
        }
    }

    #[test]
    fn only_the_line_that_changes_is_rewritten() {
        let mixed = "---\r\na: 1\nb: 2\r\n---\nOne.\r\nTwo.\n";
        let out = set(mixed, "b", &Value::Scalar("3".into()));
        assert_eq!(out, mixed.replace("b: 2", "b: 3"));
    }

    #[test]
    fn a_comment_is_no_part_of_a_field() {
        let text = "---\ncomponents: [module]\n# see: \"[[Vel]]\"\nowner: Lark's Rest # since 'spring'\nlist:\n  # the first\n  - a # one\n  - 'b # not one'\n# for the next\nsize: town\nnotes: |\n  # kept\n---\n";
        let n = crate::note::Note::parse("A.md".into(), text);
        assert_eq!(n.traits, ["module"]);
        assert_eq!(n.value("owner"), Some("Lark's Rest"));
        assert_eq!(n.values("list"), ["a", "b # not one"]);
        assert_eq!(n.field("notes"), Some("|\n  # kept"));
        assert_eq!(get(text, "owner").unwrap(), "Lark's Rest");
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
    fn a_value_with_both_kinds_of_quotes_comes_back_as_given() {
        for given in [
            r#"The mill's "big" wheel: turns"#,
            r"The mill's C:\wheel: turns",
            r#"[[The Mill's "Big" Wheel]]"#,
            r#"'Tis "late": go"#,
        ] {
            let list = Value::List(vec![given.into(), "x: y".into(), given.into()]);
            let text = set("---\na: 1\n---\n", "a", &Value::Scalar(given.into()));
            let text = set(&text, "b", &list);
            let n = crate::note::Note::parse("A.md".into(), &text);
            assert_eq!(n.value("a"), Some(given), "{text}");
            assert_eq!(n.values("b"), [given, "x: y", given], "{text}");
            assert_eq!(scalar(&get(&text, "a").unwrap()), given);
            // Writing back what was read changes nothing.
            let again = Value::Scalar(n.value("a").unwrap().into());
            assert_eq!(set(&text, "a", &again), text);
        }
        let text = "---\na:\n  b: 'It''s \"so\": yes'\nc: ['It''s \"so\"', d]\n---\n";
        let n = crate::note::Note::parse("A.md".into(), text);
        assert_eq!(scalar(&nested(n.field("a").unwrap())[0].1), "It's \"so\": yes");
        assert_eq!(n.values("c"), ["It's \"so\"", "d"]);
    }

    #[test]
    fn reads_fields() {
        assert_eq!(get(NOTE, "province").unwrap(), "\"[[Varne]]\"");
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
