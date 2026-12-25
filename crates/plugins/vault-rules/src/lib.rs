//! Vault rules: the structural checks that keep a vault sound. Note names, components, link
//! targets, broken links and two-way links, driven by the vault's `.types`, with the same rules
//! and wording as the Python checker this one replaced.
//!
//! They are an ordinary plugin, on by default: a vault can set any of them in
//! `.lorewright/rules.toml` (`broken-link-body = "off"`), or switch the whole pack off in
//! `.lorewright/plugins.toml` (`vault-rules = false`) and bring rules of its own instead.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use lorewright_core::check::{Cx, Finding, Fix, Level, Rule};
use lorewright_core::fm::{is_list, is_structured, list_items};
use lorewright_core::mdlink::{is_heading, md_links};
use lorewright_core::note::{folded, links, wikilinks_whole};
use lorewright_core::ops::headings;
use lorewright_core::vault::{Names, Target, closest, name_problem};
use lorewright_core::visibility::{HIDDEN_FIELDS, hidden_fields};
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
    &HiddenField,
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

fn straight(name: &str) -> String {
    name.replace(['\u{2018}', '\u{2019}'], "'")
        .replace(['\u{201c}', '\u{201d}'], "\"")
}

/// Note names written with curly apostrophes or quotes.
pub struct FileName;
impl Rule for FileName {
    fn kind(&self) -> &'static str {
        "file name"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        for n in &cx.vault.notes {
            if CURLY.is_match(&n.stem) {
                let mut f = Finding::new(&n.rel, "use straight apostrophes and quotes in note names");
                let straight = straight(&n.stem);
                // A file's name can't hold every quote on every computer, and it may be taken.
                if name_problem(&straight).is_none() && cx.vault.resolve(&straight).is_none() {
                    f.fixes
                        .push(Fix::new("rename-it", &n.rel, "rename", "", straight));
                }
                out.push(f);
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
        let mut kinds: HashMap<&str, Option<&str>> = HashMap::new();
        for n in &cx.vault.notes {
            if n.traits.is_empty() {
                let why = if n.has_frontmatter {
                    "frontmatter has no components:"
                } else {
                    "no frontmatter"
                };
                let mut f = Finding::new(&n.rel, why);
                let folder = folder(&n.rel);
                if let Some(kind) = *kinds.entry(folder).or_insert_with(|| kind_in(cx, folder)) {
                    let like = Fix::new("like-its-folder", &n.rel, "retype", "", kind);
                    f = f.fix(like).guess();
                }
                out.push(f);
            }
        }
    }
}

fn folder(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The kind every other note in a folder is, if there are a few and they agree.
fn kind_in<'v>(cx: &Cx<'v>, of: &str) -> Option<&'v str> {
    let vault = cx.vault;
    let there = vault.notes.iter().filter(|n| folder(&n.rel) == of);
    let mut kinds = there.filter_map(|n| n.traits.first().map(String::as_str));
    let first = kinds.next().filter(|k| cx.schema.traits.contains_key(*k))?;
    let rest: Vec<&str> = kinds.collect();
    (!rest.is_empty() && rest.iter().all(|k| *k == first)).then_some(first)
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
                    let mut f = Finding::new(&n.rel, c.clone());
                    if let Some(near) = closest(c, known.iter().map(|k| &**k)) {
                        f = f.fix(Fix::new("use-it", &n.rel, "retype", c, near)).guess();
                    }
                    out.push(f);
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

/// The most notes offered in place of one that isn't there.
const NEAR: usize = 3;
const LINK_TO: [&str; NEAR] = ["link-to", "link-to-2", "link-to-3"];

/// The names of the vault's notes, read once for every link that leads nowhere.
struct Slips<'v> {
    cx: &'v Cx<'v>,
    names: std::cell::OnceCell<Names<'v>>,
    /// What was found for a name asked about before: many notes make the same slip.
    asked: HashMap<String, Vec<usize>>,
}

impl<'v> Slips<'v> {
    fn new(cx: &'v Cx<'v>) -> Self {
        Slips {
            cx,
            names: Default::default(),
            asked: HashMap::new(),
        }
    }

    /// The notes that a link written `t` may have meant: those of that name in another folder, else those
    /// with a name close to it.
    fn meant(&mut self, t: &str) -> &[usize] {
        let (vault, names) = (self.cx.vault, &self.names);
        self.asked.entry(t.to_string()).or_insert_with(|| {
            let name = t.rsplit('/').next().unwrap_or(t);
            let same: Vec<usize> = match vault.resolve(name) {
                Some(Target::Note(_)) => {
                    let named = |i: &usize| folded(&vault.notes[*i].stem) == folded(name);
                    (0..vault.notes.len()).filter(named).collect()
                }
                _ => Vec::new(),
            };
            if !same.is_empty() {
                return same;
            }
            let names = names.get_or_init(|| Names::new(vault.notes.iter().map(|n| n.stem.as_str())));
            names.close(name, 4 * NEAR)
        })
    }

    /// Ways to mend the links written `t` in a note, where they should lead to one of `kinds` (any, when it
    /// is empty): to the notes it may have meant, or to a new one of that name.
    fn fixes(&mut self, rel: &str, t: &str, kinds: &BTreeSet<String>) -> Vec<Fix> {
        let (vault, schema) = (self.cx.vault, self.cx.schema);
        let fits = |i: &&usize| {
            let of = &vault.notes[**i].traits;
            kinds.is_empty() || of.is_empty() || of.iter().any(|k| kinds.contains(k))
        };
        let near = self.meant(t).iter().filter(fits).zip(LINK_TO);
        let mut out: Vec<Fix> = near
            .map(|(&i, name)| Fix::new(name, rel, "relink", t, vault.link_to(i)))
            .collect();
        if !t.contains('/') && name_problem(t).is_none() && !schema.traits.is_empty() {
            let mut of = kinds.iter().filter(|k| schema.traits.contains_key(*k));
            let kind = match (of.next(), of.next()) {
                (Some(only), None) => only,
                _ => "",
            };
            out.push(Fix::new("write-it", rel, "write", kind, t));
        }
        out
    }
}

/// A frontmatter link to a note that doesn't exist.
pub struct BrokenFrontmatter;
impl Rule for BrokenFrontmatter {
    fn kind(&self) -> &'static str {
        "broken link (frontmatter)"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let mut slips = Slips::new(cx);
        let (targets, any) = (cx.schema.link_targets(), BTreeSet::new());
        for (i, n) in cx.vault.notes.iter().enumerate() {
            for (field, raw) in &n.meta {
                for t in links(raw) {
                    if cx.vault.resolve_from(i, &t).is_none() {
                        let mut f = Finding::new(&n.rel, format!("{field}: [[{t}]]")).guess();
                        f.fixes = slips.fixes(&n.rel, &t, targets.get(field).unwrap_or(&any));
                        // Only what is a link and no more can come out of a field.
                        if !is_structured(raw) && list_items(raw).iter().any(|v| is_link(v, &t)) {
                            let link = format!("[[{t}]]");
                            f.fixes.push(match is_list(raw) {
                                true => Fix::new("take-off", &n.rel, "remove", field, link),
                                false => Fix::new("take-off", &n.rel, "set", field, ""),
                            });
                        }
                        out.push(f);
                    }
                }
            }
        }
    }
}

/// Whether a field's value is a link to `t`, whatever words it shows.
fn is_link(value: &str, t: &str) -> bool {
    let inner = value.trim().strip_prefix("[[").and_then(|v| v.strip_suffix("]]"));
    inner.is_some_and(|v| v.split('|').next().unwrap_or(v).trim() == t)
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
        let (mut slips, any) = (Slips::new(cx), BTreeSet::new());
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
                let mut f = Finding::new(&n.rel, message).guess();
                f.fixes = slips.fixes(&n.rel, &t, &any);
                f.fixes.push(Fix::new("take-off", &n.rel, "unlink", t, ""));
                out.push(f);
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
                let near = closest(&heading, there.iter().map(String::as_str));
                let hint = near.as_ref().map(|h| format!(" (did you mean '{h}'?)"));
                let old = format!("{name}#{heading}");
                let mut f = Finding::new(
                    &n.rel,
                    format!(
                        "[[{old}]]: {shown} has no such heading{}",
                        hint.unwrap_or_default()
                    ),
                )
                .guess();
                // Brackets and the like in a heading would end the link.
                if let Some(h) = near.filter(|h| !h.contains(['[', ']', '|', '#', '^'])) {
                    f = f.fix(Fix::new("link-to", &n.rel, "relink", &old, format!("{name}#{h}")));
                }
                out.push(f.fix(Fix::new("take-off", &n.rel, "unlink", old, "")));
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
            let (can, back) = (list || empty, l.back.clone());
            if can {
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
            if !can {
                // Each says something else, and only someone who knows can say which is right.
                let here = format!("[[{}]]", n.stem);
                f.fixes
                    .push(Fix::new("move-here", other.rel.clone(), "set", back, here));
                f.guess = true;
            }
            out.push(f);
        }
    }
}

/// A field a note means to hide and doesn't: `hidden_fields` spells it another way, or the note it links
/// to says the same from its side.
pub struct HiddenField;
impl Rule for HiddenField {
    fn kind(&self) -> &'static str {
        "hidden field"
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let (vault, schema) = (cx.vault, cx.schema);
        let hides = |i: usize, field: &str| {
            let hidden = hidden_fields(&vault.notes[i]);
            hidden.iter().any(|h| h.eq_ignore_ascii_case(field))
        };
        let two_way = schema.two_way();
        for (i, n) in vault.notes.iter().enumerate() {
            for name in hidden_fields(n) {
                let Some((field, _)) = n.meta.iter().find(|(k, _)| k.eq_ignore_ascii_case(&name)) else {
                    if schema.field_or_common(&n.traits, &name).is_none() {
                        let near = closest(&name, n.meta.iter().map(|(k, _)| k.as_str()));
                        let hint = near.as_ref().map(|k| format!(" (did you mean '{k}'?)"));
                        let what = format!(
                            "{HIDDEN_FIELDS} names '{name}', which this note doesn't have{}",
                            hint.unwrap_or_default()
                        );
                        out.push(Finding::new(&n.rel, what));
                    }
                    continue;
                };
                let mut told = BTreeSet::new();
                for r in &two_way {
                    let child = (&r.child, &r.child_field);
                    let parent = (&r.parent, &r.parent_field);
                    for ((here, mine), (there, back)) in [(child, parent), (parent, child)] {
                        if mine != field || !n.traits.contains(here) {
                            continue;
                        }
                        for to in vault.linked(i, mine) {
                            let other = &vault.notes[to];
                            if other.traits.contains(there)
                                && vault.linked(to, back).contains(&i)
                                && !hides(to, back)
                                && told.insert((to, back.clone()))
                            {
                                let what = format!(
                                    "{field} is hidden, but {} still shows it in {back}: hide that too",
                                    other.stem
                                );
                                out.push(Finding::new(&n.rel, what));
                            }
                        }
                    }
                }
            }
        }
    }
}
