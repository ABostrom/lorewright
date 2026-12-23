//! The contract `lorewright.tasks`: a vault's tasks, and how each one stands. The Task board plugin
//! answers it from the notes with the `task` trait, so that a plugin with its own view of a page can
//! show what is still to be done there. [`line`] draws one as a line to tick off, the same everywhere.
//!
//! End a struct written out with `..Default::default()`: in later versions they may gain fields.

mod line;

pub use line::{date, day, line, names, waits};

use lorewright_plugin::contract::Function;
use serde::{Deserialize, Serialize};

pub const TASKS: &str = "lorewright.tasks";

/// The tasks asked for, in the order the board has them: by column, the top card first.
pub const LIST: Function<Which, Tasks> = Function::new(TASKS, "1.0", "list");
/// What to write in a task's note to finish it, for a panel that lets the user tick one off: the change is
/// the asker's to make.
pub const FINISH: Function<One, Fields> = Function::new(TASKS, "1.1", "finish");

/// Which tasks. All of them, unless it says otherwise.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Which {
    /// Only those about this note, by its path under the notes folder.
    pub about: Option<String>,
    /// Only those that aren't done.
    pub open: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tasks {
    pub tasks: Vec<Task>,
}

/// One task. Notes are given by their path under the notes folder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub note: String,
    pub name: String,
    /// The column of the board it is in.
    pub status: String,
    /// It is in the last column.
    pub done: bool,
    /// It is in the first column and waits for nothing.
    pub ready: bool,
    /// `urgent`, `high`, `normal` or `low`.
    pub priority: String,
    /// Whose it is, as plain words. Empty: nobody's yet.
    pub owner: String,
    /// The day it should be done by, as the note has it: `2026-12-24`.
    pub due: String,
    /// The day it was done.
    pub finished: String,
    pub tags: Vec<String>,
    /// The notes it is about.
    pub about: Vec<String>,
    /// The tasks it can't start before, and those of them that aren't done.
    pub blocked_by: Vec<String>,
    pub waiting_for: Vec<String>,
}

/// A task, by its path under the notes folder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct One {
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fields {
    /// Each field to fill in, and with what.
    pub set: Vec<(String, String)>,
    /// The fields to empty.
    pub clear: Vec<String>,
}
