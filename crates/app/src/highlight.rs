//! What the editor marks in a note's Markdown, on top of the plain Markdown colouring. It knows the
//! note's traits, so it can say more than "this is a link": which kind of note a link reaches, when
//! a field points at the wrong kind of note, when a value isn't one the field allows, and which
//! frontmatter keys no trait defines. Kept free of UI types so it can be tested.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use lorewright_core::types::Schema;
use regex::Regex;

#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// A link to a note, with that note's first trait. Covers the whole link, `|shown text` and all.
    Link(String),
    /// A link to a note that doesn't exist yet.
    Missing,
    /// A field's link to a note of a kind the field doesn't take.
    WrongKind,
    /// `![[...]]`.
    Embed,
    /// A frontmatter key, with the trait that defines it.
    Key(String),
    /// A frontmatter key none of the note's traits define.
    UnknownKey,
    /// A value the field doesn't allow (an enum's list).
    BadValue,
    /// `> [!type]`, with its type.
    Callout(String),
    Tag,
    /// `%% ... %%`.
    Comment,
}

/// Keys every note may carry, whatever its traits.
const COMMON: &[&str] = &[
    "components",
    "status",
    "tags",
    "aliases",
    "created",
    "updated",
    "publish",
    "hidden_fields",
    "cssclasses",
];

static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(!?)\[\[([^\[\]|#^]*)([^\[\]|]*)(\|[^\[\]]*)?\]\]").unwrap());
static CALLOUT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^>+\s*(\[!([A-Za-z-]+)\][+-]?)").unwrap());
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[\s(])(#[A-Za-z][\w/-]*)").unwrap());
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)%%.*?%%").unwrap());

/// What the note's text holds worth marking. `targets` maps a lower-case note name or alias to
/// that note's traits.
pub fn marks(
    text: &str,
    schema: Option<&Schema>,
    targets: &HashMap<String, Vec<String>>,
) -> Vec<(Range<usize>, Mark)> {
    let mut out = Vec::new();
    let fm_end = frontmatter(text, schema, targets, &mut out);

    // Fenced code holds nothing to mark.
    let mut code: Vec<Range<usize>> = Vec::new();
    let mut open: Option<usize> = None;
    let mut pos = 0;
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        if pos >= fm_end && (t.starts_with("```") || t.starts_with("~~~")) {
            match open.take() {
                Some(s) => code.push(s..pos + line.len()),
                None => open = Some(pos),
            }
        }
        pos += line.len();
    }
    if let Some(s) = open {
        code.push(s..text.len());
    }
    let in_code = |at: usize| code.iter().any(|r| r.contains(&at));
    let body = fm_end..text.len();

    for c in LINK.captures_iter(text) {
        let m = c.get(0).unwrap();
        if m.start() < fm_end || in_code(m.start()) {
            continue;
        }
        link_marks(&c, None, targets, &mut out);
    }
    for c in CALLOUT.captures_iter(text) {
        let m = c.get(1).unwrap();
        if body.contains(&m.start()) && !in_code(m.start()) {
            out.push((m.range(), Mark::Callout(c[2].to_lowercase())));
        }
    }
    for c in TAG.captures_iter(text) {
        let m = c.get(1).unwrap();
        // Not a heading's hashes, and not inside a link.
        if body.contains(&m.start()) && !in_code(m.start()) && !inside_link(text, m.start()) {
            out.push((m.range(), Mark::Tag));
        }
    }
    for m in COMMENT.find_iter(text) {
        if body.contains(&m.start()) && !in_code(m.start()) {
            out.push((m.range(), Mark::Comment));
        }
    }
    out.sort_by_key(|(r, _)| (r.start, r.end));
    out
}

fn inside_link(text: &str, at: usize) -> bool {
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let before = &text[line_start..at];
    before.rfind("[[").is_some_and(|o| !before[o..].contains("]]"))
}

/// Marks for one link, as a whole: by the kind of note it reaches, missing, or the wrong kind for
/// `field_to`.
fn link_marks(
    c: &regex::Captures,
    field_to: Option<&[String]>,
    targets: &HashMap<String, Vec<String>>,
    out: &mut Vec<(Range<usize>, Mark)>,
) {
    let m = c.get(0).unwrap();
    let target = c[2].trim();
    let base = target
        .rsplit('/')
        .next()
        .unwrap_or(target)
        .trim_end_matches(".md")
        .to_lowercase();
    if base.contains('.') {
        // An attachment: an image or file, not a note, so it has no kind to colour it by.
        out.push((m.range(), Mark::Link(String::new())));
        if !c[1].is_empty() {
            out.push((m.range(), Mark::Embed));
        }
        return;
    }
    let mark = match targets.get(&base) {
        None if base.is_empty() => Mark::Link(String::new()),
        None => Mark::Missing,
        Some(traits) => match field_to {
            Some(to) if !to.is_empty() && !traits.iter().any(|t| to.contains(t)) => Mark::WrongKind,
            _ => Mark::Link(traits.first().cloned().unwrap_or_default()),
        },
    };
    out.push((m.range(), mark));
    if !c[1].is_empty() {
        out.push((m.start()..m.start() + 1, Mark::Embed));
    }
}

/// Mark the frontmatter; return where it ends and the note's traits.
fn frontmatter(
    text: &str,
    schema: Option<&Schema>,
    targets: &HashMap<String, Vec<String>>,
    out: &mut Vec<(Range<usize>, Mark)>,
) -> usize {
    let Some(fm) = text.strip_prefix("---\n") else {
        return 0;
    };
    let Some(close) = fm.find("\n---") else {
        return 0;
    };
    let end = 4 + close + 4;
    let traits = lorewright_core::note::Note::parse(String::new(), text).traits;
    let mut pos = 4;
    let mut key: Option<String> = None;
    for line in fm[..close + 1].split_inclusive('\n') {
        let indented = line.starts_with([' ', '\t', '-']);
        if !indented && let Some((k, v)) = line.split_once(':') {
            let k = k.trim_end();
            if !k.is_empty() && !k.starts_with('#') {
                key = Some(k.to_string());
                let range = pos..pos + k.len();
                let def = schema.and_then(|s| {
                    traits
                        .iter()
                        .find_map(|t| s.traits.get(t)?.fields.get(k).map(|f| (t.clone(), f)))
                });
                match &def {
                    Some((t, _)) => out.push((range, Mark::Key(t.clone()))),
                    None if schema.is_some()
                        && !traits.is_empty()
                        && !COMMON.contains(&k)
                        && !k.starts_with("aat-") =>
                    {
                        out.push((range, Mark::UnknownKey))
                    }
                    None => {}
                }
                // An enum's value must be one it lists.
                let vstart = pos + k.len() + 1;
                if let Some((_, f)) = &def
                    && f.kind == "enum"
                    && !f.values.is_empty()
                {
                    let raw = v.trim();
                    let items: Vec<&str> = raw
                        .trim_start_matches('[')
                        .trim_end_matches(']')
                        .split(',')
                        .map(|x| x.trim().trim_matches(['"', '\'']))
                        .filter(|x| !x.is_empty())
                        .collect();
                    if items.iter().any(|x| !f.values.iter().any(|ok| ok == x)) {
                        let off = v.find(raw).unwrap_or(0);
                        out.push((vstart + off..vstart + off + raw.len(), Mark::BadValue));
                    }
                }
            }
        }
        // Links in this line belong to the current key.
        let to = key
            .as_deref()
            .and_then(|k| schema.and_then(|s| s.field(&traits, k)))
            .map(|f| f.to.clone());
        for c in LINK.captures_iter(line) {
            link_marks_shifted(&c, pos, to.as_deref(), targets, out);
        }
        pos += line.len();
    }
    end.min(text.len())
}

/// [`link_marks`] for a match made on one line, `by` bytes into the text.
fn link_marks_shifted(
    c: &regex::Captures,
    by: usize,
    field_to: Option<&[String]>,
    targets: &HashMap<String, Vec<String>>,
    out: &mut Vec<(Range<usize>, Mark)>,
) {
    let mut local = Vec::new();
    link_marks(c, field_to, targets, &mut local);
    out.extend(local.into_iter().map(|(r, m)| (r.start + by..r.end + by, m)));
}

#[cfg(test)]
mod tests {
    use super::{Mark, marks};
    use std::collections::HashMap;

    fn schema() -> lorewright_core::types::Schema {
        lorewright_core::types::Schema::from_texts([
            "name = \"settlement\"\n[fields]\nprovince = { type = \"link\", to = [\"region\"] }\nsize = { type = \"enum\", values = [\"town\", \"city\"] }\n",
        ])
        .unwrap()
    }

    fn targets() -> HashMap<String, Vec<String>> {
        HashMap::from([
            ("elder peaks".to_string(), vec!["region".to_string()]),
            ("marcus".to_string(), vec!["character".to_string()]),
        ])
    }

    fn at<'a>(text: &'a str, ms: &[(std::ops::Range<usize>, Mark)], want: &Mark) -> Vec<&'a str> {
        ms.iter()
            .filter(|(_, m)| m == want)
            .map(|(r, _)| &text[r.clone()])
            .collect()
    }

    #[test]
    fn frontmatter_is_checked_against_the_traits() {
        let text = "---\ncomponents: [settlement]\nprovince: \"[[Marcus]]\"\nsize: village\nfoo: 1\n---\nSee [[Elder Peaks|the peaks]] and [[Nowhere]].\n";
        let s = schema();
        let ms = marks(text, Some(&s), &targets());
        assert_eq!(at(text, &ms, &Mark::WrongKind), vec!["[[Marcus]]"]);
        assert_eq!(at(text, &ms, &Mark::BadValue), vec!["village"]);
        assert_eq!(at(text, &ms, &Mark::UnknownKey), vec!["foo"]);
        assert_eq!(
            at(text, &ms, &Mark::Key("settlement".into())),
            vec!["province", "size"]
        );
        assert_eq!(
            at(text, &ms, &Mark::Link("region".into())),
            vec!["[[Elder Peaks|the peaks]]"]
        );
        assert_eq!(at(text, &ms, &Mark::Missing), vec!["[[Nowhere]]"]);
    }

    #[test]
    fn a_link_with_shown_text_is_one_colour() {
        let text = "[[Marcus|him]], [[Elder Peaks#Top|the top]], [[Nowhere|there]]\n";
        let ms = marks(text, None, &targets());
        let want = [
            ("[[Marcus|him]]", Mark::Link("character".into())),
            ("[[Elder Peaks#Top|the top]]", Mark::Link("region".into())),
            ("[[Nowhere|there]]", Mark::Missing),
        ];
        let got: Vec<_> = ms.iter().map(|(r, m)| (&text[r.clone()], m.clone())).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn a_file_link_is_one_colour_brackets_and_all() {
        let text = "![[canal.webp|300]] and [[deed.pdf]]\n";
        let ms = marks(text, None, &targets());
        assert_eq!(
            at(text, &ms, &Mark::Link(String::new())),
            vec!["![[canal.webp|300]]", "[[deed.pdf]]"]
        );
        assert_eq!(at(text, &ms, &Mark::Embed), vec!["![[canal.webp|300]]"]);
    }

    #[test]
    fn body_extras() {
        let text =
            "> [!truth]- Hidden\n> text #secret\n%% map: start %%\n```\n[[Nowhere]] #code\n```\n# Heading\n";
        let ms = marks(text, None, &targets());
        assert_eq!(at(text, &ms, &Mark::Callout("truth".into())), vec!["[!truth]-"]);
        assert_eq!(at(text, &ms, &Mark::Tag), vec!["#secret"]);
        assert_eq!(at(text, &ms, &Mark::Comment), vec!["%% map: start %%"]);
        assert!(at(text, &ms, &Mark::Missing).is_empty());
    }
}
