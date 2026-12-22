//! What a panel in each role promises, so that another plugin's can take its place: layouts,
//! hand-overs and [`Saved::shared`](crate::Saved::shared) go by role, and mean the same whoever fills
//! it.
//!
//! These roles are Lorewright's. A plugin with a panel of a new kind names the role after itself,
//! `<plugin id>.<name>`, and it can be added here once a second plugin wants to fill it. A key may be
//! added to a role, and a mode to a list, at any time; none changes its meaning. A panel ignores a
//! mode it doesn't have.

pub struct Role {
    pub name: &'static str,
    /// What the user has it for.
    pub about: &'static str,
    /// Its `mode`s, the first the one it starts in: which of its views it shows. Empty when it has one.
    pub modes: &'static [&'static str],
    /// Whether it keeps a `query`, in the query language, and narrows itself to the notes matching:
    /// the one typed in it or the one another panel handed it ([`crate::Event::Query`]). An empty
    /// query is every note.
    pub query: bool,
}

pub const ROLES: &[Role] = &[
    role(
        "outliner",
        "The vault's folders and notes, to find and arrange them",
        &[],
        false,
    ),
    role(
        "details",
        "The open note's traits and fields, to read and change them",
        &[],
        false,
    ),
    role(
        "content-browser",
        "Notes by trait and query, to find many at once",
        &["grid", "table"],
        true,
    ),
    role(
        "graph",
        "How the open note is linked to others",
        &["around", "references", "chains"],
        true,
    ),
    role(
        "family",
        "The open note's kin and house",
        &["tree", "kin", "tensions", "house", "succession"],
        false,
    ),
    role(
        "claims",
        "What is said of the open note, and who believes it",
        &["note", "all"],
        false,
    ),
    role(
        "calendar",
        "The world's days, and what happened on them",
        &["month", "year"],
        false,
    ),
    role("timeline", "Dated notes in the order they happened", &[], true),
    role(
        "map",
        "Places where they are, and where the open note is",
        &[],
        true,
    ),
    role(
        "generate",
        "Drafts of new notes, made by the vault's generators",
        &[],
        false,
    ),
    role("handout", "The open note as the players will get it", &[], false),
    role("history", "The open note's older versions", &[], false),
    role("sync", "What is to be published, and what came in", &[], false),
];

const fn role(name: &'static str, about: &'static str, modes: &'static [&'static str], query: bool) -> Role {
    Role {
        name,
        about,
        modes,
        query,
    }
}

/// Lorewright's role of this name.
pub fn known(name: &str) -> Option<&'static Role> {
    ROLES.iter().find(|r| r.name == name)
}

impl Role {
    /// What a panel in this role keeps that another couldn't make sense of.
    pub fn problems(&self, saved: &crate::Saved) -> Vec<String> {
        let mut out = Vec::new();
        for (key, value) in &saved.shared.0 {
            match (key.as_str(), value) {
                ("mode", crate::Value::Text(m)) if self.modes.contains(&m.as_str()) => {}
                ("query", crate::Value::Text(_)) if self.query => {}
                _ => out.push(format!(
                    "a '{}' panel doesn't share {key} = {value:?}: keep it in `own`",
                    self.name
                )),
            }
        }
        out
    }
}
