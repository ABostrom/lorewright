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
    /// Ways to mend it, if the checker knows any.
    pub fixes: Vec<Fix>,
}

/// One way to mend a finding: a single field edit on one note.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fix {
    /// What the user picks: `list-it`, `link-back`, `unlist`.
    pub name: &'static str,
    /// The note to edit (vault path).
    pub rel: String,
    /// `add`, `set` or `remove`.
    pub op: &'static str,
    pub field: String,
    pub value: String,
}

impl Finding {
    /// An id that stays the same from run to run while the finding does: `one-way-link:3f9a2c1b`.
    pub fn id(&self, kind: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in kind
            .bytes()
            .chain([0])
            .chain(self.rel.bytes())
            .chain([0])
            .chain(self.message.bytes())
        {
            h ^= b as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        let slug: String = kind
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .split('-')
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        format!("{slug}:{:08x}", (h ^ (h >> 32)) as u32)
    }
}

pub type Findings = BTreeMap<&'static str, Vec<Finding>>;

pub fn check(vault: &Vault, schema: &Schema) -> Findings {
    let known = schema.known();
    let targets = schema.link_targets();
    let mut out: Findings = BTreeMap::new();
    let mut add_fixed = |kind: &'static str, i: usize, msg: String, fixes: Vec<Fix>| {
        out.entry(kind).or_default().push(Finding {
            rel: vault.notes[i].rel.clone(),
            message: msg,
            fixes,
        });
    };
    macro_rules! add {
        ($kind:expr, $i:expr, $msg:expr $(,)?) => {
            add_fixed($kind, $i, $msg, Vec::new())
        };
    }

    for group in vault.name_groups() {
        if group.len() > 1 {
            for &i in group {
                let others: Vec<&str> = group
                    .iter()
                    .filter(|&&j| j != i)
                    .map(|&j| vault.notes[j].rel.as_str())
                    .collect();
                add!("duplicate name", i, format!("also at {}", others.join(", ")));
            }
        }
    }

    for (i, n) in vault.notes.iter().enumerate() {
        if CURLY.is_match(&n.stem) {
            add!(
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
            add!("no components", i, why.into());
        }
        for c in &n.components {
            if !known.contains(c) {
                add!("unknown component", i, c.clone());
            }
        }
        for (field, raw) in &n.meta {
            for t in links(raw) {
                match vault.resolve(&t) {
                    None => add!("broken link (frontmatter)", i, format!("{field}: [[{t}]]")),
                    Some(Target::Note(j)) => {
                        let tc = &vault.notes[j].components;
                        if let Some(allowed) = targets.get(field)
                            && !tc.is_empty()
                            && !tc.iter().any(|c| allowed.contains(c))
                        {
                            let want: Vec<&str> = allowed.iter().map(String::as_str).collect();
                            add!(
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
                add!("broken link (body)", i, format!("[[{t}]]"));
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
                    add_fixed(
                        "one-way link",
                        c,
                        format!(
                            "{}: [[{}]] but {} doesn't list it in {}",
                            r.child_field, pn.stem, pn.stem, r.parent_field
                        ),
                        vec![Fix {
                            name: "list-it",
                            rel: pn.rel.clone(),
                            op: "add",
                            field: r.parent_field.clone(),
                            value: format!("[[{}]]", cn.stem),
                        }],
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
                    let list = schema
                        .field(&cn.components, &r.child_field)
                        .is_some_and(|f| f.kind.starts_with("list"));
                    let empty = cn.field(&r.child_field).is_none_or(|v| {
                        let v = v.trim();
                        v.is_empty() || v == "''" || v == "[]"
                    });
                    let mut fixes = vec![Fix {
                        name: "unlist",
                        rel: pn.rel.clone(),
                        op: "remove",
                        field: r.parent_field.clone(),
                        value: format!("[[{}]]", cn.stem),
                    }];
                    // Linking back only where it can't overwrite another value.
                    if list || empty {
                        fixes.insert(
                            0,
                            Fix {
                                name: "link-back",
                                rel: cn.rel.clone(),
                                op: if list { "add" } else { "set" },
                                field: r.child_field.clone(),
                                value: format!("[[{}]]", pn.stem),
                            },
                        );
                    }
                    add_fixed(
                        "one-way link",
                        p,
                        format!(
                            "{} lists [[{}]] but its {} isn't [[{}]]",
                            r.parent_field, cn.stem, r.child_field, pn.stem
                        ),
                        fixes,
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
