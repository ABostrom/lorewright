//! Completions: suggestions plugins offer while typing in the editor, beside the app's own
//! (links, headings, fields). A completer looks at the line up to the cursor and answers with
//! what to put in place of its end.

use crate::types::Schema;
use crate::vault::Vault;

/// Where the cursor is.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct CompleteCx<'a> {
    /// The plugin whose completer is asked (filled in by [`complete`]), so one `run` can serve
    /// several, as an extension's does.
    pub plugin: &'a str,
    pub vault: Option<&'a Vault>,
    pub schema: Option<&'a Schema>,
    /// The note being edited, by name.
    pub note: Option<&'a str>,
    /// The line up to the cursor.
    pub line: &'a str,
    /// Whether the cursor is in the frontmatter.
    pub frontmatter: bool,
}

impl<'a> CompleteCx<'a> {
    /// At the end of `line`, with no vault or note; set what is known.
    pub fn new(line: &'a str) -> Self {
        CompleteCx {
            plugin: "",
            vault: None,
            schema: None,
            note: None,
            line,
            frontmatter: false,
        }
    }
}

/// One suggestion.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Completion {
    /// What the list shows.
    pub label: String,
    /// What goes in.
    pub insert: String,
    /// How many bytes before the cursor it replaces (what has been typed of it).
    pub replace: usize,
    /// A short word beside it.
    pub detail: String,
}

impl Completion {
    /// `replace`: how many bytes before the cursor it takes the place of.
    pub fn new(label: impl Into<String>, insert: impl Into<String>, replace: usize) -> Completion {
        Completion {
            label: label.into(),
            insert: insert.into(),
            replace,
            detail: String::new(),
        }
    }

    /// A short word beside it.
    pub fn detail(mut self, word: impl Into<String>) -> Completion {
        self.detail = word.into();
        self
    }
}

/// A plugin's completer.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Completer {
    pub name: &'static str,
    pub run: &'static (dyn Fn(&CompleteCx) -> Vec<Completion> + Sync),
}

impl Completer {
    pub const fn new(
        name: &'static str,
        run: &'static (dyn Fn(&CompleteCx) -> Vec<Completion> + Sync),
    ) -> Completer {
        Completer { name, run }
    }
}

/// Whether any plugin offers completions.
pub fn any() -> bool {
    !crate::snapshot::current().completers.is_empty()
}

/// Every completer's suggestions, in plugin order. One that crashes is skipped and reported.
pub fn complete(cx: &CompleteCx) -> Vec<Completion> {
    let now = crate::snapshot::current();
    let mut out = Vec::new();
    for &(plugin, c) in &now.completers {
        let one = CompleteCx { plugin, ..*cx };
        match crate::crash::catch(|| (c.run)(&one)) {
            Ok(mut v) => {
                v.retain(|x| x.replace <= cx.line.len());
                out.extend(v);
            }
            Err(_) => crate::hook::note_trouble("complete", plugin, format!("{} crashed", c.name)),
        }
    }
    out
}
