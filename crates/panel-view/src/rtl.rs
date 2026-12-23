//! Hebrew, Arabic and other text that runs from right to left, in rows that fit.
//!
//! The toolkit lays a paragraph out in one long row and then cuts it, counting from the left. That is
//! the end of a paragraph that runs the other way, and most of it was drawn outside the window. So
//! such a paragraph is given its rows here, each short enough never to be cut.

use std::iter::Peekable;
use std::str::Chars;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

/// Starts a row, and has it run from right to left whatever its first word is.
const ROW: &str = "<br>\u{200f}";

fn is_rtl(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}' | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
}

/// Whether a text has any letter that runs from right to left.
pub fn any(text: &str) -> bool {
    text.chars().any(is_rtl)
}

/// Whether a paragraph runs from right to left: as its first letter does, or most of them.
fn runs_rtl(text: &str) -> bool {
    let letters = || text.chars().filter(|c| c.is_alphabetic());
    let rtl = letters().filter(|&c| is_rtl(c)).count();
    letters().next().is_some_and(is_rtl) || rtl * 2 > letters().count()
}

/// Markdown whose right-to-left paragraphs have a `<br>` wherever a row of `width` is full. `measure`
/// gives the width of some words. No line is added or taken away, so whatever counts lines still can.
pub fn rows(md: &str, width: f32, measure: &dyn Fn(&str) -> f32) -> String {
    if !any(md) {
        return md.to_string();
    }
    let seen = lorewright_core::note::blank_code(md);
    let seen: Vec<&str> = seen.split('\n').collect();
    let lines: Vec<&str> = md.split('\n').collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut at = 0;
    while at < lines.len() {
        // A paragraph: the lines up to an empty one, or one that begins something else.
        let begins = |i: usize| marker(seen[i]).0 > 0 || seen[i].trim_start().starts_with('|');
        let mut end = at + 1;
        while end < lines.len() && !seen[at].trim().is_empty() && !seen[end].trim().is_empty() && !begins(end)
        {
            end += 1;
        }
        let words = seen[at..end].join("\n");
        // How wide a table's columns are isn't known here.
        if any(&words) && runs_rtl(&visible(&words)) && !words.trim_start().starts_with('|') {
            broken(&lines[at..end], width, measure, &mut out);
        } else {
            out.extend(lines[at..end].iter().map(|l| l.to_string()));
        }
        at = end;
    }
    out.join("\n")
}

/// The same for words that aren't Markdown, with line ends for their rows.
pub fn plain_rows(text: &str, width: f32, measure: &dyn Fn(&str) -> f32) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in text.split('\n') {
        if !any(line) || !runs_rtl(line) {
            out.push(line.to_string());
            continue;
        }
        let mut row = String::new();
        for word in line.split_inclusive(' ') {
            if !row.is_empty() && measure(&format!("{row}{word}")) > width * 0.96 {
                let full = std::mem::replace(&mut row, '\u{200f}'.to_string());
                out.push(full.trim_end().to_string());
            }
            row.push_str(word);
        }
        out.push(row);
    }
    out.join("\n")
}

/// How wide some words are in the app's own font and size.
pub fn measure(window: &Window, cx: &App) -> impl Fn(&str) -> f32 + use<> {
    let system = window.text_system().clone();
    let (font, size) = (font(cx.theme().font_family.clone()), cx.theme().font_size);
    move |words| {
        let run = TextRun {
            len: words.len(),
            font: font.clone(),
            color: Default::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = system.shape_line(words.replace('\n', " ").into(), size, &[run], None);
        line.width.into()
    }
}

/// The bytes before a line's words that make it a quote, a list's item or a heading, the depth that
/// indents it, and how much larger than the text it is.
fn marker(line: &str) -> (usize, usize, f32) {
    let mut rest = line.trim_start();
    let mut depth = (line.len() - rest.len()).div_ceil(2);
    let mut size = 1.;
    loop {
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let hashes = rest.len() - rest.trim_start_matches('#').len();
        let cut = if rest.starts_with('>') {
            1
        } else if rest.starts_with(['-', '*', '+']) && rest[1..].starts_with(' ') {
            2
        } else if digits > 0 && rest[digits..].starts_with(['.', ')']) && rest[digits + 1..].starts_with(' ')
        {
            digits + 2
        } else if (1..=6).contains(&hashes) && rest[hashes..].starts_with(' ') {
            size = [1.95, 1.45, 1.25, 1.1, 1.1, 1.1][hashes - 1];
            rest = &rest[hashes + 1..];
            break;
        } else {
            break;
        };
        depth += 1;
        rest = rest[cut..].trim_start();
        // An item's box stays with its words.
        if ["[ ] ", "[x] ", "[X] "].iter().any(|b| rest.starts_with(b)) {
            rest = &rest[4..];
            break;
        }
    }
    let is_plain = depth == 0 && size == 1.;
    (if is_plain { 0 } else { line.len() - rest.len() }, depth, size)
}

/// One paragraph with its rows.
fn broken(lines: &[&str], width: f32, measure: &dyn Fn(&str) -> f32, out: &mut Vec<String>) {
    let (_, depth, size) = marker(lines[0]);
    // Bold words are a little wider, and a row must never be cut.
    let room = (width - depth as f32 * 30.) * 0.92 / size;
    let space = measure(" ");
    let mut used = 0.;
    for line in lines {
        let (start, ..) = marker(line);
        let mut new = line[..start].to_string();
        for (i, word) in Words(line[start..].chars().peekable()).enumerate() {
            let wide = measure(&visible(&word));
            if used > 0. && used + space + wide > room {
                match (i, out.last_mut()) {
                    // The row was full at the end of the line above.
                    (0, Some(above)) => {
                        above.push_str("<br>");
                        new.push('\u{200f}');
                    }
                    _ => {
                        new.truncate(new.trim_end().len());
                        new.push_str(ROW);
                    }
                }
                used = 0.;
            }
            used += wide + if used > 0. { space } else { 0. };
            new.push_str(&word);
        }
        out.push(new);
    }
}

/// The words of a line, each with the spaces after it. One isn't cut inside code, a tag or an address.
struct Words<'a>(Peekable<Chars<'a>>);

impl Iterator for Words<'_> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        let mut word = String::new();
        let mut until: Option<char> = None;
        while let Some(c) = self.0.next() {
            word.push(c);
            match until {
                Some(end) if c == end => until = None,
                Some(_) => {}
                None if c == '`' => until = Some('`'),
                None if c == '<'
                    && self
                        .0
                        .peek()
                        .is_some_and(|c| c.is_ascii_alphabetic() || *c == '/') =>
                {
                    until = Some('>')
                }
                None if c == '(' && word.ends_with("](") => until = Some(')'),
                None => {}
            }
            let more = self.0.peek().is_some_and(|c| *c == ' ');
            if until.is_none() && c == ' ' && !more {
                break;
            }
        }
        (!word.is_empty()).then_some(word)
    }
}

/// What is seen of some Markdown: no addresses, tags or marks.
fn visible(md: &str) -> String {
    let mut out = String::new();
    let mut chars = md.trim_end().chars().peekable();
    let mut before = ' ';
    while let Some(c) = chars.next() {
        match c {
            '(' if before == ']' => _ = chars.by_ref().find(|&c| c == ')'),
            '<' if chars.peek().is_some_and(|c| c.is_ascii_alphabetic() || *c == '/') => {
                _ = chars.by_ref().find(|&c| c == '>')
            }
            '*' | '`' | '[' | ']' | '\\' => {}
            c => out.push(c),
        }
        before = c;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{ROW, plain_rows, rows};

    /// Ten letters to a row, and none lost to the margin.
    fn cut(md: &str) -> String {
        rows(md, 10. / 0.92 + 0.01, &|s| s.chars().count() as f32).replace(ROW, "/")
    }

    #[test]
    fn a_paragraph_is_cut_where_a_row_is_full() {
        assert_eq!(cut("אבגד הוזח טיכל מנסע"), "אבגד הוזח/טיכל מנסע");
        // Its lines are one paragraph, and stay lines.
        assert_eq!(cut("אבגד הוזח\nטיכל מנסע"), "אבגד הוזח<br>\n\u{200f}טיכל מנסע");
        assert_eq!(cut("אבגד\nהוזח\n\nטיכל"), "אבגד\nהוזח\n\nטיכל");
        // A word of the other direction may start a row.
        assert_eq!(cut("אבגד הוזח Mill אב"), "אבגד הוזח/Mill אב");
    }

    #[test]
    fn plain_words_get_lines() {
        let cut = |s: &str| plain_rows(s, 10. / 0.96 + 0.01, &|s| s.trim().chars().count() as f32);
        assert_eq!(
            cut("אבגד הוזח טיכל\nMill by the river"),
            "אבגד הוזח\n\u{200f}טיכל\nMill by the river"
        );
    }

    #[test]
    fn what_is_not_seen_takes_no_room() {
        let link = "[אבגד הוזח](lorewright:A%20long%20name) טיכל";
        assert_eq!(cut(link), "[אבגד הוזח](lorewright:A%20long%20name)/טיכל");
        assert_eq!(cut("**אבגד** `ה ו` טיכל"), "**אבגד** `ה ו`/טיכל");
        assert_eq!(cut("## אב גד הו"), "## אב גד/הו");
        // The box and the bullet stand before the row.
        assert_eq!(cut("- [x] אב\n> אב"), "- [x] אב\n> אב");
    }

    #[test]
    fn everything_else_stays_as_it_is() {
        for md in [
            "A mill by the river, and a long way from the hill.",
            "The mill, called טחנה by those who live a long way from it.",
            "```\nאבגד הוזח טיכל מנסע\n```",
            "| אבגד הוזח טיכל | מנסע |\n| --- | --- |\n| אבגד הוזח טיכל | מנסע |",
        ] {
            assert_eq!(cut(md), md);
        }
    }
}
