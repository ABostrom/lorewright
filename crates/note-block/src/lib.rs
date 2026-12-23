//! What a live block in a note says. A table of notes, a task board and whatever comes next are all
//! written the same way, one `key: value` to a line:
//!
//! ````markdown
//! ```table
//! from: character
//! via: house
//! where: living_status != dead
//! sort: age down
//! group: rank
//! columns: profession, location
//! ```
//! ````
//!
//! | key | what it says |
//! | --- | --- |
//! | `from` | the kinds (traits) of note to show; one of these is enough |
//! | `where` | a Lorewright query they must also match |
//! | `via` | the field that links to the note this block is in: `house` in a house's own note finds its members. Several fields, by commas: any of them |
//! | `sort` | a field, and `down` for the largest or latest first |
//! | `group` | a field to put them in groups by |
//! | `title` | what is written over it |
//!
//! A view adds keys of its own (`columns`), which it names to [`Spec::read`].

use std::collections::BTreeMap;

use lorewright_core::browse::{self, Ctx, State};
use lorewright_core::query::{self, Expr, Op};
use lorewright_core::vault::closest;
use lorewright_core::{Schema, Vault};

pub use lorewright_core::browse::Sort;

const SHARED: &[&str] = &["title", "from", "via", "where", "sort", "group"];

/// A block, read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spec {
    pub title: String,
    pub from: Vec<String>,
    pub query: String,
    pub via: Vec<String>,
    pub sort: Option<Sort>,
    pub group: String,
    /// The view's own keys that were given.
    pub own: BTreeMap<String, String>,
}

fn unknown(key: &str, shared: &[&str], own: &[&str]) -> String {
    let known = shared.iter().chain(own).copied();
    let help = match closest(key, known.clone()) {
        Some(near) => format!("did you mean “{near}”?"),
        None => format!("the keys are {}", known.collect::<Vec<_>>().join(", ")),
    };
    format!("there is no key “{key}”: {help}")
}

/// Words with commas between, without the empty ones.
pub fn words(list: &str) -> Vec<String> {
    list.split(',')
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

impl Spec {
    /// Read a block's text. `own` are the keys the view has besides the shared ones. A line that is
    /// no key says so, rather than showing something else than was meant.
    pub fn read(text: &str, own: &[&str]) -> Result<Spec, String> {
        Spec::read_some(text, SHARED, own)
    }

    /// The same for a view that has only some of the shared keys: a map has no order to sort by.
    pub fn read_some(text: &str, shared: &[&str], own: &[&str]) -> Result<Spec, String> {
        let mut s = Spec::default();
        let lines = text.lines().map(str::trim);
        for line in lines.filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let Some((key, value)) = line.split_once(':') else {
                return Err(format!(
                    "“{line}” should be a key and a value, like “from: character”"
                ));
            };
            let (key, value) = (key.trim().to_lowercase(), value.trim());
            match key.as_str() {
                k if SHARED.contains(&k) && !shared.contains(&k) => return Err(unknown(k, shared, own)),
                "title" => s.title = value.into(),
                "from" => s.from = words(value),
                "where" => {
                    if !value.is_empty() {
                        query::parse(value).map_err(|e| format!("in “where”, {e}"))?;
                    }
                    s.query = value.into();
                }
                "via" => s.via = words(value),
                "group" => s.group = value.into(),
                "sort" => s.sort = sort_of(value),
                k if own.contains(&k) => {
                    s.own.insert(key, value.into());
                }
                k => return Err(unknown(k, shared, own)),
            }
        }
        Ok(s)
    }

    /// The block's text, for writing one: what [`Spec::read`] reads the same from.
    pub fn text(&self) -> String {
        let sort = self.sort.as_ref().map(|s| match s.desc {
            true => format!("{} down", s.field),
            false => s.field.clone(),
        });
        let shared = [
            ("title", self.title.clone()),
            ("from", self.from.join(", ")),
            ("via", self.via.join(", ")),
            ("where", self.query.clone()),
            ("sort", sort.unwrap_or_default()),
            ("group", self.group.clone()),
        ];
        let own = self.own.iter().map(|(k, v)| (k.as_str(), v.clone()));
        let lines = shared.into_iter().chain(own).filter(|(_, v)| !v.is_empty());
        lines.map(|(k, v)| format!("{k}: {v}\n")).collect()
    }

    /// One of the view's own keys; empty when it isn't given.
    pub fn own(&self, key: &str) -> &str {
        self.own.get(key).map_or("", String::as_str)
    }

    /// `where` and `via` as one query, for a panel that takes one. `this` is what a link calls the note
    /// it is in.
    pub fn ask(&self, this: Option<&str>) -> String {
        let mut asks = Vec::new();
        if let Some(name) = this {
            let via: Vec<String> = (self.via.iter())
                .map(|f| format!("{f} == \"[[{name}]]\""))
                .collect();
            match via.as_slice() {
                [] => {}
                [one] => asks.push(one.clone()),
                many => asks.push(format!("({})", many.join(" || "))),
            }
        }
        if !self.query.is_empty() {
            asks.push(match asks.is_empty() {
                true => self.query.clone(),
                false => format!("({})", self.query),
            });
        }
        asks.join(" && ")
    }

    /// What every note shown has, by the query: `rank == heir` makes a new one an heir.
    pub fn settled(&self) -> Vec<(String, Vec<String>)> {
        let Ok(q) = query::parse(&self.query) else {
            return Vec::new();
        };
        let all = query::conjuncts(q).into_iter();
        all.filter_map(|e| match e {
            Expr::Cmp {
                field,
                op: Op::Eq,
                value,
                ..
            } if value.len() == 1
                && !value[0].is_empty()
                && !["name", "path", "traits", "body", "links"].contains(&field.as_str()) =>
            {
                Some((field, value))
            }
            _ => None,
        })
        .collect()
    }

    /// The notes it shows, in order and in groups. `this` is the note it is in.
    pub fn pick(
        &self,
        vault: &Vault,
        schema: Option<&Schema>,
        this: Option<usize>,
    ) -> Result<Picked, String> {
        if !self.via.is_empty() && this.is_none() {
            return Err("“via” finds what links to the note it is in, and this isn't in one".into());
        }
        let ask = match self.query.is_empty() {
            true => None,
            false => Some(query::parse(&self.query)?),
        };
        let here = this.map(|i| query::norm(&vault.notes[i].stem));
        let mut found: Vec<usize> = (0..vault.notes.len())
            .filter(|&i| {
                let n = &vault.notes[i];
                let of_kind = |t: &String| n.traits.iter().any(|x| x.eq_ignore_ascii_case(t));
                (self.from.is_empty() || self.from.iter().any(of_kind))
                    && Some(i) != this
                    && ask.as_ref().is_none_or(|q| query::matches(q, n, schema))
            })
            .filter(|&i| {
                // A field of plain text can name a note without the brackets.
                let named = |f: &String| {
                    let mut said = query::values(&vault.notes[i], f).into_iter();
                    said.any(|v| !v.contains("[[") && Some(query::norm(&v)) == here)
                };
                let links = |f: &String| this.is_some_and(|t| vault.linked(i, f).contains(&t));
                self.via.is_empty() || self.via.iter().any(|f| links(f) || named(f))
            })
            .collect();

        let config = browse::Config::default();
        let ctx = Ctx::new(&vault.notes, schema, &config);
        let state = State {
            traits: self.from.clone(),
            ..Default::default()
        };
        let by_name = Sort {
            field: "name".into(),
            desc: false,
        };
        browse::sort(&ctx, &state, &mut found, self.sort.as_ref().unwrap_or(&by_name));
        if self.group.is_empty() {
            let groups = vec![Group {
                title: None,
                notes: found,
            }];
            return Ok(Picked { groups });
        }
        // The groups come in the order their field sorts in, those without one last.
        let mut by_group = found.clone();
        let group = Sort {
            field: self.group.clone(),
            desc: false,
        };
        browse::sort(&ctx, &state, &mut by_group, &group);
        let title = |i: usize| {
            let values = browse::cell_values(&vault.notes[i], &self.group);
            values.into_iter().next().unwrap_or_default()
        };
        let mut groups: Vec<Group> = Vec::new();
        for i in by_group {
            let t = title(i);
            if !groups.iter().any(|g| g.title.as_deref() == Some(&t)) {
                groups.push(Group {
                    title: Some(t),
                    notes: Vec::new(),
                });
            }
        }
        for i in found {
            let t = title(i);
            if let Some(g) = groups.iter_mut().find(|g| g.title.as_deref() == Some(&t)) {
                g.notes.push(i);
            }
        }
        Ok(Picked { groups })
    }
}

/// A note's text with one of its blocks written anew: the first of this language that says `old`. None
/// when there isn't one, as for a view that comes from the note's type.
pub fn rewrite(note: &str, lang: &str, old: &str, new: &str) -> Option<String> {
    let lines: Vec<&str> = note.split_inclusive('\n').collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        let mark = line.chars().next().filter(|c| matches!(c, '`' | '~'));
        let long = mark.map_or(0, |m| line.chars().take_while(|c| *c == m).count());
        if long < 3 {
            i += 1;
            continue;
        }
        let closes = |l: &str| l.trim().len() >= long && l.trim().chars().all(|c| Some(c) == mark);
        let end = (i + 1..lines.len()).find(|&k| closes(lines[k]))?;
        let inside = lines[i + 1..end].concat();
        let its = line[long..].split_whitespace().next().unwrap_or("");
        if its.eq_ignore_ascii_case(lang) && inside.trim() == old.trim() {
            let new = format!("{}\n", new.trim_end());
            return Some(lines[..=i].concat() + &new + &lines[end..].concat());
        }
        i = end + 1;
    }
    None
}

fn sort_of(value: &str) -> Option<Sort> {
    let (field, way) = value.rsplit_once(' ').unwrap_or((value, ""));
    let desc = matches!(way.to_lowercase().as_str(), "down" | "desc" | "descending");
    let up = matches!(way.to_lowercase().as_str(), "up" | "asc" | "ascending");
    let field = if desc || up { field } else { value };
    (!field.trim().is_empty()).then(|| Sort {
        field: field.trim().into(),
        desc,
    })
}

/// What a block shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picked {
    /// Just one, without a title, when they aren't grouped.
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    /// The value its notes share; empty for those without one. None when nothing is grouped.
    pub title: Option<String>,
    /// Places in the vault.
    pub notes: Vec<usize>,
}

impl Picked {
    pub fn count(&self) -> usize {
        self.groups.iter().map(|g| g.notes.len()).sum()
    }

    /// Every note, in the order shown.
    pub fn notes(&self) -> impl Iterator<Item = usize> + '_ {
        self.groups.iter().flat_map(|g| g.notes.iter().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_core::Note;

    fn vault() -> Vault {
        let mut v = Vault::empty();
        let note = |rel: &str, fields: &str| Note::parse(rel.into(), &format!("---\n{fields}\n---\n"));
        v.sync(
            vec![
                note("House Vey.md", "components: [house]"),
                note("House Orrin.md", "components: [house]"),
                note(
                    "Edda.md",
                    "components: [character]\nhouse: '[[House Vey|the Veys]]'\nage: 9\nrank: heir",
                ),
                note(
                    "Bram.md",
                    "components: [character]\nhouse: House Vey\nage: 41\nrank: head",
                ),
                note(
                    "Cass.md",
                    "components: [character]\nally: '[[House Vey]]'\nage: 30\nhouse: '[[House Orrin]]'",
                ),
                note("Dog.md", "components: [animal]\nhouse: '[[House Vey]]'"),
            ],
            &[],
        );
        v
    }

    fn names(text: &str, this: Option<&str>) -> Result<Vec<String>, String> {
        let v = vault();
        let this = this.and_then(|t| v.index_of(t));
        let p = Spec::read(text, &["columns"])?.pick(&v, None, this)?;
        Ok(p.groups
            .iter()
            .map(|g| {
                let of: Vec<&str> = g.notes.iter().map(|&i| v.notes[i].stem.as_str()).collect();
                match &g.title {
                    Some(t) => format!("{t}: {}", of.join(" ")),
                    None => of.join(" "),
                }
            })
            .collect())
    }

    #[test]
    fn finds_the_notes_that_link_to_the_one_it_is_in() {
        let here = Some("House Vey.md");
        assert_eq!(names("from: character\nvia: house", here).unwrap(), ["Bram Edda"]);
        assert_eq!(
            names("from: character\nvia: house, ally", here).unwrap(),
            ["Bram Cass Edda"]
        );
        assert_eq!(names("via: house", here).unwrap(), ["Bram Dog Edda"]);
        assert_eq!(
            names("from: character, animal\nvia: house\nwhere: age > 10", here).unwrap(),
            ["Bram"]
        );
        assert!(
            names("via: house", None)
                .unwrap_err()
                .contains("this isn't in one")
        );
    }

    #[test]
    fn sorts_and_groups() {
        assert_eq!(
            names("from: character\nsort: age", None).unwrap(),
            ["Edda Cass Bram"]
        );
        assert_eq!(
            names("from: character\nsort: age down", None).unwrap(),
            ["Bram Cass Edda"]
        );
        assert_eq!(
            names("from: character\ngroup: rank\nsort: age", None).unwrap(),
            ["head: Bram", "heir: Edda", ": Cass"]
        );
    }

    #[test]
    fn one_block_of_a_note_is_written_anew() {
        let note = "a\n```rust\nfrom: x\n```\n```table\nfrom: x\n```\nb\n";
        let new = rewrite(note, "table", "from: x", "from: y\nsort: age\n").unwrap();
        assert_eq!(
            new,
            "a\n```rust\nfrom: x\n```\n```table\nfrom: y\nsort: age\n```\nb\n"
        );
        assert_eq!(rewrite(note, "table", "from: z", ""), None);
        assert_eq!(rewrite("```table\nfrom: x", "table", "from: x", ""), None);
    }

    #[test]
    fn says_what_is_wrong_and_writes_what_it_reads() {
        assert!(
            Spec::read("frm: character", &[])
                .unwrap_err()
                .contains("did you mean “from”")
        );
        assert!(
            Spec::read("character", &[])
                .unwrap_err()
                .contains("a key and a value")
        );
        assert!(Spec::read("where: (", &[]).is_err());
        let only = |text| Spec::read_some(text, &["title", "where"], &["near"]);
        assert!(only("title: Kin\nnear: 1").is_ok());
        assert_eq!(
            only("group: rank").unwrap_err(),
            "there is no key “group”: the keys are title, where, near"
        );
        let text = "title: Kin\nfrom: a, b\nvia: house\nwhere: age > 3\nsort: age down\ngroup: rank\ncolumns: x, y\n";
        let s = Spec::read(text, &["columns"]).unwrap();
        assert_eq!(s.text(), text);
        assert_eq!(words(s.own("columns")), ["x", "y"]);
    }
}
