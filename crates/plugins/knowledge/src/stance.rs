//! Writing down what somebody holds of a claim, where it is already written or else on the claim, and
//! nothing round it.

use std::ops::Range;

use lorewright_core::ops::Ops;
use lorewright_core::vault::{Target, Vault};

use crate::model::{
    Belief, CLAIM_FIELDS, Claim, Form, HOLDER_FIELDS, Holder, Knowledge, Stance, field_line, linked_items,
    quoted, split_target,
};

/// What a person or group can be set to hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Lies,
    Tells,
    Misleads,
    Believes,
    Doubts,
    KnowsFalse,
    /// Has never heard it, whatever their group teaches.
    Unaware,
    /// Nothing of their own: what their group teaches is theirs.
    Nothing,
}

/// One of them: what it is called on the command line, what a button says, and how it is written: the
/// field on the claim, the one on the holder's own note, and the word in brackets.
struct Way {
    hold: Hold,
    word: &'static str,
    label: &'static str,
    on_claim: &'static str,
    on_holder: &'static str,
    bracket: &'static str,
}

const fn way(
    hold: Hold,
    word: &'static str,
    label: &'static str,
    fields: [&'static str; 2],
    bracket: &'static str,
) -> Way {
    let [on_claim, on_holder] = fields;
    Way {
        hold,
        word,
        label,
        on_claim,
        on_holder,
        bracket,
    }
}

const TOLD: [&str; 2] = ["told_by", "tells"];
const BELIEVED: [&str; 2] = ["believed_by", "believes"];

const WAYS: &[Way] = &[
    way(Hold::Believes, "believes", "Believes it", BELIEVED, ""),
    way(Hold::Tells, "tells", "Tells it, and believes it", TOLD, ""),
    way(Hold::Lies, "lies", "Tells it as a lie", TOLD, "lie"),
    way(
        Hold::Misleads,
        "misleads",
        "Tells it to mislead",
        TOLD,
        "deceives",
    ),
    way(Hold::Doubts, "doubts", "Doubts it", ["doubted_by", "doubts"], ""),
    way(
        Hold::KnowsFalse,
        "denies",
        "Holds that it's false",
        ["known_false_by", "knows_false"],
        "",
    ),
    way(
        Hold::Unaware,
        "unaware",
        "Has never heard it",
        BELIEVED,
        "unaware",
    ),
    way(Hold::Nothing, "nothing", "Nothing of their own", ["", ""], ""),
];

impl Hold {
    pub fn all() -> impl Iterator<Item = Hold> {
        WAYS.iter().map(|w| w.hold)
    }

    /// The words the command line knows.
    pub fn words() -> Vec<&'static str> {
        WAYS.iter().map(|w| w.word).collect()
    }

    pub fn from_word(word: &str) -> Option<Hold> {
        WAYS.iter().find(|w| w.word == word).map(|w| w.hold)
    }

    fn way(self) -> &'static Way {
        WAYS.iter().find(|w| w.hold == self).unwrap_or(&WAYS[0])
    }

    pub fn word(self) -> &'static str {
        self.way().word
    }

    pub fn label(self) -> &'static str {
        self.way().label
    }

    /// Which of them a written stance is. None for a mixture none of them says, such as telling what one
    /// doubts.
    pub fn of(s: Stance) -> Option<Hold> {
        Some(match (s.tells, s.deceive, s.belief) {
            (true, true, Belief::KnowsFalse) => Hold::Lies,
            (true, true, Belief::Believes) => Hold::Misleads,
            (true, false, Belief::Believes) => Hold::Tells,
            (false, _, Belief::Believes) => Hold::Believes,
            (false, _, Belief::Doubts) => Hold::Doubts,
            (false, _, Belief::KnowsFalse) => Hold::KnowsFalse,
            (false, _, Belief::Unaware) => Hold::Unaware,
            _ => return None,
        })
    }
}

/// The links in one field's text: where each stands with its bracketed word, and what it names.
fn spans(raw: &str) -> Vec<(Range<usize>, String)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(open) = raw[at..].find("[[").map(|i| at + i) {
        let Some(close) = raw[open..].find("]]").map(|i| open + i + 2) else {
            break;
        };
        let after = &raw[close..];
        let gap = after.len() - after.trim_start_matches(' ').len();
        let end = (after[gap..].starts_with('('))
            .then(|| after.find(')'))
            .flatten()
            .map_or(close, |i| close + i + 1);
        if let Some((target, _)) = linked_items(&raw[open..close]).pop() {
            out.push((open..end, target));
        }
        at = end;
    }
    out
}

/// A field's text without the links that are `theirs`, each with the comma that set it apart. With
/// `instead`, that stands where the first of them was. The link that went, or None when there was none.
fn without(raw: &str, instead: Option<&str>, theirs: &dyn Fn(&str) -> bool) -> Option<(String, String)> {
    let mut out = raw.to_string();
    let found: Vec<_> = spans(raw).into_iter().filter(|(_, t)| theirs(t)).collect();
    let first = found.first()?.0.clone();
    let link = &raw[first.clone()];
    let link = link[..link.find("]]").map_or(link.len(), |i| i + 2)].to_string();
    for (nth, (span, _)) in found.into_iter().enumerate().rev() {
        if let (0, Some(new)) = (nth, instead) {
            out.replace_range(span, new);
            continue;
        }
        let after = &out[span.end..];
        let next = after.trim_start();
        let cut = match next.strip_prefix(',') {
            Some(rest) => span.start..out.len() - rest.trim_start().len(),
            None => {
                let before = out[..span.start].trim_end();
                before
                    .strip_suffix(',')
                    .map_or(span.start, |b| b.trim_end().len())..span.end
            }
        };
        out.replace_range(cut, "");
    }
    Some((out.trim().to_string(), link))
}

fn item(link: &str, word: &str) -> String {
    match word {
        "" => link.to_string(),
        w => format!("{link} ({w})"),
    }
}

/// Take every stance of theirs out of a callout, and write the new one: (field, word). Gives the lines
/// that stand in the callout's place.
fn callout(
    lines: &[&str],
    link: &str,
    new: Option<(&str, &str)>,
    theirs: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // Where a new line of its own would go: after the last field, or else the title.
    let (mut below, mut spare) = (1, None);
    let mut written = new.is_none();
    for line in lines {
        let field = quoted(line).and_then(field_line);
        let holds = field.filter(|(k, _)| CLAIM_FIELDS.iter().any(|(f, _)| f == k));
        let Some(((key, _), at)) = holds.zip(line.find("::")) else {
            if quoted(line).and_then(field_line).is_some() {
                below = out.len() + 1;
            }
            out.push(line.to_string());
            continue;
        };
        let (before, value) = line.split_at(at + 2);
        let here = new.filter(|(f, _)| !written && *f == key);
        let instead = here.map(|(_, word)| item(link, word));
        let line = match without(value.trim(), instead.as_deref(), theirs) {
            None => line.to_string(),
            Some((rest, _)) if rest.is_empty() => continue,
            Some((rest, _)) => {
                written |= here.is_some();
                format!("{before} {rest}")
            }
        };
        if new.is_some_and(|(f, _)| f == key) {
            spare = Some(out.len());
        }
        out.push(line);
        below = out.len();
    }
    if let Some((field, word)) = new.filter(|_| !written) {
        let new = item(link, word);
        match spare {
            Some(i) => {
                let line = out[i].trim_end();
                let comma = if line.ends_with("::") || line.ends_with(',') {
                    ""
                } else {
                    ","
                };
                out[i] = format!("{line}{comma} {new}");
            }
            None => {
                let quote = lines[0].find('>').map_or("", |i| &lines[0][..=i]);
                out.insert(below.min(out.len()), format!("{quote} {field}:: {new}"));
            }
        }
    }
    out
}

/// The same in a list field of a note's frontmatter. Gives the link that went, if one did.
fn listed(
    ops: &mut Ops,
    rel: &str,
    field: &str,
    new: Option<&str>,
    theirs: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let old = ops.note(rel)?.values(field);
    let mut now = Vec::new();
    let mut put = false;
    for i in &old {
        match without(i, new.filter(|_| !put), theirs) {
            None => now.push(i.clone()),
            Some((rest, _)) => {
                put = true;
                now.extend((!rest.is_empty()).then_some(rest));
            }
        }
    }
    now.extend(new.filter(|_| !put).map(str::to_string));
    if now == old {
        return Ok(());
    }
    match now.is_empty() {
        true => ops.clear(rel, field),
        false => ops.set(rel, field, now),
    }
}

/// How a link names a note: by its path when another has its name.
fn link_to(v: &Vault, i: usize) -> String {
    let n = &v.notes[i];
    let same = v.notes.iter().filter(|o| o.stem.eq_ignore_ascii_case(&n.stem));
    match same.count() {
        0 | 1 => format!("[[{}]]", n.stem),
        _ => format!("[[{}]]", n.rel.strip_suffix(".md").unwrap_or(&n.rel)),
    }
}

/// The link of theirs that is already in one of these texts, so that `[[Edda Vey|the reeve]]` stays so.
fn written<'a>(texts: impl IntoIterator<Item = &'a str>, theirs: &dyn Fn(&str) -> bool) -> Option<String> {
    let mut found = texts.into_iter().filter_map(|t| without(t, None, theirs));
    found.next().map(|(_, link)| link)
}

/// What an undo calls it: `Salt Company doubts it: The gate was rotten`.
pub fn undo_label(name: &str, hold: Hold, claim: &str) -> String {
    let label = hold.label();
    let mut letters = label.chars();
    let first: String = letters
        .next()
        .map(|c| c.to_lowercase().collect())
        .unwrap_or_default();
    match hold {
        Hold::Nothing => format!("{name} holds nothing of their own: {claim}"),
        _ => format!("{name} {first}{}: {claim}", letters.as_str()),
    }
}

/// Write what `who` holds of claim `ci`. It goes where theirs is written already: on the claim, or on
/// their own note. A new one goes on the claim.
pub fn set(ops: &mut Ops, k: &Knowledge, ci: usize, who: &Holder, hold: Hold) -> Result<(), String> {
    let v = ops.vault();
    let c: &Claim = &k.claims[ci];
    let way = hold.way();
    let person = |t: &str| crate::model::holder(v, t) == *who;
    let this = |t: &str| k.find(v, t) == Some(ci);
    let on_claim = c
        .fields
        .iter()
        .filter(|(f, _)| CLAIM_FIELDS.iter().any(|(k, _)| k == f));
    let their_link = written(on_claim.map(|(_, val)| val.as_str()), &person);
    let own = match who {
        Holder::Note(i) => HOLDER_FIELDS
            .iter()
            .filter_map(|(f, _)| v.notes[*i].field(f))
            .collect(),
        Holder::Name(_) => Vec::new(),
    };
    let claim_link = written(own, &this);
    let at_home = their_link.is_none() && claim_link.is_some();

    let new = (hold != Hold::Nothing && !at_home).then_some((way.on_claim, way.bracket));
    if their_link.is_some() || new.is_some() {
        let link = their_link.unwrap_or_else(|| match who {
            Holder::Note(i) => link_to(v, *i),
            Holder::Name(n) => format!("[[{n}]]"),
        });
        let note = &v.notes[c.note];
        if c.form == Form::Note {
            for (field, _) in CLAIM_FIELDS {
                let new = new.filter(|(f, _)| f == field).map(|(_, w)| item(&link, w));
                listed(ops, &note.rel, field, new.as_deref(), &person)?;
            }
        } else {
            let lines: Vec<&str> = note.body.lines().collect();
            let now = callout(&lines[c.line..c.end], &link, new, &person);
            let mut all: Vec<&str> = lines[..c.line].to_vec();
            all.extend(now.iter().map(String::as_str));
            all.extend(&lines[c.end..]);
            let mut body = all.join("\n");
            if note.body.ends_with('\n') {
                body.push('\n');
            }
            ops.set_body(&note.rel, &body)?;
        }
    }
    if let (Holder::Note(i), Some(link)) = (who, claim_link) {
        let rel = &v.notes[*i].rel;
        let new = (hold != Hold::Nothing && at_home).then(|| item(&link, way.bracket));
        // `knows:` reads as `believes:`: keep the one that is there.
        let has = |f: &str| {
            v.notes[*i]
                .field(f)
                .is_some_and(|raw| without(raw, None, &this).is_some())
        };
        let field = match way.on_holder {
            "believes" if has("knows") => "knows",
            f => f,
        };
        for (f, _) in HOLDER_FIELDS {
            let new = new.as_deref().filter(|_| *f == field);
            listed(ops, rel, f, new, &this)?;
        }
    }
    Ok(())
}

/// A holder by name: a note, or somebody the claims name who has none.
pub fn who(v: &Vault, k: &Knowledge, name: &str) -> Result<Holder, String> {
    if let Some(Target::Note(i)) = v.resolve(split_target(name).0) {
        return Ok(Holder::Note(i));
    }
    let named = |h: &Holder| matches!(h, Holder::Name(n) if n.eq_ignore_ascii_case(name));
    let mut all = k.claims.iter().flat_map(|c| &c.held).map(|h| &h.holder);
    match all.find(|h| named(h)) {
        Some(h) => Ok(h.clone()),
        None => Err(match v.suggest(name) {
            Some(near) => format!("no note called '{name}'; did you mean '{near}'?"),
            None => format!("no note called '{name}', and no claim names them"),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(name: &'static str) -> impl Fn(&str) -> bool {
        move |t| t == name
    }

    #[test]
    fn a_link_goes_with_its_comma_and_its_word() {
        let gone = |raw: &str| without(raw, None, &is("B")).map(|(rest, link)| (rest, link));
        let left = |raw: &str| gone(raw).unwrap().0;
        assert_eq!(left("[[A]], [[B]] (lie), [[C|x]]"), "[[A]], [[C|x]]");
        assert_eq!(left("[[B]], [[A]] (lie)"), "[[A]] (lie)");
        assert_eq!(left("[[A]] (lie), [[B|b]]"), "[[A]] (lie)");
        assert_eq!(left("[[B]]"), "");
        assert_eq!(gone("[[B|b]] (lie)").unwrap().1, "[[B|b]]");
        assert_eq!(left("[[B]], everyone in town"), "everyone in town");
        assert!(gone("[[A]], [[BB]]").is_none());
        let swapped = without("[[A]], [[B]], [[C]]", Some("[[B]] (lie)"), &is("B")).unwrap();
        assert_eq!(swapped.0, "[[A]], [[B]] (lie), [[C]]");
    }

    #[test]
    fn a_callout_keeps_everything_else_as_it_was() {
        let lines = [
            "> [!claim] It rains ^rain",
            "> truth:: false",
            "> told_by:: [[A]], [[B]]",
            "> So they say.",
        ];
        let set = |new| callout(&lines, "[[B]]", new, &is("B")).join("\n");
        assert_eq!(
            set(Some(("told_by", "lie"))),
            "> [!claim] It rains ^rain\n> truth:: false\n> told_by:: [[A]], [[B]] (lie)\n> So they say."
        );
        assert_eq!(
            set(Some(("doubted_by", ""))),
            "> [!claim] It rains ^rain\n> truth:: false\n> told_by:: [[A]]\n> doubted_by:: [[B]]\n> So they say."
        );
        assert_eq!(
            set(None),
            "> [!claim] It rains ^rain\n> truth:: false\n> told_by:: [[A]]\n> So they say."
        );
        let bare = callout(
            &["> [!truth] He lives", "> Still."],
            "[[B]]",
            Some(("believed_by", "")),
            &is("B"),
        );
        assert_eq!(bare, ["> [!truth] He lives", "> believed_by:: [[B]]", "> Still."]);
    }

    #[test]
    fn every_hold_reads_back_as_itself() {
        for w in WAYS.iter().filter(|w| w.hold != Hold::Nothing) {
            for (field, fields) in [(w.on_claim, CLAIM_FIELDS), (w.on_holder, HOLDER_FIELDS)] {
                let base = fields.iter().find(|(f, _)| *f == field).unwrap().1;
                let s = match w.bracket {
                    "" => base,
                    b => base.with_word(b).unwrap(),
                };
                assert_eq!(Hold::of(s), Some(w.hold), "{} in {field}", w.word);
            }
            assert_eq!(Hold::from_word(w.word), Some(w.hold));
        }
    }
}
