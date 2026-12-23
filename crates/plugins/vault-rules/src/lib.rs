//! Vault rules: the structural checks that keep a vault sound. Note names, components, link
//! targets, broken links and two-way links, driven by the vault's `.types`, with the same rules
//! and wording as the Python checker this one replaced.
//!
//! They are an ordinary plugin, on by default: a vault can set any of them in
//! `.lorewright/rules.toml` (`broken-link-body = "off"`), or switch the whole pack off in
//! `.lorewright/plugins.toml` (`vault-rules = false`) and bring rules of its own instead.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use lorewright_core::check::{Cx, Finding, Fix, Level, Rule};
use lorewright_core::mdlink::{is_heading, md_links};
use lorewright_core::note::{links, wikilinks_whole};
use lorewright_core::ops::headings;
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
    &BrokenHeading,
];

impl Plugin for VaultRules {
    fn info(&self) -> Info {
        Info::new(
            "vault-rules",
            "Vault rules",
            "The structural checks: note names, components, link targets, broken links and two-way links",
            Kind::Rules,
        )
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
                    "use straight apostrophes and quotes in note names",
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
            if n.traits.is_empty() {
                let why = if n.has_frontmatter {
                    "frontmatter has no components:"
                } else {
                    "no frontmatter"
                };
                out.push(Finding::new(&n.rel, why));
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
            for c in &n.traits {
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
        for (i, n) in vault.notes.iter().enumerate() {
            for (field, raw) in &n.meta {
                let Some(allowed) = targets.get(field) else {
                    continue;
                };
                for t in links(raw) {
                    if let Some(Target::Note(j)) = vault.resolve_from(i, &t) {
                        let tc = &vault.notes[j].traits;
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
        for (i, n) in cx.vault.notes.iter().enumerate() {
            for (field, raw) in &n.meta {
                for t in links(raw) {
                    if cx.vault.resolve_from(i, &t).is_none() {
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
            for t in cx.vault.unwritten(n) {
                // A path that is wrong, though there is a note of that name.
                let elsewhere = match t.rsplit_once('/') {
                    Some((_, name)) => cx.vault.resolve(name),
                    None => None,
                };
                let message = match elsewhere {
                    Some(Target::Note(j)) => {
                        format!("{t}: no note there (is it {}?)", cx.vault.notes[j].rel)
                    }
                    _ => format!("[[{t}]]"),
                };
                out.push(Finding::new(&n.rel, message));
            }
        }
    }
}

/// A link in the text to a heading its note doesn't have: the heading was renamed, or mistyped.
pub struct BrokenHeading;
impl Rule for BrokenHeading {
    fn kind(&self) -> &'static str {
        "broken link (heading)"
    }
    fn default_level(&self) -> Level {
        Level::Warning
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let vault = cx.vault;
        let mut known: HashMap<usize, Vec<String>> = HashMap::new();
        for (i, n) in vault.notes.iter().enumerate() {
            let mut seen = HashSet::new();
            let wiki = wikilinks_whole(&n.body);
            let wiki = wiki.iter().filter_map(|w| {
                let target = w.split('|').next()?.trim().trim_end_matches('\\');
                let (name, heading) = target.split_once('#')?;
                // `[[Note#One#Two]]` is Two, under One. `[[Note#^id]]` is a block, not a heading.
                let heading = heading.rsplit('#').next()?.trim();
                (!heading.is_empty() && !heading.starts_with('^'))
                    .then(|| (name.trim().to_string(), heading.to_string()))
            });
            let md = md_links(&n.body).into_iter();
            // An attachment, or a note not written, is another rule's to tell.
            let wiki = wiki.filter_map(|(name, heading)| match vault.resolve_from(i, &name) {
                _ if name.is_empty() => Some((i, name, heading)),
                Some(Target::Note(j)) => Some((j, name, heading)),
                _ => None,
            });
            let md = md.filter_map(|l| Some((vault.led_to(i, &l)?, l.name, l.anchor?)));
            for (to, name, heading) in wiki.chain(md) {
                if !seen.insert((to, heading.to_lowercase())) {
                    continue;
                }
                let there = known
                    .entry(to)
                    .or_insert_with(|| headings(&vault.notes[to].body).into_iter().map(|h| h.1).collect());
                if there.iter().any(|h| is_heading(&heading, h))
                    || has_anchor(&vault.notes[to].body, &heading)
                {
                    continue;
                }
                let shown = if name.is_empty() { "this note" } else { &name };
                let hint = lorewright_core::vault::closest(&heading, there.iter().map(String::as_str))
                    .map(|h| format!(" (did you mean '{h}'?)"))
                    .unwrap_or_default();
                out.push(Finding::new(
                    &n.rel,
                    format!("[[{name}#{heading}]]: {shown} has no such heading{hint}"),
                ));
            }
        }
    }
}

/// Whether the text marks a place of this name in HTML: `<a id="part">`, `<a name="part">`.
fn has_anchor(body: &str, name: &str) -> bool {
    [format!("id=\"{name}\""), format!("name=\"{name}\"")]
        .iter()
        .any(|a| body.contains(a.as_str()))
}

/// A child that names its parent the parent doesn't list, or the other way round.
pub struct OneWayLink;
impl Rule for OneWayLink {
    fn kind(&self) -> &'static str {
        "one-way link"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let (vault, schema) = (cx.vault, cx.schema);
        for l in schema.one_sided(vault) {
            let (n, other) = (&vault.notes[l.note], &vault.notes[l.to]);
            if l.from_child {
                let mut f = Finding::new(
                    &n.rel,
                    format!(
                        "{}: [[{}]] but {} doesn't list it in {}",
                        l.field, other.stem, other.stem, l.back
                    ),
                );
                f.fixes.push(Fix::new(
                    "list-it",
                    other.rel.clone(),
                    "add",
                    l.back,
                    format!("[[{}]]", n.stem),
                ));
                out.push(f);
                continue;
            }
            let list = schema
                .field(&other.traits, &l.back)
                .is_some_and(|f| f.kind.starts_with("list"));
            let empty = other.field(&l.back).is_none_or(|v| {
                let v = v.trim();
                v.is_empty() || v == "''" || v == "[]"
            });
            let mut f = Finding::new(
                &n.rel,
                format!(
                    "{} lists [[{}]] but its {} isn't [[{}]]",
                    l.field, other.stem, l.back, n.stem
                ),
            );
            // Linking back only where it can't overwrite another value.
            if list || empty {
                f.fixes.push(Fix::new(
                    "link-back",
                    other.rel.clone(),
                    if list { "add" } else { "set" },
                    l.back,
                    format!("[[{}]]", n.stem),
                ));
            }
            f.fixes.push(Fix::new(
                "unlist",
                n.rel.clone(),
                "remove",
                l.field,
                format!("[[{}]]", other.stem),
            ));
            out.push(f);
        }
    }
}
