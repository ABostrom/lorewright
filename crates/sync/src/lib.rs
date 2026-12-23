//! Lorewright's git and sync engine. [`git`] is plain git for any host, [`github`] GitHub's own part,
//! [`round`] a whole safe round of pull, commit and push, [`clash`] what to do when both sides changed
//! the same thing, [`history`] a note's versions, and
//! [`repo`] the code repository a vault documents.
//!
//! It is part of Lorewright, not of a plugin: it runs programs and holds the user's sign-in, which
//! nothing in a sandbox may. Plugins reach it through the contracts in `lorewright-sync-api`, which
//! [`live`] answers; the app and those contracts share what it knows of each open vault there.

pub mod clash;
pub mod git;
pub mod github;
pub mod history;
pub mod live;
pub mod repo;
pub mod round;
pub mod settings;

/// Gate before a publish or a round pushes.
pub const BEFORE: &str = "publish.before";
/// Event after a publish or a round pushed.
pub const DONE: &str = "publish.done";
