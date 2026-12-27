//! What the screens show: kinds, lists, search and notes, from the copy on the phone.

use std::collections::{BTreeMap, HashMap};

use lorewright_core::note::{self, Note};
use lorewright_core::vault::{Target, Vault};
use lorewright_core::{browse, search};
use lorewright_site::{Resolver, encode, render, to_html};
use serde_json::{Value, json};

use crate::store::{State, Store};

/// Fields that are for the tools rather than the reader.
const UNSHOWN: &[&str] = &[
    "components",
    "publish",
    "hidden_fields",
    "cssclasses",
    "aliases",
    "tags",
];
/// Notes with no kind are listed under this.
const OTHER: &str = "other";
/// Most notes a search shows.
const MOST: usize = 60;

pub(crate) struct Open {
    pub state: State,
    vault: Vault,
    /// Lowercase file name of each picture -> its path.
    pictures: HashMap<String, String>,
}

/// As search compares words: any case, and no apostrophes ("larks rest" finds "Lark's Rest").
fn plain(s: &str) -> String {
    s.to_lowercase().replace(['\'', '’', '‘', 'ʼ'], "")
}

/// The other names a note goes by, leaving out its own name spelled another way.
fn other_names(n: &Note) -> Vec<String> {
    let own = plain(&n.stem);
    aliases(n).into_iter().filter(|a| plain(a) != own).collect()
}

/// A line that matched, as words to read: a frontmatter line gets its field's label, and a link cut
/// off at either end loses what is left of its brackets.
fn shown(line: &str) -> String {
    let line = match line.split_once(": ") {
        Some((key, value))
            if key
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '_' || c == '-') =>
        {
            format!("{}: {}", browse::label(key), note::scalar(value))
        }
        _ => line.to_string(),
    };
    let line = search::readable(&line).replace("[[", "").replace("]]", "");
    note::scalar(&line).to_string()
}

fn aliases(n: &Note) -> Vec<String> {
    n.values("aliases")
        .iter()
        .map(|a| note::scalar(a).to_string())
        .filter(|a| !a.is_empty())
        .collect()
}

fn row(n: &Note) -> Value {
    json!({ "name": n.stem, "kinds": n.traits })
}

struct Links<'a>(&'a Open);

impl Resolver for Links<'_> {
    fn note(&self, target: &str) -> Option<String> {
        self.0.find(target).map(|i| self.0.vault.notes[i].stem.clone())
    }
    fn file(&self, target: &str) -> Option<String> {
        let name = target.rsplit('/').next().unwrap_or(target);
        self.0
            .pictures
            .contains_key(&name.to_lowercase())
            .then(|| format!("picture:{}", encode(name)))
    }
}

impl Open {
    pub fn new(store: &Store, state: State) -> Result<Self, String> {
        let vault = Vault::open(&store.vault()).map_err(|e| format!("Can't open the vault: {e}"))?;
        let pictures = state
            .pictures
            .keys()
            .map(|p| (p.rsplit('/').next().unwrap_or(p).to_lowercase(), p.clone()))
            .collect();
        Ok(Open {
            state,
            vault,
            pictures,
        })
    }

    /// A note by its name, or by another name it goes by.
    fn find(&self, name: &str) -> Option<usize> {
        if let Some(Target::Note(i)) = self.vault.resolve(name) {
            return Some(i);
        }
        let want = name.trim().to_lowercase();
        self.vault
            .notes
            .iter()
            .position(|n| aliases(n).iter().any(|a| a.to_lowercase() == want))
    }

    pub fn picture(&self, name: &str) -> Option<(&str, &str)> {
        let path = self.pictures.get(&name.to_lowercase())?;
        Some((path, self.state.pictures.get(path)?))
    }

    pub fn status(&self) -> Value {
        json!({
            "repo": self.state.repo,
            "updated": self.state.updated,
            "notes": self.vault.notes.len(),
        })
    }

    pub fn kinds(&self) -> Value {
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for n in &self.vault.notes {
            for t in &n.traits {
                *count.entry(t).or_default() += 1;
            }
            if n.traits.is_empty() {
                *count.entry(OTHER).or_default() += 1;
            }
        }
        let mut out: Vec<_> = count.into_iter().collect();
        out.sort_by_key(|&(k, n)| (k == OTHER, std::cmp::Reverse(n)));
        json!(
            out.iter()
                .map(|(k, n)| json!({ "kind": k, "notes": n }))
                .collect::<Vec<_>>()
        )
    }

    pub fn list(&self, kind: &str) -> Value {
        let mut found: Vec<&Note> = self
            .vault
            .notes
            .iter()
            .filter(|n| n.is_a(kind) || (kind == OTHER && n.traits.is_empty()))
            .collect();
        found.sort_by_cached_key(|n| plain(&n.stem));
        json!(found.into_iter().map(row).collect::<Vec<_>>())
    }

    /// Notes by name first (the closest names at the top), then by what they say, each once with
    /// the first line that matches.
    pub fn search(&self, query: &str) -> Value {
        let terms = search::terms(query);
        if terms.is_empty() {
            return json!([]);
        }
        let whole = terms.join(" ");
        let rank = |name: &str| {
            let name = plain(name);
            if !terms.iter().all(|t| name.contains(t.as_str())) {
                None
            } else if name == whole {
                Some(0)
            } else if name.starts_with(&whole) {
                Some(1)
            } else if name.split_whitespace().any(|w| w.starts_with(&terms[0])) {
                Some(2)
            } else {
                Some(3)
            }
        };
        let mut named: Vec<(i32, usize, Option<String>)> = Vec::new();
        for (i, n) in self.vault.notes.iter().enumerate() {
            let by_name = rank(&n.stem);
            let by_alias = other_names(n)
                .into_iter()
                .filter_map(|a| rank(&a).map(|r| (r, a)))
                .min_by_key(|(r, _)| *r);
            match (by_name, by_alias) {
                (Some(r), Some((ra, a))) if ra < r => named.push((ra, i, Some(a))),
                (Some(r), _) => named.push((r, i, None)),
                (None, Some((r, a))) => named.push((r, i, Some(a))),
                (None, None) => {}
            }
        }
        named.sort_by_key(|(r, i, _)| (*r, self.vault.notes[*i].stem.len()));
        let mut seen: Vec<bool> = vec![false; self.vault.notes.len()];
        let mut out = Vec::new();
        for (_, i, alias) in named {
            seen[i] = true;
            let mut r = row(&self.vault.notes[i]);
            if let Some(a) = alias {
                r["line"] = json!(format!("Also called {a}"));
            }
            out.push(r);
        }
        for hit in search::search(&self.vault, query, usize::MAX) {
            if out.len() >= MOST {
                break;
            }
            if !std::mem::replace(&mut seen[hit.note], true) {
                let mut r = row(&self.vault.notes[hit.note]);
                r["line"] = json!(shown(&hit.text));
                out.push(r);
            }
        }
        out.truncate(MOST);
        json!(out)
    }

    pub fn note(&self, name: &str) -> Result<Value, String> {
        let i = self
            .find(name)
            .ok_or_else(|| format!("{name} hasn't been written yet"))?;
        let n = &self.vault.notes[i];
        let fields: Vec<Value> = n
            .meta
            .iter()
            .filter(|(k, _)| !UNSHOWN.contains(&k.as_str()) && !k.starts_with("aat-"))
            .filter_map(|(k, _)| {
                let values: Vec<Value> = n
                    .values(k)
                    .iter()
                    .map(|v| note::scalar(v))
                    .filter(|v| !v.is_empty())
                    .map(|v| {
                        let to = note::links(v)
                            .first()
                            .and_then(|t| self.find(t))
                            .map(|j| self.vault.notes[j].stem.clone());
                        json!({ "text": note::plain_links(v), "to": to })
                    })
                    .collect();
                (!values.is_empty()).then(|| json!({ "label": browse::label(k), "values": values }))
            })
            .collect();
        let mut from: Vec<&Note> = self
            .vault
            .backlinks(i)
            .into_iter()
            .map(|j| &self.vault.notes[j])
            .collect();
        from.sort_by_cached_key(|n| plain(&n.stem));
        let body = render::without_title(&n.body, &n.stem);
        let body = lorewright_dataview::draw(&body, &self.vault, Some(i));
        // Pictures are fetched through the engine, so the page must not go looking for them itself.
        let html = to_html(&body, &Links(self)).replace("<img src=\"picture:", "<img data-picture=\"");
        Ok(json!({
            "name": n.stem,
            "kinds": n.traits,
            "aliases": other_names(n),
            "fields": fields,
            "html": html,
            "from": from.into_iter().map(row).collect::<Vec<_>>(),
        }))
    }
}
