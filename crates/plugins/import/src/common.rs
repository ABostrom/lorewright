//! What the importers of other programs' exports share: names that work as notes, the traits a
//! folder's notes get, field names, and text kept from reading as Markdown.

use std::collections::{BTreeMap, HashSet};

use lorewright_core::Schema;
use lorewright_core::vault::name_problem;
use lorewright_plugin::ImportCx;

/// `raw` as a note's name: what file names and links can't hold is taken out or written another way.
pub(crate) fn clean_name(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.chars() {
        match c {
            '’' | '‘' | 'ʼ' => out.push('\''),
            ':' => out.push_str(" - "),
            '/' | '\\' | '|' => out.push('-'),
            '"' => out.push('\''),
            '[' => out.push('('),
            ']' => out.push(')'),
            '*' | '?' | '<' | '>' | '#' | '^' => {}
            c if c.is_whitespace() || c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    let words = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = words
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .trim_end_matches(" -")
        .to_string();
    match name_problem(&name) {
        None => name,
        Some(_) if name.is_empty() => "Untitled".into(),
        // A name Windows keeps for itself.
        Some(_) => format!("{name} note"),
    }
}

/// Names given out so far, so that no two notes share one.
#[derive(Default)]
pub(crate) struct Names(HashSet<String>);

impl Names {
    /// A free name for a note called `raw`: itself, or with the page it sits under (`Tavern
    /// (Greyvale)`), or numbered.
    pub(crate) fn take(&mut self, raw: &str, under: Option<&str>) -> String {
        let name = clean_name(raw);
        let under = under.map(clean_name).filter(|u| *u != name);
        let tries = std::iter::once(name.clone())
            .chain(under.map(|u| format!("{name} ({u})")))
            .chain((2..).map(|n| format!("{name} {n}")));
        for t in tries {
            if self.0.insert(t.to_lowercase()) {
                return t;
            }
        }
        name
    }
}

/// Folder names as one path under `docs/`.
pub(crate) fn folder<S: AsRef<str>>(parts: &[S]) -> String {
    parts
        .iter()
        .map(|p| clean_name(p.as_ref()))
        .collect::<Vec<_>>()
        .join("/")
}

/// The traits a note gets: what `--opt trait.<Folder>=` says for the nearest folder or page above
/// it, else the trait its own folder is named after (`Characters` for `character`), else
/// `--opt trait=`.
pub(crate) fn traits(cx: &ImportCx, above: &[String]) -> Vec<String> {
    let split = |v: &str| -> Vec<String> {
        v.split(',')
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect()
    };
    for name in above.iter().rev() {
        let said = cx.options.iter().find(|(k, _)| {
            k.strip_prefix("trait.")
                .is_some_and(|f| f.trim().eq_ignore_ascii_case(name.trim()))
        });
        if let Some((_, v)) = said {
            return split(v);
        }
    }
    if let (Some(schema), Some(name)) = (cx.schema, above.last())
        && let Some(t) = trait_called(schema, name)
    {
        return vec![t];
    }
    cx.options.get("trait").map(|v| split(v)).unwrap_or_default()
}

/// The trait `name` is the name of, one or many: `Characters`, `Cities`, `Boxes`, `Cosmic forces`.
fn trait_called(schema: &Schema, name: &str) -> Option<String> {
    let want = key(name);
    let mut forms = vec![want.clone()];
    forms.extend(want.strip_suffix("ies").map(|s| format!("{s}y")));
    forms.extend(want.strip_suffix("es").map(str::to_string));
    forms.extend(want.strip_suffix('s').map(str::to_string));
    let named = |form: &String| schema.traits.keys().find(|t| key(t) == *form).cloned();
    forms.iter().find_map(named)
}

/// A label as a field's name: `Located in` is `located_in`.
pub(crate) fn key(label: &str) -> String {
    let mut out = String::new();
    for c in label.trim().chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_end_matches('_').to_string()
}

/// Whether a note with these traits keeps `field` as a list.
pub(crate) fn is_list(cx: &ImportCx, traits: &[String], field: &str) -> bool {
    cx.schema
        .and_then(|s| s.field_or_common(traits, field))
        .is_some_and(|f| f.kind.starts_with("list"))
}

/// Set a field, adding to it when two labels come to the same name.
pub(crate) fn add_field(fields: &mut Vec<(String, Vec<String>)>, name: String, values: Vec<String>) {
    // The importer decides the traits, never a page's own label.
    if name.is_empty() || name == "components" || values.is_empty() {
        return;
    }
    match fields.iter_mut().find(|(f, _)| *f == name) {
        Some((_, have)) => have.extend(values),
        None => fields.push((name, values)),
    }
}

/// Plain words kept from reading as Markdown. A `[[link]]` typed in them stays one.
pub(crate) fn escape(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        let before = i.checked_sub(1).map(|j| chars[j]);
        let after = chars.get(i + 1).copied();
        let special = match c {
            '\\' | '*' | '`' => true,
            '<' => after.is_some_and(|a| a.is_alphabetic() || matches!(a, '/' | '!')),
            '_' => !(before.is_some_and(char::is_alphanumeric) && after.is_some_and(char::is_alphanumeric)),
            ']' => after == Some('('),
            '~' | '=' | '%' => after == Some(c) && before != Some(c),
            _ => false,
        };
        if special {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A paragraph's lines, none of them starting as a heading, quote, list or rule does.
pub(crate) fn escape_starts(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let line = line.trim_start();
            let hashes = line.trim_start_matches('#');
            let heading = hashes.len() < line.len() && (hashes.is_empty() || hashes.starts_with(' '));
            let marker = line.starts_with('>')
                || ["- ", "+ "].iter().any(|m| line.starts_with(m))
                || (line.len() > 2 && line.chars().all(|c| c == '-'))
                || matches!(line, "-" | "+");
            if heading || marker {
                return format!("\\{line}");
            }
            let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let rest = &line[digits..];
            if (1..10).contains(&digits) && (rest.starts_with(". ") || rest.starts_with(") ")) {
                return format!("{}\\{rest}", &line[..digits]);
            }
            line.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `inner` between Markdown marks, with the spaces at its ends left outside them.
pub(crate) fn mark(inner: &str, open: &str, close: &str) -> String {
    let core = inner.trim();
    if core.is_empty() {
        return inner.to_string();
    }
    let lead = &inner[..inner.len() - inner.trim_start().len()];
    let tail = &inner[inner.trim_end().len()..];
    format!("{lead}{open}{core}{close}{tail}")
}

/// A link to a note, showing `shown` when that isn't its name.
pub(crate) fn wikilink(name: &str, shown: &str) -> String {
    let shown = shown.replace(['[', ']', '|', '\n'], " ");
    let shown = shown.trim();
    if shown.is_empty() || shown == name {
        format!("[[{name}]]")
    } else {
        format!("[[{name}|{shown}]]")
    }
}

/// Rows of cells as a Markdown table, the first row its head.
pub(crate) fn table(rows: &[Vec<String>]) -> String {
    let wide = rows.iter().map(Vec::len).max().unwrap_or(0);
    if wide == 0 {
        return String::new();
    }
    let mut out = String::new();
    for (i, row) in rows.iter().enumerate() {
        out.push('|');
        for c in 0..wide {
            let cell = row.get(c).map(String::as_str).unwrap_or("");
            let cell = cell.trim().replace("\\|", "|").replace('|', "\\|");
            out.push_str(&format!(" {} |", cell.replace('\n', "<br>")));
        }
        out.push('\n');
        if i == 0 {
            out.push_str(&format!("|{}\n", " --- |".repeat(wide)));
        }
    }
    out.trim_end().to_string()
}

/// `text` as a callout: a collapsed one when `folded`.
pub(crate) fn callout(kind: &str, title: &str, folded: bool, text: &str) -> String {
    let fold = if folded { "-" } else { "" };
    let mut out = format!("> [!{kind}]{fold} {title}").trim_end().to_string();
    for line in text.trim().lines() {
        out.push_str(format!("\n> {line}").trim_end());
    }
    out
}

/// What the GM alone reads: the title Lorewright's websites, exports and handouts leave out.
pub(crate) fn behind_the_screen(text: &str) -> String {
    callout("warning", "Behind the screen", true, text)
}

/// The headings of `text` this many levels down, outside code.
pub(crate) fn deeper(text: &str, by: usize) -> String {
    let mut fenced = false;
    text.lines()
        .map(|line| {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
            }
            let level = line.len() - line.trim_start_matches('#').len();
            if fenced || level == 0 || !line[level..].starts_with(' ') {
                return line.to_string();
            }
            format!("{}{}", "#".repeat((level + by).min(6)), &line[level..])
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Options an importer knows, so a misspelt one is an error and not a silence.
pub(crate) fn known(options: &BTreeMap<String, String>, names: &[&str]) -> Result<(), String> {
    let odd = options
        .keys()
        .find(|k| !k.starts_with("trait.") && !names.contains(&k.as_str()));
    match odd {
        Some(k) => Err(format!("unknown option '{k}' ({})", names.join(", "))),
        None => Ok(()),
    }
}

/// A word or two as a tag, which holds no spaces.
pub(crate) fn tag(raw: &str) -> String {
    let words = raw.trim().trim_start_matches('#').split_whitespace();
    words.collect::<Vec<_>>().join("-")
}

/// Whether Lorewright keeps a file of this name in a vault: a picture, a sound, a film or a PDF.
pub(crate) fn can_keep(name: &str) -> bool {
    const KINDS: &[&str] = &[
        "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif", "tif", "tiff", "pdf", "mp3", "ogg", "wav",
        "m4a", "mp4", "webm",
    ];
    let ending = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    ending.is_some_and(|e| KINDS.contains(&e.as_str()))
}
