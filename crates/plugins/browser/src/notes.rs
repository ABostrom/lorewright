//! What the browser reads off a note.

use std::path::Path;
use std::sync::LazyLock;

use lorewright_core::Vault;
use regex::Regex;

/// A note's picture: its own first one, else its place-map picture.
pub fn picture(vault: &Vault, i: usize) -> Option<&Path> {
    static EMBED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)!\[\[([^\[\]|#]+\.(?:png|jpe?g|webp|gif))(?:\|[^\]]*)?\]\]").unwrap()
    });
    let n = vault.notes.get(i)?;
    EMBED
        .captures_iter(&n.body)
        .map(|c| c[1].trim().to_string())
        .find(|f| !f.ends_with(" map.jpg"))
        .and_then(|f| vault.attachment(&f))
        .or_else(|| vault.attachment(&format!("{} map.jpg", n.stem)))
}

/// The letters a note without a picture shows instead.
pub fn monogram(stem: &str) -> String {
    stem.split_whitespace()
        .filter_map(|w| w.chars().next())
        .filter(|c| c.is_alphanumeric())
        .take(2)
        .collect()
}

/// The note's opening lines: the first paragraph of plain text, skipping headings, callouts
/// (where secrets live), pictures and generated blocks.
pub fn opening(body: &str) -> String {
    let mut out = Vec::new();
    let mut in_block = false;
    let heads = lorewright_core::note::headings(body);
    for (k, line) in body.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("%%") {
            in_block = !(t.len() > 2 && t.ends_with("%%") && t != "%%") && !in_block;
            continue;
        }
        if in_block {
            continue;
        }
        if t.is_empty() {
            if !out.is_empty() {
                break;
            }
            continue;
        }
        if t.starts_with('#')
            || t.starts_with('>')
            || t.starts_with("![[")
            || t.starts_with('|')
            || t.starts_with("---")
            || heads.iter().any(|h| h.has(k))
        {
            if !out.is_empty() {
                break;
            }
            continue;
        }
        out.push(t.to_string());
    }
    let text = out.join(" ");
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]|]*\|)?([^\]]*)\]\]").unwrap());
    let text = LINK.replace_all(&text, "$2").replace("**", "").replace('*', "");
    if text.chars().count() > 360 {
        format!("{}…", text.chars().take(360).collect::<String>())
    } else {
        text
    }
}
