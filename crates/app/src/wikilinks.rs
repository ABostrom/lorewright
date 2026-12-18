//! Turning Obsidian markdown into plain markdown the preview can draw.

use std::sync::LazyLock;

use regex::Regex;

const SCHEME: &str = "lorewright:";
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
        format!("*[embedded: {target}]*")
    });
    let s = LINK.replace_all(&s, |c: &regex::Captures| {
        let target = c.get(1).map_or("", |m| m.as_str()).trim();
        let shown = c
            .get(2)
            .map(|m| m.as_str().trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(target);
        let shown = shown.replace('[', "\\[").replace(']', "\\]");
        format!("[{shown}]({SCHEME}{})", encode(target))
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
    url.strip_prefix(SCHEME).map(decode)
}

#[cfg(test)]
mod tests {
    use super::*;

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
