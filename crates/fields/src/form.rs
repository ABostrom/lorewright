//! Which fields a note has, how each is edited, and whether what was typed fits.

use lorewright_core::fm::list_items;
use lorewright_core::note::Note;
use lorewright_core::types::{Field, Schema};
use lorewright_core::vault::{Target, Vault};

/// How a field is edited, from its type in the trait's schema.
#[derive(Clone, PartialEq, Debug)]
pub enum Control {
    /// One of a fixed set of values: a dropdown.
    Choice(Vec<String>),
    /// A link to one note of these kinds (any kind when empty): a note picker.
    Link(Vec<String>),
    /// Links to several notes.
    Links(Vec<String>),
    /// Several words or phrases.
    List,
    Number,
    Date,
    Text,
}

impl Control {
    pub fn of(def: Option<&Field>, raw: Option<&str>) -> Control {
        let c = Self::by_type(def, raw);
        // A text field that holds links (`house: "[[House Marlow]]"`) is edited as links.
        let links = raw.map(lorewright_core::note::links).unwrap_or_default();
        match c {
            Control::Text if links.len() == 1 => Control::Link(Vec::new()),
            Control::Text | Control::List if !links.is_empty() => Control::Links(Vec::new()),
            c => c,
        }
    }

    fn by_type(def: Option<&Field>, raw: Option<&str>) -> Control {
        let Some(f) = def else {
            // Not in any trait: go by what is written.
            return match raw {
                Some(r)
                    if list_items(r).len() > 1
                        || r.trim_start().starts_with('[') && !r.trim_start().starts_with("[[") =>
                {
                    Control::List
                }
                _ => Control::Text,
            };
        };
        let kind = f.kind.as_str();
        if !f.values.is_empty() && !kind.starts_with("list") {
            return Control::Choice(f.values.clone());
        }
        match kind {
            "link" => Control::Link(f.to.clone()),
            k if k.starts_with("list") && k.contains("link") => Control::Links(f.to.clone()),
            k if k.starts_with("list") => Control::List,
            "number" | "int" | "integer" | "float" => Control::Number,
            "date" => Control::Date,
            _ => Control::Text,
        }
    }

    /// Why `text` can't be this field's value, if it can't.
    pub fn refuses(&self, field: &str, text: &str) -> Option<String> {
        match self {
            _ if text.is_empty() => None,
            Control::Number if text.parse::<f64>().is_err() => Some(format!("{field} is a number")),
            Control::Date if !is_date(text) => Some(format!("{field} is a date: YYYY-MM-DD")),
            _ => None,
        }
    }
}

/// One line of the form.
#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    pub field: String,
    /// The value as written; None for a field still to fill.
    pub raw: Option<String>,
    pub control: Control,
}

impl Row {
    /// The one called `field`, whether or not the note has it.
    pub fn of(note: &Note, schema: Option<&Schema>, field: &str) -> Row {
        let raw = note.field(field).map(str::to_string);
        let def = schema.and_then(|s| s.field_or_common(&note.traits, field));
        Row {
            field: field.to_string(),
            control: Control::of(def, raw.as_deref()),
            raw,
        }
    }

    pub fn items(&self) -> Vec<String> {
        self.raw.as_deref().map(list_items).unwrap_or_default()
    }

    /// The value of a field that has one, without quotes.
    pub fn text(&self) -> String {
        self.raw.as_deref().map(scalar_text).unwrap_or_default()
    }
}

/// The note's fields in its order, then its traits' fields it doesn't have yet.
pub fn rows(note: &Note, schema: Option<&Schema>) -> (Vec<Row>, Vec<Row>) {
    let has = note
        .meta
        .iter()
        .filter(|(k, _)| k != "components")
        .map(|(k, _)| Row::of(note, schema, k))
        .collect();
    let mut empty: Vec<Row> = Vec::new();
    for t in note
        .traits
        .iter()
        .filter_map(|c| schema.and_then(|s| s.traits.get(c)))
    {
        for (k, f) in &t.fields {
            if !note.meta.iter().any(|(m, _)| m == k) && !empty.iter().any(|e| e.field == *k) {
                empty.push(Row {
                    field: k.clone(),
                    raw: None,
                    control: Control::of(Some(f), None),
                });
            }
        }
    }
    (has, empty)
}

/// The traits the note doesn't have, each with its first few fields.
pub fn traits_to_add(note: &Note, schema: Option<&Schema>) -> Vec<(String, String)> {
    schema
        .iter()
        .flat_map(|s| s.traits.values())
        .filter(|t| !note.traits.contains(&t.name))
        .map(|t| {
            let fields: Vec<&str> = t.fields.keys().map(String::as_str).take(4).collect();
            (t.name.clone(), fields.join(", "))
        })
        .collect()
}

/// The title of the note picker for a link field.
pub fn pick_title(field: &str, kinds: &[String]) -> String {
    if kinds.is_empty() {
        format!("Choose a note for {field}")
    } else {
        format!("Choose a {} for {field}", kinds.join(" or "))
    }
}

/// `2026-12-19`: a real calendar day.
fn is_date(s: &str) -> bool {
    let p: Vec<&str> = s.split('-').collect();
    let [y, m, d] = p.as_slice() else { return false };
    let (Ok(y), Ok(m), Ok(d)) = (y.parse::<i32>(), m.parse::<u32>(), d.parse::<u32>()) else {
        return false;
    };
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => return false,
    };
    p[0].len() == 4 && (1..=days).contains(&d)
}

/// A scalar field's value as typed: no quotes.
pub(crate) fn scalar_text(raw: &str) -> String {
    list_items(raw).into_iter().next().unwrap_or_default()
}

/// A link item's note name: `[[Vellow|the city]]` -> `Vellow`.
pub fn link_name(item: &str) -> String {
    let t = item.trim().trim_matches(|c| c == '"' || c == '\'');
    let inner = t.trim_start_matches("[[").trim_end_matches("]]");
    inner.split(['|', '#']).next().unwrap_or(inner).trim().to_string()
}

/// The path of the note a link item is to; the name in it when that isn't written yet.
pub fn link_path(vault: &Vault, item: &str) -> String {
    let name = link_name(item);
    match vault.resolve(&name) {
        Some(Target::Note(i)) => vault.notes[i].rel.clone(),
        _ => name,
    }
}

/// How a link names the note at `rel`: by its name, or by its path when another note has that name.
pub fn name_in_link(vault: &Vault, rel: &str) -> String {
    let path = rel.strip_suffix(".md").unwrap_or(rel);
    let name = path.rsplit('/').next().unwrap_or(path);
    // Which of two notes a bare name finds depends on the order the disk lists them in.
    let same = vault.notes.iter().filter(|n| n.stem.eq_ignore_ascii_case(name));
    match same.count() {
        0 | 1 => name.into(),
        _ => path.into(),
    }
}

/// What a link item shows: `[[Vellow|the city]]` -> `the city`.
pub fn link_shown(item: &str) -> String {
    match item.split_once('|') {
        Some((_, s)) => s.trim_end_matches("]]").trim().to_string(),
        None => link_name(item),
    }
}

#[cfg(test)]
mod tests {
    use super::{Control, is_date, link_name, link_shown};
    use lorewright_core::types::Schema;

    #[test]
    fn dates_are_real_days() {
        assert!(is_date("2026-12-19"));
        assert!(is_date("2024-02-29"));
        assert!(!is_date("2026-02-29"));
        assert!(!is_date("2026-13-01"));
        assert!(!is_date("19 Dec"));
    }

    #[test]
    fn fields_get_the_control_their_type_calls_for() {
        let s = Schema::from_texts([r#"
name = "character"
[fields]
race = { type = "link", to = ["race"] }
affiliation = { type = "list<link>", to = ["faction", "house"] }
importance = { type = "enum", values = ["minor", "major"] }
role = { type = "list<text>" }
age = { type = "number" }
born = { type = "date" }
house = { type = "text" }
"#])
        .unwrap();
        let c = vec!["character".to_string()];
        let of = |k: &str, raw: Option<&str>| Control::of(s.field(&c, k), raw);
        assert_eq!(of("race", None), Control::Link(vec!["race".into()]));
        assert_eq!(
            of("affiliation", None),
            Control::Links(vec!["faction".into(), "house".into()])
        );
        assert_eq!(
            of("importance", None),
            Control::Choice(vec!["minor".into(), "major".into()])
        );
        assert_eq!(of("role", None), Control::List);
        assert_eq!(of("age", None), Control::Number);
        assert_eq!(of("born", None), Control::Date);
        assert_eq!(of("house", Some("Marlow")), Control::Text);
        // A text field holding a link is edited as one.
        assert_eq!(of("house", Some("\"[[House Marlow]]\"")), Control::Link(vec![]));
        assert_eq!(link_name("\"[[Vellow|the city]]\""), "Vellow");
        assert_eq!(link_shown("[[Vellow|the city]]"), "the city");
        assert_eq!(link_shown("[[Vellow]]"), "Vellow");
    }
}
