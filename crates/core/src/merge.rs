//! Two changes to the same text made side by side, put together: [`merged`] when nobody has to choose,
//! and [`pieces`] with the spots where somebody does.

use std::ops::Range;

use serde::{Deserialize, Serialize};
use similar::{DiffTag, TextDiff};

use crate::note::{headings, split_frontmatter};

/// A stretch of two texts put together: `text` where they agree, or only one side changed it, and a
/// `spot` where a person has to choose.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spot: Option<Spot>,
}

/// Where both sides changed the same words, or the same field.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    /// The field, or the heading the text is under. Empty above the first heading.
    pub place: String,
    pub field: bool,
    pub base: String,
    pub mine: String,
    pub theirs: String,
    /// The two one after the other, where that makes sense: a field has one value, and what one side
    /// took out can't be there as well.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub both: Option<String>,
}

/// Which side a spot gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pick {
    Mine,
    Theirs,
    Both,
}

impl Spot {
    /// None when it can't have both.
    pub fn text(&self, pick: Pick) -> Option<&str> {
        match pick {
            Pick::Mine => Some(&self.mine),
            Pick::Theirs => Some(&self.theirs),
            Pick::Both => self.both.as_deref(),
        }
    }
}

/// The spots among `pieces`, in order.
pub fn spots(pieces: &[Piece]) -> impl Iterator<Item = &Spot> {
    pieces.iter().filter_map(|p| p.spot.as_ref())
}

/// The whole text, with a pick for each spot in order. None when there are too few or too many, or
/// one that its spot can't have.
pub fn compose(pieces: &[Piece], picks: &[Pick]) -> Option<String> {
    let mut picks = picks.iter();
    let mut out = String::new();
    for p in pieces {
        out.push_str(match &p.spot {
            None => &p.text,
            Some(spot) => spot.text(*picks.next()?)?,
        });
    }
    picks.next().is_none().then_some(out)
}

/// The picks that come nearest to `text`: what was chosen, for a text that may have been edited since.
/// `likely` is where to start from, and stands where nothing speaks against it.
pub fn picks_in(pieces: &[Piece], likely: &[Pick], text: &str) -> Vec<Pick> {
    let mut picks: Vec<Pick> = spots(pieces).map(|_| Pick::Mine).collect();
    if compose(pieces, likely).is_some() {
        picks = likely.to_vec();
    }
    let like = |picks: &[Pick]| {
        let t = compose(pieces, picks).unwrap_or_default();
        TextDiff::from_words(t.as_str(), text).ratio()
    };
    let mut best = like(&picks);
    for i in 0..picks.len() {
        for pick in [Pick::Mine, Pick::Theirs, Pick::Both] {
            let was = std::mem::replace(&mut picks[i], pick);
            let now = match compose(pieces, &picks) {
                Some(_) => like(&picks),
                None => 0.,
            };
            if now > best {
                best = now;
            } else {
                picks[i] = was;
            }
        }
    }
    picks
}

/// `base` with the changes of both `mine` and `theirs`. None when they changed the same words or the
/// same field, so that a person has to choose.
pub fn merged(base: &str, mine: &str, theirs: &str) -> Option<String> {
    compose(&pieces(base, mine, theirs), &[])
}

/// `base` with the changes of both `mine` and `theirs`, and a [`Spot`] wherever they changed the same
/// words or the same field.
pub fn pieces(base: &str, mine: &str, theirs: &str) -> Vec<Piece> {
    let whole = |t: &str| vec![agreed(t)];
    if mine == theirs || theirs == base {
        return whole(mine);
    }
    if mine == base {
        return whole(theirs);
    }
    let [base, mine, theirs] = last_changed([base, mine, theirs]);
    let mut out = joined(&base, &mine, &theirs);
    let all = |pick| {
        let picks: Vec<Pick> = spots(&out).map(|_| pick).collect();
        doubled(&compose(&out, &picks).unwrap_or_default())
    };
    if all(Pick::Mine).max(all(Pick::Theirs)) > doubled(&mine).max(doubled(&theirs)) {
        // A field added on both sides, in two places. The fields are then one spot.
        let [b, m, t] = [&base, &mine, &theirs].map(|x| x.split_at(x.len() - split_frontmatter(x).1.len()));
        out = vec![clash(true, b.0, m.0, t.0)];
        out.extend(joined(b.1, m.1, t.1));
    }
    name_places(&mut out);
    out
}

fn agreed(text: &str) -> Piece {
    Piece {
        text: text.into(),
        spot: None,
    }
}

fn clash(field: bool, base: &str, mine: &str, theirs: &str) -> Piece {
    let spot = Spot {
        place: String::new(),
        field,
        base: base.into(),
        mine: mine.into(),
        theirs: theirs.into(),
        both: both(field, mine, theirs),
    };
    Piece {
        text: String::new(),
        spot: Some(spot),
    }
}

fn joined(base: &str, mine: &str, theirs: &str) -> Vec<Piece> {
    let fields = split_frontmatter(base).0.map_or(0, |fm| fm.lines().count() + 2);
    let lines = |t: &str| -> Vec<String> { t.split_inclusive('\n').map(String::from).collect() };
    let settle = |at: Range<usize>, b: &[String], m: &[String], t: &[String]| {
        // Two values for one field aren't to be mixed.
        if at.start < fields {
            return field_by_field(b, m, t);
        }
        let (b, m, t) = (b.concat(), m.concat(), t.concat());
        let word = |left: &[String]| left.iter().any(|w| w.contains(char::is_alphanumeric));
        let clashes =
            |_: Range<usize>, _: &[String], _: &[String], _: &[String]| vec![clash(false, "", "", "")];
        let within = together(&words(&b), &words(&m), &words(&t), &word, &clashes);
        match compose(&within, &[]) {
            Some(text) => vec![agreed(&text)],
            None => vec![clash(false, &b, &m, &t)],
        }
    };
    together(&lines(base), &lines(mine), &lines(theirs), &|_| true, &settle)
}

/// The name of the field that a line gives a value to.
fn field_of(line: &str) -> Option<&str> {
    if line.starts_with([' ', '-', '#', '\t']) {
        return None;
    }
    Some(line.split_once(':')?.0)
}

/// Fields next to one another that both sides changed: each on its own, when they are the same ones.
fn field_by_field(base: &[String], mine: &[String], theirs: &[String]) -> Vec<Piece> {
    let names =
        |ls: &[String]| -> Option<Vec<String>> { ls.iter().map(|l| field_of(l).map(String::from)).collect() };
    let same = names(base).is_some_and(|n| names(mine).as_ref() == Some(&n) && names(theirs) == Some(n));
    if !same {
        return vec![clash(true, &base.concat(), &mine.concat(), &theirs.concat())];
    }
    let each = base.iter().zip(mine).zip(theirs);
    each.map(|((b, m), t)| match () {
        _ if m == t || t == b => agreed(m),
        _ if m == b => agreed(t),
        _ => clash(true, b, m, t),
    })
    .collect()
}

/// One after the other, if that can be.
fn both(field: bool, mine: &str, theirs: &str) -> Option<String> {
    if mine.trim().is_empty() || theirs.trim().is_empty() {
        return None;
    }
    let mut out = mine.to_string();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    let is_item = |l: &str| {
        let l = l.trim_start();
        let number = l.trim_start_matches(|c: char| c.is_ascii_digit());
        l.starts_with(['-', '*', '+', '|', '>']) || (number.len() < l.len() && number.starts_with(['.', ')']))
    };
    if field {
        let (m, t): (Vec<&str>, Vec<&str>) = (mine.lines().collect(), theirs.lines().collect());
        let entry = |l: &&str| l.trim_start().starts_with("- ");
        if m.iter().chain(&t).all(entry) {
            // Two lists: what is in both is in there once.
            for l in t.iter().filter(|l| !m.contains(l)) {
                out.push_str(l);
                out.push('\n');
            }
            return Some(out);
        }
        let starts = |ls: &[&str]| ls.first().is_some_and(|l| field_of(l).is_some());
        let names =
            |ls: &[&str]| -> Vec<String> { ls.iter().filter_map(|l| Some(field_of(l)?.into())).collect() };
        let apart = names(&m).iter().all(|n| !names(&t).contains(n));
        if !(starts(&m) && starts(&t) && apart) {
            return None;
        }
    } else {
        if mine.starts_with("---\n") || theirs.starts_with("---\n") {
            return None;
        }
        let list = mine.trim_end().lines().last().is_some_and(is_item)
            && theirs.trim_start().lines().next().is_some_and(is_item);
        if !list && !out.ends_with("\n\n") && !theirs.starts_with('\n') {
            out.push('\n');
        }
    }
    out.push_str(theirs);
    Some(out)
}

/// Fields that say when a note was last changed.
const STAMPS: [&str; 2] = ["updated", "modified"];

/// Two people who edit a note on different days both change the day it was last changed, and neither
/// has to be asked about that: the later one is right.
fn last_changed(texts: [&str; 3]) -> [String; 3] {
    let mut out = texts.map(String::from);
    for name in STAMPS {
        let found = texts.map(|t| {
            let fm = split_frontmatter(t).0?;
            let line = fm.lines().find(|l| field_of(l) == Some(name))?;
            let day = line.split_once(':')?.1.trim().trim_matches(['"', '\'']);
            let is_day = day.len() >= 10
                && (day.bytes().take(10).enumerate()).all(|(i, b)| {
                    if i == 4 || i == 7 {
                        b == b'-'
                    } else {
                        b.is_ascii_digit()
                    }
                });
            is_day.then_some((day, line))
        });
        let [Some(base), Some(mine), Some(theirs)] = found else {
            continue;
        };
        if base.0 == mine.0 || base.0 == theirs.0 {
            continue;
        }
        let later = if theirs.0 > mine.0 { theirs.1 } else { mine.1 };
        for (text, (_, line)) in out.iter_mut().zip([base, mine, theirs]) {
            *text = text.replacen(&format!("\n{line}\n"), &format!("\n{later}\n"), 1);
        }
    }
    out
}

/// Say of each spot which field it is, or which heading it is under.
fn name_places(pieces: &mut [Piece]) {
    let mut before = String::new();
    for p in pieces {
        let Some(spot) = &mut p.spot else {
            before.push_str(&p.text);
            continue;
        };
        if spot.field {
            let names =
                |t: &str| -> Vec<String> { t.lines().filter_map(|l| Some(field_of(l)?.into())).collect() };
            let mut all = names(&spot.mine);
            for n in names(&spot.theirs) {
                if !all.contains(&n) {
                    all.push(n);
                }
            }
            if all.is_empty() {
                all.extend(before.lines().rev().find_map(field_of).map(String::from));
            }
            spot.place = all.join(", ");
        } else {
            let body = split_frontmatter(&before).1;
            spot.place = headings(body).last().map(|h| h.title()).unwrap_or_default();
        }
        before.push_str(&spot.mine);
    }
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
        .filter_map(field_of)
        .collect();
    let all = names.len();
    names.sort_unstable();
    names.dedup();
    all - names.len()
}

/// What to make of a stretch of the base that both sides changed: where it is, and its three texts.
type Settle<'a> = &'a dyn Fn(Range<usize>, &[String], &[String], &[String]) -> Vec<Piece>;

/// Both sides' changes in one pass over the base. `settle` has the say where they meet; `apart` says
/// whether what is left of the base between two changes keeps them from meeting.
fn together(
    base: &[String],
    mine: &[String],
    theirs: &[String],
    apart: &dyn Fn(&[String]) -> bool,
    settle: Settle,
) -> Vec<Piece> {
    let sides = [(mine, changes(base, mine)), (theirs, changes(base, theirs))];
    let mut all: Vec<(usize, &Change)> = Vec::new();
    for (side, (_, changes)) in sides.iter().enumerate() {
        all.extend(changes.iter().map(|c| (side, c)));
    }
    all.sort_by_key(|(_, c)| (c.was.start, c.was.end));
    let mut out: Vec<Piece> = Vec::new();
    // What agrees is one piece for as long as it lasts.
    let mut add = |p: Piece| match out.last_mut() {
        Some(last) if last.spot.is_none() && p.spot.is_none() => last.text.push_str(&p.text),
        _ if p == Piece::default() => {}
        _ => out.push(p),
    };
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
        add(agreed(&base[at..spot.start].concat()));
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
        match &texts {
            [m, t] if m == t || t == was => add(agreed(&m.concat())),
            [m, t] if m == was => add(agreed(&t.concat())),
            [m, t] => settle(spot.clone(), was, m, t).into_iter().for_each(&mut add),
        }
        at = spot.end;
        rest = later;
    }
    add(agreed(&base[at..].concat()));
    out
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
    use super::{Pick, compose, merged, picks_in, pieces, spots};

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

    #[test]
    fn a_spot_says_where_it_is_and_what_each_side_has() {
        let mine = NOTE
            .replace("Wool.", "Wool and salt.")
            .replace("size: town", "size: city");
        let theirs = NOTE
            .replace("Wool.", "Salt fish.")
            .replace("size: town", "size: hamlet");
        let theirs = theirs.replace("A mill", "An old mill");
        let all = pieces(NOTE, &mine, &theirs);
        let spots: Vec<_> = spots(&all).collect();
        assert_eq!(spots.len(), 2);
        assert_eq!((spots[0].place.as_str(), spots[0].field), ("size", true));
        assert_eq!((spots[1].place.as_str(), spots[1].field), ("Trade", false));
        assert_eq!((spots[0].mine.as_str(), &spots[0].both), ("size: city\n", &None));
        // What didn't clash is in, whatever is picked.
        let text = compose(&all, &[Pick::Mine, Pick::Both]).unwrap();
        assert_eq!(
            text,
            "---\nsize: city\ntags: [a]\n---\nAn old mill by [[Ashford]], on the river.\n\n## Trade\nWool and salt.\n\nSalt fish.\n"
        );
        assert_eq!(compose(&all, &[Pick::Both, Pick::Both]), None);
        assert_eq!(compose(&all, &[Pick::Mine]), None);
        assert_eq!(compose(&all, &[Pick::Mine; 3]), None);
        // What was picked shows in the text, edited since or not.
        let picks = [Pick::Theirs, Pick::Both];
        let text = compose(&all, &picks)
            .unwrap()
            .replace("on the river", "by the river");
        assert_eq!(picks_in(&all, &[Pick::Mine; 2], &text), picks);
        assert_eq!(picks_in(&all, &[], &text), picks);
    }

    #[test]
    fn both_go_in_one_after_the_other_where_they_can() {
        let both = |base: &str, mine: &str, theirs: &str| {
            let all = pieces(base, mine, theirs);
            let spots: Vec<_> = spots(&all).cloned().collect();
            assert_eq!(spots.len(), 1, "{spots:?}");
            compose(&all, &[Pick::Both])
        };
        // Added to one list on both sides, one thing twice.
        let list = |more: &str| format!("---\ntowns:\n  - A\n{more}size: 1\n---\n");
        let all = pieces(&list(""), &list("  - B\n  - C\n"), &list("  - C\n  - D\n"));
        assert_eq!(spots(&all).next().unwrap().place, "towns");
        assert_eq!(compose(&all, &[Pick::Both]), Some(list("  - B\n  - C\n  - D\n")));
        // Two new fields, and two values for one.
        assert_eq!(
            both(
                "---\na: 1\n---\n",
                "---\na: 1\nb: 2\n---\n",
                "---\na: 1\nc: 3\n---\n"
            )
            .as_deref(),
            Some("---\na: 1\nb: 2\nc: 3\n---\n")
        );
        assert_eq!(
            both("---\na: 1\n---\n", "---\na: 2\n---\n", "---\na: 3\n---\n"),
            None
        );
        // Items stay a list, and paragraphs stay apart.
        assert_eq!(
            both("- a\n", "- a\n- b\n", "- a\n- c").as_deref(),
            Some("- a\n- b\n- c")
        );
        assert_eq!(both("a", "b", "c").as_deref(), Some("b\n\nc"));
        // One side took it out.
        assert_eq!(both("a b c\n\nd\n", "a b more c\n\nd\n", "d\n"), None);
        // Two notes made in one place.
        assert_eq!(both("", "---\na: 1\n---\nx\n", "---\nb: 1\n---\ny\n"), None);
    }

    #[test]
    fn nobody_is_asked_which_day_was_the_last() {
        let on = |day: &str, size: &str| format!("---\nsize: {size}\nupdated: {day}\n---\nA mill.\n");
        let base = on("2026-12-01", "town");
        ok(
            &base,
            &on("2026-12-23", "city"),
            &on("2026-12-22", "town"),
            &on("2026-12-23", "city"),
        );
        // Fields next to one another are looked at one by one.
        let all = pieces(&base, &on("2026-12-22", "city"), &on("2026-12-23", "hamlet"));
        assert_eq!(compose(&all, &[Pick::Mine]), Some(on("2026-12-23", "city")));
        let two = |a: u8, b: u8| format!("---\na: {a}\nb: {b}\n---\n");
        let all = pieces(&two(1, 1), &two(2, 2), &two(2, 3));
        assert_eq!(compose(&all, &[Pick::Theirs]), Some(two(2, 3)));
        // Any other date is somebody's to say.
        let born = |day: &str| format!("---\nborn: {day}\n---\n");
        clash(&born("0900-01-01"), &born("0901-01-01"), &born("0902-01-01"));
    }
}
