//! Actions: named, undoable changes that plugins offer for buttons, the command palette,
//! right-click menus and checker findings.
//!
//! An action never writes files itself. Its `run` gets a read-only [`ActionCx`] and the open
//! change ([`Ops`]); whoever runs it (the CLI's `act`, the app's palette) plans that change, shows
//! a dry run if asked, checks it and commits it as one undoable transaction. So every action can
//! be previewed and undone, whoever wrote it.
//!
//! Plugins hand theirs over through `Plugin::actions`; the switched-on plugins' are part of
//! the installed [`crate::snapshot`]. A checker finding names the actions that mend it
//! by id ([`Finding::actions`]), beside its plain field [`Fix`]es, which run as actions too
//! ([`for_finding`]).

use std::ops::Range;

use crate::check::{Finding, Fix};
use crate::ops::Ops;
use crate::types::Schema;
use crate::vault::Vault;

/// What an action gets to look at.
#[non_exhaustive]
pub struct ActionCx<'a> {
    pub vault: &'a Vault,
    pub schema: Option<&'a Schema>,
    /// The note it acts on (an index into `vault.notes`), if any.
    pub note: Option<usize>,
    /// The selected text in that note's body (byte offsets), for right-click actions.
    pub selection: Option<Range<usize>>,
    /// The finding it mends, for a finding's actions.
    pub finding: Option<&'a Finding>,
    /// The action's id as asked for, so one `run` can serve several (an extension's).
    pub action: &'a str,
}

impl<'a> ActionCx<'a> {
    /// A context on one note (or none), with no selection or finding.
    pub fn new(vault: &'a Vault, schema: Option<&'a Schema>, note: Option<usize>, action: &'a str) -> Self {
        ActionCx {
            vault,
            schema,
            note,
            selection: None,
            finding: None,
            action,
        }
    }

    /// The note acted on, by name.
    pub fn note_name(&self) -> Option<&'a str> {
        self.note.map(|i| self.vault.notes[i].stem.as_str())
    }
}

/// Make the change into `ops` and say what was done, in a line.
pub type Run = &'static (dyn Fn(&ActionCx, &mut Ops) -> Result<String, String> + Sync);

/// One undoable change with a name.
#[derive(Clone)]
#[non_exhaustive]
pub struct Action {
    /// Stable, as a slug: `link-back`, `claim-from-selection`. Unique among the installed actions.
    pub id: &'static str,
    /// What the button or menu entry says.
    pub label: String,
    /// One line on what it does, for the palette and `lorewright actions`.
    pub about: &'static str,
    /// Whether it is offered here (a note's traits, a selection). [`always`] when it always is.
    pub when: &'static (dyn Fn(&ActionCx) -> bool + Sync),
    pub run: Run,
}

impl Action {
    /// One that is offered everywhere.
    pub fn new(id: &'static str, label: impl Into<String>, about: &'static str, run: Run) -> Action {
        Action {
            id,
            label: label.into(),
            about,
            when: &always,
            run,
        }
    }

    /// Where it is offered.
    pub fn when(mut self, when: &'static (dyn Fn(&ActionCx) -> bool + Sync)) -> Action {
        self.when = when;
        self
    }
}

impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Action")
            .field("id", &self.id)
            .field("label", &self.label)
            .finish()
    }
}

/// An action offered everywhere.
pub fn always(_: &ActionCx) -> bool {
    true
}

/// An action offered only on a note.
pub fn on_a_note(cx: &ActionCx) -> bool {
    cx.note.is_some()
}

/// An action offered only with text selected.
pub fn with_selection(cx: &ActionCx) -> bool {
    cx.note.is_some() && cx.selection.as_ref().is_some_and(|r| !r.is_empty())
}

/// Every installed action.
pub fn all() -> Vec<Action> {
    crate::snapshot::current().actions.clone()
}

/// An installed action by id.
pub fn get(id: &str) -> Option<Action> {
    crate::snapshot::current()
        .actions
        .iter()
        .find(|a| a.id == id)
        .cloned()
}

/// The installed actions offered in this context (their `when` says yes), as the palette and a
/// note's menu list them. Finding actions are left to [`for_finding`].
pub fn offered(cx: &ActionCx) -> Vec<Action> {
    all()
        .into_iter()
        .filter(|a| {
            let here = ActionCx {
                action: a.id,
                selection: cx.selection.clone(),
                ..*cx
            };
            is_offered(a, &here)
        })
        .collect()
}

/// The actions that mend a finding: each of its field fixes, then the installed actions it names.
pub fn for_finding(f: &Finding) -> Vec<Action> {
    let mut out: Vec<Action> = f.fixes.iter().map(fix_action).collect();
    for id in &f.actions {
        if let Some(a) = get(id)
            && !out.iter().any(|x| x.id == a.id)
        {
            out.push(a);
        }
    }
    out
}

/// A field fix as an action. Its id is the fix's name (`link-back`); `run` finds that fix on the
/// finding in its context.
pub fn fix_action(fix: &Fix) -> Action {
    let what = match fix.op {
        "add" => format!(
            "Add [[{}]] to {} on {}",
            clean(&fix.value),
            fix.field,
            stem(&fix.rel)
        ),
        "remove" => format!(
            "Take [[{}]] off {} on {}",
            clean(&fix.value),
            fix.field,
            stem(&fix.rel)
        ),
        _ => format!("Set {} on {} to {}", fix.field, stem(&fix.rel), fix.value),
    };
    Action {
        id: fix.name,
        label: what,
        about: "a field edit that mends this finding",
        when: &always,
        run: &run_fix,
    }
}

fn clean(v: &str) -> &str {
    v.trim_start_matches("[[").trim_end_matches("]]")
}

fn stem(rel: &str) -> &str {
    let file = rel.rsplit('/').next().unwrap_or(rel);
    file.strip_suffix(".md").unwrap_or(file)
}

fn run_fix(cx: &ActionCx, ops: &mut Ops) -> Result<String, String> {
    let f = cx.finding.ok_or("a fix needs the finding it mends")?;
    let fix = f
        .fixes
        .iter()
        .find(|x| x.name == cx.action)
        .ok_or_else(|| format!("this finding has no fix called '{}'", cx.action))?;
    apply_fix(fix, ops)?;
    Ok(fix_action(fix).label)
}

/// Apply one field fix to an open change.
pub fn apply_fix(fix: &Fix, ops: &mut Ops) -> Result<(), String> {
    let v = std::slice::from_ref(&fix.value);
    match fix.op {
        "add" => ops.add(&fix.rel, &fix.field, v),
        "remove" => ops.remove(&fix.rel, &fix.field, v),
        _ => ops.set(&fix.rel, &fix.field, v),
    }
}

/// Whether an action's `when` says yes here. One that crashes isn't offered, and is reported.
fn is_offered(a: &Action, cx: &ActionCx) -> bool {
    crate::crash::catch(|| (a.when)(cx)).unwrap_or_else(|why| {
        crate::hook::note_trouble("actions", a.id, format!("crashed deciding if it applies ({why})"));
        false
    })
}

/// Run an action into an open change: the one way every caller runs one. An action that crashes
/// is an error like any other, and leaves none of its edits behind.
pub fn run(action: &Action, cx: &ActionCx, ops: &mut Ops) -> Result<String, String> {
    let here = ActionCx {
        action: action.id,
        selection: cx.selection.clone(),
        ..*cx
    };
    if !is_offered(action, &here) {
        return Err(format!("'{}' isn't offered here", action.id));
    }
    let mark = ops.mark();
    crate::crash::catch(|| (action.run)(&here, ops)).unwrap_or_else(|why| {
        ops.back_to(mark);
        Err(format!("the action '{}' crashed ({why})", action.id))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests-fixture")
    }

    fn stub(cx: &ActionCx, ops: &mut Ops) -> Result<String, String> {
        let name = cx.note_name().ok_or("no note")?;
        ops.set(name, "status", &["stub".into()])?;
        Ok(format!("{name} is a stub"))
    }

    fn half_done(cx: &ActionCx, ops: &mut Ops) -> Result<String, String> {
        stub(cx, ops)?;
        panic!("on purpose");
    }

    fn cannot_say(_: &ActionCx) -> bool {
        panic!("on purpose");
    }

    #[test]
    fn a_crashing_action_fails_alone() {
        let vault = Vault::open(&fixture()).unwrap();
        let schema = Schema::load(&fixture().join(".types")).unwrap();
        let action = |id, when, run| Action {
            id,
            label: id.into(),
            about: "",
            when,
            run,
        };
        let i = vault.notes.iter().position(|n| n.stem == "Millford").unwrap();
        let cx = ActionCx::new(&vault, Some(&schema), Some(i), "");
        let mut ops = Ops::new(&vault, Some(&schema), "t");
        ops.set("Millford", "tags", &["kept".into()]).unwrap();
        let e = run(&action("half", &always, &half_done), &cx, &mut ops).unwrap_err();
        assert_eq!(e, "the action 'half' crashed (on purpose)");
        // The one after it still runs, and the crashed one's half-made edit is gone.
        run(&action("unsure", &cannot_say, &stub), &cx, &mut ops).unwrap_err();
        let diff = ops.plan().diff();
        assert!(diff.contains("kept") && !diff.contains("status: stub"), "{diff}");
    }

    #[test]
    fn an_action_plans_a_change_and_a_fix_runs_as_one() {
        let vault = Vault::open(&fixture()).unwrap();
        let schema = Schema::load(&fixture().join(".types")).unwrap();
        let a = Action {
            id: "mark-stub",
            label: "Mark as a stub".into(),
            about: "",
            when: &on_a_note,
            run: &stub,
        };
        let i = vault.notes.iter().position(|n| n.stem == "Millford").unwrap();
        let mut ops = Ops::new(&vault, Some(&schema), "t");
        let said = run(&a, &ActionCx::new(&vault, Some(&schema), Some(i), ""), &mut ops).unwrap();
        assert_eq!(said, "Millford is a stub");
        let plan = ops.plan();
        assert!(plan.diff().contains("status: stub"), "{}", plan.diff());

        // Not offered without a note.
        let mut ops = Ops::new(&vault, Some(&schema), "t");
        assert!(run(&a, &ActionCx::new(&vault, Some(&schema), None, ""), &mut ops).is_err());

        let mut f = Finding::new("Millford.md", "x".into());
        f.fixes
            .push(Fix::new("list-it", "Millford.md", "add", "tags", "town"));
        let acts = for_finding(&f);
        assert_eq!(acts.len(), 1);
        assert_eq!(acts[0].id, "list-it");
        let mut cx = ActionCx::new(&vault, Some(&schema), None, "");
        cx.finding = Some(&f);
        let mut ops = Ops::new(&vault, Some(&schema), "t");
        run(&acts[0], &cx, &mut ops).unwrap();
        assert!(ops.plan().diff().contains("town"));
    }
}
