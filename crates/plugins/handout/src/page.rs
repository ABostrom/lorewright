//! A handout as one self-contained HTML page: its styles, fonts and pictures are all inside it, so
//! it prints the same anywhere and a headless browser can turn it into a PDF or a picture.

use std::path::Path;

use lorewright_core::Vault;
use lorewright_map_api::places::{Around, PICTURE};
use lorewright_plugin::Trust;
use lorewright_plugin::contract::{Problem, Seat};
use lorewright_site::{Resolver, render::escape, to_html};

use crate::handout::Handout;

/// The built-in styles, in the order the panel offers them.
pub const STYLES: &[(&str, &str)] = &[
    ("letter", "Parchment, no title, the signature on the right"),
    ("notice", "Parchment in a frame, a large title, centred"),
    ("guide", "Clean paper, headings and tables, any length"),
    (
        "aged",
        "An old letter: stained, darkened parchment with scorched edges",
    ),
    (
        "map",
        "A picture filling the page, for a map or a sketch, with any words below it",
    ),
    ("plain", "Black on white, for a cheap print"),
];

/// A sheet of paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub name: &'static str,
    pub w_mm: f32,
    pub h_mm: f32,
}

pub const A4: Paper = Paper {
    name: "A4",
    w_mm: 210.0,
    h_mm: 297.0,
};
pub const LETTER: Paper = Paper {
    name: "Letter",
    w_mm: 215.9,
    h_mm: 279.4,
};

impl Paper {
    /// A paper by name (`A4`, `Letter`), any case.
    pub fn named(name: &str) -> Option<Paper> {
        match name.trim().to_lowercase().as_str() {
            "a4" => Some(A4),
            "letter" | "us letter" => Some(LETTER),
            _ => None,
        }
    }

    /// The sheet in CSS pixels (96 to the inch), for a picture of one page.
    pub fn px(self) -> (u32, u32) {
        let px = |mm: f32| (mm / 25.4 * 96.0).round() as u32;
        (px(self.w_mm), px(self.h_mm))
    }
}

/// Where a vault keeps its handout settings: `.lorewright/handouts.toml`.
pub fn settings_path(root: &Path) -> std::path::PathBuf {
    root.join(".lorewright").join("handouts.toml")
}

/// The vault's paper: `paper = "Letter"` in `.lorewright/handouts.toml`, else A4.
pub fn paper(root: &Path) -> Paper {
    std::fs::read_to_string(settings_path(root))
        .ok()
        .and_then(|s| s.parse::<toml::Table>().ok())
        .and_then(|t| t.get("paper").and_then(|v| v.as_str()).and_then(Paper::named))
        .unwrap_or(A4)
}

const BASE: &str = include_str!("css/base.css");

fn style_css(style: &str) -> &'static str {
    match style {
        "letter" => include_str!("css/letter.css"),
        "notice" => include_str!("css/notice.css"),
        "plain" => include_str!("css/plain.css"),
        "aged" => include_str!("css/aged.css"),
        "map" => include_str!("css/map.css"),
        _ => include_str!("css/guide.css"),
    }
}

/// The style a `format:` asks for: letters and journals on parchment, notices framed, the rest
/// (player guides and anything unknown) as a guide.
pub fn style_for(format: &str) -> &'static str {
    let f = format.trim().to_lowercase();
    match f.as_str() {
        "letter" | "journal" | "diary" | "note" => "letter",
        "notice" | "contract" | "proclamation" | "wanted" | "poster" | "decree" => "notice",
        "map" | "chart" | "sketch" | "drawing" => "map",
        _ => "guide",
    }
}

/// Where a vault restyles a style, or adds its own: `.lorewright/handouts/<style>.css`.
pub fn vault_css_path(root: &Path, style: &str) -> std::path::PathBuf {
    root.join(".lorewright")
        .join("handouts")
        .join(format!("{style}.css"))
}

/// The styles a vault can pick: the built-in ones and any of its own.
pub fn styles(root: &Path) -> Vec<String> {
    let mut out: Vec<String> = STYLES.iter().map(|(s, _)| s.to_string()).collect();
    if let Ok(dir) = std::fs::read_dir(root.join(".lorewright").join("handouts")) {
        let mut own: Vec<String> = dir
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                (p.extension().is_some_and(|x| x == "css"))
                    .then(|| p.file_stem()?.to_str().map(str::to_string))
                    .flatten()
            })
            .filter(|s| !out.contains(s))
            .collect();
        own.sort();
        out.extend(own);
    }
    out
}

/// Links print as their words; pictures go inside the page.
struct Inline<'a> {
    vault: &'a Vault,
}

impl Resolver for Inline<'_> {
    fn note(&self, _: &str) -> Option<String> {
        None
    }
    fn file(&self, target: &str) -> Option<String> {
        let path = self.vault.attachment(target)?;
        let bytes = std::fs::read(path).ok()?;
        Some(data_url(mime(target), &bytes))
    }
}

fn mime(name: &str) -> &'static str {
    let l = name.to_lowercase();
    match l.rsplit('.').next().unwrap_or("") {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ttf" => "font/ttf",
        _ => "application/octet-stream",
    }
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", base64(bytes))
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// The page holds everything it shows, and no script runs in it: a `<script>` or `onload=` in a
/// note (one pulled from someone else's vault, say) does nothing while the browser prints it.
const CSP: &str = "default-src 'none'; img-src data: https:; font-src data:; style-src 'unsafe-inline'";

/// The handout as a page. `style` is one of [`styles`]; `title` prints the note's name at the top.
pub fn html(vault: &Vault, h: &Handout, style: &str, title: bool, paper: Paper) -> String {
    let fonts: String = lorewright_site::look::FONTS
        .iter()
        .filter(|(p, _)| p.ends_with("Cinzel.ttf"))
        .map(|(_, b)| {
            format!(
                "@font-face {{ font-family: \"Cinzel\"; src: url({}) format(\"truetype\"); font-weight: 400 900; }}\n",
                data_url("font/ttf", b)
            )
        })
        .collect();
    let own = std::fs::read_to_string(vault_css_path(&vault.root, style)).unwrap_or_default();
    let mut body = mark_signature(&to_html(&hard_breaks(&h.text), &Inline { vault }));
    // A map handout with no picture of its own gets the world map around what it reveals.
    if style == "map" && !h.text.contains("![[") && !h.reveals.is_empty() {
        let ask = Around {
            places: h.reveals.clone(),
            ..Default::default()
        };
        // Drawn from the map files, which a lesser reader isn't lent; it shows only what is asked for.
        let seat = Seat {
            vault,
            schema: None,
            reader: Trust::Full,
        };
        let pic = match PICTURE.ask(&seat, &ask) {
            Ok(p) => format!(
                "<img class=\"excerpt\" src=\"{}\" alt=\"\">\n",
                escape(&p.data_url())
            ),
            Err(e) => {
                let why = match e {
                    Problem::Unavailable => "no map plugin is on".into(),
                    Problem::Failed(why) => why,
                };
                format!("<p class=\"excerpt-missing\">(No map: {})</p>\n", escape(&why))
            }
        };
        body = pic + &body;
    }
    let head = if title {
        format!("<h1 class=\"handout-title\">{}</h1>\n", escape(&h.name))
    } else {
        String::new()
    };
    let size = format!(
        "@page {{ size: {w}mm {h}mm; margin: 0; }}\n:root {{ --page-w: {w}mm; --page-h: {h}mm; }}\n",
        w = paper.w_mm,
        h = paper.h_mm
    );
    let class: String = style
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"{CSP}\">\n<title>{}</title>\n<style>\n{fonts}{size}{BASE}\n{}\n{own}\n</style>\n</head>\n<body class=\"style-{class}\">\n<main class=\"sheet\">\n{head}{body}</main>\n</body>\n</html>\n",
        escape(&h.name),
        style_css(style),
    )
}

/// One newline is a line break on the page, as Obsidian shows it (a letter's signature lines stay
/// apart). Code blocks are left alone.
fn hard_breaks(md: &str) -> String {
    let lines: Vec<&str> = md.split('\n').collect();
    let mut out = String::with_capacity(md.len() + lines.len() * 2);
    let mut fenced = false;
    for (k, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
        }
        out.push_str(l.trim_end());
        let next = lines.get(k + 1).map(|n| n.trim()).unwrap_or("");
        if !fenced && !l.trim().is_empty() && !next.is_empty() && !t.starts_with('|') && !t.starts_with('#') {
            out.push_str("  ");
        }
        if k + 1 < lines.len() {
            out.push('\n');
        }
    }
    out
}

/// The last paragraph, when it is all in italics or bold, is the signature.
fn mark_signature(html: &str) -> String {
    static SIGN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r"(?s)<p>((?:\s*<(?:em|strong)>[^<]*</(?:em|strong)>\s*(?:<br\s*/?>)?)+\s*)</p>\s*$",
        )
        .unwrap()
    });
    SIGN.replace(html, "<p class=\"sign\">$1</p>\n").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn breaks_and_signature() {
        assert_eq!(hard_breaks("a\nb\n\nc"), "a  \nb\n\nc");
        assert_eq!(hard_breaks("```\nx\ny\n```"), "```\nx\ny\n```");
        let h = mark_signature("<p>Text</p>\n<p><em>Razan</em><br />\n<em>Khadi</em></p>\n");
        assert!(h.contains("<p class=\"sign\">"), "{h}");
        assert!(!mark_signature("<p>Plain <em>end</em></p>").contains("sign"));
    }

    #[test]
    fn styles_from_formats() {
        assert_eq!(style_for("letter"), "letter");
        assert_eq!(style_for("Notice"), "notice");
        assert_eq!(style_for("player guide"), "guide");
        assert_eq!(style_for(""), "guide");
        assert_eq!(style_for("map"), "map");
    }

    #[test]
    fn papers() {
        assert_eq!(Paper::named("letter"), Some(LETTER));
        assert_eq!(A4.px(), (794, 1123));
        assert_eq!(LETTER.px(), (816, 1056));
        let root = std::env::temp_dir().join(format!("lw-paper-{}", std::process::id()));
        std::fs::create_dir_all(root.join(".lorewright")).unwrap();
        assert_eq!(paper(&root), A4);
        std::fs::write(settings_path(&root), "paper = \"Letter\"\n").unwrap();
        assert_eq!(paper(&root), LETTER);
        let _ = std::fs::remove_dir_all(&root);
    }
}
