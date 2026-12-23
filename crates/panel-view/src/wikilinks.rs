//! Turning a note's markdown into plain markdown the preview can draw.

use std::sync::LazyLock;

use lorewright_core::{footnotes, note};
use regex::Regex;

use crate::callouts::{self, Callout, Folds};

const SCHEME: &str = "lorewright:";
/// A link to a note that isn't written yet: drawn in italics, and still handed back on click.
const NEW_SCHEME: &str = "lorewright-new:";
const IMAGE: &str = "lorewright-file:";
/// The small arrow that folds a callout inside another; the callout's key follows.
const FOLD: &str = "lorewright-fold:";

/// Around highlighted words: a yellow clear enough to read the theme's own text through.
pub(crate) const MARK: &str = r##"<mark color="#ffd00066">"##;
pub(crate) const MARK_END: &str = "</mark>";

static EMBED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!\[\[([^\[\]|]*)(?:\|([^\[\]]*))?\]\]").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\[\]|]*)(?:\|([^\[\]]*))?\]\]").unwrap());
/// A block id (`^flood`) at a line's end or alone on it: a link target, not something to read.
static BLOCK_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)(?:^|[ \t]+)\^[A-Za-z0-9-]+[ \t]*$").unwrap());
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)%%.*?%%").unwrap());

pub(crate) fn encode(target: &str) -> String {
    let mut out = String::new();
    for c in target.chars() {
        match c {
            ' ' => out.push_str("%20"),
            '(' => out.push_str("%28"),
            ')' => out.push_str("%29"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            '%' => out.push_str("%25"),
            c => out.push(c),
        }
    }
    out
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp"];

/// The opening of a note (or of one of its sections), for showing it embedded in another.
pub fn excerpt(body: &str, heading: Option<&str>) -> String {
    lorewright_core::note::opening(body, heading)
}

/// A body as Markdown the preview can draw, and the callouts [`callouts::dress`] draws round parts
/// of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub text: String,
    pub callouts: Vec<Callout>,
}

/// `[[Target|Shown]]` becomes a link the preview hands back to us; `![[image.png]]` an image when
/// `find` knows where the file is, and `![[Note]]` a quote of the note's opening, by the name and
/// body `note` gives for it. `==Words==` are highlighted, `^[a footnote]` joins the numbered ones,
/// `$maths$` is set aside for [`crate::maths`],
/// and `%% comments %%` and block ids vanish. `folds` are the callouts folded or opened by hand.
pub fn shown(
    body: &str,
    folds: &Folds,
    find: &dyn Fn(&str) -> Option<String>,
    note: &dyn Fn(&str) -> Option<(String, String)>,
    exists: &dyn Fn(&str) -> bool,
) -> Shown {
    // Set aside first: a formula's `_`, `[[` and `%` are its own.
    let s = lorewright_maths::mark(body);
    let s = COMMENT.replace_all(&s, "");
    let s = note::map_outside_code(&s, |p| BLOCK_ID.replace_all(p, "").into_owned(), str::to_string);
    let s = lorewright_core::render::cards(&s);
    let s = lorewright_core::render::fields_in_words(&s);
    let (s, mut callouts) = callouts::split(&footnotes::gather(&s), folds);
    // Links and embeds inside code are examples: they stay as written.
    let words = |s: &str| {
        let s = note::map_outside_code(s, |prose| links_in(prose, find, note, exists), str::to_string);
        lorewright_maths::plain_dollars(&highlighted(&s))
    };
    let mut text = words(&s);
    for c in &mut callouts {
        c.title = words(&c.title);
        for (_, value) in &mut c.rows {
            *value = words(value);
        }
    }
    // The footnotes are drawn after the text; a line sets them off.
    if !footnotes::Footnotes::of(&text).is_empty() {
        text.push_str("\n\n---\n");
    }
    Shown { text, callouts }
}

/// Markdown with its `==highlights==` marked.
pub fn highlighted(md: &str) -> String {
    note::highlights(md, MARK, MARK_END)
}

/// A few words of a note on their own, with their highlights and maths.
pub fn words(md: &str) -> String {
    lorewright_maths::plain_dollars(&highlighted(&lorewright_maths::mark(md)))
}

/// The callout a fold arrow's link turns, if it is one.
pub fn fold_of(url: &str) -> Option<String> {
    url.strip_prefix(FOLD).map(decode)
}

/// The arrow that folds the callout `key`, as a link.
pub(crate) fn fold_link(key: &str, open: bool) -> String {
    format!("[{}]({FOLD}{})", if open { "▾" } else { "▸" }, encode(key))
}

/// [`shown`]'s links and embeds, for a piece of text with no code in it.
fn links_in(
    s: &str,
    find: &dyn Fn(&str) -> Option<String>,
    note: &dyn Fn(&str) -> Option<(String, String)>,
    exists: &dyn Fn(&str) -> bool,
) -> String {
    let s = EMBED.replace_all(s, |c: &regex::Captures| {
        let target = c.get(1).map_or("", |m| m.as_str()).trim();
        let ext = target.rsplit('.').next().unwrap_or("").to_lowercase();
        if IMAGE_EXT.contains(&ext.as_str())
            && let Some(path) = find(target)
        {
            return format!("![{target}]({IMAGE}{})", encode(&path.replace('\\', "/")));
        }
        let (name, heading) = match target.split_once('#') {
            Some((n, h)) => (n.trim(), Some(h)),
            None => (target, None),
        };
        if let Some((title, text)) = note(name) {
            let quote = excerpt(&text, heading);
            // Its footnotes are the other note's, and stay there.
            let quote = lorewright_maths::mark(&footnotes::without(&quote));
            let inner = links_in(&quote, &|_| None, &|_| None, &|_| true);
            let shown = match heading {
                Some(h) => format!("{title} › {}", h.trim()),
                None => title.clone(),
            };
            let shown = shown.replace('[', "\\[").replace(']', "\\]");
            let mut out = format!("> **[{shown}]({SCHEME}{})**", encode(target));
            if !inner.trim().is_empty() {
                out.push_str("\n>\n> ");
                out.push_str(inner.trim());
            }
            return out;
        }
        format!("*[embedded: {target}]*")
    });
    let s = LINK.replace_all(&s, |c: &regex::Captures| {
        let target = c
            .get(1)
            .map_or("", |m| m.as_str())
            .trim()
            .trim_end_matches('\\')
            .trim(); // `[[A\|b]]` in tables
        let shown = c
            .get(2)
            .map(|m| m.as_str().trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(target);
        let shown = shown.replace('[', "\\[").replace(']', "\\]");
        let name = target.split('#').next().unwrap_or(target).trim();
        if name.is_empty() || exists(name) {
            format!("[{shown}]({SCHEME}{})", encode(target))
        } else {
            format!("*[{shown}]({NEW_SCHEME}{})*", encode(target))
        }
    });
    s.into_owned()
}

/// The preview link that opens the note `target`.
pub(crate) fn link_to(target: &str) -> String {
    format!("{SCHEME}{}", encode(target))
}

/// The file an embedded image points at.
pub fn image_path(uri: &str) -> Option<std::path::PathBuf> {
    uri.strip_prefix(IMAGE)
        .map(|p| std::path::PathBuf::from(decode(p)))
}

/// The note a preview link points at, if it is one of ours.
pub fn target_of(url: &str) -> Option<String> {
    url.strip_prefix(SCHEME)
        .or_else(|| url.strip_prefix(NEW_SCHEME))
        .map(decode)
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in, which would expand itself forever.
    use core::prelude::v1::test;

    use super::*;

    fn to_markdown_with(
        body: &str,
        find: &dyn Fn(&str) -> Option<String>,
        note: &dyn Fn(&str) -> Option<(String, String)>,
        exists: &dyn Fn(&str) -> bool,
    ) -> String {
        shown(body, &Folds::default(), find, note, exists).text
    }

    fn to_markdown(body: &str) -> String {
        to_markdown_with(body, &|_| None, &|_| None, &|_| true)
    }

    #[test]
    fn highlights_footnotes_and_block_ids() {
        assert_eq!(
            to_markdown("==The [[Ash]]== fell. ^fall\n^alone\n\n`==x== ^y`"),
            format!("{MARK}The [Ash](lorewright:Ash){MARK_END} fell.\n\n\n`==x== ^y`")
        );
        assert_eq!(to_markdown("a[^1]\n\n[^1]: b"), "a[^1]\n\n[^1]: b\n\n---\n");
        // One that is never referred to isn't drawn, so there is nothing to set off.
        assert_eq!(to_markdown("a\n\n[^1]: b"), "a\n\n[^1]: b");
    }

    #[test]
    fn maths_is_left_alone_and_prices_are_words() {
        let md = to_markdown("$a==b_{[[x]]}==c$ costs $5 or $10");
        let (code, words) = md.split_once("` ").unwrap();
        let formula = lorewright_maths::Formula::of_code(&code[1..]).unwrap();
        assert_eq!(formula.tex, "a==b_{[[x]]}==c");
        assert_eq!(words, r"costs \$5 or \$10");
    }

    #[test]
    fn an_embeds_footnotes_stay_in_its_own_note() {
        let note = |_: &str| Some(("Ash".to_string(), "It ==fell==[^1].\n\n[^1]: Once.".to_string()));
        let md = to_markdown_with("![[Ash]]", &|_| None, &note, &|_| true);
        assert_eq!(
            md,
            format!("> **[Ash](lorewright:Ash)**\n>\n> It {MARK}fell{MARK_END}.")
        );
    }

    #[test]
    fn note_embeds_quote_the_opening() {
        let body = "# Port Arnley\n- [[Aspen Plains]]\n\nA harbour of [[Ash]] and salt.\nMore of it.\n\n## Trade\nFish.\n";
        let md = to_markdown_with(
            "![[Port Arnley]]\n![[Port Arnley#Trade]]",
            &|_| None,
            &|n| (n == "Port Arnley").then(|| ("Port Arnley".to_string(), body.to_string())),
            &|_| true,
        );
        assert_eq!(
            md,
            "> **[Port Arnley](lorewright:Port%20Arnley)**\n>\n> A harbour of [Ash](lorewright:Ash) and salt. More of it.\n> **[Port Arnley › Trade](lorewright:Port%20Arnley#Trade)**\n>\n> Fish."
        );
    }

    #[test]
    fn missing_notes_are_marked() {
        let md = to_markdown_with("[[Here]] and [[Nowhere|there]]", &|_| None, &|_| None, &|n| {
            n == "Here"
        });
        assert_eq!(
            md,
            "[Here](lorewright:Here) and *[there](lorewright-new:Nowhere)*"
        );
        assert_eq!(target_of("lorewright-new:Nowhere").as_deref(), Some("Nowhere"));
    }

    #[test]
    fn links_round_trip() {
        let md = to_markdown("See [[Lark's Rest|the Rest]] and [[Elder Peaks (range)]] %%hidden%%.");
        assert_eq!(
            md,
            "See [the Rest](lorewright:Lark's%20Rest) and [Elder Peaks (range)](lorewright:Elder%20Peaks%20%28range%29) ."
        );
        assert_eq!(
            target_of("lorewright:Elder%20Peaks%20%28range%29").unwrap(),
            "Elder Peaks (range)"
        );
    }
}
