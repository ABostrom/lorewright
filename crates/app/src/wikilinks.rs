//! Turning Obsidian markdown into plain markdown the preview can draw.

use std::sync::LazyLock;

use regex::Regex;

const SCHEME: &str = "lorewright:";
/// A link to a note that isn't written yet: drawn in italics, and still handed back on click.
const NEW_SCHEME: &str = "lorewright-new:";
const IMAGE: &str = "lorewright-file:";

static EMBED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!\[\[([^\[\]|]*)(?:\|([^\[\]]*))?\]\]").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\[\]|]*)(?:\|([^\[\]]*))?\]\]").unwrap());
static CALLOUT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^(\s*>\s*)\[!(\w+)\][+-]?[ \t]*(.*)$").unwrap());
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)%%.*?%%").unwrap());

fn encode(target: &str) -> String {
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

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp"];

/// `[[Target|Shown]]` becomes a link the preview hands back to us; `%% comments %%` vanish;
/// `![[image.png]]` becomes an image when `find` knows where the file is; callouts get a bold title.
pub fn to_markdown(body: &str, find: impl Fn(&str) -> Option<String>) -> String {
    to_markdown_with(body, &find, &|_| None, &|_| true)
}

/// The opening of a note (or of one of its sections), for showing it embedded in another.
pub fn excerpt(body: &str, heading: Option<&str>) -> String {
    let body = COMMENT.replace_all(body, "");
    let mut lines = body.lines();
    if let Some(h) = heading {
        let want = h.trim().to_lowercase();
        for l in lines.by_ref() {
            let t = l.trim_start();
            let text = t
                .trim_start_matches('#')
                .trim()
                .replace("[[", "")
                .replace("]]", "")
                .to_lowercase();
            if t.starts_with('#') && text == want {
                break;
            }
        }
    }
    let mut para = Vec::new();
    for l in lines {
        let t = l.trim();
        if t.starts_with('#') && !para.is_empty() {
            break;
        }
        // The first prose paragraph: lists, tables, quotes and embeds before it are passed over.
        let not_prose =
            t.starts_with("- ") || t.starts_with("* ") || t.starts_with('|') || t.starts_with('>');
        if t.is_empty() || t.starts_with('#') || t.starts_with("![[") || not_prose {
            if !para.is_empty() {
                break;
            }
            continue;
        }
        para.push(t.to_string());
    }
    let mut text = para.join(" ");
    if text.chars().count() > 420 {
        text = text.chars().take(420).collect::<String>();
        if let Some(cut) = text.rfind(' ') {
            text.truncate(cut);
        }
        text.push('…');
    }
    text
}

/// [`to_markdown`], with `![[Note]]` shown as a quote of the note's opening: `note` gives a
/// note's name and body for an embed target.
pub fn to_markdown_with(
    body: &str,
    find: &dyn Fn(&str) -> Option<String>,
    note: &dyn Fn(&str) -> Option<(String, String)>,
    exists: &dyn Fn(&str) -> bool,
) -> String {
    let s = COMMENT.replace_all(body, "");
    let s = CALLOUT.replace_all(&s, |c: &regex::Captures| {
        let kind = title_case(&c[2]);
        let title = c[3].trim();
        if title.is_empty() {
            format!("{}**{kind}**", &c[1])
        } else {
            format!("{}**{kind}: {title}**\n{}", &c[1], &c[1])
        }
    });
    let s = EMBED.replace_all(&s, |c: &regex::Captures| {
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
            let inner = to_markdown(&quote, |_| None);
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
    use super::*;

    #[test]
    fn note_embeds_quote_the_opening() {
        let body = "# Port Ardere\n- [[Ashen Plains]]\n\nA harbour of [[Ash]] and salt.\nMore of it.\n\n## Trade\nFish.\n";
        let md = to_markdown_with(
            "![[Port Ardere]]\n![[Port Ardere#Trade]]",
            &|_| None,
            &|n| (n == "Port Ardere").then(|| ("Port Ardere".to_string(), body.to_string())),
            &|_| true,
        );
        assert_eq!(
            md,
            "> **[Port Ardere](lorewright:Port%20Ardere)**\n>\n> A harbour of [Ash](lorewright:Ash) and salt. More of it.\n> **[Port Ardere › Trade](lorewright:Port%20Ardere#Trade)**\n>\n> Fish."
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
        let md = to_markdown(
            "See [[Lion's Rest|the Rest]] and [[Ember Peaks (range)]] %%hidden%%.",
            |_| None,
        );
        assert_eq!(
            md,
            "See [the Rest](lorewright:Lion's%20Rest) and [Ember Peaks (range)](lorewright:Ember%20Peaks%20%28range%29) ."
        );
        assert_eq!(
            target_of("lorewright:Ember%20Peaks%20%28range%29").unwrap(),
            "Ember Peaks (range)"
        );
    }
}
