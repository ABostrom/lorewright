//! The notes and traits the agent skill's examples name: an invented world, or for a vault with other
//! kinds of note, that vault's own.

use std::collections::BTreeMap;

use lorewright_core::{Schema, Vault};

/// What stands in the skill's text for each `@name@`. A line with a name that isn't here is left out.
#[derive(Default)]
pub struct Words(BTreeMap<&'static str, String>);

/// The examples of a made-up world. `about` and `under` are the vault's either way.
const WORLD: &[(&str, &str)] = &[
    ("about", "people, places, factions, events, links, maps, timeline"),
    ("under", " under docs/"),
    ("folder", " under `docs/`"),
    ("holding", "the folder holding `docs/` and `.types/`"),
    (
        "pair",
        " (a settlement's `province` and its region's `settlements`)",
    ),
    ("kind", "settlement"),
    ("other", "character"),
    ("extra", "region"),
    ("note", "Millford"),
    ("named", "\"Greyvale\""),
    ("heading", "History"),
    ("new", "Ashford"),
    ("renamed", "\"Ash Ford\""),
    ("newother", "\"Mira Vey\""),
    ("from", "Millford"),
    ("plain", "Ashwick"),
    ("link", "province"),
    ("target", "Greyvale"),
    ("targetarg", "Greyvale"),
    ("targetkind", "region"),
    ("inverse", "settlements"),
    ("select", "size,controlled_by"),
    ("fields", "province,size"),
    ("set", "size"),
    ("value", "village"),
    ("tags", "river market"),
    ("bulk", "status draft"),
    ("bulkwhere", "settlement && status == stub"),
    ("only", "Places"),
    ("in", ",\"in\":\"Places\""),
    (
        "query",
        "settlement && province == [[Greyvale]] && status != canon",
    ),
    ("atleast", " (`size >= town`)"),
];

impl Words {
    pub fn world() -> Self {
        Words(WORLD.iter().map(|(k, v)| (*k, v.to_string())).collect())
    }

    /// The words for a vault. One with settlements and characters keeps the made-up world's: they
    /// show more than a real vault's first notes would.
    pub fn of(vault: &Vault, schema: &Schema) -> Self {
        let flat = vault.docs == vault.root;
        let mut w = Words::world();
        if flat {
            w.put("under", "");
            w.put("folder", "");
            w.put("holding", "the folder holding the notes and `.types/`");
        }
        let count = |t: &str| vault.notes.iter().filter(|n| n.is_a(t)).count();
        let mut kinds: Vec<(&str, usize)> = schema.traits.keys().map(|t| (t.as_str(), count(t))).collect();
        kinds.sort_by_key(|(t, n)| (std::cmp::Reverse(*n), *t));
        let has = |t: &str| schema.traits.contains_key(t);
        if kinds.is_empty() || (has("settlement") && has("character")) {
            return w;
        }

        let places = [
            w.0["under"].clone(),
            w.0["folder"].clone(),
            w.0["holding"].clone(),
        ];
        w.0.clear();
        for (k, v) in ["under", "folder", "holding"].into_iter().zip(places) {
            w.put(k, v);
        }
        let kind = kinds[0].0;
        let all: Vec<&str> = kinds.iter().take(6).map(|(t, _)| *t).collect();
        w.put("about", format!("{}, and the links between them", all.join(", ")));
        w.put("kind", kind);
        w.put("pair", "");
        w.put("atleast", "");
        w.put("tags", "first second");
        w.put("new", "\"A new note\"");
        w.put("renamed", "\"A better name\"");
        w.put("plain", "Another note");
        w.put("in", "");
        w.put("query", kind);
        if let Some((other, _)) = kinds.get(1) {
            w.put("other", *other);
            w.put("extra", *other);
            w.put("newother", "\"One more\"");
        } else {
            w.put("other", kind);
        }

        let mut notes: Vec<_> = vault.notes.iter().filter(|n| n.is_a(kind)).collect();
        // One that has something to show: the most headings.
        notes.sort_by_key(|n| std::cmp::Reverse(lorewright_core::ops::headings(&n.body).len()));
        if let Some(n) = notes.first() {
            w.put("note", arg(&n.stem));
            w.put("named", format!("\"{}\"", n.stem));
            w.put("from", arg(&n.stem));
            let heads = lorewright_core::ops::headings(&n.body);
            if let Some(h) = heads.iter().find(|h| h.0 > 1) {
                w.put("heading", arg(&h.1));
            }
            if let Some((folder, _)) = n.rel.split_once('/') {
                w.put("only", arg(folder));
                w.put("in", format!(",\"in\":\"{folder}\""));
            }
        }

        let t = &schema.traits[kind];
        let mut shown: Vec<&str> = Vec::new();
        for (name, rel) in &t.relations {
            let Some((there, inverse)) = rel.inverse.split_once('.') else {
                continue;
            };
            shown.push(name);
            let Some(to) = vault.notes.iter().find(|n| n.is_a(there)) else {
                continue;
            };
            w.put("link", name);
            w.put("target", &to.stem);
            w.put("targetarg", arg(&to.stem));
            w.put("targetkind", there);
            w.put("inverse", inverse);
            w.put(
                "pair",
                format!(" (a {kind}'s `{name}` and the {there}'s `{inverse}`)"),
            );
            w.put("query", format!("{kind} && {name} == [[{}]]", to.stem));
            break;
        }
        let fields = t.fields.iter().chain(&schema.common);
        if let Some((name, f)) = fields.clone().find(|(_, f)| f.values.len() > 1) {
            shown.push(name);
            w.put("set", name);
            w.put("value", &f.values[0]);
            w.put("bulk", format!("{name} {}", arg(&f.values[1])));
            w.put("bulkwhere", format!("{kind} && {name} == {}", f.values[0]));
            w.put("atleast", format!(" (`{name} >= {}`)", f.values[1]));
        }
        shown.extend(fields.map(|(k, _)| k.as_str()));
        shown.dedup();
        shown.truncate(2);
        if !shown.is_empty() {
            w.put("select", shown.join(","));
            w.put("fields", shown.join(","));
        }
        w
    }

    fn put(&mut self, key: &'static str, value: impl Into<String>) {
        self.0.insert(key, value.into());
    }

    /// `text` with the words in it, less the lines that need one there isn't.
    pub fn fill(&self, text: &str) -> String {
        let mut out = String::new();
        'lines: for line in text.split_inclusive('\n') {
            let mut parts = line.split('@');
            let mut done = parts.next().unwrap_or_default().to_string();
            while let (Some(key), Some(rest)) = (parts.next(), parts.next()) {
                let Some(word) = self.0.get(key) else {
                    continue 'lines;
                };
                done.push_str(word);
                done.push_str(rest);
            }
            out.push_str(&done);
        }
        out
    }
}

/// A name as typed on the command line.
fn arg(name: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "-_.".contains(c);
    if name.chars().all(plain) {
        name.to_string()
    } else {
        format!("\"{name}\"")
    }
}
