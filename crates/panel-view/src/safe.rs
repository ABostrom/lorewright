//! What a plugin's words and pictures may not do: run as markup, fetch something, or fill the memory.

use std::borrow::Cow;
use std::io::Cursor;
use std::sync::{Arc, LazyLock};

use gpui_kit::{Image, ImageFormat};
use regex::{Captures, Regex};

use crate::wikilinks::{MARK, MARK_END};

/// The most dots a panel's picture may have once unpacked.
const DOTS: u64 = 64_000_000;

/// The picture in `bytes`, by what they start with. None for anything too large or not a picture.
pub(crate) fn picture(bytes: Vec<u8>) -> Option<Arc<Image>> {
    if bytes.len() > lorewright_panel::MOST_BYTES {
        return None;
    }
    let format = match bytes.as_slice() {
        [0x89, b'P', b'N', b'G', ..] => ImageFormat::Png,
        [0xff, 0xd8, ..] => ImageFormat::Jpeg,
        [b'G', b'I', b'F', ..] => ImageFormat::Gif,
        [b'R', b'I', b'F', b'F', ..] => ImageFormat::Webp,
        _ => {
            let svg = alone(std::str::from_utf8(&bytes).ok()?)?;
            let svg = svg.into_owned().into_bytes();
            return Some(Arc::new(Image::from_bytes(ImageFormat::Svg, svg)));
        }
    };
    let reader = image::ImageReader::new(Cursor::new(&bytes));
    let (w, h) = reader.with_guessed_format().ok()?.into_dimensions().ok()?;
    if u64::from(w) * u64::from(h) > DOTS {
        return None;
    }
    Some(Arc::new(Image::from_bytes(format, bytes)))
}

static HREF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)href\s*=\s*("[^"]*"|'[^']*')"#).unwrap());

/// An SVG that shows only what is in it: links to files and pages outside are emptied. None when it
/// isn't one, or has entities of its own, which could hide such a link.
fn alone(svg: &str) -> Option<Cow<'_, str>> {
    if !svg.contains("<svg") || svg.contains("<!ENTITY") {
        return None;
    }
    Some(HREF.replace_all(svg, |c: &Captures| {
        let to = c[1][1..].trim_start();
        match to.starts_with('#') || to.starts_with("data:") {
            true => c[0].to_string(),
            false => "href=\"\"".into(),
        }
    }))
}

/// Markdown with its HTML as plain text: `<` is escaped everywhere but in code, which shows it, and
/// in our own highlights.
pub(crate) fn no_html(markdown: &str) -> Cow<'_, str> {
    if !markdown.contains('<') {
        return markdown.into();
    }
    let mut out = String::with_capacity(markdown.len() + 16);
    // The fence of the code block we are in.
    let mut fence: Option<(char, usize)> = None;
    let mut words = String::new();
    for line in markdown.split_inclusive('\n') {
        // Fences may stand in a quote or a list.
        let bare = line.trim_start_matches([' ', '\t', '>']);
        let mark = bare.chars().next().unwrap_or(' ');
        let run = bare.chars().take_while(|c| *c == mark).count();
        let is_fence = matches!(mark, '`' | '~') && run >= 3;
        match fence {
            Some((m, n)) => {
                out.push_str(line);
                if is_fence && m == mark && run >= n && bare[run..].trim().is_empty() {
                    fence = None;
                }
            }
            None if is_fence && !(mark == '`' && bare[run..].contains('`')) => {
                spans(&std::mem::take(&mut words), &mut out);
                // What follows the fence is a language, never markup.
                out.push_str(&line.replace('<', ""));
                fence = Some((mark, run));
            }
            None => {
                words.push_str(line);
                if bare.trim().is_empty() {
                    spans(&std::mem::take(&mut words), &mut out);
                }
            }
        }
    }
    spans(&words, &mut out);
    out.into()
}

/// Copy a paragraph with every `<` outside `code` escaped.
fn spans(words: &str, out: &mut String) {
    let mut rest = words;
    while let Some(at) = rest.find(['<', '`', '\\']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let ticks = rest.len() - rest.trim_start_matches('`').len();
        let len = if ticks > 0 {
            closing(&rest[ticks..], ticks).map_or(ticks, |end| ticks + end + ticks)
        } else if rest.starts_with("\\<") || rest.starts_with("\\`") || rest.starts_with(r"\\") {
            2
        } else if let Some(ours) = [MARK, MARK_END].iter().find(|m| rest.starts_with(**m)) {
            ours.len()
        } else if rest.starts_with('<') {
            out.push('\\');
            1
        } else {
            1
        };
        out.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    out.push_str(rest);
}

/// Where the next run of exactly `n` backticks starts.
fn closing(text: &str, n: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(next) = text[at..].find('`') {
        let run = text[at + next..].bytes().take_while(|b| *b == b'`').count();
        if run == n {
            return Some(at + next);
        }
        at += next + run;
    }
    None
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn html_is_shown_as_words() {
        for (from, to) in [
            ("a <b>c</b>", r"a \<b>c\</b>"),
            ("1 < 2", r"1 \< 2"),
            ("`<b>` and <b>", r"`<b>` and \<b>"),
            ("``a ` <b>`` <i>", r"``a ` <b>`` \<i>"),
            ("` <b>", r"` \<b>"),
            (r"\` <b> `", r"\` \<b> `"),
            (r"\<b>", r"\<b>"),
            ("```\n<b>\n```\n<i>", "```\n<b>\n```\n\\<i>"),
            ("> ```\n> <b>\n> ```\n> <i>", "> ```\n> <b>\n> ```\n> \\<i>"),
            ("`a\n\n<b>`", "`a\n\n\\<b>`"),
        ] {
            assert_eq!(no_html(from), to, "{from}");
        }
        let marked = crate::wikilinks::highlighted("==a== <mark>");
        assert_eq!(no_html(&marked), format!(r"{MARK}a{MARK_END} \<mark>"));
    }

    #[test]
    fn a_picture_stands_alone() {
        let svg = r##"<svg><image href="/home/me/secret.png"/><image xlink:href = 'http://x'/><use href="#a"/><image href="data:image/png;base64,AA"/></svg>"##;
        assert_eq!(
            alone(svg).unwrap(),
            r##"<svg><image href=""/><image xlink:href=""/><use href="#a"/><image href="data:image/png;base64,AA"/></svg>"##
        );
        assert!(alone("<!DOCTYPE svg [<!ENTITY x 'y'>]><svg/>").is_none());
        assert!(picture(b"hello".to_vec()).is_none());
        assert!(picture(b"<svg/>".to_vec()).is_some());
    }

    #[test]
    fn a_picture_that_would_fill_the_memory_is_refused() {
        // A PNG's first part says how large it will be.
        let png = |side: u32| {
            let mut head = b"IHDR".to_vec();
            head.extend(side.to_be_bytes());
            head.extend(side.to_be_bytes());
            head.extend([8, 6, 0, 0, 0]);
            let mut all = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 0, 0, 0, 13];
            all.extend(&head);
            all.extend(crc(&head).to_be_bytes());
            all.extend(b"\0\0\0\0IDAT\x35\xaf\x06\x1e");
            all
        };
        assert!(picture(png(100)).is_some());
        assert!(picture(png(60_000)).is_none());
    }

    fn crc(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(!0, |crc, b| {
            (0..8).fold(crc ^ u32::from(*b), |c, _| {
                (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg())
            })
        })
    }
}
