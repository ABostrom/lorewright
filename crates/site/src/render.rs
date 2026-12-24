//! A note's markdown as HTML: wikilinks, embeds and callouts, and the
//! public filter (the wiki's hiding rules). Pure text in, text out, so the browser app can use it too.

use lorewright_core::render::{Fact, fact};
use std::sync::LazyLock;

use lorewright_core::footnotes::{self, Footnotes};
use lorewright_drawing::{Drawing, LANGUAGE, Leads, leads};
use lorewright_maths::Formula;
use pulldown_cmark::{Event, Options, Parser, Tag, html};
use regex::Regex;

static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)%%.*?%%").unwrap());
/// A block id at a line's end (`^flood`): a link target, not something to read.
static BLOCK_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)[ \t]+\^[A-Za-z0-9-]+[ \t]*$").unwrap());
static EMBED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[\[([^\[\]]+?)\]\]").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\[\]]+?)\]\]").unwrap());
static CALLOUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*>\s*\[!(\w+)\]([-+]?)\s*(.*)$").unwrap());

static MATHS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("<code>(lorewright-maths-[0-9a-z]+)</code>").unwrap());
static DRAWING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        "(?s)<pre><code class=\"language-{LANGUAGE}\">(.*?)</code></pre>"
    ))
    .unwrap()
});
/// How a formula's picture says black.
const BLACK: &str = "rgba(0,0,0,1)";

/// How links and embeds are written into the page.
pub trait Resolver {
    /// The note a link names, as the name to link to, or `None` when it isn't on the site.
    fn note(&self, target: &str) -> Option<String>;
    /// The address of an attachment (image...) by file name, or `None` when it isn't on the site.
    fn file(&self, target: &str) -> Option<String>;
}

/// Cut what the players mustn't read, as the switched-on plugins say (the core's visibility
/// hook): "Behind the screen" sections and callouts (GM notes), secret `[!truth]` callouts and the
/// stance lines of claims (knowledge)... The site knows none of that markup itself.
pub fn strip_secrets(md: &str) -> String {
    lorewright_core::visibility::cut(md, lorewright_core::visibility::Trust::Public)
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
                    // In a span, since an `<img>` alone on its line would make HTML of the lines below it.
                    let (url, alt) = (escape(&url), escape(target));
                    format!("<span><img src=\"{url}\" alt=\"{alt}\"{width}></span>")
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

/// The address on the site of a picture written the Markdown way, `![a mill](../images/mill.png)`.
/// `None` for one on the web, and for one the vault doesn't have.
fn picture(url: &str, r: &dyn Resolver) -> Option<String> {
    if url.contains(':') || url.starts_with("//") {
        return None;
    }
    let path = crate::decode(url);
    is_image(&path).then(|| r.file(&path)).flatten()
}

fn markdown(md: &str, r: &dyn Resolver) -> String {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    let mut s = String::new();
    let events = Parser::new_ext(md, opts).map(|mut e| {
        if let Event::Start(Tag::Image { dest_url, .. }) = &mut e
            && let Some(url) = picture(dest_url, r)
        {
            *dest_url = url.into();
        }
        e
    });
    html::push_html(&mut s, events);
    s
}

/// The body without its `# Title` line when that is the note's own name and the first heading:
/// the page already shows the name above the text.
pub fn without_title(md: &str, name: &str) -> String {
    let first = lorewright_core::note::headings(md).into_iter().next();
    if let Some(h) = first.filter(|h| h.level == 1 && h.title().eq_ignore_ascii_case(name.trim())) {
        let own = |(k, _): &(usize, &str)| !h.has(*k);
        let lines = md.split_inclusive('\n').enumerate().filter(own);
        return lines.map(|(_, l)| l).collect();
    }
    md.to_string()
}

/// The note body as HTML.
pub fn to_html(md: &str, r: &dyn Resolver) -> String {
    drawings(&maths(&words(md, r)), r)
}

/// The Markdown without the comments in its Mermaid blocks. They are notes to whoever wrote it, and in
/// a block nothing draws they would be there to read. Each takes a line, and has no end mark for
/// [`COMMENT`] to stop at.
fn without_diagram_comments(md: &str) -> String {
    if !md.contains("mermaid") {
        return md.to_string();
    }
    // The fence of the Mermaid block we are in, or of any other code.
    let mut fence: Option<(String, bool)> = None;
    let kept = md.split('\n').filter(|line| {
        let (_, inner) = lorewright_core::visibility::unquote(line);
        let t = inner.trim();
        let mark = t.chars().next().filter(|c| matches!(c, '`' | '~')).unwrap_or(' ');
        let marks = t.len() - t.trim_start_matches(mark).len();
        match &fence {
            Some((f, _)) if t.starts_with(f.as_str()) && marks == t.len() => fence = None,
            Some((_, mermaid)) => return !(*mermaid && t.starts_with("%%")),
            None if marks >= 3 => {
                let lang = t[marks..].split_whitespace().next().unwrap_or_default();
                fence = Some((t[..marks].to_string(), lang.eq_ignore_ascii_case("mermaid")));
            }
            None => {}
        }
        true
    });
    kept.collect::<Vec<_>>().join("\n")
}

/// The body as HTML but for its maths and drawings, which stay as code.
fn words(md: &str, r: &dyn Resolver) -> String {
    // Plugins may change the Markdown first (`render.body`) and draw their code blocks.
    let prepared = lorewright_core::render::prepare(md);
    let md = lorewright_maths::mark(&without_diagram_comments(&prepared));
    let md = COMMENT.replace_all(&md, "");
    let md = BLOCK_ID.replace_all(&md, "");
    let md = lorewright_core::render::cards(&md);
    let md = lorewright_core::render::fields_in_words(&md);
    let md = lorewright_core::note::highlights(&links(&md, r), "<mark>", "</mark>");
    // Numbered before the callouts are taken out, so that the numbers run through them too.
    let md = footnotes::gather(&md);
    let notes = Footnotes::of(&md);
    let raise = |md: &str| {
        notes.raise_as(md, &|n| {
            format!("<sup class=\"footnote-reference\" id=\"fnref-{n}\"><a href=\"#fn-{n}\">{n}</a></sup>")
        })
    };
    let md = if notes.is_empty() {
        md
    } else {
        raise(&footnotes::cut(&md))
    };
    let lines: Vec<&str> = md.split('\n').collect();
    // A callout written in code is an example of one.
    let seen = lorewright_core::note::blank_code(&md);
    let is_code: Vec<bool> = seen.split('\n').map(|l| l.trim().is_empty()).collect();
    let mut out = String::new();
    let mut plain: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some(c) = CALLOUT.captures(lines[i]).filter(|_| !is_code[i]) else {
            plain.push(lines[i]);
            i += 1;
            continue;
        };
        out.push_str(&markdown(&plain.join("\n"), r));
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
        let (mut mark, mut rows) = (String::new(), String::new());
        while i < lines.len() && lines[i].trim_start().starts_with('>') {
            let l = lines[i].trim_start().strip_prefix('>').unwrap_or("");
            i += 1;
            match fact(l) {
                None => inner.push(l.strip_prefix(' ').unwrap_or(l)),
                Some(Fact::Row { label, value }) => {
                    let value = markdown(value, r);
                    let value = without_p(&value);
                    rows.push_str(&format!("<dt>{}</dt><dd>{value}</dd>", escape(label)));
                }
                // One that isn't written may have been cut from what this reader is given.
                Some(Fact::Mark {
                    words,
                    colour,
                    written: true,
                }) => {
                    mark = format!(
                        "<span class=\"callout-mark dot-{colour}\"><span class=\"apart\"> · </span>{}</span>",
                        escape(words)
                    );
                }
                Some(Fact::Mark { .. }) => {}
            }
        }
        let body = words(&inner.join("\n"), r);
        let title = markdown(&title, r);
        let title = without_p(&title);
        let rows = match rows.is_empty() {
            true => rows,
            false => format!("<dl class=\"callout-rows\">{rows}</dl>"),
        };
        let card = match lorewright_core::render::card(&kind).is_some() {
            true => " callout-card",
            false => "",
        };
        if fold.is_empty() {
            out.push_str(&format!(
                "<div class=\"callout callout-{kind}{card}\"><div class=\"callout-title\">{title}{mark}</div><div class=\"callout-body\">{body}{rows}</div></div>\n"
            ));
        } else {
            let open = if fold == "+" { " open" } else { "" };
            out.push_str(&format!(
                "<details class=\"callout callout-{kind}{card}\"{open}><summary class=\"callout-title\">{title}{mark}</summary><div class=\"callout-body\">{body}{rows}</div></details>\n"
            ));
        }
    }
    out.push_str(&markdown(&plain.join("\n"), r));
    if !notes.is_empty() {
        out.push_str("<ol class=\"footnotes\">\n");
        for (n, words) in (1..).zip(notes.words()) {
            let words = markdown(&raise(words), r);
            out.push_str(&format!(
                "<li id=\"fn-{n}\">{words}<a class=\"footnote-back\" href=\"#fnref-{n}\">↩</a></li>\n"
            ));
        }
        out.push_str("</ol>\n");
    }
    out
}

/// A line of HTML out of its paragraph.
fn without_p(html: &str) -> &str {
    let html = html.trim();
    let inside = html.strip_prefix("<p>").and_then(|t| t.strip_suffix("</p>"));
    inside.unwrap_or(html)
}

/// The code blocks that hold a drawing, as its picture.
fn drawings(html: &str, r: &dyn Resolver) -> String {
    let href = |key: &str| match leads(key)? {
        Leads::Note(name) => {
            let name = name.split('#').next().unwrap_or(name).trim();
            Some(format!("#/n/{}", encode(&r.note(name)?)))
        }
        Leads::Web(url) => Some(url.to_string()),
    };
    DRAWING
        .replace_all(html, |c: &regex::Captures| {
            let code = c[1].replace("&lt;", "<").replace("&gt;", ">");
            let code = code.replace("&quot;", "\"").replace("&amp;", "&");
            Drawing::read(&code).map_or_else(String::new, |d| d.svg(&href))
        })
        .into_owned()
}

/// The formulas set aside, as pictures in the colour and size of the text round them.
fn maths(html: &str) -> String {
    MATHS
        .replace_all(html, |c: &regex::Captures| {
            let Some(f) = Formula::of_code(&c[1]) else {
                return c[0].to_string();
            };
            let written = escape(&f.written());
            let Some(p) = lorewright_maths::draw(&f) else {
                let class = if lorewright_maths::DRAWS { "maths-wrong" } else { "maths-tex" };
                return format!("<code class=\"{class}\">{written}</code>");
            };
            let kind = if f.display { "maths maths-display" } else { "maths" };
            format!(
                "<span class=\"{kind}\" role=\"img\" aria-label=\"{written}\" style=\"width:{:.3}em;height:{:.3}em;vertical-align:{:.3}em\">{}</span>",
                p.width,
                p.height,
                p.baseline - p.height,
                p.svg.replace(BLACK, "currentColor"),
            )
        })
        .into_owned()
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
        assert_eq!(without_title("Greyvale\n===\nText\n", "Greyvale"), "Text\n");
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
    fn a_picture_the_markdown_way_is_found_like_an_embed() {
        let md = "![A mill](/images/Old%20mill.png)\n\n> [!note] ![b](../b.jpg \"B\")\n> ![c][c]\n>\n> [c]: <c d.png>\n";
        let h = to_html(md, &R);
        for img in [
            "<img src=\"files/%2Fimages%2FOld%20mill.png\" alt=\"A mill\" />",
            "<img src=\"files/..%2Fb.jpg\" alt=\"b\" title=\"B\" />",
            "<img src=\"files/c%20d.png\" alt=\"c\" />",
        ] {
            assert!(h.contains(img), "no {img} in {h}");
        }
        for kept in ["https://example.org/a.png", "//example.org/a.png", "notes.txt"] {
            let h = to_html(&format!("![x]({kept}) `![x](a.png)`"), &R);
            assert!(h.contains(&format!("src=\"{kept}\"")), "{h}");
            assert!(h.contains("<code>![x](a.png)</code>"), "{h}");
        }
    }

    #[test]
    fn the_line_after_a_picture_is_still_markdown() {
        for embed in ["![[a.png]]", "![[a.png|200]]"] {
            let h = to_html(
                &format!("{embed}\n- **first**\n- second\n\n> [!note] N\n> {embed}\n> **bold**\n"),
                &R,
            );
            assert!(h.contains("<li><strong>first</strong></li>"), "{h}");
            assert!(h.contains("<strong>bold</strong>"), "{h}");
            assert_eq!(h.matches("<img src=\"files/a.png\"").count(), 2, "{h}");
        }
    }

    #[test]
    fn a_drawing_is_a_picture_whose_links_are_only_to_what_is_on_the_site() {
        use lorewright_panel::{at, label};
        let d = Drawing::new(
            90.,
            20.,
            [
                label(at(9, 9), "==A== [[x]] <b> & 100%% $$").key("note:Greyvale"),
                label(at(9, 9), "Hidden").key("note:Vault").colour("link"),
                label(at(9, 9), "Web").key("https://example.org"),
            ],
        );
        let quoted = d.markdown().replace('\n', "\n> ");
        for md in [d.markdown(), format!("> [!note] A\n> {quoted}\n\nEnd %%x%%")] {
            let h = to_html(&md, &R);
            assert!(h.contains("<a href=\"#/n/Greyvale\">"), "{h}");
            assert!(h.contains(">==A== [[x]] &lt;b&gt; &amp; 100%% $$</text>"), "{h}");
            assert!(h.contains("Hidden") && !h.contains("Vault"), "{h}");
            assert!(h.contains("https://example.org") && !h.contains("<pre>"), "{h}");
        }
        assert_eq!(to_html("```lorewright-drawing\n{}\n```", &R).trim(), "");
    }

    #[test]
    fn what_a_diagram_says_to_its_writer_is_nobody_elses() {
        let md = "```mermaid\ngraph LR\n%% the mayor did it\nA-->B\n  %% and the clerk\nB-->C\n```\nA %%c%% b\n> ```mermaid\n> %% she knows\n> pie\n> ```\n```\n%% x\n```";
        let h = to_html(md, &R);
        for w in ["mayor", "clerk", "knows"] {
            assert!(!h.contains(w), "{h}");
        }
        assert!(
            h.contains("A--&gt;B\nB--&gt;C") && h.contains("pie") && h.contains("A  b"),
            "{h}"
        );
        assert!(h.contains("%% x"), "{h}");
    }

    #[test]
    fn highlights_and_footnotes_run_through_the_whole_note() {
        let md = "A ==[[Greyvale]] lie==[^1].\n\n> [!tip]- More\n> Of ==it==[^2]^[In [[Greyvale]].].\n\nEnd[^2].\n\n```\n> [!note] ==x==\n```\n\n[^1]: One.\n[^2]: Two.\n";
        let h = to_html(md, &R);
        assert!(h.contains("<mark><a class=\"wl\""), "{h}");
        assert!(h.contains("Of <mark>it</mark><sup"), "{h}");
        assert!(
            !h.contains("[^") && h.matches("footnote-reference").count() == 4,
            "{h}"
        );
        assert!(h.contains("<li id=\"fn-3\"><p>In <a class=\"wl\""), "{h}");
        let at = |what: &str| h.find(what).unwrap_or_else(|| panic!("no {what} in {h}"));
        assert!(at("lie") < at("<details") && at("</details>") < at("End"), "{h}");
        assert!(h.contains("<code>&gt; [!note] ==x==\n</code>"), "{h}");
    }

    #[test]
    fn maths_is_drawn_in_the_texts_colour() {
        let h = to_html(
            "So $x_1$ and:\n\n> [!note] $y$\n> $$\n> \\frac{1}{2}\n> $$\n\nIt is $5, $\\oops$ `$z$`.",
            &R,
        );
        assert_eq!(h.matches("<svg").count(), 3, "{h}");
        assert!(
            h.contains("aria-label=\"$x_1$\"") && h.contains("maths-display"),
            "{h}"
        );
        assert!(h.contains("currentColor") && !h.contains("rgba("), "{h}");
        assert!(
            h.contains("<code class=\"maths-wrong\">$\\oops$</code> <code>$z$</code>"),
            "{h}"
        );
    }

    /// The site asks the core's hiders; here one stands in for the GM notes plugin.
    struct BehindTheScreen;
    impl lorewright_core::visibility::Hider for BehindTheScreen {
        fn hidden(&self, body: &str) -> Vec<lorewright_core::visibility::Hidden> {
            lorewright_core::visibility::blocks(body)
                .into_iter()
                .filter(|b| b.title().eq_ignore_ascii_case("behind the screen"))
                .map(|b| {
                    lorewright_core::visibility::Hidden::new(
                        b.lines,
                        lorewright_core::visibility::Trust::Public,
                    )
                })
                .collect()
        }
    }

    #[test]
    fn public_rules() {
        let installed = lorewright_core::snapshot::Snapshot {
            hiders: vec![std::sync::Arc::new(BehindTheScreen)],
            ..Default::default()
        };
        let _pinned = lorewright_core::snapshot::pin(installed.settled());
        let md = "Open.\n> [!warning] Behind the screen\n> Secret.\n\nMore.";
        let s = strip_secrets(md);
        assert!(!s.contains("Secret"));
        assert!(s.contains("More."));
        assert!(!crate::is_public("Story/Ashes/Session 1.md", None));
        assert!(!crate::is_public("Cosmology/X.md", Some("false")));
        assert!(crate::is_public("Cosmology/X.md", None));
    }

    #[test]
    fn a_plugins_callout_is_a_card() {
        use lorewright_core::render::Card;
        let look = Card::new(
            "truth",
            &[("false", "False", "danger"), ("true", "True", "success")],
        );
        let mut now = lorewright_core::snapshot::Snapshot::default();
        now.cards.push(("claim", look.unwritten("true")));
        let shown = |md: &str| lorewright_core::snapshot::with(now.clone().settled(), || to_html(md, &R));
        let h = shown("> [!claim] Rot\n> truth:: false\n> told_by:: [[Greyvale]] (lie)\n> They say so.");
        assert!(
            h.contains("callout-card") && h.contains("dot-danger\"") && h.contains("</span>False</span>"),
            "{h}"
        );
        assert!(
            h.contains("<dt>Told by</dt><dd><a ") && h.contains("They say so."),
            "{h}"
        );
        // What it is taken for isn't said: the line may have been cut from what the reader is given.
        let h = shown("> [!claim] Rot\n> They say so.");
        assert!(h.contains("callout-card") && !h.contains("callout-mark"), "{h}");
    }
}
