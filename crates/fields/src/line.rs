//! A field in one line: in a cell, or on a card.

use lorewright_core::browse;
use lorewright_core::fm::list_items;
use lorewright_core::note::Note;
use lorewright_core::ops::Ops;
use lorewright_core::types::Schema;
use lorewright_core::vault::{Target, Vault};
use lorewright_panel::{Node, badge, input, option, row, text};
use lorewright_parts::title_case;

use crate::form::{Control, Row, link_name, link_shown, name_in_link, scalar_text};

/// Most suggestions shown at once.
const MOST: usize = 8;
/// What a suggestion that makes a note begins with, and so what [`read`] is given when it is taken.
const MAKE: &str = "+ ";

/// How `field` is edited in all of these notes alike. One of plain text that mostly holds links is
/// links, for the notes that have nothing in it too.
pub fn control_of(vault: &Vault, schema: Option<&Schema>, notes: &[usize], field: &str) -> Control {
    let (mut links, mut said) = (0, 0);
    let mut first = None;
    let mut control = Control::Text;
    for (nth, &i) in notes.iter().enumerate() {
        let n = &vault.notes[i];
        let def = schema.and_then(|s| s.field_or_common(&n.traits, field));
        let raw = n.field(field).filter(|r| !list_items(r).is_empty());
        if nth == 0 || def.is_some() && control == Control::Text {
            control = Control::of(def, None);
        }
        let Some(raw) = raw else { continue };
        said += 1;
        let now = Control::of(def, Some(raw));
        if matches!(now, Control::Link(_) | Control::Links(_)) {
            links += 1;
        }
        let wider = matches!(now, Control::Links(_) | Control::List);
        if first.is_none() || wider {
            first = Some(now);
        }
    }
    match control {
        Control::Text if links * 2 > said => first.unwrap_or(Control::Text),
        Control::Text if matches!(first, Some(Control::List)) => Control::List,
        c => c,
    }
}

/// A field's value as the text one edits: a link by its note's name, a list with commas between.
pub fn typed(control: &Control, raw: Option<&str>) -> String {
    let Some(raw) = raw else { return String::new() };
    match control {
        Control::Link(_) => list_items(raw).first().map(|l| link_name(l)).unwrap_or_default(),
        Control::Links(_) => join(list_items(raw).iter().map(|l| link_name(l))),
        Control::List => join(list_items(raw)),
        _ => scalar_text(raw),
    }
}

/// Items in one line, those with a comma of their own in quotes.
fn join(items: impl IntoIterator<Item = String>) -> String {
    let quoted = items.into_iter().map(|i| match i.contains(',') {
        true => format!("\"{i}\""),
        false => i,
    });
    quoted.collect::<Vec<_>>().join(", ")
}

/// The items of [`join`] again: cut at the commas that are in no quotes and no link.
fn split(line: &str) -> Vec<String> {
    let (mut out, mut item, mut quoted, mut deep) = (Vec::new(), String::new(), false, 0);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            '[' => deep += 1,
            ']' => deep -= 1,
            ',' if !quoted && deep <= 0 => {
                out.push(std::mem::take(&mut item));
                continue;
            }
            _ => {}
        }
        if c != '"' {
            item.push(c);
        }
    }
    out.push(item);
    out.retain(|i| !i.trim().is_empty());
    out.iter().map(|i| i.trim().to_string()).collect()
}

/// What was typed, read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    /// The values to write; none empties the field.
    pub values: Vec<String>,
    /// Notes to make first, which the values link to.
    pub make: Vec<String>,
}

/// Turn what was typed into values that fit, or say why it can't be one.
pub fn read(control: &Control, field: &str, said: &str, vault: &Vault) -> Result<Said, String> {
    let said = said.trim();
    let mut make = Vec::new();
    let label = browse::label(field);
    if said.is_empty() {
        return Ok(Said::default());
    }
    if let Some(why) = control.refuses(&label, said) {
        return Err(why);
    }
    let mut link = |item: &str| {
        let (new, name) = match item.strip_prefix(MAKE) {
            Some(name) => (true, name.trim().to_string()),
            None => (false, link_name(item)),
        };
        match vault.resolve(&name) {
            Some(Target::Note(i)) => Ok(format!("[[{}]]", name_in_link(vault, &vault.notes[i].rel))),
            _ if new => {
                make.push(name.clone());
                Ok(format!("[[{name}]]"))
            }
            _ => Err(format!(
                "there is no note called “{name}” yet: write “+ {name}” to make one"
            )),
        }
    };
    let values = match control {
        Control::Choice(values) => {
            let found = values.iter().find(|v| v.eq_ignore_ascii_case(said));
            let found = found.ok_or_else(|| format!("{label} is one of: {}", values.join(", ")))?;
            vec![found.clone()]
        }
        Control::Link(_) => vec![link(said)?],
        Control::Links(_) => split(said).iter().map(|i| link(i)).collect::<Result<_, _>>()?,
        Control::List => split(said),
        Control::Number | Control::Date | Control::Text => vec![said.to_string()],
    };
    Ok(Said { values, make })
}

/// Make the notes a new link names ([`Said::make`]), if nothing in this change has yet.
pub fn make_notes(ops: &mut Ops, control: &Control, names: &[String], near: &str) -> Result<(), String> {
    let kinds = match control {
        Control::Link(k) | Control::Links(k) => k.as_slice(),
        _ => &[],
    };
    // Of several kinds it could be, which isn't known: just a note, then.
    let kinds = if kinds.len() == 1 { kinds } else { &[] };
    for name in names {
        if ops.resolve(name).is_err() {
            ops.create_from(kinds, name, "", vec![], Some(near))?;
        }
    }
    Ok(())
}

/// The box a field is typed in: what fits is offered under it as one types, and a new note where none
/// has the name. It answers with `Changed`, and `done` once it is Enter or left.
///
/// `now` is what is in it, and `was` what the field had when it was opened.
pub fn editor(
    key: impl Into<String>,
    control: &Control,
    now: &str,
    was: &str,
    vault: &Vault,
    problem: Option<&str>,
) -> Node {
    let hint = match control {
        Control::Number => "A number",
        Control::Date => "YYYY-MM-DD",
        Control::Links(_) | Control::List => "Commas between",
        _ => "",
    };
    input(key, now)
        .prop("live", true)
        .prop("style", "plain")
        .prop("placeholder", hint)
        .maybe("error", problem.map(str::to_string))
        .small()
        .children(offers(control, now, was, vault))
}

fn offers(control: &Control, now: &str, was: &str, vault: &Vault) -> Vec<Node> {
    // Just opened: everything there is, with what it has now first, which is what Enter leaves.
    let untouched = now == was;
    let mut out = Vec::new();
    // Enter takes the first, and on an empty box that should leave it empty.
    if now.trim().is_empty() && matches!(control, Control::Choice(_) | Control::Link(_)) {
        out.push(option("", "Nothing"));
    }
    match control {
        Control::Choice(values) => {
            let mut fits: Vec<&String> = (values.iter())
                .filter(|v| untouched || fit(v, now).is_some())
                .collect();
            fits.sort_by_key(|v| match untouched {
                true => u8::from(!v.eq_ignore_ascii_case(now)),
                false => fit(v, now).unwrap_or(9),
            });
            out.extend(fits.into_iter().map(|v| option(v, v)));
        }
        Control::Link(kinds) => out.extend(notes(kinds, "", now, vault)),
        Control::Links(kinds) => {
            // The one being typed, after what stands already.
            let at = now.rfind(',').map_or(0, |i| i + 1);
            let last = now[at..].trim();
            let before = match now[..at].trim() {
                "" => String::new(),
                b => format!("{b} "),
            };
            // With nothing begun, Enter is done.
            if !last.is_empty() && !untouched {
                out.extend(notes(kinds, &before, last, vault));
            }
        }
        _ => {}
    }
    out
}

/// How well a name fits what is typed: the start of it, of a word in it, or somewhere in it.
fn fit(name: &str, typed: &str) -> Option<u8> {
    let (name, typed) = (name.to_lowercase(), typed.trim().to_lowercase());
    let at = name.find(&typed)?;
    Some(match at {
        _ if name == typed => 0,
        0 => 1,
        _ if name[..at].ends_with([' ', '-', '_', '\'']) => 2,
        _ => 3,
    })
}

fn notes(kinds: &[String], before: &str, now: &str, vault: &Vault) -> Vec<Node> {
    let of_kind = |n: &Note| kinds.is_empty() || kinds.iter().any(|k| n.is_a(k));
    let mut found: Vec<(u8, &Note)> = (vault.notes.iter())
        .filter(|n| of_kind(n))
        .filter_map(|n| Some((fit(&n.stem, now)?, n)))
        .collect();
    found.sort_by(|(a, n), (b, m)| (a, n.stem.to_lowercase()).cmp(&(b, m.stem.to_lowercase())));
    let exact = found.first().is_some_and(|(f, _)| *f == 0);
    let mut out: Vec<Node> = (found.into_iter().take(MOST))
        .map(|(_, n)| {
            let name = name_in_link(vault, &n.rel);
            let kind = n.traits.first().cloned().unwrap_or_default();
            option(format!("{before}{name}"), &n.stem).prop("about", kind.replace('_', " "))
        })
        .collect();
    let new = now.trim().trim_start_matches(MAKE);
    let free = !new.is_empty() && !exact && vault.resolve(new).is_none();
    if free && lorewright_core::vault::name_problem(new).is_none() {
        let what = match kinds {
            [one] => one.replace('_', " "),
            _ => "note".into(),
        };
        out.push(option(
            format!("{before}{MAKE}{new}"),
            format!("+ Make “{new}” a new {what}"),
        ));
    }
    out
}

/// Words that say how things stand, whatever the vault is about, and the colour each group wears.
/// One wants green for done and red for dead, wherever they come in the list.
const STANDING: &[(&str, &[&str])] = &[
    (
        "#4FA35B",
        &[
            "done",
            "canon",
            "final",
            "settled",
            "finished",
            "complete",
            "completed",
            "active",
            "alive",
            "living",
            "calm",
            "friendly",
            "safe",
            "allied",
        ],
    ),
    (
        "#CF9A32",
        &[
            "high", "draft", "doing", "waiting", "review", "paused", "missing", "shifting", "wary", "tense",
            "wounded",
        ],
    ),
    (
        "#D35B4B",
        &[
            "urgent",
            "dead",
            "deceased",
            "destroyed",
            "hostile",
            "blocked",
            "failed",
            "rejected",
            "broken",
            "lost",
        ],
    ),
    (
        "muted",
        &[
            "normal", "low", "stub", "idea", "unknown", "none", "neutral", "other",
        ],
    ),
];

/// The colours any other value wears, in the order of its set, so that neighbours are told apart on
/// dark and on light. None says good or bad.
const COLOURS: &[&str] = &["#5B8DEF", "#B073D6", "#3F9FB3", "#D0708C", "#8A9A4E"];

/// The colour of one of a field's fixed values; the same in every view.
pub fn colour_of(values: &[String], value: &str) -> &'static str {
    let is = |w: &&str| w.eq_ignore_ascii_case(value);
    if let Some((colour, _)) = STANDING.iter().find(|(_, words)| words.iter().any(is)) {
        return colour;
    }
    let at = values.iter().position(|v| v.eq_ignore_ascii_case(value));
    at.map_or("muted", |i| COLOURS[i % COLOURS.len()])
}

/// A field as it looks when nobody is typing in it: one line.
pub fn shown(control: &Control, field: &Row) -> Node {
    let items = field.items();
    if items.iter().all(|i| i.is_empty()) {
        return text("");
    }
    match control {
        Control::Choice(values) => {
            let v = field.text();
            // On the left of its cell, as wide as its word.
            row([badge(title_case(&v.replace('_', " "))).colour(colour_of(values, &v))])
        }
        Control::Link(_) | Control::Links(_) => {
            let names: Vec<String> = items.iter().map(|i| link_shown(i)).collect();
            let all = items.iter().all(|i| i.contains("[["));
            text(names.join(", ")).when(all, |t| t.colour("link"))
        }
        Control::List => text(
            items
                .iter()
                .map(|i| browse::display(i))
                .collect::<Vec<_>>()
                .join(", "),
        ),
        Control::Number | Control::Date | Control::Text => text(browse::display(&field.text())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_wears_the_colour_it_means() {
        let set = |v: &[&str]| v.iter().map(|v| v.to_string()).collect::<Vec<_>>();
        let status = set(&["stub", "draft", "done"]);
        let life = set(&["Alive", "Dead"]);
        assert_eq!(colour_of(&status, "done"), colour_of(&life, "alive"));
        assert_ne!(colour_of(&status, "done"), colour_of(&life, "Dead"));
        let size = set(&["hamlet", "town", "city"]);
        let worn: Vec<_> = size.iter().map(|v| colour_of(&size, v)).collect();
        assert!(worn.iter().all(|c| COLOURS.contains(c)));
        assert!(worn[0] != worn[1] && worn[1] != worn[2]);
        assert_eq!(colour_of(&size, "nowhere"), "muted");
    }

    fn vault() -> Vault {
        let mut v = Vault::empty();
        let note = |rel: &str, fields: &str| Note::parse(rel.into(), &format!("---\n{fields}\n---\n"));
        v.sync(
            vec![
                note("Factions/The Salters.md", "components: [faction]"),
                note("Factions/Lamplighters.md", "components: [faction]"),
                note("Places/Saltreach.md", "components: [town]"),
                note("Edda.md", "components: [character]\nhome: '[[Saltreach]]'"),
                note("Bram.md", "components: [character]\nhome:"),
            ],
            &[],
        );
        v
    }

    fn values(control: &Control, said: &str) -> Result<Vec<String>, String> {
        read(control, "home_town", said, &vault()).map(|s| s.values)
    }

    #[test]
    fn typing_is_read_by_the_fields_type() {
        let of = |words: &[&str]| -> Vec<String> { words.iter().map(|w| w.to_string()).collect() };
        let ranks = Control::Choice(of(&["Heir", "Head"]));
        assert_eq!(values(&ranks, "head"), Ok(of(&["Head"])));
        assert_eq!(
            values(&ranks, "duke"),
            Err("Home town is one of: Heir, Head".into())
        );
        assert_eq!(values(&ranks, " "), Ok(vec![]));
        let factions = Control::Links(vec!["faction".into()]);
        assert_eq!(
            values(&factions, "the salters, [[Lamplighters|the lamps]]"),
            Ok(of(&["[[The Salters]]", "[[Lamplighters]]"]))
        );
        assert!(
            values(&factions, "Nobody")
                .unwrap_err()
                .contains("no note called “Nobody”")
        );
        let made = read(&factions, "f", "The Salters, + Reeds", &vault()).unwrap();
        assert_eq!(
            (made.values, made.make),
            (of(&["[[The Salters]]", "[[Reeds]]"]), of(&["Reeds"]))
        );
        assert_eq!(
            values(&Control::List, "one, \"two, three\""),
            Ok(of(&["one", "two, three"]))
        );
        assert!(values(&Control::Number, "old").is_err() && values(&Control::Date, "May").is_err());
    }

    #[test]
    fn what_is_typed_starts_as_what_is_there() {
        for (control, raw, line) in [
            (Control::Link(vec![]), "\"[[The Salters|them]]\"", "The Salters"),
            (Control::Links(vec![]), "[\"[[A]]\", \"[[B|b]]\"]", "A, B"),
            (Control::List, "[one, \"two, three\"]", "one, \"two, three\""),
            (Control::Text, "'plain'", "plain"),
        ] {
            assert_eq!(typed(&control, Some(raw)), line);
        }
        assert_eq!(typed(&Control::Text, None), "");
    }

    #[test]
    fn suggestions_fit_and_a_new_note_is_offered() {
        let v = vault();
        let say = |c: &Control, now: &str, was: &str| -> Vec<String> {
            let node = editor("k", c, now, was, &v, None);
            node.children
                .iter()
                .map(|o| o.props.text("value").unwrap().to_string())
                .collect()
        };
        let one = Control::Link(vec!["faction".into()]);
        assert_eq!(say(&one, "salt", ""), ["The Salters", "+ salt"]);
        assert_eq!(say(&one, "The Salters", ""), ["The Salters"]);
        assert_eq!(say(&one, "", "x"), ["", "Lamplighters", "The Salters"]);
        let many = Control::Links(vec!["faction".into()]);
        assert_eq!(
            say(&many, "The Salters, la", ""),
            ["The Salters, Lamplighters", "The Salters, + la"]
        );
        let ranks = Control::Choice(vec!["heir".into(), "head".into()]);
        assert_eq!(say(&ranks, "head", "head"), ["head", "heir"]);
        assert_eq!(say(&ranks, "he", ""), ["heir", "head"]);
    }

    #[test]
    fn a_text_field_that_holds_links_is_links_for_all() {
        let v = vault();
        assert_eq!(control_of(&v, None, &[3, 4], "home"), Control::Link(vec![]));
        assert_eq!(control_of(&v, None, &[4], "home"), Control::Text);
    }
}
