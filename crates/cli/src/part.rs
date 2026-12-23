//! Which part of a note's body to show, for a reader who can't take all of it at once: a section, a
//! number of characters, or an opening with the headings below it.

use lorewright_core::note::folded;
use lorewright_core::ops::headings;

/// Some of a body's lines, counted from 1 as `outline` counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub from: usize,
    /// The first line after it.
    pub to: usize,
}

/// What is left of a part that was cut short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rest {
    pub from: usize,
    pub chars: usize,
}

/// A heading and its section: (level, text, first line, its size).
pub type Heading = (usize, String, usize, Size);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub lines: usize,
    pub chars: usize,
}

impl std::fmt::Display for Size {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = if self.lines == 1 { "" } else { "s" };
        write!(f, "{} line{s}, {}", self.lines, characters(self.chars))
    }
}

/// `840 characters`, `41k characters`.
pub fn characters(n: usize) -> String {
    match n {
        1 => "1 character".into(),
        0..1000 => format!("{n} characters"),
        1000..9950 => format!("{:.1}k characters", n as f64 / 1000.0),
        _ => format!("{}k characters", (n + 500) / 1000),
    }
}

impl Part {
    /// The whole body, without the empty lines round it.
    pub fn whole(body: &str) -> Part {
        let full = |l: &&str| !l.trim().is_empty();
        let from = body.lines().take_while(|l| !full(l)).count() + 1;
        let to = body.lines().collect::<Vec<_>>().iter().rposition(full);
        Part {
            from,
            to: to.map_or(from, |i| i + 2),
        }
    }

    /// The section under a heading, with it. Case and `#`s are forgiven.
    pub fn section(body: &str, name: &str) -> Option<Part> {
        let want = folded(name.trim().trim_start_matches('#').trim());
        let mut all = headings(body).into_iter();
        all.find(|h| folded(&h.1) == want).map(|h| Part {
            from: h.2 + 1,
            to: h.2 + 1 + h.3,
        })
    }

    pub fn text(self, body: &str) -> String {
        let lines = body.lines().skip(self.from - 1).take(self.to - self.from);
        lines.collect::<Vec<_>>().join("\n")
    }

    pub fn size(self, body: &str) -> Size {
        Size {
            lines: self.to - self.from,
            chars: self.text(body).chars().count(),
        }
    }

    /// From a line of it on.
    pub fn starting(self, from: usize) -> Result<Part, String> {
        if !(self.from..self.to).contains(&from) {
            let last = self.to.saturating_sub(1);
            return Err(format!(
                "--from {from} is outside it: lines {} to {last}",
                self.from
            ));
        }
        Ok(Part { from, ..self })
    }

    /// As many whole lines as `limit` characters hold, and what is left. At least one line, however
    /// long, so that reading on always gets further.
    pub fn at_most(self, body: &str, limit: usize) -> (Part, Option<Rest>) {
        let mut taken = 0;
        let lines = body.lines().skip(self.from - 1).take(self.to - self.from);
        for (i, line) in lines.enumerate() {
            taken += line.chars().count() + usize::from(i > 0);
            if i > 0 && taken > limit {
                let to = self.from + i;
                let left = Part { from: to, ..self };
                let rest = Rest {
                    from: to,
                    chars: left.size(body).chars,
                };
                return (Part { to, ..self }, Some(rest));
            }
        }
        (self, None)
    }

    /// The part up to the first heading below its own, and the headings after that.
    pub fn brief(self, body: &str) -> (Part, Vec<Heading>) {
        let below: Vec<Heading> = (outline(body).into_iter())
            .filter(|h| h.2 > self.from && h.2 < self.to)
            .collect();
        let to = below.first().map_or(self.to, |h| h.2);
        (Part { to, ..self }, below)
    }
}

/// A body's headings, each with the size of its section.
pub fn outline(body: &str) -> Vec<Heading> {
    let sized = |(level, text, at, lines): (usize, String, usize, usize)| {
        let part = Part {
            from: at + 1,
            to: at + 1 + lines,
        };
        (level, text, part.from, part.size(body))
    };
    headings(body).into_iter().map(sized).collect()
}

/// The headings as lines, indented by level.
pub fn listed(headings: &[Heading]) -> String {
    let line = |h: &Heading| format!("{}{} ({})\n", "  ".repeat(h.0.saturating_sub(1)), h.1, h.3);
    headings.iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = "\n# Net\nOpening.\n\n## How\nabcde\nfghij\n### Deep\nx\n## Traps\nMind é.\n\n";

    #[test]
    fn a_section_is_read_in_parts_that_join_up() {
        let how = Part::section(BODY, "## how").unwrap();
        assert_eq!((how.from, how.to), (5, 10));
        let (mut part, mut parts) = (how, Vec::new());
        loop {
            let (some, rest) = part.at_most(BODY, 12);
            assert!(some.size(BODY).chars <= 12);
            parts.push(some.text(BODY));
            let Some(rest) = rest else { break };
            assert_eq!(rest.chars, how.starting(rest.from).unwrap().size(BODY).chars);
            part = how.starting(rest.from).unwrap();
        }
        assert_eq!(parts, ["## How\nabcde", "fghij", "### Deep\nx"]);
        assert_eq!(parts.join("\n"), how.text(BODY));

        // A line longer than the limit comes whole: there is no other way on.
        let (some, rest) = how.at_most(BODY, 1);
        assert_eq!((some.text(BODY).as_str(), rest.unwrap().from), ("## How", 6));
        assert!(how.starting(10).unwrap_err().contains("lines 5 to 9"));
        assert!(how.starting(4).is_err());
    }

    #[test]
    fn a_brief_section_is_its_opening_and_the_headings_below() {
        let (own, below) = Part::section(BODY, "How").unwrap().brief(BODY);
        assert_eq!(own.text(BODY), "## How\nabcde\nfghij");
        assert_eq!(listed(&below), "    Deep (2 lines, 10 characters)\n");
        let (own, below) = Part::whole(BODY).brief(BODY);
        assert_eq!((own.from, below.len()), (2, 3));
        assert_eq!(own.text(BODY).trim(), "# Net\nOpening.");
        // Characters, not bytes.
        assert_eq!(below[2].3, Part { from: 10, to: 13 }.size(BODY));
        assert_eq!(Part { from: 11, to: 12 }.size(BODY).chars, 7);
    }

    #[test]
    fn the_whole_leaves_out_empty_ends() {
        assert_eq!(Part::whole(BODY).text(BODY), BODY.trim());
        assert_eq!(Part::whole("\n \n").text("\n \n"), "");
        assert_eq!(Part::whole("").at_most("", 5).1, None);
    }

    #[test]
    fn sizes_read_easily() {
        let said = [840, 1000, 9949, 9950, 41_204].map(characters);
        assert_eq!(
            said,
            [
                "840 characters",
                "1.0k characters",
                "9.9k characters",
                "10k characters",
                "41k characters"
            ]
        );
    }
}
