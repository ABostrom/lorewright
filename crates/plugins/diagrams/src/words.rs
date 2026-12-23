//! What the kinds of diagram share: the lines of a block, the words in it, and its colours.

use lorewright_drawing::text;
use lorewright_panel::{Point, Shape};
use lorewright_panel::{at, label};

/// Text height.
pub const TEXT: f64 = 14.;
/// For what is written on lines and round groups.
pub const SMALL: f64 = 12.;
/// Where words in a box wrap.
pub const WIDEST: f64 = 200.;

/// Why a block isn't drawn: what is wrong, and on which of its lines (from 1).
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub line: usize,
    pub what: String,
}

pub type Read<T> = Result<T, Trouble>;

pub fn trouble<T>(line: usize, what: impl Into<String>) -> Read<T> {
    Err(Trouble {
        line,
        what: what.into(),
    })
}

/// A block without what isn't the diagram.
#[derive(Debug, Default, PartialEq)]
pub struct Block {
    /// The statements, each with its line.
    pub lines: Vec<(usize, String)>,
    /// `title:` in the lines between `---` at its top, or the diagram's own.
    pub title: String,
    /// `accTitle:`, or `accDescr:` without one.
    pub about: String,
}

impl Block {
    /// Leave out comments (`%% ...`), settings (`%%{init: ...}%%`), the lines between `---` and what is
    /// said for screen readers.
    pub fn read(code: &str) -> Block {
        let mut out = Block::default();
        let mut lines = code
            .lines()
            .enumerate()
            .map(|(i, l)| (i + 1, l.trim()))
            .peekable();
        while lines.next_if(|(_, l)| l.is_empty()).is_some() {}
        if lines.next_if(|(_, l)| *l == "---").is_some() {
            for (_, l) in lines.by_ref().take_while(|(_, l)| *l != "---") {
                if let Some(t) = l.strip_prefix("title:") {
                    out.title = plain(t.trim().trim_matches(['"', '\'']));
                }
            }
        }
        // A setting may run over several lines.
        let mut setting = false;
        while let Some((n, l)) = lines.next() {
            if setting || l.starts_with("%%{") {
                setting = !l.contains("}%%");
                continue;
            }
            if l.starts_with("%%") || l.is_empty() {
                continue;
            }
            if let Some(t) = l.strip_prefix("accTitle:") {
                out.about = plain(t);
                continue;
            }
            if let Some(t) = l.strip_prefix("accDescr") {
                let mut said = t.trim_start_matches([':', ' ']).to_string();
                if t.trim_start().starts_with('{') {
                    while !said.contains('}') {
                        let Some((_, more)) = lines.next() else { break };
                        said = format!("{said} {more}");
                    }
                }
                if out.about.is_empty() {
                    out.about = plain(said.trim_matches(['{', '}', ' ']));
                }
                continue;
            }
            out.lines.push((n, l.to_string()));
        }
        out
    }
}

/// Words as they are read: `<br>` as a new line, `#quot;` and `&amp;` as the letters they stand for, and
/// without the marks for bold, a picture font's names or other HTML.
pub fn plain(s: &str) -> String {
    let s = s.trim();
    // "`Markdown`" text.
    let (s, markdown) = match s.strip_prefix('`').and_then(|s| s.strip_suffix('`')) {
        Some(inner) => (inner, true),
        None => (s, false),
    };
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(['<', '#', '&', '\\']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let (said, len) = mark(rest);
        out.push_str(&said);
        rest = &rest[len..];
    }
    out.push_str(rest);
    if markdown {
        out = out.replace("**", "").replace("__", "");
        out = out.replace('*', "");
    }
    let words = |l: &str| {
        let icon = |w: &&str| {
            let name = w.split_once(":fa-").map(|(set, _)| set);
            !name.is_some_and(|set| ["fa", "fas", "far", "fab", "fal", "fad"].contains(&set))
        };
        l.split_whitespace().filter(icon).collect::<Vec<_>>().join(" ")
    };
    let lines: Vec<String> = out.split('\n').map(words).collect();
    lines.join("\n").trim().to_string()
}

/// What the mark at the start of `s` stands for, and how long it is.
fn mark(s: &str) -> (String, usize) {
    let first = s.chars().next().map_or(0, char::len_utf8);
    let as_is = || (s[..first].to_string(), first);
    if s.starts_with("\\n") {
        return ("\n".into(), 2);
    }
    if let Some(tag) = s.strip_prefix('<') {
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        let Some(end) = s.find('>').filter(|_| !name.is_empty()) else {
            return as_is();
        };
        let said = if name.eq_ignore_ascii_case("br") { "\n" } else { "" };
        return (said.into(), end + 1);
    }
    let Some(end) = s.find(';').filter(|e| (2..10).contains(e)) else {
        return as_is();
    };
    let name = s[1..end].trim_start_matches('#');
    let known = match name {
        "quot" => Some('"'),
        "apos" => Some('\''),
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "nbsp" => Some(' '),
        "semi" => Some(';'),
        "colon" => Some(':'),
        "num" => Some('#'),
        _ => match name.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok().and_then(char::from_u32),
            None => name.parse().ok().and_then(char::from_u32),
        },
    };
    match known.filter(|c| !c.is_control()) {
        Some(c) => (c.to_string(), end + 1),
        None => as_is(),
    }
}

/// Lines of text about a point.
pub fn write(lines: &[String], middle: Point, size: f64, dress: impl Fn(Shape) -> Shape) -> Vec<Shape> {
    let tall = size * text::LINE;
    let top = middle.y - tall * (lines.len() as f64 - 1.) / 2.;
    let line = |(i, l): (usize, &String)| {
        let s = label(at(middle.x, top + tall * i as f64), l.clone());
        dress(s.size(size as f32).prop("scales", true))
    };
    let shown = lines.iter().enumerate().filter(|(_, l)| !l.is_empty());
    shown.map(line).collect()
}

/// A colour as `#rrggbb`, from the ways CSS has of writing one that diagrams use.
pub fn colour(css: &str) -> Option<String> {
    let c = css
        .trim()
        .trim_end_matches("!important")
        .trim()
        .to_ascii_lowercase();
    if let Some(h) = c.strip_prefix('#') {
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        return match h.len() {
            3 | 4 => Some(format!(
                "#{}",
                h.chars().take(3).flat_map(|d| [d, d]).collect::<String>()
            )),
            6 | 8 => Some(format!("#{}", &h[..6])),
            _ => None,
        };
    }
    if let Some(inside) = c.strip_prefix("rgb") {
        let inside = inside
            .trim_start_matches('a')
            .trim()
            .strip_prefix('(')?
            .strip_suffix(')')?;
        let parts = inside.split([',', ' ', '/']).filter(|p| !p.is_empty());
        let parts: Vec<u8> = parts
            .take(3)
            .map_while(|p| Some(p.parse::<f64>().ok()?.clamp(0., 255.) as u8))
            .collect();
        let [r, g, b] = parts[..] else { return None };
        return Some(format!("#{r:02x}{g:02x}{b:02x}"));
    }
    let known = NAMES.iter().find(|(n, _)| *n == c)?;
    Some(format!("#{:06x}", known.1))
}

/// The names of colours people do write; CSS has a hundred more.
const NAMES: &[(&str, u32)] = &[
    ("aqua", 0x00ffff),
    ("beige", 0xf5f5dc),
    ("black", 0x000000),
    ("blue", 0x0000ff),
    ("brown", 0xa52a2a),
    ("coral", 0xff7f50),
    ("crimson", 0xdc143c),
    ("cyan", 0x00ffff),
    ("darkblue", 0x00008b),
    ("darkgray", 0xa9a9a9),
    ("darkgreen", 0x006400),
    ("darkgrey", 0xa9a9a9),
    ("darkorange", 0xff8c00),
    ("darkred", 0x8b0000),
    ("gold", 0xffd700),
    ("gray", 0x808080),
    ("green", 0x008000),
    ("grey", 0x808080),
    ("indigo", 0x4b0082),
    ("ivory", 0xfffff0),
    ("khaki", 0xf0e68c),
    ("lavender", 0xe6e6fa),
    ("lightblue", 0xadd8e6),
    ("lightcyan", 0xe0ffff),
    ("lightgray", 0xd3d3d3),
    ("lightgreen", 0x90ee90),
    ("lightgrey", 0xd3d3d3),
    ("lightpink", 0xffb6c1),
    ("lightyellow", 0xffffe0),
    ("lime", 0x00ff00),
    ("magenta", 0xff00ff),
    ("maroon", 0x800000),
    ("navy", 0x000080),
    ("olive", 0x808000),
    ("orange", 0xffa500),
    ("orchid", 0xda70d6),
    ("pink", 0xffc0cb),
    ("plum", 0xdda0dd),
    ("purple", 0x800080),
    ("red", 0xff0000),
    ("salmon", 0xfa8072),
    ("silver", 0xc0c0c0),
    ("skyblue", 0x87ceeb),
    ("steelblue", 0x4682b4),
    ("tan", 0xd2b48c),
    ("teal", 0x008080),
    ("tomato", 0xff6347),
    ("turquoise", 0x40e0d0),
    ("violet", 0xee82ee),
    ("wheat", 0xf5deb3),
    ("white", 0xffffff),
    ("yellow", 0xffff00),
];

/// Black or white, whichever is read more easily on `fill` (`#rrggbb`).
pub fn ink_on(fill: &str) -> &'static str {
    let n = u32::from_str_radix(fill.trim_start_matches('#'), 16).unwrap_or(0);
    let part = |by: u32, share: f64| f64::from((n >> by) & 255) / 255. * share;
    let light = part(16, 0.299) + part(8, 0.587) + part(0, 0.114);
    if light > 0.55 { "#1a1a1a" } else { "#ffffff" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_read_without_what_isnt_drawn() {
        let b = Block::read(
            "\n---\ntitle: \"A day\"\nconfig:\n  theme: dark\n---\n%%{init: {\n 'x': 1}\n}%%\nflowchart LR\n  %% a secret\n  accTitle: The day\n  accDescr {\n   more\n  }\n  A --> B\n",
        );
        assert_eq!(b.title, "A day");
        assert_eq!(b.about, "The day");
        assert_eq!(b.lines, [(10, "flowchart LR".into()), (16, "A --> B".into())]);
    }

    #[test]
    fn words_lose_their_marks() {
        for (said, want) in [
            ("one<br/>two", "one\ntwo"),
            ("a #lt; b #35; &amp; #9829;", "a < b # & ♥"),
            ("<b>bold</b> 3 < 4", "bold 3 < 4"),
            ("`**Bold** and *so*`", "Bold and so"),
            ("fa:fa-car Ferry #1", "Ferry #1"),
            (r"a\nb", "a\nb"),
        ] {
            assert_eq!(plain(said), want, "{said}");
        }
    }

    #[test]
    fn colours_are_read_or_left_out() {
        assert_eq!(colour("#F9f").as_deref(), Some("#ff99ff"));
        assert_eq!(colour(" rgba(1, 2,255, 0.5)").as_deref(), Some("#0102ff"));
        assert_eq!(colour("Navy").as_deref(), Some("#000080"));
        for bad in ["#12", "rgb(1,2)", "url(x)", "#ééé"] {
            assert_eq!(colour(bad), None);
        }
        assert_eq!((ink_on("#ffff00"), ink_on("#000080")), ("#1a1a1a", "#ffffff"));
    }
}
