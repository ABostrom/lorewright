//! How a command's change to the notes is written: straight to the vault here ([`Disk`]), or by
//! the host when the plugin runs in its sandbox. Either way it is checked, and one step the user
//! can undo.

use lorewright_core::ops::{Change, Ops};
use lorewright_core::tx::TxError;
use lorewright_core::{Gate, Journal, Schema, Vault};

/// What the user asked for on the command line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Terms {
    /// Show what would change and write nothing.
    pub dry_run: bool,
    /// Write even if the checker finds new errors.
    pub force: bool,
}

impl Terms {
    pub const fn new(dry_run: bool, force: bool) -> Terms {
        Terms { dry_run, force }
    }
}

/// How writing a change went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    /// There was nothing to write.
    #[default]
    Unchanged,
    /// A dry run: nothing was written, and the diff is there to show.
    Shown,
    Written,
    Refused,
}

impl Outcome {
    /// The word commands print.
    pub fn word(self) -> &'static str {
        match self {
            Outcome::Unchanged => "unchanged",
            Outcome::Shown => "dry-run",
            Outcome::Written => "written",
            Outcome::Refused => "refused",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Applied {
    pub outcome: Outcome,
    /// Why it was refused, or on a dry run why it would be.
    pub why: String,
    pub files: Vec<String>,
    /// The change as a unified diff, on a dry run.
    pub diff: String,
    pub errors_before: usize,
    pub errors_after: usize,
}

/// Whatever writes a command's changes.
pub trait Writer {
    /// Check a change against the vault and write it. `Err` is a change that couldn't be tried;
    /// one that was turned down is [`Outcome::Refused`].
    fn apply(
        &self,
        vault: &Vault,
        schema: Option<&Schema>,
        change: Change,
        terms: Terms,
    ) -> Result<Applied, String>;
}

/// Writes to the vault's folder, through its journal.
pub struct Disk;

impl Writer for Disk {
    fn apply(
        &self,
        vault: &Vault,
        schema: Option<&Schema>,
        change: Change,
        terms: Terms,
    ) -> Result<Applied, String> {
        let mut ops = Ops::new(vault, schema, change.label.clone());
        if let Err(why) = ops.stage(change) {
            return Ok(Applied {
                outcome: Outcome::Refused,
                why,
                ..Default::default()
            });
        }
        let plan = ops.plan();
        let worse = plan.worse().filter(|_| !terms.force);
        let mut done = Applied {
            files: plan.edits.iter().map(|e| e.rel.clone()).collect(),
            errors_before: plan.errors_before,
            errors_after: plan.errors_after,
            ..Default::default()
        };
        if plan.is_empty() {
            return Ok(done);
        }
        if terms.dry_run {
            done.outcome = Outcome::Shown;
            done.diff = plan.diff();
            done.why = worse.unwrap_or_default();
            return Ok(done);
        }
        let journal = Journal::for_vault(&vault.root).map_err(|e| e.to_string())?;
        let gate = if terms.force { Gate::Warn } else { Gate::Block };
        match plan.commit(gate, Some(&journal)) {
            Ok(_) => done.outcome = Outcome::Written,
            Err(e) => {
                done.outcome = Outcome::Refused;
                done.why = match (&e, worse) {
                    (TxError::Worse { .. }, Some(why)) => why,
                    _ => e.to_string(),
                };
            }
        }
        Ok(done)
    }
}
