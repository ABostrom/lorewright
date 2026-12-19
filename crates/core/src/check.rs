//! The checker: a list of rules, each reporting one kind of finding.
//!
//! The core's own rules keep the vault sound (names, components, links, two-way links); they use
//! the same rules and wording as `scripts/check_vault.py`, driven by `.types/`. Plugins add more
//! rules through [`set_plugin_rules`]. A vault sets how loud each rule is in
//! `.lorewright/rules.toml`, by the rule's id (its kind, as a slug):
//!
//! ```toml
//! [rules]
//! broken-link-body = "off"     # or "warning", "error"
//! ```
//!
//! Errors block a transaction that would add more of them; warnings are a to-do list.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::{LazyLock, RwLock};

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

/// The core's kinds that are a to-do list rather than an error, unless a vault says otherwise.
pub const WARNINGS: &[&str] = &["broken link (body)"];

/// How loud a rule is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Off,
    Warning,
    Error,
}

/// What a rule gets to look at.
pub struct Cx<'a> {
    pub vault: &'a Vault,
    pub schema: &'a Schema,
    /// Work shared between rules in one check: see [`Cx::shared`].
    pub memo: Memo,
}

impl<'a> Cx<'a> {
    pub fn new(vault: &'a Vault, schema: &'a Schema) -> Self {
        Cx {
            vault,
            schema,
            memo: Memo::default(),
        }
    }

    /// Build a value once per check and hand every rule the same one. A plugin whose rules all
    /// read one model of the vault (the knowledge plugin's claims, say) builds it here.
    pub fn shared<T: Send + Sync + 'static>(&self, make: impl FnOnce(&Vault) -> T) -> std::sync::Arc<T> {
        use std::any::{Any, TypeId};
        let mut m = self.memo.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = m.get(&TypeId::of::<T>())
            && let Ok(t) = v.clone().downcast::<T>()
        {
            return t;
        }
        let t = std::sync::Arc::new(make(self.vault));
        m.insert(
            TypeId::of::<T>(),
            t.clone() as std::sync::Arc<dyn Any + Send + Sync>,
        );
        t
    }
}

/// Values built once per check, by type.
#[derive(Default)]
pub struct Memo(
    std::sync::Mutex<
        std::collections::HashMap<std::any::TypeId, std::sync::Arc<dyn std::any::Any + Send + Sync>>,
    >,
);

/// One check. It reports findings of one kind; the checker sets their level.
pub trait Rule: Sync {
    /// The finding kind, as shown in reports: `one-way link`. Its slug is the rule's id.
    fn kind(&self) -> &'static str;
    fn default_level(&self) -> Level {
        Level::Error
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>);
}

/// A rule's id: its kind as a lowercase slug, `broken link (body)` -> `broken-link-body`.
pub fn slug(kind: &str) -> String {
    kind.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub rel: String,
    pub message: String,
    /// Ways to mend it, if the checker knows any.
    pub fixes: Vec<Fix>,
    /// A to-do rather than an error. Set by the checker from the rule's level.
    pub warning: bool,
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
    pub fn new(rel: &str, message: String) -> Self {
        Finding {
            rel: rel.to_string(),
            message,
            fixes: Vec::new(),
            warning: false,
        }
    }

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
        format!("{}:{:08x}", slug(kind), (h ^ (h >> 32)) as u32)
    }
}

pub type Findings = BTreeMap<&'static str, Vec<Finding>>;

static CORE: &[&dyn Rule] = &[
    &FileName,
    &NoComponents,
    &UnknownComponent,
    &DuplicateName,
    &WrongTarget,
    &OneWayLink,
    &BrokenFrontmatter,
    &BrokenBody,
];

static PLUGIN_RULES: RwLock<Vec<&'static dyn Rule>> = RwLock::new(Vec::new());

/// The rules plugins add, replacing any set before (the app calls this when a vault opens).
pub fn set_plugin_rules(rules: Vec<&'static dyn Rule>) {
    *PLUGIN_RULES.write().unwrap_or_else(|e| e.into_inner()) = rules;
}

/// Every rule: the core's, then the plugins'.
pub fn rules() -> Vec<&'static dyn Rule> {
    let plugins = PLUGIN_RULES.read().unwrap_or_else(|e| e.into_inner());
    CORE.iter().copied().chain(plugins.iter().copied()).collect()
}

/// Finding kinds in report order: the core's, then the plugins' in the order they were added.
pub fn order() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = ORDER.to_vec();
    for r in rules() {
        if !out.contains(&r.kind()) {
            out.push(r.kind());
        }
    }
    out
}

/// Where a vault sets its rule levels.
pub fn levels_path(root: &Path) -> std::path::PathBuf {
    root.join(".lorewright").join("rules.toml")
}

#[derive(Default, serde::Deserialize)]
struct LevelsFile {
    #[serde(default)]
    rules: BTreeMap<String, Level>,
}

/// A vault's rule levels, by rule id. None if the file is missing.
pub fn levels(root: &Path) -> Result<BTreeMap<String, Level>, String> {
    let path = levels_path(root);
    match std::fs::read_to_string(&path) {
        Ok(text) => toml::from_str::<LevelsFile>(&text)
            .map(|f| f.rules)
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Run every rule at the vault's levels. A `rules.toml` that won't read leaves every rule at its
/// default (the CLI's `rules` command shows the error).
pub fn check(vault: &Vault, schema: &Schema) -> Findings {
    let levels = levels(&vault.root).unwrap_or_default();
    run(&rules(), &levels, vault, schema)
}

/// Run these rules at these levels.
pub fn run(
    rules: &[&'static dyn Rule],
    levels: &BTreeMap<String, Level>,
    vault: &Vault,
    schema: &Schema,
) -> Findings {
    run_timed(rules, levels, vault, schema).0
}

/// How long one part of a check took.
#[derive(Debug, Clone)]
pub struct Timing {
    /// A rule's kind, or `setup` for building the shared context.
    pub part: &'static str,
    pub took: std::time::Duration,
    pub found: usize,
}

/// [`run`], timing the setup and each rule (`check --profile`).
pub fn run_timed(
    rules: &[&'static dyn Rule],
    levels: &BTreeMap<String, Level>,
    vault: &Vault,
    schema: &Schema,
) -> (Findings, Vec<Timing>) {
    let start = std::time::Instant::now();
    let cx = Cx::new(vault, schema);
    let mut times = vec![Timing {
        part: "setup",
        took: start.elapsed(),
        found: 0,
    }];
    let active: Vec<(&'static dyn Rule, Level)> = rules
        .iter()
        .map(|&r| {
            (
                r,
                levels.get(&slug(r.kind())).copied().unwrap_or(r.default_level()),
            )
        })
        .filter(|(_, level)| *level != Level::Off)
        .collect();
    let results = run_rules(&active, &cx);
    let mut out: Findings = BTreeMap::new();
    for ((r, level), (mut found, took)) in active.iter().zip(results) {
        times.push(Timing {
            part: r.kind(),
            took,
            found: found.len(),
        });
        if found.is_empty() {
            continue;
        }
        for f in &mut found {
            f.warning = *level == Level::Warning;
        }
        let list = out.entry(r.kind()).or_default();
        list.extend(found);
        list.sort();
    }
    (out, times)
}

type RuleResult = (Vec<Finding>, std::time::Duration);

fn run_one(r: &dyn Rule, cx: &Cx) -> RuleResult {
    let start = std::time::Instant::now();
    let mut found = Vec::new();
    r.check(cx, &mut found);
    (found, start.elapsed())
}

/// Each rule's findings, in the rules' order. Rules only read the vault, so on the desktop they
/// run side by side; the web build has no threads and runs them one after another.
#[cfg(not(target_arch = "wasm32"))]
fn run_rules(active: &[(&'static dyn Rule, Level)], cx: &Cx) -> Vec<RuleResult> {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(active.len());
    if workers <= 1 {
        return active.iter().map(|(r, _)| run_one(*r, cx)).collect();
    }
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<RuleResult>>> = active.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((r, _)) = active.get(i) else { break };
                    let result = run_one(*r, cx);
                    *slots[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
                }
            });
        }
    });
    slots
        .into_iter()
        .map(|m| {
            m.into_inner()
                .unwrap_or_else(|e| e.into_inner())
                .unwrap_or_default()
        })
        .collect()
}

#[cfg(target_arch = "wasm32")]
fn run_rules(active: &[(&'static dyn Rule, Level)], cx: &Cx) -> Vec<RuleResult> {
    active.iter().map(|(r, _)| run_one(*r, cx)).collect()
}

/// Errors only: what a transaction counts.
pub fn error_count(findings: &Findings) -> usize {
    findings.values().flatten().filter(|f| !f.warning).count()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_sets_rule_levels() {
        let root = std::env::temp_dir().join(format!("lw-check-levels-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".lorewright")).unwrap();
        std::fs::write(
            root.join("A.md"),
            "---\ncomponents: [thing]\n---\nSee [[Nowhere]].\n",
        )
        .unwrap();
        let vault = Vault::open(&root).unwrap();
        let schema = Schema::default();
        let body = |f: &Findings| f.get("broken link (body)").cloned().unwrap_or_default();

        let found = check(&vault, &schema);
        assert!(body(&found)[0].warning, "a body link is a warning by default");
        assert_eq!(
            error_count(&found),
            1,
            "only the unknown component counts as an error"
        );

        std::fs::write(levels_path(&root), "[rules]\nbroken-link-body = \"error\"\n").unwrap();
        let found = check(&vault, &schema);
        assert!(!body(&found)[0].warning);
        assert_eq!(error_count(&found), 2);

        std::fs::write(
            levels_path(&root),
            "[rules]\nbroken-link-body = \"off\"\nunknown-component = \"off\"\n",
        )
        .unwrap();
        assert!(check(&vault, &schema).is_empty());

        std::fs::write(levels_path(&root), "[rules]\nbroken-link-body = \"loud\"\n").unwrap();
        assert!(levels(&root).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ids_are_slugs_of_kinds() {
        assert_eq!(slug("broken link (frontmatter)"), "broken-link-frontmatter");
        assert_eq!(order()[..ORDER.len()], *ORDER);
    }
}
