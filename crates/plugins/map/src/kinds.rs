//! What the key tells apart: the kinds of place, each with its colour.

/// In the key's order: the trait, and what it says. A place whose note has none of these traits is
/// `other`, and one with no note yet is `unwritten`.
pub const KINDS: &[(&str, &str)] = &[
    ("settlement", "Settlements"),
    ("landmark", "Landmarks"),
    ("region", "Regions"),
    ("continent", "Continents"),
    ("feature", "Forests, deserts…"),
    ("range", "Mountains"),
    ("waterway", "Rivers and seas"),
    ("other", "Other"),
    ("unwritten", "No note yet"),
];

/// The kind of a note with these traits.
pub fn of(traits: &[String]) -> &'static str {
    traits
        .iter()
        .find_map(|t| KINDS.iter().find(|(k, _)| k == t).map(|(k, _)| *k))
        .unwrap_or("other")
}
