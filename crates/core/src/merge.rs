//! Two changes to the same text made side by side, put together.

use std::ops::Range;

use similar::{DiffTag, TextDiff};

use crate::note::split_frontmatter;

/// `base` with the changes of both `mine` and `theirs`. None when they changed the same words or the
/// same field, so that a person has to choose.
pub fn merged(base: &str, mine: &str, theirs: &str) -> Option<String> {
    if mine == theirs || theirs == base {
        return Some(mine.to_string());
    }
    if mine == base {
        return Some(theirs.to_string());
    }
    let fields = split_frontmatter(base).0.map_or(0, |fm| fm.lines().count() + 2);
    let lines = |t: &str| -> Vec<String> { t.split_inclusive('\n').map(String::from).collect() };
    let out = together(
        &lines(base),
        &lines(mine),
        &lines(theirs),
        &|_| true,
        &|at, b, m, t| {
            // Two values for one field aren't to be mixed.
            if at.start < fields {
                return None;
            }
            let (b, m, t) = (b.concat(), m.concat(), t.concat());
            let word = |left: &[String]| left.iter().any(|w| w.contains(char::is_alphanumeric));
            together(&words(&b), &words(&m), &words(&t), &word, &|_, _, _, _| None)
        },
    )?;
    // A field added on both sides, in two places.
    (doubled(&out) <= doubled(mine).max(doubled(theirs))).then_some(out)
}

/// Words, with what stands between two of them as a word of its own.
fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut last = None;
    for c in text.chars() {
        let kind = c.is_alphanumeric();
        match out.last_mut() {
            Some(w) if last == Some(kind) => w.push(c),
            _ => out.push(c.to_string()),
        }
        last = Some(kind);
    }
    out
}

/// How many fields are there more than once.
fn doubled(text: &str) -> usize {
    let mut names: Vec<&str> = (split_frontmatter(text).0.unwrap_or("").lines())
        .filter(|l| !l.starts_with([' ', '-', '#', '\t']))
        .filter_map(|l| Some(l.split_once(':')?.0))
        .collect();
    let all = names.len();
    names.sort_unstable();
    names.dedup();
    all - names.len()
}

/// What to make of a stretch of the base that both sides changed: where it is, and its three texts.
type Settle<'a> = &'a dyn Fn(Range<usize>, &[String], &[String], &[String]) -> Option<String>;

/// Both sides' changes in one pass over the base. `settle` has the say where they meet; `apart` says
/// whether what is left of the base between two changes keeps them from meeting.
fn together(
    base: &[String],
    mine: &[String],
    theirs: &[String],
    apart: &dyn Fn(&[String]) -> bool,
    settle: Settle,
) -> Option<String> {
    let sides = [(mine, changes(base, mine)), (theirs, changes(base, theirs))];
    let mut all: Vec<(usize, &Change)> = Vec::new();
    for (side, (_, changes)) in sides.iter().enumerate() {
        all.extend(changes.iter().map(|c| (side, c)));
    }
    all.sort_by_key(|(_, c)| (c.was.start, c.was.end));
    let mut out = String::new();
    let mut at = 0;
    let mut rest = all.as_slice();
    while let Some((_, first)) = rest.first() {
        let mut spot = first.was.clone();
        let mut n = 1;
        while let Some((_, next)) = rest.get(n) {
            // Next to one another is no clash, unless both put something in at the same place.
            let meet = next.was.start < spot.end || (next.was == spot && spot.is_empty());
            if !meet && apart(&base[spot.end..next.was.start]) {
                break;
            }
            spot.end = spot.end.max(next.was.end);
            n += 1;
        }
        let (here, later) = rest.split_at(n);
        out.push_str(&base[at..spot.start].concat());
        let texts = [0, 1].map(|side| {
            let mut text = Vec::new();
            let mut from = spot.start;
            for (_, c) in here.iter().filter(|(s, _)| *s == side) {
                text.extend_from_slice(&base[from..c.was.start]);
                text.extend_from_slice(&sides[side].0[c.now.clone()]);
                from = c.was.end;
            }
            text.extend_from_slice(&base[from..spot.end]);
            text
        });
        let was = &base[spot.clone()];
        out.push_str(&match &texts {
            [m, t] if m == t || t == was => m.concat(),
            [m, t] if m == was => t.concat(),
            [m, t] => settle(spot.clone(), was, m, t)?,
        });
        at = spot.end;
        rest = later;
    }
    out.push_str(&base[at..].concat());
    Some(out)
}

/// One stretch that a side changed: which of the base's pieces, and which of its own are there now.
struct Change {
    was: Range<usize>,
    now: Range<usize>,
}

fn changes(base: &[String], new: &[String]) -> Vec<Change> {
    let (old, now): (Vec<&str>, Vec<&str>) = (
        base.iter().map(String::as_str).collect(),
        new.iter().map(String::as_str).collect(),
    );
    let diff = TextDiff::configure().diff_slices(&old, &now);
    let ops = diff.ops().iter().filter(|o| o.tag() != DiffTag::Equal);
    let mut out: Vec<Change> = Vec::new();
    for o in ops {
        let (was, now) = (o.old_range(), o.new_range());
        match out.last_mut() {
            Some(c) if c.was.end == was.start && c.now.end == now.start => {
                c.was.end = was.end;
                c.now.end = now.end;
            }
            _ => out.push(Change { was, now }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::merged;

    fn ok(base: &str, mine: &str, theirs: &str, want: &str) {
        assert_eq!(merged(base, mine, theirs).as_deref(), Some(want));
        assert_eq!(
            merged(base, theirs, mine).as_deref(),
            Some(want),
            "the other way round"
        );
    }

    fn clash(base: &str, mine: &str, theirs: &str) {
        assert_eq!(merged(base, mine, theirs), None);
        assert_eq!(merged(base, theirs, mine), None, "the other way round");
    }

    const NOTE: &str =
        "---\nsize: town\ntags: [a]\n---\nA mill by [[Ashford]], on the river.\n\n## Trade\nWool.\n";

    #[test]
    fn changes_in_different_places_go_together() {
        let typed = NOTE.replace("Wool.", "Wool and salt.");
        let field = NOTE.replace("size: town\n", "size: city\nruler: \"[[Odrin]]\"\n");
        ok(NOTE, &typed, &field, &field.replace("Wool.", "Wool and salt."));
        // In the first line of the text, right under the fields.
        let first = NOTE.replace("A mill", "An old mill");
        let last = NOTE.replace("tags: [a]\n", "tags: [a]\nage: 4\n");
        ok(NOTE, &first, &last, &last.replace("A mill", "An old mill"));
        // A link renamed in the very paragraph that is being typed in.
        let link = NOTE.replace("[[Ashford]]", "[[Lark's Rest]]");
        let more = NOTE.replace("river.", "river, and a bridge.");
        ok(
            NOTE,
            &more,
            &link,
            &link.replace("river.", "river, and a bridge."),
        );
        // Added at the end, and at the end of the last line.
        ok("a\n", "a b\n", "a\nc\n", "a b\nc\n");
        ok("a\n", "a\n", "b\n", "b\n");
        ok("a\n", "b\n", "b\n", "b\n");
        ok("", "a\n", "a\n", "a\n");
    }

    #[test]
    fn changes_in_one_place_are_a_clash() {
        clash("one\n", "abone\n", "theirs\n");
        clash("one\n", "one\nmine\n", "one\ntheirs\n");
        clash("", "mine\n", "theirs\n");
        // Next to one another, with only a space between.
        clash("the old mill\n", "the ruined mill\n", "the old barn\n");
        clash("the old mill\n", "the mill\n", "the old, mill\n");
        let field = |v: &str| NOTE.replace("size: town", v);
        clash(NOTE, &field("size: city"), &field("size: hamlet"));
        clash(NOTE, &field("size: town # sure"), &field("size: city"));
        // The same field added in two places.
        clash(
            NOTE,
            &field("age: 4\nsize: town"),
            &NOTE.replace("[a]\n", "[a]\nage: 5\n"),
        );
        // One side let the paragraph go while the other wrote in it.
        clash("a b c\n\nd\n", "a b more c\n\nd\n", "d\n");
    }
}
