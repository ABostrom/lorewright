//! Vault rules: the structural checks that keep a vault sound. Note names, components, link
//! targets, broken links and two-way links, driven by the vault's `.types`, with the same rules
//! and wording as Renascitur's `scripts/check_vault.py`.
//!
//! They are an ordinary plugin, on by default: a vault can set any of them in
//! `.lorewright/rules.toml` (`broken-link-body = "off"`), or switch the whole pack off in
//! `.lorewright/plugins.toml` (`vault-rules = false`) and bring rules of its own instead.

use std::collections::HashSet;
use std::sync::LazyLock;

use lorewright_core::check::{Cx, Finding, Fix, Level, Rule};
use lorewright_core::note::links;
use lorewright_core::vault::Target;
use lorewright_plugin::{CheckRule, Info, Kind, Plugin};
use regex::Regex;

pub struct VaultRules;

/// The plugin, for the registry.
pub static VAULT_RULES: VaultRules = VaultRules;

/// The rules, in report order.
pub static RULES: &[&dyn Rule] = &[
    &FileName,
    &NoComponents,
    &UnknownComponent,
    &DuplicateName,
    &WrongTarget,
    &OneWayLink,
    &BrokenFrontmatter,
    &BrokenBody,
];

impl Plugin for VaultRules {
    fn info(&self) -> Info {
        Info {
            id: "vault-rules",
            name: "Vault rules",
            about: "The structural checks: note names, components, link targets, broken links and two-way links",
            kind: Kind::Rules,
            on_by_default: true,
            experimental: false,
        }
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        RULES.to_vec()
    }
}

static CURLY: LazyLock<Regex> = LazyLock::new(|| Regex::new("[\u{2018}\u{2019}\u{201c}\u{201d}]").unwrap());

/// Note names written with curly apostrophes or quotes.
pub struct FileName;
impl Rule for FileName {
    fn kind(&self) -> &'static str {
        "file name"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        for n in &cx.vault.notes {
            if CURLY.is_match(&n.stem) {
                out.push(Finding::new(
                    &n.rel,
                    "use straight apostrophes and quotes in note names".into(),
                ));
            }
        }
    }
}

/// Notes that say nothing about what they are.
pub struct NoComponents;
impl Rule for NoComponents {
    fn kind(&self) -> &'static str {
        "no components"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        for n in &cx.vault.notes {
            if n.components.is_empty() {
                let why = if n.has_frontmatter {
                    "frontmatter has no components:"
                } else {
                    "no frontmatter"
                };
                out.push(Finding::new(&n.rel, why.into()));
            }
        }
    }
}

/// Components `.types/` doesn't define.
pub struct UnknownComponent;
impl Rule for UnknownComponent {
    fn kind(&self) -> &'static str {
        "unknown component"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let known = cx.schema.known();
        for n in &cx.vault.notes {
            for c in &n.components {
                if !known.contains(c) {
                    out.push(Finding::new(&n.rel, c.clone()));
                }
            }
        }
    }
}

/// Two notes with one name: links can't tell them apart.
pub struct DuplicateName;
impl Rule for DuplicateName {
    fn kind(&self) -> &'static str {
        "duplicate name"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let vault = cx.vault;
        for group in vault.name_groups() {
            if group.len() > 1 {
                for &i in group {
                    let others: Vec<&str> = group
                        .iter()
                        .filter(|&&j| j != i)
                        .map(|&j| vault.notes[j].rel.as_str())
                        .collect();
                    out.push(Finding::new(
                        &vault.notes[i].rel,
                        format!("also at {}", others.join(", ")),
                    ));
                }
            }
        }
    }
}

/// A linking field pointing at the wrong kind of note.
pub struct WrongTarget;
impl Rule for WrongTarget {
    fn kind(&self) -> &'static str {
        "wrong target"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let targets = cx.schema.link_targets();
        let vault = cx.vault;
        for n in &vault.notes {
            for (field, raw) in &n.meta {
                let Some(allowed) = targets.get(field) else {
                    continue;
                };
                for t in links(raw) {
                    if let Some(Target::Note(j)) = vault.resolve(&t) {
                        let tc = &vault.notes[j].components;
                        if !tc.is_empty() && !tc.iter().any(|c| allowed.contains(c)) {
                            let want: Vec<&str> = allowed.iter().map(String::as_str).collect();
                            out.push(Finding::new(
                                &n.rel,
                                format!(
                                    "{field}: [[{t}]] is {}, expected {}",
                                    tc.join("+"),
                                    want.join("/")
                                ),
                            ));
                        }
                    }
                }
            }
        }
    }
}

/// A frontmatter link to a note that doesn't exist.
pub struct BrokenFrontmatter;
impl Rule for BrokenFrontmatter {
    fn kind(&self) -> &'static str {
        "broken link (frontmatter)"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        for n in &cx.vault.notes {
            for (field, raw) in &n.meta {
                for t in links(raw) {
                    if cx.vault.resolve(&t).is_none() {
                        out.push(Finding::new(&n.rel, format!("{field}: [[{t}]]")));
                    }
                }
            }
        }
    }
}

/// A link in the text to a note not written yet: a to-do, not an error.
pub struct BrokenBody;
impl Rule for BrokenBody {
    fn kind(&self) -> &'static str {
        "broken link (body)"
    }
    fn default_level(&self) -> Level {
        Level::Warning
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        for n in &cx.vault.notes {
            let mut seen = HashSet::new();
            for t in links(&n.body) {
                if !seen.insert(t.to_lowercase()) {
                    continue;
                }
                if cx.vault.resolve(&t).is_none() {
                    out.push(Finding::new(&n.rel, format!("[[{t}]]")));
                }
            }
        }
    }
}

/// A child that names its parent the parent doesn't list, or the other way round.
pub struct OneWayLink;
impl Rule for OneWayLink {
    fn kind(&self) -> &'static str {
        "one-way link"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let (vault, schema) = (cx.vault, cx.schema);
        for r in schema.two_way() {
            for (c, cn) in vault.notes.iter().enumerate() {
                if !cn.components.contains(&r.child) {
                    continue;
                }
                for p in vault.linked(c, &r.child_field) {
                    let pn = &vault.notes[p];
                    if pn.components.contains(&r.parent) && !vault.linked(p, &r.parent_field).contains(&c) {
                        let mut f = Finding::new(
                            &cn.rel,
                            format!(
                                "{}: [[{}]] but {} doesn't list it in {}",
                                r.child_field, pn.stem, pn.stem, r.parent_field
                            ),
                        );
                        f.fixes.push(Fix {
                            name: "list-it",
                            rel: pn.rel.clone(),
                            op: "add",
                            field: r.parent_field.clone(),
                            value: format!("[[{}]]", cn.stem),
                        });
                        out.push(f);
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
                        let mut f = Finding::new(
                            &pn.rel,
                            format!(
                                "{} lists [[{}]] but its {} isn't [[{}]]",
                                r.parent_field, cn.stem, r.child_field, pn.stem
                            ),
                        );
                        // Linking back only where it can't overwrite another value.
                        if list || empty {
                            f.fixes.push(Fix {
                                name: "link-back",
                                rel: cn.rel.clone(),
                                op: if list { "add" } else { "set" },
                                field: r.child_field.clone(),
                                value: format!("[[{}]]", pn.stem),
                            });
                        }
                        f.fixes.push(Fix {
                            name: "unlist",
                            rel: pn.rel.clone(),
                            op: "remove",
                            field: r.parent_field.clone(),
                            value: format!("[[{}]]", cn.stem),
                        });
                        out.push(f);
                    }
                }
            }
        }
    }
}
