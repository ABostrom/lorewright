//! A note as one holder would read it: claims they hold shown as plain text, claims they've never
//! heard and secrets they don't know left out, and accounts they believe told their way (field
//! overrides and retold sections).

use lorewright_core::vault::{Target, Vault};
use lorewright_core::visibility::{self, Trust};

use crate::model::{Belief, Claim, Form, Holder, Knowledge, Stance, linked_items};

/// Keys on an account that say who tells it, rather than which fields it changes.
pub(crate) const ACCOUNT_KEYS: &[&str] = &[
    "truth",
    "told_by",
    "believed_by",
    "doubted_by",
    "known_false_by",
    "retells",
    "secret",
    "about",
    "components",
    "status",
    "created",
    "updated",
    "aliases",
    "tags",
    "title",
];

/// Does a stance mean the holder takes the claim as so?
pub fn holds(s: Stance) -> bool {
    match s.belief {
        Belief::Believes => true,
        Belief::Unaware => s.tells && !s.deceive,
        Belief::Doubts | Belief::KnowsFalse => false,
    }
}

/// Account notes about a note: `about: "[[Note]]"`.
fn account_notes(v: &Vault, k: &Knowledge, n: usize) -> Vec<usize> {
    (0..k.claims.len())
        .filter(|&c| {
            let cl = &k.claims[c];
            cl.form == Form::Note
                && v.notes[cl.note].traits.iter().any(|x| x == "account")
                && cl
                    .field("about")
                    .map(linked_items)
                    .unwrap_or_default()
                    .iter()
                    .any(|(t, _)| matches!(v.resolve(crate::model::split_target(t).0), Some(Target::Note(i)) if i == n))
        })
        .collect()
}

/// A body cut into a preamble and `#` sections: (heading line or empty, heading text, lines).
fn sections(body: &str) -> Vec<(String, String, Vec<String>)> {
    let mut out = vec![(String::new(), String::new(), Vec::new())];
    let mut heads = lorewright_core::note::headings(body).into_iter().peekable();
    let mut below = 0;
    for (k, l) in body.lines().enumerate() {
        if let Some(h) = heads.next_if(|h| h.line <= k) {
            below = h.line + h.lines;
            let own: Vec<&str> = body.lines().skip(h.line).take(h.lines).collect();
            out.push((own.join("\n"), h.title(), Vec::new()));
        }
        if k >= below
            && let Some(s) = out.last_mut()
        {
            s.2.push(l.to_string());
        }
    }
    out
}

/// A note as somebody would read it.
pub struct Telling {
    /// The fields, as the note writes them.
    pub fields: Vec<(String, String)>,
    pub body: String,
}

pub fn telling(v: &Vault, k: &Knowledge, h: &Holder, n: usize) -> Telling {
    let note = &v.notes[n];
    let mut fields: Vec<(String, String)> = note.meta.clone();
    // (section title, retold text)
    let mut retold: Vec<(String, String)> = Vec::new();

    let believed = |ci: usize| holds(k.stance_of(v, h, ci).0);
    let apply = |c: &Claim, fields: &mut Vec<(String, String)>| {
        for (key, val) in &c.fields {
            if ACCOUNT_KEYS.contains(&key.as_str()) {
                continue;
            }
            match fields.iter_mut().find(|(k2, _)| k2 == key) {
                Some(slot) => slot.1 = val.clone(),
                None => fields.push((key.clone(), val.clone())),
            }
        }
    };

    // Account notes believed: their fields, and their sections retold.
    for ci in account_notes(v, k, n) {
        if !believed(ci) {
            continue;
        }
        apply(&k.claims[ci], &mut fields);
        for (_, title, lines) in sections(&v.notes[k.claims[ci].note].body) {
            if !title.is_empty() {
                retold.push((title, lines.join("\n").trim().to_string()));
            }
        }
    }

    // Callouts in the note: kept as plain text, dropped, or moved into the section they retell.
    let lines: Vec<&str> = note.body.lines().collect();
    let mut keep: Vec<Option<String>> = lines.iter().map(|l| Some(l.to_string())).collect();
    // What only the GM reads (a "Behind the screen" section) goes, but for a claim they hold in it.
    for h in visibility::hidden(&note.body) {
        for i in h.lines {
            if let Some(slot) = keep.get_mut(i).filter(|_| h.from >= Trust::Shared) {
                *slot = None;
            }
        }
    }
    for ci in k.on(n) {
        let c = &k.claims[ci];
        if c.form == Form::Note {
            continue;
        }
        let s = k.stance_of(v, h, ci).0;
        for slot in keep.iter_mut().take(c.end).skip(c.line) {
            *slot = None;
        }
        let text = if c.text.is_empty() {
            c.title.clone()
        } else {
            c.text.clone()
        };
        let shown = if holds(s) {
            if c.form == Form::Account {
                apply(c, &mut fields);
                if let Some(sec) = c.field("retells") {
                    retold.push((sec.trim().to_string(), text));
                    continue;
                }
            }
            Some(text)
        } else if s.belief == Belief::Doubts {
            Some(format!("*Doubted:* {text}"))
        } else {
            None
        };
        if let Some(t) = shown {
            keep[c.line] = Some(t);
        }
    }
    let body: Vec<String> = keep.into_iter().flatten().collect();
    let mut out_sections = sections(&body.join("\n"));
    for (title, text) in retold {
        match out_sections.iter_mut().find(|s| s.1.eq_ignore_ascii_case(&title)) {
            Some(s) => s.2 = vec![String::new(), text, String::new()],
            None => out_sections.push((
                format!("## {title}"),
                title,
                vec![String::new(), text, String::new()],
            )),
        }
    }

    let mut out = String::new();
    for (head, _, lines) in out_sections {
        if !head.is_empty() {
            out.push_str(&head);
            out.push('\n');
        }
        // Squeeze runs of blank lines left where callouts were taken out.
        let mut blank = false;
        for l in lines {
            let b = l.trim().is_empty();
            if b && blank {
                continue;
            }
            blank = b;
            out.push_str(&l);
            out.push('\n');
        }
    }
    Telling { fields, body: out }
}

/// [`telling`] as the note's text would be.
pub fn view_as(v: &Vault, k: &Knowledge, h: &Holder, n: usize) -> String {
    let Telling { fields, body } = telling(v, k, h, n);
    let mut out = String::new();
    if !fields.is_empty() {
        out.push_str("---\n");
        for (key, val) in &fields {
            if val.contains('\n') {
                out.push_str(&format!("{key}:{val}\n"));
            } else {
                out.push_str(&format!("{key}: {val}\n"));
            }
        }
        out.push_str("---\n");
    }
    out.push_str(&body);
    out
}
