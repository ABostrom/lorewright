//! A note's markdown as HTML: wikilinks, embeds and callouts the way Obsidian shows them, and the
//! public filter (the wiki's hiding rules). Pure text in, text out, so the browser app can use it too.

use std::sync::LazyLock;

use pulldown_cmark::{Options, Parser, html};
use regex::Regex;

static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)%%.*?%%").unwrap());
/// An Obsidian block id at a line's end (`^flood`): a link target, not something to read.
static BLOCK_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)[ \t]+\^[A-Za-z0-9-]+[ \t]*$").unwrap());
static EMBED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[\[([^\[\]]+?)\]\]").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\[\]]+?)\]\]").unwrap());
static CALLOUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*>\s*\[!(\w+)\]([-+]?)\s*(.*)$").unwrap());
/// A `key:: value` line inside a callout (the knowledge plugin's fields).
static FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*>\s*([A-Za-z_]+)::\s*(.*)$").unwrap());
static SECRET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\s*>\s*\[!\w+\][-+]?\s*Behind the screen").unwrap());

/// How links and embeds are written into the page.
pub trait Resolver {
    /// The note a link names, as the name to link to, or `None` when it isn't on the site.
    fn note(&self, target: &str) -> Option<String>;
    /// The address of an attachment (image...) by file name, or `None` when it isn't on the site.
    fn file(&self, target: &str) -> Option<String>;
}

/// Whether a note goes on the public site: not under `Story/`, and not `publish: false`.
pub fn is_public(rel: &str, publish: Option<&str>) -> bool {
    let p = publish.map(|v| v.trim().trim_matches(['\'', '"']).to_lowercase());
    !rel.starts_with("Story/") && !matches!(p.as_deref(), Some("false" | "no"))
}

/// Cut what the players mustn't read: every callout titled "Behind the screen" (as the wiki
/// does), every `[!truth]` callout that doesn't say `secret:: false` (the knowledge plugin's
/// secrets, as the export plugin cuts them), and in `[!claim]` / `[!account]` callouts the
/// `key:: value` lines, which say who lies and who is fooled. The claim's own words stay.
pub fn strip_secrets(md: &str) -> String {
    let lines: Vec<&str> = md.split('\n').collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0;
    let quoted = |l: &str| l.trim_start().starts_with('>');
    while i < lines.len() {
        let kind = CALLOUT.captures(lines[i]).map(|c| c[1].to_lowercase());
        let end = {
            let mut j = i + 1;
            while j < lines.len() && quoted(lines[j]) {
                j += 1;
            }
            j
        };
        if SECRET.is_match(lines[i]) {
            i = end;
            continue;
        }
        match kind.as_deref() {
            Some("truth") => {
                let open = lines[i + 1..end].iter().any(|l| {
                    FIELD.captures(l).is_some_and(|c| {
                        c[1].eq_ignore_ascii_case("secret")
                            && matches!(c[2].trim().to_lowercase().as_str(), "false" | "no")
                    })
                });
                if open {
                    out.push(lines[i]);
                    out.extend(lines[i + 1..end].iter().filter(|l| !FIELD.is_match(l)));
                }
                i = end;
            }
            Some("claim" | "account") => {
                out.push(lines[i]);
                out.extend(lines[i + 1..end].iter().filter(|l| !FIELD.is_match(l)));
                i = end;
            }
            _ => {
                out.push(lines[i]);
                i += 1;
            }
        }
    }
    out.join("\n")
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Percent-encode a name for a URL fragment or path.
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn is_image(name: &str) -> bool {
    let l = name.to_lowercase();
    [".png", ".jpg", ".jpeg", ".webp", ".gif", ".svg"]
        .iter()
        .any(|e| l.ends_with(e))
}

/// Swap wikilinks and embeds for HTML, outside code.
fn links(md: &str, r: &dyn Resolver) -> String {
    lorewright_core::note::map_outside_code(md, |prose| links_in(prose, r), str::to_string)
}

/// [`links`] for a piece of text with no code in it.
fn links_in(text: &str, r: &dyn Resolver) -> String {
    if !text.contains("[[") {
        return text.to_string();
    }
    let line = EMBED.replace_all(text, |c: &regex::Captures| {
        let inner = &c[1];
        let (target, alt) = inner.split_once('|').unwrap_or((inner, ""));
        let target = target.trim();
        if is_image(target) {
            return match r.file(target) {
                Some(url) => {
                    let width = alt
                        .trim()
                        .parse::<u32>()
                        .map(|w| format!(" width=\"{w}\""))
                        .unwrap_or_default();
                    format!("<img src=\"{}\" alt=\"{}\"{width}>", escape(&url), escape(target))
                }
                None => String::new(),
            };
        }
        format!("[[{inner}]]")
    });
    let line = LINK.replace_all(&line, |c: &regex::Captures| {
        let inner = &c[1];
        let (target, text) = match inner.split_once('|') {
            // `[[Name\|shown]]` is the form used inside table rows.
            Some((t, x)) => (t.trim_end_matches('\\'), x.to_string()),
            None => (inner, inner.split('#').next().unwrap_or(inner).to_string()),
        };
        let name = target.split('#').next().unwrap_or(target).trim();
        match r.note(name) {
            Some(n) => format!(
                "<a class=\"wl\" href=\"#/n/{}\">{}</a>",
                encode(&n),
                escape(text.trim())
            ),
            None => format!("<span class=\"wl-missing\">{}</span>", escape(text.trim())),
        }
    });
    line.into_owned()
}

fn markdown(md: &str) -> String {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_FOOTNOTES);
    let mut s = String::new();
    html::push_html(&mut s, Parser::new_ext(md, opts));
    s
}

/// The body without its `# Title` line when that is the note's own name and the first heading:
/// the page already shows the name above the text.
pub fn without_title(md: &str, name: &str) -> String {
    let mut fenced = false;
    let mut at = 0;
    for line in md.split_inclusive('\n') {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
        } else if !fenced && t.starts_with('#') {
            if let Some(title) = t.strip_prefix("# ")
                && title.trim().eq_ignore_ascii_case(name.trim())
            {
                return format!("{}{}", &md[..at], &md[at + line.len()..]);
            }
            break;
        }
        at += line.len();
    }
    md.to_string()
}

/// The note body as HTML.
pub fn to_html(md: &str, r: &dyn Resolver) -> String {
    let md = COMMENT.replace_all(md, "");
    let md = BLOCK_ID.replace_all(&md, "");
    let md = links(&md, r);
    let lines: Vec<&str> = md.split('\n').collect();
    let mut out = String::new();
    let mut plain: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some(c) = CALLOUT.captures(lines[i]) else {
            plain.push(lines[i]);
            i += 1;
            continue;
        };
        out.push_str(&markdown(&plain.join("\n")));
        plain.clear();
        let kind = c[1].to_lowercase();
        let fold = &c[2];
        let title = match c[3].trim() {
            "" => {
                let mut t = kind.clone();
                if let Some(f) = t.get_mut(0..1) {
                    f.make_ascii_uppercase();
                }
                t
            }
            t => t.to_string(),
        };
        i += 1;
        let mut inner = Vec::new();
        while i < lines.len() && lines[i].trim_start().starts_with('>') {
            let l = lines[i].trim_start().strip_prefix('>').unwrap_or("");
            inner.push(l.strip_prefix(' ').unwrap_or(l));
            i += 1;
        }
        let body = to_html_inner(&inner.join("\n"));
        let title = markdown(&title);
        let title = title
            .trim()
            .strip_prefix("<p>")
            .and_then(|t| t.strip_suffix("</p>"))
            .unwrap_or(title.trim());
        if fold.is_empty() {
            out.push_str(&format!(
                "<div class=\"callout callout-{kind}\"><div class=\"callout-title\">{title}</div><div class=\"callout-body\">{body}</div></div>\n"
            ));
        } else {
            let open = if fold == "+" { " open" } else { "" };
            out.push_str(&format!(
                "<details class=\"callout callout-{kind}\"{open}><summary class=\"callout-title\">{title}</summary><div class=\"callout-body\">{body}</div></details>\n"
            ));
        }
    }
    out.push_str(&markdown(&plain.join("\n")));
    out
}

/// A callout's inside: links are already HTML, but it may hold callouts of its own.
fn to_html_inner(md: &str) -> String {
    struct Done;
    impl Resolver for Done {
        fn note(&self, _: &str) -> Option<String> {
            None
        }
        fn file(&self, _: &str) -> Option<String> {
            None
        }
    }
    to_html(md, &Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct R;
    impl Resolver for R {
        fn note(&self, t: &str) -> Option<String> {
            (t == "Greyvale").then(|| t.to_string())
        }
        fn file(&self, t: &str) -> Option<String> {
            Some(format!("files/{}", encode(t)))
        }
    }

    #[test]
    fn code_keeps_its_links_as_written() {
        let h = to_html("Use `[[Greyvale]]` to link.\n\n```\n[[Greyvale]]\n```\n", &R);
        assert!(!h.contains("class=\"wl\""), "{h}");
        assert!(h.contains("<code>[[Greyvale]]</code>"), "{h}");
    }

    #[test]
    fn the_title_line_is_dropped_once() {
        assert_eq!(
            without_title("%% map %%\n# Greyvale\nText\n# Greyvale\n", "Greyvale"),
            "%% map %%\nText\n# Greyvale\n"
        );
        assert_eq!(
            without_title("## Other\n# Greyvale\n", "Greyvale"),
            "## Other\n# Greyvale\n"
        );
    }

    #[test]
    fn links_embeds_and_callouts() {
        let md = "See [[Greyvale|the vale]] and [[Nowhere]].\n\n![[Greyvale map.jpg]]\n\n> [!note] Proposed\n> An idea about [[Greyvale]].\n\nAfter.";
        let h = to_html(md, &R);
        assert!(
            h.contains("<a class=\"wl\" href=\"#/n/Greyvale\">the vale</a>"),
            "{h}"
        );
        assert!(h.contains("<span class=\"wl-missing\">Nowhere</span>"));
        assert!(h.contains("<img src=\"files/Greyvale%20map.jpg\""));
        assert!(h.contains("callout-note"));
        assert!(h.contains("<a class=\"wl\" href=\"#/n/Greyvale\">Greyvale</a>"));
        assert!(h.contains("<p>After.</p>"));
    }

    #[test]
    fn public_rules() {
        let md = "Open.\n> [!warning] Behind the screen\n> Secret.\n\nMore.";
        let s = strip_secrets(md);
        assert!(!s.contains("Secret"));
        assert!(s.contains("More."));
        assert!(!is_public("Story/Ashes/Session 1.md", None));
        assert!(!is_public("Cosmology/X.md", Some("false")));
        assert!(is_public("Cosmology/X.md", None));
    }

    #[test]
    fn knowledge_secrets_stay_off_the_public_site() {
        let md = "A.\n> [!truth] What happened ^t\n> The mill was burned.\n\nB.\n> [!truth] Known\n> secret:: false\n> Everyone knows.\n\n> [!claim] An accident ^c\n> truth:: false\n> told_by:: [[Aren]] (lie)\n> It was an accident.\n\nC.";
        let s = strip_secrets(md);
        assert!(!s.contains("burned"), "{s}");
        assert!(s.contains("Everyone knows.") && !s.contains("secret::"), "{s}");
        assert!(
            s.contains("It was an accident.") && !s.contains("(lie)") && !s.contains("truth::"),
            "{s}"
        );
        assert!(s.contains("A.") && s.contains("B.") && s.contains("C."));
    }
}
