//! Maths in notes, as Obsidian writes it: `$x^2$` in a line, `$$x^2$$` on its own. [`mark`] sets it
//! aside so that nothing else reads its `_`, `*` and `[[` as Markdown, and [`draw`] makes the picture.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use lorewright_core::note::{blank_code, map_outside_code};

/// A formula in a note.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Formula {
    pub tex: String,
    /// Written with `$$`: larger, and in the middle when it is on its own.
    pub display: bool,
}

/// A formula's picture, in black. Sizes are in ems of the text round it.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub svg: String,
    pub width: f32,
    pub height: f32,
    /// How far down from its top the line of the text runs.
    pub baseline: f32,
}

/// Code that stands for a formula starts so; `i` or `d` and the TeX in hex follow.
const CODE: &str = "lorewright-maths-";
/// How many pictures are kept before starting over.
const KEPT: usize = 1000;

impl Formula {
    /// The formula as it was written.
    pub fn written(&self) -> String {
        let mark = if self.display { "$$" } else { "$" };
        format!("{mark}{}{mark}", self.tex)
    }

    /// The code that stands for it (without backticks).
    fn code(&self) -> String {
        let hex: String = self.tex.bytes().map(|b| format!("{b:02x}")).collect();
        format!("{CODE}{}{hex}", if self.display { 'd' } else { 'i' })
    }

    /// The formula some code stands for, if it does.
    pub fn of_code(code: &str) -> Option<Formula> {
        let rest = code.strip_prefix(CODE)?;
        let (display, hex) = match rest.strip_prefix('d') {
            Some(hex) => (true, hex),
            None => (false, rest.strip_prefix('i')?),
        };
        let byte = |two: &[u8]| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok();
        let bytes: Option<Vec<u8>> = hex.as_bytes().chunks(2).map(byte).collect();
        let tex = String::from_utf8(bytes?).ok()?;
        Some(Formula { tex, display })
    }
}

/// Markdown with each formula as a piece of code that stands for it ([`Formula::of_code`]). Prices
/// (`$5 and $10`) aren't formulas: as in Obsidian, one starts and ends on something other than a
/// space, and no digit follows it.
pub fn mark(md: &str) -> String {
    if !md.contains('$') {
        return md.to_string();
    }
    let seen = blank_code(md);
    let mut out = String::with_capacity(md.len());
    let mut done = 0;
    let mut at = 0;
    while let Some(start) = next_dollar(&seen, at) {
        let display = seen[start..].starts_with("$$");
        let len = if display { 2 } else { 1 };
        let inside = start + len;
        let Some(end) = end(&seen, inside, display) else {
            at = inside;
            continue;
        };
        at = end + len;
        // In a quote each line starts with its `>`.
        let lines = md[inside..end].split('\n').enumerate();
        let lines = lines.map(|(i, l)| {
            if i == 0 {
                l
            } else {
                l.trim_start_matches([' ', '>'])
            }
        });
        let tex = lines.collect::<Vec<_>>().join("\n").trim().to_string();
        let code = format!("`{}`", Formula { tex, display }.code());
        let line = md[..start].rfind('\n').map_or(0, |n| n + 1);
        let before = &md[line..start];
        let after = md[at..].split('\n').next().unwrap_or("");
        out.push_str(&md[done..start]);
        done = at;
        if display && before.trim_matches([' ', '>']).is_empty() && after.trim().is_empty() {
            // On lines of its own, so a paragraph of its own.
            let quote = before.trim_end();
            out.push_str(&format!("\n{before}{code}\n{quote}"));
        } else {
            out.push_str(&code);
        }
    }
    out.push_str(&md[done..]);
    out
}

/// The next `$` from `from` on that isn't written `\$`.
fn next_dollar(text: &str, from: usize) -> Option<usize> {
    let b = text.as_bytes();
    let mut i = from;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'$' => return Some(i),
            _ => i += 1,
        }
    }
    None
}

/// Where the formula whose TeX starts at `inside` ends.
fn end(text: &str, inside: usize, display: bool) -> Option<usize> {
    let b = text.as_bytes();
    let space = |at: usize| b.get(at).is_none_or(|c| c.is_ascii_whitespace());
    let mut end = next_dollar(text, inside)?;
    if display {
        while !text[end..].starts_with("$$") {
            end = next_dollar(text, end + 1)?;
        }
        let tex = &text[inside..end];
        let gap = tex
            .split('\n')
            .skip(1)
            .any(|l| l.trim_matches([' ', '\t', '\r', '>']).is_empty());
        // The lines the marks are on may be empty but for them.
        let whole = tex.trim_matches([' ', '\t', '\r', '\n', '>']);
        let gap = gap
            && whole
                .split('\n')
                .any(|l| l.trim_matches([' ', '\t', '\r', '>']).is_empty());
        return (!whole.is_empty() && !gap).then_some(end);
    }
    let price = b.get(end + 1).is_some_and(u8::is_ascii_digit);
    let one_line = !text[inside..end].contains('\n');
    // `$10, and then $x$`: no formula starts with a number and has a plain word in it.
    let word = |w: &str| w.len() > 2 && w.bytes().all(|c| c.is_ascii_alphabetic());
    let price = price || b[inside].is_ascii_digit() && text[inside..end].split([' ', ',']).any(word);
    (end > inside && !space(inside) && !space(end - 1) && !price && one_line).then_some(end)
}

/// Markdown with each `$` left in it as only that, for a reader that would take two for a formula.
pub fn plain_dollars(md: &str) -> String {
    if !md.contains('$') {
        return md.to_string();
    }
    let prose = |text: &str| {
        let mut out = String::with_capacity(text.len() + 8);
        let mut rest = text;
        while let Some(at) = rest.find(['$', '\\', ']']) {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            let link = rest.starts_with("](").then(|| rest.find(')')).flatten();
            let len = match (link, rest.as_bytes()[0]) {
                // An address can't have a backslash.
                (Some(end), _) => {
                    out.push_str(&rest[..end].replace('$', "%24"));
                    rest = &rest[end..];
                    continue;
                }
                (_, b'\\') => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
                (_, b'$') => {
                    out.push('\\');
                    1
                }
                _ => 1,
            };
            out.push_str(&rest[..len]);
            rest = &rest[len..];
        }
        out + rest
    };
    map_outside_code(md, prose, str::to_string)
}

type Drawn = Option<Arc<Picture>>;
static DRAWN: LazyLock<Mutex<HashMap<Formula, Drawn>>> = LazyLock::new(Mutex::default);

/// Whether formulas can be drawn here at all.
pub const DRAWS: bool = cfg!(feature = "draw");

/// A formula's picture, kept for the next time it is asked for. None for TeX that doesn't read.
pub fn draw(formula: &Formula) -> Drawn {
    let kept = || DRAWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(known) = kept().get(formula) {
        return known.clone();
    }
    let drawn = lorewright_core::crash::catch(|| picture(formula)).ok().flatten();
    let drawn = drawn.map(Arc::new);
    let mut kept = kept();
    if kept.len() >= KEPT {
        kept.clear();
    }
    kept.insert(formula.clone(), drawn.clone());
    drawn
}

#[cfg(not(feature = "draw"))]
fn picture(_: &Formula) -> Option<Picture> {
    None
}

#[cfg(feature = "draw")]
use pictures::picture;

#[cfg(feature = "draw")]
mod pictures {
    use ratex_layout::{LayoutOptions, layout, to_display_list, validate_layout};
    use ratex_svg::{SvgOptions, render_to_svg};
    use ratex_types::math_style::MathStyle;

    use super::{Formula, Picture};

    /// Units of the picture to an em, and the room left round it for strokes on its edge.
    const EM: f64 = 40.;
    const ROOM: f64 = 2.;
    /// How much larger than the text formulas are drawn: their letters are small for their size.
    const LARGER: f64 = 1.15;
    /// Longer than any formula by hand, and short enough to draw at once.
    const LONGEST: usize = 4000;

    pub fn picture(formula: &Formula) -> Option<Picture> {
        if formula.tex.len() > LONGEST {
            return None;
        }
        let style = if formula.display {
            MathStyle::Display
        } else {
            MathStyle::Text
        };
        let read = ratex_parser::parser::parse(&formula.tex).ok()?;
        let laid = layout(&read, &LayoutOptions::default().with_style(style));
        validate_layout(&laid).ok()?;
        let list = to_display_list(&laid);
        let options = SvgOptions {
            font_size: EM,
            padding: ROOM,
            embed_glyphs: true,
            ..Default::default()
        };
        let ems = |units: f64| (LARGER * (units * EM + 2. * ROOM) / EM) as f32;
        let (width, height) = (ems(list.width), ems(list.height + list.depth));
        if !(width.is_finite() && height.is_finite()) || list.width <= 0. {
            return None;
        }
        Some(Picture {
            svg: render_to_svg(&list, &options),
            width,
            height,
            baseline: (LARGER * (list.height * EM + ROOM) / EM) as f32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Markdown with its formulas back as `<i:tex>` and `<d:tex>`.
    fn marked(md: &str) -> String {
        let mut out = mark(md);
        while let Some(at) = out.find(&format!("`{CODE}")) {
            let end = at + 1 + out[at + 1..].find('`').unwrap();
            let f = Formula::of_code(&out[at + 1..end]).unwrap();
            let kind = if f.display { 'd' } else { 'i' };
            out.replace_range(at..=end, &format!("<{kind}:{}>", f.tex));
        }
        out
    }

    #[test]
    fn formulas_are_set_aside() {
        for (md, want) in [
            ("a $x_1*y*$, b", "a <i:x_1*y*>, b"),
            ("$é$ and $$y$$ in", "<i:é> and <d:y> in"),
            ("$10, and $x$", "$10, and <i:x>"),
            ("$2 x$ th", "<i:2 x> th"),
            ("$$\nx\n$$", "\n<d:x>\n"),
            ("> $$\n> x\n> y\n> $$\n> z", "> \n> <d:x\ny>\n>\n> z"),
        ] {
            assert_eq!(marked(md), want, "{md}");
        }
        for same in [
            "$5 and $10",
            "$5/$10",
            "`$x$`",
            r"\$x\$",
            "$ x $",
            "$x\ny$",
            "$$x\n\ny$$",
            "$$$$",
            "one $",
        ] {
            assert_eq!(marked(same), same);
        }
    }

    #[test]
    fn other_dollars_are_only_dollars() {
        assert_eq!(
            plain_dollars(r"$5, \$6, `$7` [$8](lorewright:$9)"),
            r"\$5, \$6, `$7` [\$8](lorewright:%249)"
        );
    }

    #[cfg(feature = "draw")]
    #[test]
    fn a_formula_has_a_picture_that_needs_no_fonts() {
        let formula = |tex: &str, display| Formula {
            tex: tex.into(),
            display,
        };
        let p = draw(&formula(r"\frac{1}{2} \sum_{i=0}^n \sqrt{x_i}", true)).unwrap();
        assert!(p.svg.contains("<path") && !p.svg.contains("<text"), "{}", p.svg);
        assert!(p.width > p.height && p.baseline > 0. && p.baseline < p.height);
        let small = draw(&formula(r"\frac{1}{2}", false)).unwrap();
        assert!(small.height < draw(&formula(r"\frac{1}{2}", true)).unwrap().height);
        for bad in [r"\frac{1", r"\nosuchthing", "", &"x".repeat(5000)] {
            assert_eq!(draw(&formula(bad, false)), None);
        }
    }
}
