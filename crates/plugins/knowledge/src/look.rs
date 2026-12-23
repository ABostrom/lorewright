//! How a claim looks wherever it is shown: its truth as a word with a dot, and who holds what of it under
//! the same few words. The dots are the only colour: a claim's truth, a lie and a false belief.

use lorewright_panel::*;
use lorewright_plugin::Card;

use crate::model::{Belief, Case, Claim, Form, Stance, Truth};

type Rows = &'static [(&'static str, &'static str, &'static str)];

const TOLD_LIE: &str = "Lie told by";
const TOLD_MISLEADING: &str = "Told to mislead by";
const TOLD: &str = "Told by";
const TOLD_DOUBTING: &str = "Told in doubt by";
const KNOWN: &str = "Known by";
const BELIEVED: &str = "Believed by";
const DOUBTED: &str = "Doubted by";
const KNOWN_FALSE: &str = "Known false by";
const CONFLICTING: &str = "Conflicting";
const UNAWARE: &str = "Unaware";

/// The order the rows of a claim go in.
const ORDER: [&str; 10] = [
    TOLD_LIE,
    TOLD_MISLEADING,
    TOLD,
    TOLD_DOUBTING,
    KNOWN,
    BELIEVED,
    DOUBTED,
    KNOWN_FALSE,
    CONFLICTING,
    UNAWARE,
];

/// A claim's callout in a note. The words in brackets are those of [`Stance::with_word`].
pub const CARD: Card = Card::new(
    "truth",
    &[
        ("true", "True", "success"),
        ("yes", "True", "success"),
        ("false", "False", "danger"),
        ("no", "False", "danger"),
        ("partly", "Partly true", "warning"),
        ("partial", "Partly true", "warning"),
        ("partly true", "Partly true", "warning"),
        ("open", "Open", "muted"),
        ("unknown", "Open", "muted"),
        ("unsettled", "Open", "muted"),
    ],
)
.unwritten("true")
.flag("secret", "secret", false)
.rows(CLAIM_ROWS);

const CLAIM_ROWS: Rows = &[
    ("told_by", "lie", TOLD_LIE),
    ("told_by", "lies", TOLD_LIE),
    ("told_by", "lying", TOLD_LIE),
    ("told_by", "deceives", TOLD_MISLEADING),
    ("told_by", "to deceive", TOLD_MISLEADING),
    ("told_by", "misleads", TOLD_MISLEADING),
    ("told_by", "", TOLD),
    ("believed_by", "", BELIEVED),
    ("doubted_by", "", DOUBTED),
    ("known_false_by", "", KNOWN_FALSE),
];

/// What a `[!truth]` says is known, not just believed.
pub const TRUTH_ROWS: Rows = &[
    ("told_by", "lie", TOLD_LIE),
    ("told_by", "deceives", TOLD_MISLEADING),
    ("told_by", "to deceive", TOLD_MISLEADING),
    ("told_by", "misleads", TOLD_MISLEADING),
    ("told_by", "", TOLD),
    ("believed_by", "", KNOWN),
    ("doubted_by", "", DOUBTED),
    ("known_false_by", "", KNOWN_FALSE),
];

/// Which row of a claim somebody goes in, and its place among them.
pub fn row_of(c: &Claim, s: Stance, mixed: bool) -> (usize, &'static str) {
    let words = match (s.tells, s.belief) {
        _ if mixed => CONFLICTING,
        (true, Belief::KnowsFalse) => TOLD_LIE,
        (true, Belief::Doubts) => TOLD_DOUBTING,
        (true, _) if s.deceive => TOLD_MISLEADING,
        (true, _) => TOLD,
        (_, Belief::Believes) if c.form == Form::Truth => KNOWN,
        (_, Belief::Believes) => BELIEVED,
        (_, Belief::Doubts) => DOUBTED,
        (_, Belief::KnowsFalse) => KNOWN_FALSE,
        (_, Belief::Unaware) => UNAWARE,
    };
    (
        ORDER.iter().position(|o| *o == words).unwrap_or(ORDER.len()),
        words,
    )
}

fn small(t: impl Into<String>) -> Node {
    text(t).small()
}

/// A round dot; a ring for `muted`, which is what is left open.
fn dot(colour: &str) -> Node {
    let d = space().width(8.).height(8.).prop("rounded", 4);
    match colour {
        "muted" => d.prop("border", "muted"),
        _ => d.background(colour),
    }
}

/// Words after a dot of this colour, or by themselves.
pub fn marked(said: Node, colour: Option<&str>) -> Node {
    match colour {
        Some(c) => row([dot(c), said]).gap(6.).align("center"),
        None => said,
    }
}

/// A claim's truth, and whether it is secret.
pub fn truth(c: &Claim, secret: bool) -> Node {
    let (word, colour) = match c.truth {
        Truth::True => ("True", "success"),
        Truth::False => ("False", "danger"),
        Truth::Partly => ("Partly true", "warning"),
        Truth::Open => ("Open", "muted"),
    };
    let secret = if secret && c.secret() { ", secret" } else { "" };
    marked(small(format!("{word}{secret}")).muted(), Some(colour))
}

/// The dot of what somebody holds: red for a lie, amber for a false belief, and none for the rest.
pub fn wrong(case: Case, mixed: bool) -> Option<&'static str> {
    match case {
        _ if mixed => Some("danger"),
        Case::Lie | Case::AccidentalTruth | Case::DeceptiveTruth => Some("danger"),
        Case::FalseBelief => Some("warning"),
        _ => None,
    }
}

/// What somebody holds, in the words given: quiet, unless it is wrong or a lie.
pub fn stance(said: Node, case: Case, mixed: bool) -> Node {
    let wrong = wrong(case, mixed);
    let said = said.when(wrong.is_none(), Node::muted);
    marked(said, wrong)
}
