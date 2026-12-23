//! The checker: a list of rules, each reporting one kind of finding.
//!
//! The core runs rules; it has none of its own. Every rule comes from a plugin through
//! the installed [`snapshot`]: the structural ones (names, components, links, two-way links) are the
//! `vault-rules` plugin, on by default. A vault sets how loud each rule is in
//! `.lorewright/rules.toml`, by the rule's id (its kind, as a slug):
//!
//! ```toml
//! [rules]
//! broken-link-body = "off"     # or "warning", "error"
//! ```
//!
//! Errors block a transaction that would add more of them; warnings are a to-do list, and their rules
//! don't run for a transaction at all.
//!
//! A rule that crashes becomes one finding of its own kind saying so, and the rest still run.

use std::collections::BTreeMap;
use std::path::Path;

use crate::snapshot;
use crate::types::Schema;
use crate::vault::Vault;

/// How loud a rule is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Off,
    Warning,
    Error,
}

/// What a rule gets to look at.
#[non_exhaustive]
pub struct Cx<'a> {
    pub vault: &'a Vault,
    pub schema: &'a Schema,
    /// Work shared between rules in one check: see [`Cx::shared`].
    pub memo: Memo,
    /// The kinds of the rules this check runs, or none where nobody said.
    asked: Option<Vec<&'static str>>,
}

impl<'a> Cx<'a> {
    pub fn new(vault: &'a Vault, schema: &'a Schema) -> Self {
        Cx {
            vault,
            schema,
            memo: Memo::default(),
            asked: None,
        }
    }

    /// Whether this check runs the rule of this kind: a change runs only those at the error level, and a vault
    /// can switch any off. For a plugin that works out all its rules in one go.
    pub fn runs(&self, kind: &str) -> bool {
        self.asked.as_ref().is_none_or(|kinds| kinds.contains(&kind))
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
#[derive(Clone, Default)]
pub struct Memo(
    std::sync::Arc<
        std::sync::Mutex<
            std::collections::HashMap<std::any::TypeId, std::sync::Arc<dyn std::any::Any + Send + Sync>>,
        >,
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
#[non_exhaustive]
pub struct Finding {
    pub rel: String,
    pub message: String,
    /// Ways to mend it, if the checker knows any.
    pub fixes: Vec<Fix>,
    /// Installed actions that mend it, by id (see [`crate::action::for_finding`]).
    pub actions: Vec<&'static str>,
    /// Its fixes rest on a guess (a did-you-mean), so they wait for someone to pick them:
    /// `fix --all` leaves them alone.
    pub guess: bool,
    /// A to-do rather than an error. Set by the checker from the rule's level.
    pub warning: bool,
    /// Not about a note: the rule itself broke, so what it would have found is missing.
    pub crashed: bool,
    /// It broke only by running out of time (`crashed` too): how busy the computer was may be all
    /// that is wrong, so it says nothing about the notes.
    pub timed_out: bool,
}

/// One way to mend a finding: a small edit, written as data so that it can be shown before it is made.
/// Usually it is on one field of one note, but see [`Fix::OPS`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub struct Fix {
    /// What the user picks: `list-it`, `link-back`, `unlist`. Different for each fix of a finding.
    pub name: &'static str,
    /// The note to edit (vault path).
    pub rel: String,
    /// One of [`Fix::OPS`].
    pub op: &'static str,
    pub field: String,
    pub value: String,
}

impl Fix {
    /// What a fix can do to its note:
    ///
    /// - `add`, `set`, `remove`: put `value` in `field`, or take it out;
    /// - `relink`: links written `field` lead to `value` instead (`Name`, `Name#Heading`);
    /// - `unlink`: links in the text written `field` come off, and their words stay;
    /// - `write`: write the note called `value` that it links to, as a note with the trait `field`. With no
    ///   trait the user is asked for one;
    /// - `rename`: call it `value`;
    /// - `retype`: it has the trait `value` in place of `field`, either of which may be empty.
    ///
    /// A fix with another op, from a plugin made for a later Lorewright, is left out.
    pub const OPS: &'static [&'static str] = &[
        "add", "set", "remove", "relink", "unlink", "write", "rename", "retype",
    ];

    pub fn new(
        name: &'static str,
        rel: impl Into<String>,
        op: &'static str,
        field: impl Into<String>,
        value: impl Into<String>,
    ) -> Fix {
        Fix {
            name,
            rel: rel.into(),
            op,
            field: field.into(),
            value: value.into(),
        }
    }

    /// Whether the user has to say something first: what kind of note to write.
    pub fn asks(&self) -> bool {
        self.op == "write" && self.field.is_empty()
    }
}

impl Finding {
    pub fn new(rel: &str, message: impl Into<String>) -> Self {
        Finding {
            rel: rel.to_string(),
            message: message.into(),
            fixes: Vec::new(),
            actions: Vec::new(),
            guess: false,
            warning: false,
            crashed: false,
            timed_out: false,
        }
    }

    /// The same, with a way to mend it.
    pub fn fix(mut self, fix: Fix) -> Self {
        self.fixes.push(fix);
        self
    }

    /// The same, with its fixes left for someone to pick ([`Finding::guess`]).
    pub fn guess(mut self) -> Self {
        self.guess = true;
        self
    }

    /// The finding that stands in for a rule that broke.
    pub fn crash(message: String) -> Self {
        Finding {
            crashed: true,
            ..Finding::new("", message)
        }
    }

    /// The finding that stands in for a rule that was stopped for taking too long.
    pub fn out_of_time(message: String) -> Self {
        Finding {
            timed_out: true,
            ..Finding::crash(message)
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

/// Every rule the switched-on plugins gave, in their order.
pub fn rules() -> Vec<&'static dyn Rule> {
    crate::snapshot::current().rules.clone()
}

/// Finding kinds in report order: the order the plugins' rules were added.
pub fn order() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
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

/// What in the vault's `rules.toml` sets nothing, as lines to show: a table or key that isn't
/// `[rules]`, and an id no installed rule has. The file not reading at all is one too.
pub fn levels_trouble(root: &Path) -> Vec<String> {
    let set = match levels(root) {
        Ok(set) => set,
        Err(e) => return vec![format!("{} (so every rule is at its default)", e.trim_end())],
    };
    let text = std::fs::read_to_string(levels_path(root)).unwrap_or_default();
    let file: toml::Table = toml::from_str(&text).unwrap_or_default();
    let ids: Vec<String> = rules().iter().map(|r| slug(r.kind())).collect();
    let mut out: Vec<String> = (file.iter().filter(|(k, _)| *k != "rules"))
        .map(|(k, v)| {
            let what = if v.is_table() {
                format!("[{k}]")
            } else {
                format!("'{k}'")
            };
            format!("rules.toml: {what} sets nothing: write levels under [rules], such as broken-link-body = \"off\"")
        })
        .collect();
    out.extend(set.keys().filter(|id| !ids.contains(id)).map(|id| {
        let hint = crate::vault::closest(id, ids.iter().map(String::as_str))
            .map(|near| format!(" (did you mean '{near}'?)"))
            .unwrap_or_default();
        format!("rules.toml: no plugin that is on has a rule '{id}'{hint}")
    }));
    out
}

/// Run every rule at the vault's levels. A `rules.toml` that won't read leaves every rule at its
/// default (the CLI's `rules` command shows the error).
pub fn check(vault: &Vault, schema: &Schema) -> Findings {
    let levels = levels(&vault.root).unwrap_or_default();
    // One snapshot from start to finish, whatever is switched meanwhile.
    snapshot::with(snapshot::current(), || run(&rules(), &levels, vault, schema))
}

/// [`check`] with only the rules at the error level, for a change: it counts errors alone, so a rule that
/// only warns, however slow, needn't run before and after every edit.
pub fn check_errors(vault: &Vault, schema: &Schema) -> Findings {
    let levels = levels(&vault.root).unwrap_or_default();
    snapshot::with(snapshot::current(), || {
        let mut rules = rules();
        rules.retain(|r| level_of(*r, &levels) == Level::Error);
        run(&rules, &levels, vault, schema)
    })
}

/// How loud a rule is in a vault with these levels.
fn level_of(rule: &dyn Rule, levels: &BTreeMap<String, Level>) -> Level {
    let set = levels.get(&slug(rule.kind()));
    set.copied().unwrap_or(rule.default_level())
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
    let active: Vec<(&'static dyn Rule, Level)> = rules
        .iter()
        .map(|&r| (r, level_of(r, levels)))
        .filter(|(_, level)| *level != Level::Off)
        .collect();
    let mut cx = Cx::new(vault, schema);
    cx.asked = Some(active.iter().map(|(r, _)| r.kind()).collect());
    let mut times = vec![Timing {
        part: "setup",
        took: start.elapsed(),
        found: 0,
    }];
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
    if let Err(why) = crate::crash::catch(|| r.check(cx, &mut found)) {
        // Whatever it had found so far goes too: half a list reads like a whole one.
        found = vec![Finding::crash(format!(
            "rule '{}' crashed ({why})",
            slug(r.kind())
        ))];
    }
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
    let work = || {
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some((r, _)) = active.get(i) else { break };
            let result = run_one(*r, cx);
            *slots[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
        }
    };
    // The rules ask what is installed as this thread would.
    let now = snapshot::current();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| snapshot::with(now.clone(), work));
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

/// Errors before and after a change, for deciding whether it makes the vault worse. A rule that
/// was already broken before the change can't be compared, so it counts on neither side: its
/// crash never holds up the edit that mends it. A rule the change breaks counts as one error
/// more than it had, so a change can't slip past a rule by crashing it. A rule that ran out of
/// time on either side counts on neither: the same notes may pass on the next try.
pub fn error_counts(before: &Findings, after: &Findings) -> (usize, usize) {
    let errors =
        |f: &Findings, kind: &str| f.get(kind).map_or(0, |l| l.iter().filter(|f| !f.warning).count());
    let broke = |f: &Findings, kind: &str| f.get(kind).is_some_and(|l| l.iter().any(|f| f.crashed));
    let kinds: std::collections::BTreeSet<&str> = before.keys().chain(after.keys()).copied().collect();
    let mut out = (0, 0);
    for kind in kinds {
        let late = after.get(kind).is_some_and(|l| l.iter().any(|f| f.timed_out));
        if broke(before, kind) || late {
            continue;
        }
        let (b, a) = (errors(before, kind), errors(after, kind));
        out.0 += b;
        out.1 += if a > 0 && broke(after, kind) { b + 1 } else { a };
    }
    out
}

/// The errors `after` has and `before` hasn't, each as a line: `one-way link: Edda.md: …`.
pub fn new_errors(before: &Findings, after: &Findings) -> Vec<String> {
    let mut out = Vec::new();
    for (kind, found) in after {
        let mut old: Vec<&Finding> = before.get(kind).into_iter().flatten().collect();
        for f in found.iter().filter(|f| !f.warning) {
            // Taken out as it is matched: two alike are two errors.
            if let Some(i) = old.iter().position(|o| o.rel == f.rel && o.message == f.message) {
                old.swap_remove(i);
            } else if f.rel.is_empty() {
                out.push(format!("{kind}: {}", f.message));
            } else {
                out.push(format!("{kind}: {}: {}", f.rel, f.message));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in rule: every note is a finding.
    struct Every;
    impl Rule for Every {
        fn kind(&self) -> &'static str {
            "every note"
        }
        fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
            for n in &cx.vault.notes {
                out.push(Finding::new(&n.rel, "here"));
            }
        }
    }

    /// One that is a to-do by default.
    struct Todo;
    impl Rule for Todo {
        fn kind(&self) -> &'static str {
            "to do"
        }
        fn default_level(&self) -> Level {
            Level::Warning
        }
        fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
            for n in &cx.vault.notes {
                out.push(Finding::new(&n.rel, "later"));
            }
        }
    }

    #[test]
    fn a_rules_file_that_sets_nothing_is_told() {
        let root = std::env::temp_dir().join(format!("lw-rules-toml-{}", std::process::id()));
        std::fs::create_dir_all(root.join(".lorewright")).unwrap();
        let told = |text: &str| {
            std::fs::write(levels_path(&root), text).unwrap();
            levels_trouble(&root)
        };
        assert_eq!(told("[rules]\n"), [""; 0]);
        let of = told("top = \"off\"\n[levels]\nbroken = \"off\"\n[rules]\nno-such-rule = \"off\"\n");
        assert_eq!(of.len(), 3, "{of:?}");
        assert!(of.iter().any(|t| t.contains("[levels] sets nothing")));
        assert!(of.iter().any(|t| t.contains("'top' sets nothing")));
        assert!(of.iter().any(|t| t.contains("rule 'no-such-rule'")));
        assert!(told("[rules]\nx = \"loud\"\n")[0].contains("every rule is at its default"));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(levels_trouble(&root), [""; 0]);
    }

    #[test]
    fn new_errors_are_the_ones_a_change_adds() {
        let found = |list: &[(&str, bool)]| -> Findings {
            let f = list.iter().map(|(rel, warning)| Finding {
                warning: *warning,
                ..Finding::new(rel, "here")
            });
            BTreeMap::from([("every note", f.collect())])
        };
        let before = found(&[("A.md", false)]);
        let after = found(&[("A.md", false), ("A.md", false), ("B.md", false), ("C.md", true)]);
        assert_eq!(
            new_errors(&before, &after),
            ["every note: A.md: here", "every note: B.md: here"]
        );
    }

    #[test]
    fn vault_sets_rule_levels() {
        let root = std::env::temp_dir().join(format!("lw-check-levels-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".lorewright")).unwrap();
        std::fs::write(root.join("A.md"), "---\ncomponents: [thing]\n---\nText.\n").unwrap();
        let vault = Vault::open(&root).unwrap();
        let schema = Schema::default();
        let rules: Vec<&'static dyn Rule> = vec![&Every, &Todo];
        let lv = || levels(&root).unwrap();
        let todo = |f: &Findings| f.get("to do").cloned().unwrap_or_default();

        let found = run(&rules, &lv(), &vault, &schema);
        assert!(todo(&found)[0].warning, "a warning rule's findings are warnings");
        assert_eq!(error_count(&found), 1, "only the error rule counts");

        std::fs::write(levels_path(&root), "[rules]\nto-do = \"error\"\n").unwrap();
        let found = run(&rules, &lv(), &vault, &schema);
        assert!(!todo(&found)[0].warning);
        assert_eq!(error_count(&found), 2);

        std::fs::write(
            levels_path(&root),
            "[rules]\nto-do = \"off\"\nevery-note = \"off\"\n",
        )
        .unwrap();
        assert!(run(&rules, &lv(), &vault, &schema).is_empty());

        std::fs::write(levels_path(&root), "[rules]\nto-do = \"loud\"\n").unwrap();
        assert!(levels(&root).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_change_runs_no_rule_that_only_warns() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static RAN: AtomicUsize = AtomicUsize::new(0);
        struct Slow;
        impl Rule for Slow {
            fn kind(&self) -> &'static str {
                "slow"
            }
            fn default_level(&self) -> Level {
                Level::Warning
            }
            fn check(&self, _: &Cx, out: &mut Vec<Finding>) {
                RAN.fetch_add(1, Ordering::Relaxed);
                out.push(Finding::new("A.md", "slow"));
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::empty();
        vault.root = dir.path().to_path_buf();
        vault.put_many([("A.md", Some("a"))]);
        let snap = crate::snapshot::Snapshot {
            rules: vec![&Slow, &Every],
            ..Default::default()
        };
        snapshot::with(snap.into(), || {
            let schema = Schema::default();
            let counted = check_errors(&vault, &schema);
            assert_eq!((counted.len(), error_count(&counted)), (1, 1));
            assert_eq!(RAN.load(Ordering::Relaxed), 0);
            assert_eq!(check(&vault, &schema).len(), 2);

            // Made an error, it can refuse a change, so it runs.
            std::fs::create_dir(dir.path().join(".lorewright")).unwrap();
            std::fs::write(levels_path(dir.path()), "[rules]\nslow = \"error\"\n").unwrap();
            assert_eq!(check_errors(&vault, &schema).len(), 2);
        });
    }

    /// Crashes on a note called Bad, after finding something.
    struct Fragile;
    impl Rule for Fragile {
        fn kind(&self) -> &'static str {
            "fragile (rule)"
        }
        fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
            for n in &cx.vault.notes {
                out.push(Finding::new(&n.rel, "seen"));
                assert!(n.stem != "Bad", "can't read {}", n.stem);
            }
        }
    }

    #[test]
    fn a_crashing_rule_is_one_finding_and_the_rest_still_run() {
        let mut vault = Vault::empty();
        let text = "---\ncomponents: [thing]\n---\nText.\n";
        for n in ["A.md", "B.md"] {
            vault.put_many([(n, Some(text))]);
        }
        let mut bad = vault.clone();
        bad.put_many([("Bad.md", Some(text))]);
        let schema = Schema::default();
        let rules: Vec<&'static dyn Rule> = vec![&Fragile, &Every, &Todo];
        let look = |v: &Vault| run(&rules, &BTreeMap::new(), v, &schema);

        let (fine, broken) = (look(&vault), look(&bad));
        assert_eq!(fine["fragile (rule)"].len(), 2);
        let crash = &broken["fragile (rule)"];
        assert_eq!(crash.len(), 1);
        assert!(crash[0].crashed && !crash[0].warning);
        assert_eq!(crash[0].message, "rule 'fragile-rule' crashed (can't read Bad)");
        assert_eq!(broken["every note"].len(), 3, "the other rules still ran");
        assert_eq!(broken["to do"].len(), 3);

        // Breaking a rule makes things worse, though its two findings became one; a rule broken
        // already is left out, so mending it is never refused.
        assert_eq!(error_counts(&fine, &broken), (4, 6));
        assert_eq!(error_counts(&broken, &fine), (3, 2));
        assert_eq!(error_counts(&fine, &fine), (4, 4));

        // One that only ran out of time isn't the change's doing, whichever side it was on.
        let mut late = fine.clone();
        late.insert("fragile (rule)", vec![Finding::out_of_time("too slow".into())]);
        assert_eq!(error_counts(&fine, &late), (2, 2));
        assert_eq!(error_counts(&late, &fine), (2, 2));
        // The check itself still says so.
        assert_eq!(error_count(&late), 3);
    }

    #[test]
    fn ids_are_slugs_of_kinds() {
        assert_eq!(slug("broken link (frontmatter)"), "broken-link-frontmatter");
    }
}
