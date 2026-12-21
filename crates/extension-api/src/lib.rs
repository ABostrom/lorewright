//! Write a Lorewright extension in Rust.
//!
//! An extension is a crate built as a `cdylib` for `wasm32-wasip2`. It implements [`Extension`]
//! and names its type with [`register_extension!`]; its `extension.toml` declares the checks and
//! commands it answers for. Lorewright runs it sandboxed: it reads the vault through [`vault`]
//! and nothing else (no files, network or clock).
//!
//! ```ignore
//! use lorewright_extension_api::{self as lw, Extension, Finding};
//!
//! struct Stubs;
//!
//! impl Extension for Stubs {
//!     fn new() -> Self {
//!         Stubs
//!     }
//!
//!     fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
//!         match check {
//!             "stub-in-canon" => Ok(Vec::new()),
//!             _ => Err(format!("no check called {check}")),
//!         }
//!     }
//! }
//!
//! lw::register_extension!(Stubs);
//! ```

// wit-bindgen's export glue takes a record's fields as separate arguments.
#![allow(clippy::too_many_arguments)]

use std::sync::OnceLock;

wit_bindgen::generate!({
    // `register_extension!` exports this itself, so it can make the extension first.
    skip: ["init-extension"],
    path: "./wit/since_v0.1.1",
});

pub use lorewright::extension::types::{Audience, BodyEdit, Edit, FieldEdit, Level, NewNote, UiKind};

/// What an exporter is handed: the notes picked for one audience, with what that audience
/// mustn't see already cut. The same shape as `lorewright export json`'s `lore.json`, plus each
/// note's text as HTML.
pub mod bundle {
    use serde::Deserialize;
    pub use serde_json::{Map, Value};

    #[derive(Debug, Clone, Deserialize)]
    pub struct Bundle {
        /// `public` or `gm`.
        pub audience: String,
        /// The traits (components) the exported notes have.
        #[serde(default)]
        pub traits: Vec<String>,
        /// The exported notes, sorted by name.
        pub notes: Vec<Note>,
    }

    #[derive(Debug, Clone, Deserialize)]
    pub struct Note {
        pub name: String,
        /// Its path in the vault: `Geography/Pyrosia/Pyrosia.md`.
        pub path: String,
        pub traits: Vec<String>,
        /// Frontmatter fields: a string, or an array of strings for a list. Links are names.
        #[serde(default)]
        pub fields: Map<String, Value>,
        /// For each field that links to other exported notes, their names.
        #[serde(default)]
        pub links: Map<String, Value>,
        /// The text in Markdown; `[[links]]` remain only to other exported notes.
        pub text: String,
        /// The text as HTML; a link to another exported note is
        /// `<a class="wl" href="#/n/<Name>">`, the name percent-encoded.
        #[serde(default)]
        pub html: String,
    }

    impl Note {
        /// A field as text: a list joined with `, `.
        pub fn field(&self, name: &str) -> Option<String> {
            match self.fields.get(name)? {
                Value::String(s) => Some(s.clone()),
                Value::Array(a) => Some(a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", ")),
                other => Some(other.to_string()),
            }
        }
    }

    /// Read the bundle text an exporter is called with.
    pub fn parse(text: &str) -> Result<Bundle, String> {
        serde_json::from_str(text).map_err(|e| format!("export bundle: {e}"))
    }
}

impl OutFile {
    /// A file at `path` (inside the export folder, `/` separated).
    pub fn new(path: impl Into<String>, contents: impl Into<Vec<u8>>) -> Self {
        OutFile {
            path: path.into(),
            contents: contents.into(),
        }
    }
}

/// The version of the interface this crate builds against.
pub const API_VERSION: &str = "0.1.1";

/// Read the vault. Notes are named by their name, which is unique across a vault.
/// The code repository the vault documents, through git, read-only. Needs
/// `capabilities = ["repo"]` in extension.toml; without it every call is an error.
pub mod repo {
    use crate::lorewright::extension::repo as host;

    /// The repository's root folder.
    pub fn root() -> Result<String, String> {
        host::root()
    }

    /// The commit checked out, as a full hash.
    pub fn head() -> Result<String, String> {
        host::head()
    }

    /// Whether `rev` names a commit.
    pub fn has_commit(rev: &str) -> bool {
        host::has_commit(rev)
    }

    /// Files under a folder (`""` for all), `/`-separated from the root: tracked, and new ones
    /// git doesn't ignore.
    pub fn files(prefix: &str) -> Result<Vec<String>, String> {
        host::files(prefix)
    }

    /// Files whose content differs between `rev` and the commit checked out.
    pub fn changed_since(rev: &str) -> Result<Vec<String>, String> {
        host::changed_since(rev)
    }
}

/// Path globs as `.gitignore`-style wikis write them: `*` within a folder, `**` across folders,
/// `?` one character.
pub mod glob {
    /// Whether `path` matches `pattern`.
    pub fn matches(pattern: &str, path: &str) -> bool {
        fn go(p: &[u8], s: &[u8]) -> bool {
            if p.is_empty() {
                return s.is_empty();
            }
            if p.starts_with(b"**/") {
                // Zero folders, or any number of whole ones.
                if go(&p[3..], s) {
                    return true;
                }
                return s
                    .iter()
                    .enumerate()
                    .any(|(i, &c)| c == b'/' && go(&p[3..], &s[i + 1..]));
            }
            if p.starts_with(b"**") {
                return (0..=s.len()).any(|i| go(&p[2..], &s[i..]));
            }
            match p[0] {
                b'*' => (0..=s.len())
                    .take_while(|&i| i == 0 || s[i - 1] != b'/')
                    .any(|i| go(&p[1..], &s[i..])),
                b'?' => !s.is_empty() && s[0] != b'/' && go(&p[1..], &s[1..]),
                c => !s.is_empty() && s[0] == c && go(&p[1..], &s[1..]),
            }
        }
        go(pattern.as_bytes(), path.as_bytes())
    }

    /// The folder a pattern can only match inside: everything before its first wildcard, up to
    /// the last `/`. `Source/Ball/**` gives `Source/Ball`.
    pub fn base(pattern: &str) -> &str {
        let cut = pattern.find(['*', '?', '[']).unwrap_or(pattern.len());
        match pattern[..cut].rfind('/') {
            Some(i) if cut < pattern.len() => &pattern[..i],
            _ if cut < pattern.len() => "",
            _ => pattern,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn globs() {
            assert!(matches("A/**", "A/b/c.h"));
            assert!(matches("A/*/X.*", "A/Public/X.h"));
            assert!(!matches("A/*/X.*", "A/Public/Deep/X.h"));
            assert!(matches("A/**/X.h", "A/X.h"));
            assert!(matches("A/**/X.h", "A/b/c/X.h"));
            assert!(matches("Config/Tags/*.ini", "Config/Tags/Ball.ini"));
            assert!(!matches("Config/Tags/*.ini", "Config/Tags/Sub/Ball.ini"));
            assert!(matches("a?c", "abc") && !matches("a?c", "a/c"));
            assert_eq!(base("Source/Ball/**"), "Source/Ball");
            assert_eq!(base("Source/*/X.*"), "Source");
            assert_eq!(
                base("Config/DefaultGameplayTags.ini"),
                "Config/DefaultGameplayTags.ini"
            );
            assert_eq!(base("*.md"), "");
        }
    }
}

pub mod vault {
    use crate::lorewright::extension::vault as host;

    /// Every note's name, in vault order.
    pub fn note_names() -> Vec<String> {
        host::note_names()
    }

    /// A note's path from the vault's root.
    pub fn note_path(note: &str) -> Option<String> {
        host::note_path(note)
    }

    /// The note's components.
    pub fn components(note: &str) -> Vec<String> {
        host::components(note)
    }

    /// Whether the note has a component.
    pub fn has_component(note: &str, component: &str) -> bool {
        host::components(note)
            .iter()
            .any(|c| c.eq_ignore_ascii_case(component))
    }

    /// The frontmatter keys a note has, in file order.
    pub fn field_names(note: &str) -> Vec<String> {
        host::field_names(note)
    }

    /// A frontmatter field's raw text, as written.
    pub fn field(note: &str, name: &str) -> Option<String> {
        host::field(note, name)
    }

    /// A field's values, one per list item, with quotes and `[[ ]]` taken off.
    pub fn field_values(note: &str, name: &str) -> Vec<String> {
        host::field_values(note, name)
    }

    /// The note's text below the frontmatter.
    pub fn body(note: &str) -> Option<String> {
        host::body(note)
    }

    /// Names of the notes this note links to.
    pub fn links(note: &str) -> Vec<String> {
        host::links(note)
    }

    /// Notes matching a Lorewright query, by name.
    pub fn query(expr: &str) -> Result<Vec<String>, String> {
        host::query(expr)
    }

    /// Every note matching a query (`""` for all), with the fields asked for, in one call:
    /// much faster than `query` and a `field_values` per note. `"components"` as a field gives
    /// the note's components. Needs Lorewright with API 0.1.1.
    pub fn rows(expr: &str, fields: &[&str]) -> Result<Vec<Row>, String> {
        let fields: Vec<String> = fields.iter().map(|f| f.to_string()).collect();
        host::rows(expr, &fields)
    }

    pub use host::Row;
}

impl Finding {
    /// A finding on a note.
    pub fn new(note: impl Into<String>, message: impl Into<String>) -> Self {
        Finding {
            note: note.into(),
            message: message.into(),
            actions: Vec::new(),
        }
    }

    /// Offer one of this extension's actions (`[actions.<id>]`) to mend it.
    pub fn with_action(mut self, id: impl Into<String>) -> Self {
        self.actions.push(id.into());
        self
    }
}

impl Edit {
    /// Set a field on a note (by name) to these values.
    pub fn set(note: impl Into<String>, field: impl Into<String>, values: &[&str]) -> Self {
        Edit::Set(field_edit(note, field, values))
    }

    /// Add these values to a list field.
    pub fn add(note: impl Into<String>, field: impl Into<String>, values: &[&str]) -> Self {
        Edit::Add(field_edit(note, field, values))
    }

    /// Take these values off a list field.
    pub fn remove(note: impl Into<String>, field: impl Into<String>, values: &[&str]) -> Self {
        Edit::Remove(field_edit(note, field, values))
    }

    /// Replace a note's text below the frontmatter.
    pub fn set_body(note: impl Into<String>, text: impl Into<String>) -> Self {
        Edit::SetBody(BodyEdit {
            note: note.into(),
            text: text.into(),
        })
    }

    /// Make a note from its traits' templates, in the usual folder for its first trait.
    pub fn create(name: impl Into<String>, traits: &[&str], fields: &[(&str, &[&str])]) -> Self {
        Edit::Create(NewNote {
            name: name.into(),
            traits: traits.iter().map(|t| t.to_string()).collect(),
            folder: String::new(),
            fields: fields
                .iter()
                .map(|(k, v)| (k.to_string(), v.iter().map(|x| x.to_string()).collect()))
                .collect(),
        })
    }
}

fn field_edit(note: impl Into<String>, field: impl Into<String>, values: &[&str]) -> FieldEdit {
    FieldEdit {
        note: note.into(),
        field: field.into(),
        values: values.iter().map(|v| v.to_string()).collect(),
    }
}

impl UiNode {
    fn of(kind: UiKind, text: impl Into<String>, target: impl Into<String>) -> Self {
        UiNode {
            kind,
            text: text.into(),
            target: target.into(),
            depth: 0,
        }
    }
    pub fn heading(text: impl Into<String>) -> Self {
        Self::of(UiKind::Heading, text, "")
    }
    pub fn text(text: impl Into<String>) -> Self {
        Self::of(UiKind::Text, text, "")
    }
    pub fn muted(text: impl Into<String>) -> Self {
        Self::of(UiKind::Muted, text, "")
    }
    /// A link to a note, by name.
    pub fn note(name: impl Into<String>) -> Self {
        let n = name.into();
        Self::of(UiKind::Note, n.clone(), n)
    }
    /// A button running one of this extension's actions on the open note.
    pub fn action(label: impl Into<String>, action: impl Into<String>) -> Self {
        Self::of(UiKind::Action, label, action)
    }
    pub fn field(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::of(UiKind::Field, name, value)
    }
    pub fn divider() -> Self {
        Self::of(UiKind::Divider, "", "")
    }
    /// Indented this many steps.
    pub fn at(mut self, depth: u32) -> Self {
        self.depth = depth;
        self
    }
}

impl Hidden {
    /// Lines `start..end` of the body kept from `from` and every audience less trusted.
    pub fn new(lines: std::ops::Range<u32>, from: Audience) -> Self {
        Hidden {
            start: lines.start,
            end: lines.end,
            from,
        }
    }
}

impl ImportedNote {
    /// A note to bring in, with these traits; set `folder`, `fields` and `body` as needed.
    pub fn new(name: impl Into<String>, traits: &[&str]) -> Self {
        ImportedNote {
            name: name.into(),
            traits: traits.iter().map(|t| t.to_string()).collect(),
            folder: String::new(),
            fields: Vec::new(),
            body: String::new(),
        }
    }

    /// Add a field (a scalar is one value).
    pub fn field(mut self, name: &str, values: &[&str]) -> Self {
        self.fields
            .push((name.to_string(), values.iter().map(|v| v.to_string()).collect()));
        self
    }
}

impl ActionResult {
    /// What an action did: a line to show and the edits to make.
    pub fn new(message: impl Into<String>, edits: Vec<Edit>) -> Self {
        ActionResult {
            message: message.into(),
            edits,
        }
    }
}

/// A Lorewright extension. Implement only what its extension.toml declares.
pub trait Extension: Send + Sync {
    /// Make the extension. Called once, when it loads.
    fn new() -> Self
    where
        Self: Sized;

    /// Run the checker rule declared as `[checks.<check>]`.
    fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
        Err(format!("this extension has no check called '{check}'"))
    }

    /// Run the command declared as `[commands.<command>]` with the words after its name.
    /// Return what to print; give JSON when `json` is set.
    fn run_command(&self, command: &str, args: &[String], json: bool) -> Result<String, String> {
        let _ = (args, json);
        Err(format!("this extension has no command called '{command}'"))
    }

    /// Run the action declared as `[actions.<action>]`: say which edits to make. Lorewright makes
    /// them as one change the user can preview and undo. `cx` names the note, the selected text
    /// and the finding it was asked for.
    fn run_action(&self, action: &str, cx: &ActionContext) -> Result<ActionResult, String> {
        let _ = cx;
        Err(format!("this extension has no action called '{action}'"))
    }

    /// The lines of the panel declared as `[panels.<panel>]`, for the open note.
    fn run_panel(&self, panel: &str, note: Option<&str>) -> Result<Vec<UiNode>, String> {
        let _ = note;
        Err(format!("this extension has no panel called '{panel}'"))
    }

    /// Draw a ```` ```<lang> ```` block declared as `[renderers.<lang>]`, as Markdown.
    fn run_render(&self, lang: &str, code: &str) -> Result<String, String> {
        let _ = code;
        Err(format!("this extension draws no '{lang}' blocks"))
    }

    /// Suggestions while typing (extension.toml: `completions = true`). `line` is the line up
    /// to the cursor.
    fn run_complete(&self, note: Option<&str>, line: &str, frontmatter: bool) -> Vec<Completion> {
        let _ = (note, line, frontmatter);
        Vec::new()
    }

    /// Run the build step declared as `[build_steps.<step>]`: the edits to join the build's
    /// change, and a line for its report. `notes`: the `--note` names, empty for all.
    fn run_build_step(&self, step: &str, notes: &[String]) -> Result<ActionResult, String> {
        let _ = notes;
        Err(format!("this extension has no build step called '{step}'"))
    }

    /// Answer at a hook point listed in extension.toml's `hooks`: [`HookResult::Pass`],
    /// `Refuse` at a gate, `Text` at a pipeline, `Edits` at an event.
    fn run_hook(&self, point: &str, files: &[String], text: Option<&str>) -> Result<HookResult, String> {
        let _ = (point, files, text);
        Ok(HookResult::Pass)
    }

    /// The lines of a note's body an audience mustn't read (0-based, end excluded), when
    /// extension.toml sets `[visibility] code = true`. For hiding by callout type or title, a
    /// `[[hide]]` rule in extension.toml needs no code. The vault can't be read here.
    fn run_visibility(&self, body: &str) -> Result<Vec<Hidden>, String> {
        let _ = body;
        Ok(Vec::new())
    }

    /// Run the importer declared as `[importers.<importer>]`: turn the files read for it into
    /// notes. Lorewright makes them as one change the user can preview and undo.
    fn run_import(
        &self,
        importer: &str,
        files: &[InFile],
        options: &std::collections::BTreeMap<String, String>,
    ) -> Result<Vec<ImportedNote>, String> {
        let _ = (files, options);
        Err(format!("this extension has no importer called '{importer}'"))
    }

    /// Run the exporter declared as `[exporters.<exporter>]`: turn the bundle into files.
    /// `options` are the `--opt key=value` settings, by key.
    fn run_export(
        &self,
        exporter: &str,
        bundle: &bundle::Bundle,
        options: &std::collections::BTreeMap<String, String>,
    ) -> Result<Vec<OutFile>, String> {
        let _ = (bundle, options);
        Err(format!("this extension has no exporter called '{exporter}'"))
    }
}

/// Name the type that is the extension. Use once, at the crate's root.
#[macro_export]
macro_rules! register_extension {
    ($extension:ty) => {
        #[unsafe(export_name = "init-extension")]
        pub extern "C" fn __init_extension() {
            $crate::register_extension(|| Box::new(<$extension as $crate::Extension>::new()));
        }
    };
}

static EXTENSION: OnceLock<Box<dyn Extension>> = OnceLock::new();

#[doc(hidden)]
pub fn register_extension(make: fn() -> Box<dyn Extension>) {
    let _ = EXTENSION.set(make());
}

fn extension() -> &'static dyn Extension {
    EXTENSION
        .get()
        .map(|e| e.as_ref())
        .expect("register_extension! was not called")
}

struct Component;

impl Guest for Component {
    fn run_check(check: String) -> Result<Vec<Finding>, String> {
        extension().run_check(&check)
    }

    fn run_command(command: String, args: Vec<String>, json: bool) -> Result<String, String> {
        extension().run_command(&command, &args, json)
    }

    fn run_action(action: String, cx: ActionContext) -> Result<ActionResult, String> {
        extension().run_action(&action, &cx)
    }

    fn run_visibility(body: String) -> Result<Vec<Hidden>, String> {
        extension().run_visibility(&body)
    }

    fn run_panel(panel: String, note: Option<String>) -> Result<Vec<UiNode>, String> {
        extension().run_panel(&panel, note.as_deref())
    }

    fn run_render(lang: String, code: String) -> Result<String, String> {
        extension().run_render(&lang, &code)
    }

    fn run_complete(note: Option<String>, line: String, frontmatter: bool) -> Vec<Completion> {
        extension().run_complete(note.as_deref(), &line, frontmatter)
    }

    fn run_build_step(step: String, notes: Vec<String>) -> Result<ActionResult, String> {
        extension().run_build_step(&step, &notes)
    }

    fn run_hook(point: String, files: Vec<String>, text: Option<String>) -> Result<HookResult, String> {
        extension().run_hook(&point, &files, text.as_deref())
    }

    fn run_import(
        importer: String,
        files: Vec<InFile>,
        options: Vec<(String, String)>,
    ) -> Result<Vec<ImportedNote>, String> {
        extension().run_import(&importer, &files, &options.into_iter().collect())
    }

    fn run_export(
        exporter: String,
        bundle: String,
        options: Vec<(String, String)>,
    ) -> Result<Vec<OutFile>, String> {
        let b = bundle::parse(&bundle)?;
        extension().run_export(&exporter, &b, &options.into_iter().collect())
    }
}

export!(Component);
