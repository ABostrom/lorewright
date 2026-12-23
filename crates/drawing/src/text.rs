//! How much room words take, near enough. A drawing is laid out before anyone knows the font it will be
//! shown in, so this goes by the app's own (Inter), which is wider than most.

/// The width of each letter from the space to `~`, in hundredths of the text's height.
const WIDTHS: [u8; 95] = [
    28, 29, 47, 63, 64, 98, 64, 30, 36, 36, 50, 66, 29, 46, 29, 36, 63, 41, 61, 62, 65, 59, 62, 57, 62, 62,
    29, 30, 66, 66, 66, 51, 97, 69, 65, 73, 72, 60, 59, 75, 74, 27, 57, 67, 57, 90, 75, 76, 64, 76, 64, 64,
    65, 74, 69, 99, 68, 68, 63, 36, 36, 36, 47, 46, 32, 56, 61, 57, 61, 58, 37, 61, 59, 24, 24, 55, 24, 88,
    59, 60, 61, 61, 38, 53, 33, 59, 56, 82, 55, 56, 55, 43, 33, 43, 66,
];

/// A line's height, in times the text's.
pub const LINE: f64 = 1.3;

/// The width of one line of text `size` high.
pub fn width(text: &str, size: f64) -> f64 {
    let letter = |c: char| match c {
        ' '..='~' => WIDTHS[c as usize - 32] as f64 / 100.,
        // Accents that are put on the letter before them.
        '\u{300}'..='\u{36f}' => 0.,
        // Chinese, Japanese, Korean and the pictures are square.
        '\u{1100}'..='\u{115f}'
        | '\u{2e80}'..='\u{a4cf}'
        | '\u{ac00}'..='\u{d7a3}'
        | '\u{f900}'..='\u{faff}'
        | '\u{ff00}'..='\u{ff60}' => 1.,
        c if c as u32 >= 0x1f000 => 1.3,
        _ => 0.65,
    };
    text.chars().map(letter).sum::<f64>() * size
}

/// The same in bold, which the table of widths isn't for.
pub fn bold(text: &str, size: f64) -> f64 {
    width(text, size) * 1.07
}

/// `text`, or as much of it as fits in `most` with an ellipsis after it.
pub fn cut(text: &str, size: f64, most: f64, strong: bool) -> String {
    let wide = |t: &str| if strong { bold(t, size) } else { width(t, size) };
    if wide(text) <= most {
        return text.into();
    }
    let mut kept = text.to_string();
    while kept.pop().is_some() {
        let short = format!("{}…", kept.trim_end());
        if wide(&short) <= most {
            return short;
        }
    }
    "…".into()
}

/// `text` in lines no wider than `most`, but for a single word that is.
pub fn wrap(text: &str, size: f64, most: f64) -> Vec<String> {
    let mut out = Vec::new();
    for given in text.split('\n') {
        let mut line = String::new();
        for word in given.split_whitespace() {
            let longer = format!("{line} {word}");
            if line.is_empty() {
                line = word.into();
            } else if width(&longer, size) > most {
                out.push(std::mem::replace(&mut line, word.into()));
            } else {
                line = longer;
            }
        }
        out.push(line);
    }
    out
}

/// The room some lines take.
pub fn room(lines: &[String], size: f64) -> (f64, f64) {
    let widest = lines.iter().map(|l| width(l, size)).fold(0., f64::max);
    (widest, lines.len() as f64 * size * LINE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_wrap_where_they_no_longer_fit() {
        assert_eq!(
            wrap("one two three\nfour", 10., 45.),
            ["one two", "three", "four"]
        );
        assert_eq!(wrap("unbreakable", 10., 5.), ["unbreakable"]);
        assert!(width("WWW", 10.) > width("iii", 10.));
        assert_eq!(room(&["a".into(), "b".into()], 10.).1, 26.);
    }
}
