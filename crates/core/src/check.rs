//! Structural checks: the same rules and wording as `scripts/check_vault.py`, driven by `.types/`.

use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::note::links;
use crate::types::Schema;
use crate::vault::{Target, Vault};

static CURLY: LazyLock<Regex> = LazyLock::new(|| Regex::new("[\u{2018}\u{2019}\u{201c}\u{201d}]").unwrap());

/// Finding kinds in report order.
pub const ORDER: &[&str] = &[
    "file name",
    "no components",
    "unknown component",
    "duplicate name",
    "wrong target",
    "one-way link",
    "broken link (frontmatter)",
    "broken link (body)",
];

/// Kinds that are a to-do list rather than an error.
pub const WARNINGS: &[&str] = &["broken link (body)"];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub rel: String,
    pub message: String,
}

pub type Findings = BTreeMap<&'static str, Vec<Finding>>;

pub fn check(vault: &Vault, schema: &Schema) -> Findings {
    let known = schema.known();
    let targets = schema.link_targets();
    let mut out: Findings = BTreeMap::new();
    let mut add = |kind: &'static str, i: usize, msg: String| {
        out.entry(kind).or_default().push(Finding {
            rel: vault.notes[i].rel.clone(),
            message: msg,
        });
    };

    for group in vault.name_groups() {
        if group.len() > 1 {
            for &i in group {
                let others: Vec<&str> = group
                    .iter()
                    .filter(|&&j| j != i)
                    .map(|&j| vault.notes[j].rel.as_str())
                    .collect();
                add("duplicate name", i, format!("also at {}", others.join(", ")));
            }
        }
    }

    for (i, n) in vault.notes.iter().enumerate() {
        if CURLY.is_match(&n.stem) {
            add(
                "file name",
                i,
                "use straight apostrophes and quotes in note names".into(),
            );
        }
        if n.components.is_empty() {
            let why = if n.has_frontmatter {
                "frontmatter has no components:"
            } else {
                "no frontmatter"
            };
            add("no components", i, why.into());
        }
        for c in &n.components {
            if !known.contains(c) {
                add("unknown component", i, c.clone());
            }
        }
        for (field, raw) in &n.meta {
            for t in links(raw) {
                match vault.resolve(&t) {
                    None => add("broken link (frontmatter)", i, format!("{field}: [[{t}]]")),
                    Some(Target::Note(j)) => {
                        let tc = &vault.notes[j].components;
                        if let Some(allowed) = targets.get(field)
                            && !tc.is_empty()
                            && !tc.iter().any(|c| allowed.contains(c))
                        {
                            let want: Vec<&str> = allowed.iter().map(String::as_str).collect();
                            add(
                                "wrong target",
                                i,
                                format!(
                                    "{field}: [[{t}]] is {}, expected {}",
                                    tc.join("+"),
                                    want.join("/")
                                ),
                            );
                        }
                    }
                    Some(Target::File) => {}
                }
            }
        }
        let mut seen = HashSet::new();
        for t in links(&n.body) {
            if !seen.insert(t.to_lowercase()) {
                continue;
            }
            if vault.resolve(&t).is_none() {
                add("broken link (body)", i, format!("[[{t}]]"));
            }
        }
    }

    for r in schema.two_way() {
        for (c, cn) in vault.notes.iter().enumerate() {
            if !cn.components.contains(&r.child) {
                continue;
            }
            for p in vault.linked(c, &r.child_field) {
                let pn = &vault.notes[p];
                if pn.components.contains(&r.parent) && !vault.linked(p, &r.parent_field).contains(&c) {
                    add(
                        "one-way link",
                        c,
                        format!(
                            "{}: [[{}]] but {} doesn't list it in {}",
                            r.child_field, pn.stem, pn.stem, r.parent_field
                        ),
                    );
                }
            }
        }
        for (p, pn) in vault.notes.iter().enumerate() {
            if !pn.components.contains(&r.parent) {
                continue;
            }
            for c in vault.linked(p, &r.parent_field) {
                let cn = &vault.notes[c];
                if cn.components.contains(&r.child) && !vault.linked(c, &r.child_field).contains(&p) {
                    add(
                        "one-way link",
                        p,
                        format!(
                            "{} lists [[{}]] but its {} isn't [[{}]]",
                            r.parent_field, cn.stem, r.child_field, pn.stem
                        ),
                    );
                }
            }
        }
    }

    for v in out.values_mut() {
        v.sort();
    }
    out
}
