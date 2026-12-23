//! What Lorewright's git and sync engine does for plugins, as three contracts:
//!
//! - `lorewright.sync` ([`LOOK`] to [`REFS`]): what has changed in the vault, publish it, bring in
//!   what changed elsewhere;
//! - `lorewright.history` ([`VERSIONS`] to [`SINCE`]): every saved version of a note. It only reads;
//! - `lorewright.repo` ([`REPOSITORY`] to [`CHANGED`]): the code repository a vault documents. It only
//!   reads, and only names: which files there are and which changed, never what is in one.
//!
//! The engine runs the user's own `git` with their sign-in, which nothing in a sandbox can. It alone
//! decides what is safe: it never forces a push, never commits a file it wasn't given, leaves no
//! merge half done, and holds a push back when a plugin refuses it (`publish.before`).
//!
//! In the app the engine also syncs in the background, and keeps every panel told of how things
//! stand through the shared value [`STATE`]: a panel reads that and never has to look for itself.
//! [`LOOK`] is for a command, where there is no app.
//!
//! The functions wait for git, and most for the network. A panel asks them from a job.
//!
//! Notes are named by their path under the notes folder (`People/Edda Vey.md`), as everywhere. A
//! *file* is anything in the vault, by its path from the vault's root (`docs/People/Edda Vey.md`,
//! `maps/world.json`). Only a reader who may see everything is answered: old versions and changed
//! files can hold what others mustn't see. Under `--dry-run` what would change something is refused.

use lorewright_core::Vault;
pub use lorewright_core::merge::{Pick, Piece, Spot};
use lorewright_plugin::contract::Function;
use serde::{Deserialize, Serialize};

pub const SYNC: &str = "lorewright.sync";
pub const HISTORY: &str = "lorewright.history";
pub const REPO: &str = "lorewright.repo";

/// The shared value (`Cx::shared`) that holds a [`State`]. Lorewright sets it whenever it changes.
pub const STATE: &str = "lorewright.sync/state";

/// What has changed, read from git now.
pub const LOOK: Function<Look, Status> = Function::new(SYNC, "1.0", "look");
/// Bring in what changed elsewhere. Nothing changes when somebody has to choose first ([`CLASHES`]).
pub const PULL: Function<All, Done> = Function::new(SYNC, "1.0", "pull");
/// Commit these files and nothing else, bring in what changed elsewhere, and push. With no files,
/// push what is committed already.
pub const PUBLISH: Function<Publish, Done> = Function::new(SYNC, "1.0", "publish");
/// One whole round, as background sync does it: see [`Round`].
pub const ROUND: Function<Round, Report> = Function::new(SYNC, "1.0", "round");
/// Publish to this address from now on.
pub const CONNECT: Function<Connect, Done> = Function::new(SYNC, "1.0", "connect");
/// How the vault syncs. The engine keeps it in `.lorewright/sync.toml`.
pub const SETTINGS: Function<All, Settings> = Function::new(SYNC, "1.0", "settings");
/// Change how the vault syncs, and answer how it does then.
pub const CONFIGURE: Function<Configure, Settings> = Function::new(SYNC, "1.0", "configure");
/// Where the branch was before changes came in, newest first, to go back to.
pub const REFS: Function<All, Vec<SafetyRef>> = Function::new(SYNC, "1.0", "refs");
/// The files that changed both here and elsewhere in a way that somebody has to choose between, and
/// the ones settled lately. Looking changes nothing. Since 1.1.
pub const CLASHES: Function<All, Clashes> = Function::new(SYNC, "1.1", "clashes");
/// Bring in what changed elsewhere with these choices, one for every clash, and push. Refused, with
/// nothing changed, when a clash has none or isn't what it was when it was chosen. Since 1.1.
pub const SETTLE: Function<Settle, Report> = Function::new(SYNC, "1.1", "settle");

/// Every saved version of a note, newest first, followed back through moves.
pub const VERSIONS: Function<Of, Vec<Version>> = Function::new(HISTORY, "1.0", "versions");
/// The version of a note that somebody means by `3`, `a1b2c3d` or `session-4`.
pub const FIND: Function<Which, Version> = Function::new(HISTORY, "1.0", "find");
/// A file's text at a commit, with plain line ends.
pub const TEXT: Function<At, Text> = Function::new(HISTORY, "1.0", "text");
/// Notes deleted and not back since, newest first.
pub const DELETED: Function<All, Vec<Deleted>> = Function::new(HISTORY, "1.0", "deleted");
/// Notes new, changed, moved or deleted since a day or a commit, unsaved edits included.
pub const SINCE: Function<Since, Vec<Changed>> = Function::new(HISTORY, "1.0", "since");

/// The repository a vault documents: the one that holds the vault, or the one that the vault's
/// `.lorewright/repo.toml` names. Refused when there is none, or when it holds the home folder.
pub const REPOSITORY: Function<All, Repository> = Function::new(REPO, "1.0", "repository");
/// Whether a commit, tag or branch is in the repository, and which commit that is.
pub const COMMIT: Function<Named, Commit> = Function::new(REPO, "1.0", "commit");
/// The same for many names in one go, which costs no more than one. Since 1.2.
pub const COMMITS: Function<Names, Commits> = Function::new(REPO, "1.2", "commits");
/// The files under a folder of the repository: those git keeps, and new ones it doesn't ignore.
/// Since 1.1 it can be asked for several folders at once.
pub const FILES: Function<Under, Files> = Function::new(REPO, "1.1", "files");
/// The files that differ between a commit and the one checked out, whether changed, new or gone.
/// Edits not committed yet don't count. Since 1.1 it can be asked for some folders alone, which in a
/// big repository is many times faster.
pub const CHANGED: Function<Differs, Files> = Function::new(REPO, "1.1", "changed");

/// Nothing to say about what is asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct All {}

/// How things stand, for panels.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// None until git has been read, or while it can't be (then `error` says why).
    pub status: Option<Status>,
    pub error: String,
    /// What is running now, whoever started it (`Syncing…`). Another change is refused meanwhile.
    pub busy: Option<String>,
    pub settings: Settings,
    /// What the last round did, since the vault was opened.
    pub last: Option<Report>,
    /// Why the last round couldn't be done at all; empty when it was.
    pub trouble: String,
    /// What waits for somebody to choose, if anything does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clashing: Option<Clashing>,
}

/// That there are clashes. [`CLASHES`] has what is in them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Clashing {
    pub files: Vec<String>,
    /// Names the two states that clash: when it is another, so are the clashes.
    pub between: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Clashes {
    pub files: Vec<Clash>,
    /// Newest first.
    pub settled: Vec<Settled>,
}

/// A file that changed both here and elsewhere.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Clash {
    pub file: String,
    /// Names the two versions: a choice holds only for those.
    pub id: String,
    pub mine: Side,
    pub theirs: Side,
    /// A note's text put together, with a spot wherever somebody has to choose. Empty when it can
    /// only be one version or the other: a note one side deleted, a picture, a map.
    pub pieces: Vec<Piece>,
}

impl Clash {
    /// How many choices it takes.
    pub fn choices(&self) -> usize {
        lorewright_core::merge::spots(&self.pieces).count().max(1)
    }

    /// Whether these picks settle it.
    pub fn takes(&self, picks: &[Pick]) -> bool {
        match self.pieces.is_empty() {
            true => matches!(picks, [Pick::Mine | Pick::Theirs]),
            false => lorewright_core::merge::compose(&self.pieces, picks).is_some(),
        }
    }

    /// What the file is with these picks. None when they don't settle it, when it is gone then, or
    /// when it isn't text.
    pub fn text(&self, picks: &[Pick]) -> Option<String> {
        if !self.pieces.is_empty() {
            return lorewright_core::merge::compose(&self.pieces, picks);
        }
        match picks {
            [Pick::Mine] => self.mine.text.clone(),
            [Pick::Theirs] => self.theirs.text.clone(),
            _ => None,
        }
    }
}

/// One side's version of a file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Side {
    /// `new`, `changed` or `deleted`.
    pub change: String,
    /// Who changed it last on this side, and when: `2026-12-23 12:04`.
    pub who: String,
    pub when: String,
    /// None when it is deleted, or isn't text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settle {
    pub choices: Vec<Choice>,
}

/// How one [`Clash`] is settled.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub file: String,
    /// The clash's own.
    pub id: String,
    /// One for each spot, in order; or a single one for a clash without.
    pub picks: Vec<Pick>,
}

/// A clash that was settled here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settled {
    pub clash: Clash,
    pub picks: Vec<Pick>,
    /// `2026-12-23 12:04`.
    pub when: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// Ask the remote what is new first. Without, `behind` is as of the last time.
    pub fetch: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub branch: String,
    /// Where it publishes to; None while there is nowhere.
    pub remote: Option<Remote>,
    /// Commits here and not there, and there and not here.
    pub ahead: usize,
    pub behind: usize,
    pub changes: Vec<Change>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remote {
    pub name: String,
    pub url: String,
    /// The service it is on, when Lorewright knows it: `GitHub`.
    pub service: Option<String>,
}

/// A file that differs from the last commit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Change {
    pub file: String,
    /// `new`, `changed`, `renamed` or `deleted`.
    pub change: String,
    /// Changed through Lorewright, or since the vault was opened: most likely meant to go out.
    pub fresh: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Publish {
    pub files: Vec<String>,
    /// The commit's message; empty, one naming the files.
    pub message: String,
}

/// How something went, in a line to show.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Done {
    pub line: String,
}

/// Pull, commit these files and push. What stops one step is said in the [`Report`], and the
/// rest goes on as far as is safe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Round {
    pub files: Vec<String>,
    /// As background sync does it: the files Lorewright has written since the last round too, and
    /// committing and pushing only as far as [`Settings`] say.
    pub auto: bool,
    pub message: String,
    pub push: bool,
}

/// What a round did.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Report {
    /// Lock files moved aside (left by a git that crashed).
    pub unlocked: Vec<String>,
    /// The remote couldn't be reached: commits wait for the next round.
    pub offline: bool,
    /// Commits brought in.
    pub pulled: usize,
    /// The ref holding where the branch was before changes came in.
    pub safety_ref: Option<String>,
    /// Files committed.
    pub committed: usize,
    /// Commits published.
    pub pushed: usize,
    /// Clashes settled.
    pub settled: usize,
    /// Why something waited (a conflict, checker errors, git refusing).
    pub waiting: Vec<String>,
}

impl Report {
    /// What went out and came in, for a job's last word.
    pub fn moved(&self) -> String {
        match (self.committed, self.pulled) {
            (0, 0) => "Nothing to send or bring in".into(),
            (c, 0) => format!("Sent {c} file(s)"),
            (0, p) => format!("Brought in {p} file(s)"),
            (c, p) => format!("Sent {c} file(s), brought in {p}"),
        }
    }

    /// It all in one line.
    pub fn line(&self) -> String {
        let mut said = Vec::new();
        if self.offline {
            said.push("offline: will try again".to_string());
        }
        if self.settled > 0 {
            said.push(format!("settled {}", self.settled));
        }
        if self.pulled > 0 {
            said.push(format!("brought in {}", self.pulled));
        }
        if self.committed > 0 {
            said.push(format!("saved {} file(s)", self.committed));
        }
        if self.pushed > 0 {
            said.push(format!("published {}", self.pushed));
        }
        said.extend(self.waiting.iter().cloned());
        if said.is_empty() {
            "in step".into()
        } else {
            said.join("; ")
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Connect {
    pub url: String,
}

/// `.lorewright/sync.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Sync in the background while the app is open.
    pub auto: bool,
    pub every_minutes: u64,
    /// Commit what Lorewright writes.
    pub commit: bool,
    pub push: bool,
    /// The remote to publish to, by name. Unset: GitHub's, the upstream, or `origin`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            auto: false,
            every_minutes: 5,
            commit: true,
            push: true,
            remote: None,
        }
    }
}

/// Changes to the [`Settings`]: what is left out stays as it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Configure {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub every_minutes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub push: Option<bool>,
    /// Empty to unset it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
}

impl Configure {
    pub fn apply(self, to: &mut Settings) {
        let Configure {
            auto,
            every_minutes,
            commit,
            push,
            remote,
        } = self;
        to.auto = auto.unwrap_or(to.auto);
        to.every_minutes = every_minutes.unwrap_or(to.every_minutes);
        to.commit = commit.unwrap_or(to.commit);
        to.push = push.unwrap_or(to.push);
        if let Some(name) = remote {
            to.remote = (!name.is_empty()).then_some(name);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SafetyRef {
    pub name: String,
    pub commit: String,
    pub subject: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Of {
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Which {
    pub note: String,
    /// Its number in [`VERSIONS`], or a commit, tag or branch: then the version current at that time.
    pub version: String,
}

/// One commit that touched a note.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Version {
    /// 1 for the newest, counting back.
    pub n: usize,
    pub sha: String,
    pub short: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub author: String,
    pub subject: String,
    /// The note's file then: it differs if the note was moved since.
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct At {
    /// A commit, or any other name git has for one.
    pub commit: String,
    pub file: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Text {
    pub text: String,
}

/// A note that was deleted and is not back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deleted {
    pub name: String,
    /// Its file when it went.
    pub path: String,
    /// The commit that deleted it: `<sha>^` still has it.
    pub sha: String,
    pub date: String,
    pub subject: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Since {
    /// `2026-12-01`, `3 days ago`, or a commit, tag or branch.
    pub when: String,
}

/// A note changed since some point, and how.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Changed {
    /// `new`, `changed`, `deleted` or `moved`.
    pub change: String,
    /// Its file (the new one, for a move).
    pub path: String,
    /// The old file, for a move.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

/// The code repository a vault documents.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Repository {
    /// Its folder on this computer, with `/` between names. For telling a path typed in full from one
    /// inside the repository: nothing in a sandbox can read it.
    pub root: String,
    /// The commit checked out, in full.
    pub commit: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Named {
    /// A commit, tag or branch.
    pub commit: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Commit {
    /// Its full name; None when the repository has no such commit.
    pub sha: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Names {
    /// Commits, tags or branches.
    pub commits: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Commits {
    /// The full name of each asked for, in the same order; None when the repository has no such commit.
    pub shas: Vec<Option<String>>,
}

/// End one written out with `..Default::default()`: it may gain fields.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Under {
    /// A folder or a file, from the repository's root (`src/ball`); empty for all of it. It names
    /// just that: a `*` in it is a star.
    pub folder: String,
    /// More of them, for one answer about all. With `folder` empty, only these.
    pub folders: Vec<String>,
}

/// End one written out with `..Default::default()`: it may gain fields.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Differs {
    /// A commit, tag or branch.
    pub commit: String,
    /// Only files in these folders (or these files), named as [`Under`] names them. Empty for all.
    pub folders: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Files {
    /// By path from the repository's root, with `/` between names.
    pub files: Vec<String>,
}

/// The notes' folder from the vault's root, ending in `/` (`docs/`), or empty when it is the root.
pub fn notes_folder(vault: &Vault) -> String {
    let docs = vault.docs.strip_prefix(&vault.root).unwrap_or(&vault.docs);
    let docs = docs.to_string_lossy().replace('\\', "/");
    match docs.trim_end_matches('/') {
        "" => String::new(),
        docs => format!("{docs}/"),
    }
}

/// The file of the note at `path` under the notes folder.
pub fn file_of(vault: &Vault, path: &str) -> String {
    notes_folder(vault) + path
}

/// The path under the notes folder of a file, when it is in there.
pub fn note_of(vault: &Vault, file: &str) -> Option<String> {
    file.strip_prefix(&notes_folder(vault)).map(str::to_string)
}
