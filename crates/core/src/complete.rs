//! Completions: suggestions plugins offer while typing in the editor, beside the app's own
//! (links, headings, fields). A completer looks at the line up to the cursor and answers with
//! what to put in place of its end.

use crate::types::Schema;
use crate::vault::Vault;

/// Where the cursor is.
#[derive(Clone, Copy)]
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

/// One suggestion.
#[derive(Clone, Debug, PartialEq, Eq)]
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

/// A plugin's completer.
#[derive(Clone, Copy)]
pub struct Completer {
    pub name: &'static str,
    pub run: &'static (dyn Fn(&CompleteCx) -> Vec<Completion> + Sync),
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
