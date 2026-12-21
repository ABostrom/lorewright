//! `extension.toml`: what an extension is and what it answers for.
//!
//! ```toml
//! id = "status-checks"
//! name = "Status checks"
//! version = "0.1.0"
//! schema_version = 1
//! authors = ["Someone <someone@example.com>"]
//! description = "Checks a note's status against what it holds"
//! repository = "https://github.com/someone/lw-status-checks"
//! kind = "rules"                 # view, rules, world or tool
//!
//! [checks.empty-canon]           # the id run-check is called with
//! kind = "canon note with no text"
//! level = "warning"              # off, warning or error (default warning)
//!
//! [commands.stubs]               # `lorewright stubs ...`
//! about = "stubs [<component>]: the notes still marked as stubs"
//! help = "Arguments:\n  [<component>]  only notes with this component"   # optional, for --help
//!
//! [exporters.csv]                # `lorewright export csv ...`
//! about = "a CSV file per trait"
//!
//! [actions.mark-canon]           # `lorewright act mark-canon`, the palette, a finding's fixes
//! label = "Mark as canon"
//! about = "set status to canon"
//! traits = ["character"]         # offered only on notes with one of these (default: any note)
//! selection = false              # offered only with text selected (default false)
//!
//! [build_steps.index-pages]      # a step of `lorewright build`
//! about = "keep each faction's member list current"
//!
//! hooks = ["note.saving", "publish.before"]   # hook points it answers (`lorewright hooks`)
//!
//! [panels.coverage]             # a panel in the app's Extensions panel
//! title = "Coverage"
//! about = "what the open page covers"
//!
//! [renderers.dice]              # draws ```dice blocks as Markdown
//! about = "a roll table"
//!
//! completions = true             # (top level) suggestions while typing
//!
//! [settings.max-words]           # drawn on the Settings page; read with `setting("max-words")`
//! label = "Longest stub"
//! help = "a stub with more words than this is flagged"
//! type = "number"                # flag, number, text, choice (+ choices = [...]), note, colour
//! default = 50
//!
//! [importers.scrivener]          # `lorewright import scrivener <source>`
//! about = "a Scrivener project's documents"
//! files = ["rtf", "txt"]         # which files under the source it is given (default: all)
//!
//! [callouts.rumour]              # a callout type it gives meaning to (`> [!rumour]`)
//! label = "Rumour"
//! about = "something people say"
//! colour = "#C08A3E"
//! icon = "message-circle"
//!
//! [[hide]]                       # what an audience mustn't read, as data
//! callout = "rumour"             # every callout of this type, and/or
//! title = "Spoilers"             # every section or callout with this title
//! from = "players"               # public, players or gm (default players)
//!
//! [visibility]
//! code = true                    # also ask run-visibility for each body
//! ```

use std::collections::BTreeMap;
use std::path::Path;

use lorewright_core::check::Level;
use serde::Deserialize;

/// The manifest schema this host reads.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default = "one")]
    pub schema_version: u32,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub repository: String,
    /// `view`, `rules`, `world` or `tool`: how lists group it.
    #[serde(default)]
    pub kind: Option<String>,
    /// What it needs beyond reading notes, shown before install. `repo`: read the code
    /// repository the vault documents (files and git history), read-only.
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// Plugin ids this one runs after, and before, at every hook point.
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub before: Vec<String>,
    /// Plugin ids it can't work without: off while any is off.
    #[serde(default)]
    pub requires: Vec<String>,
    /// Still being tried out: shown as experimental.
    #[serde(default)]
    pub experimental: bool,
    #[serde(default)]
    pub checks: BTreeMap<String, CheckDecl>,
    #[serde(default)]
    pub commands: BTreeMap<String, CommandDecl>,
    #[serde(default)]
    pub exporters: BTreeMap<String, ExporterDecl>,
    #[serde(default)]
    pub actions: BTreeMap<String, ActionDecl>,
    #[serde(default)]
    pub importers: BTreeMap<String, ImporterDecl>,
    #[serde(default)]
    pub build_steps: BTreeMap<String, BuildStepDecl>,
    /// Hook points it answers, by name: `note.saving`, `publish.before`...
    #[serde(default)]
    pub hooks: Vec<String>,
    /// Panels it draws, shown in the app's Extensions panel: `[panels.cover]`.
    #[serde(default)]
    pub panels: BTreeMap<String, PanelDecl>,
    /// Code-block languages it draws: `[renderers.dice]`.
    #[serde(default)]
    pub renderers: BTreeMap<String, ExporterDecl>,
    /// Offers suggestions while typing (`run-complete`).
    #[serde(default)]
    pub completions: bool,
    /// What the user can tweak, drawn on the Settings page; read with `setting(key)`.
    #[serde(default)]
    pub settings: BTreeMap<String, SettingDecl>,
    #[serde(default)]
    pub callouts: BTreeMap<String, CalloutDecl>,
    #[serde(default)]
    pub hide: Vec<HideDecl>,
    #[serde(default)]
    pub visibility: VisibilityDecl,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImporterDecl {
    #[serde(default)]
    pub about: String,
    /// File extensions (no dot) it is given; empty: every file.
    #[serde(default)]
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CalloutDecl {
    pub label: String,
    #[serde(default)]
    pub about: String,
    /// `#RRGGBB`.
    #[serde(default = "grey")]
    pub colour: String,
    /// A Lucide icon name.
    #[serde(default = "info")]
    pub icon: String,
}

fn grey() -> String {
    "#8A8A8A".into()
}

fn info() -> String {
    "info".into()
}

/// A hiding rule: callouts of a type and/or sections and callouts with a title, kept from an
/// audience (and every audience less trusted).
#[derive(Debug, Clone, Deserialize)]
pub struct HideDecl {
    #[serde(default)]
    pub callout: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default = "players")]
    pub from: String,
}

fn players() -> String {
    "players".into()
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct VisibilityDecl {
    /// Ask the extension's `run-visibility` for each body too.
    #[serde(default)]
    pub code: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PanelDecl {
    /// Its name on the Extensions panel's tab.
    pub title: String,
    #[serde(default)]
    pub about: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SettingDecl {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub help: String,
    /// flag, number, text, choice, note or colour.
    #[serde(rename = "type", default = "text_word")]
    pub kind: String,
    /// The value when the vault says nothing: a string, number or true/false.
    #[serde(default)]
    pub default: Option<toml::Value>,
    /// For `type = "choice"`.
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
}

fn text_word() -> String {
    "text".into()
}

impl SettingDecl {
    /// The default as text.
    pub fn default_text(&self) -> String {
        match &self.default {
            None => match self.kind.as_str() {
                "flag" => "false".into(),
                "choice" => self.choices.first().cloned().unwrap_or_default(),
                _ => String::new(),
            },
            Some(toml::Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct BuildStepDecl {
    #[serde(default)]
    pub about: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ActionDecl {
    /// What the button or menu entry says.
    pub label: String,
    #[serde(default)]
    pub about: String,
    /// Offered only on notes with one of these traits. Empty: on any note.
    #[serde(default)]
    pub traits: Vec<String>,
    /// Offered only with text selected.
    #[serde(default)]
    pub selection: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExporterDecl {
    #[serde(default)]
    pub about: String,
}

/// The capabilities an extension may ask for, and how the Plugins page words each.
pub const CAPABILITIES: &[(&str, &str)] = &[(
    "repo",
    "Reads the code repository this vault documents: its files and git history",
)];

/// How the Plugins page words a capability.
pub fn capability_words(c: &str) -> &str {
    CAPABILITIES.iter().find(|(k, _)| *k == c).map_or(c, |(_, w)| w)
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize)]
pub struct CheckDecl {
    /// The finding kind shown in reports; its slug is the rule's id in `rules.toml`.
    pub kind: String,
    #[serde(default = "warning")]
    pub level: Level,
}

fn warning() -> Level {
    Level::Warning
}

#[derive(Debug, Clone, Deserialize)]
pub struct CommandDecl {
    /// `"<args>: what it does"`, one line.
    #[serde(default)]
    pub about: String,
    /// The rest of `--help`: arguments, options, examples. Optional.
    #[serde(default)]
    pub help: String,
}

impl Manifest {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let path = dir.join("extension.toml");
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let m: Manifest = toml::from_str(text).map_err(|e| e.to_string())?;
        m.validate()?;
        Ok(m)
    }

    fn validate(&self) -> Result<(), String> {
        if !valid_id(&self.id) {
            return Err(format!(
                "id '{}' should be lowercase letters, digits and hyphens",
                self.id
            ));
        }
        if self.schema_version > SCHEMA_VERSION {
            return Err(format!(
                "schema_version {} is newer than this Lorewright reads ({SCHEMA_VERSION}): update Lorewright",
                self.schema_version
            ));
        }
        for c in self
            .checks
            .keys()
            .chain(self.commands.keys())
            .chain(self.exporters.keys())
            .chain(self.actions.keys())
            .chain(self.importers.keys())
            .chain(self.build_steps.keys())
            .chain(self.settings.keys())
            .chain(self.renderers.keys())
            .chain(self.panels.keys())
            .chain(self.callouts.keys())
        {
            if !valid_id(c) {
                return Err(format!("'{c}' should be lowercase letters, digits and hyphens"));
            }
        }
        for c in self.callouts.values() {
            let hex = c.colour.strip_prefix('#').unwrap_or("");
            if hex.len() != 6 || !hex.chars().all(|x| x.is_ascii_hexdigit()) {
                return Err(format!("callout colour '{}' should be #RRGGBB", c.colour));
            }
        }
        for (k, d) in &self.settings {
            if !matches!(
                d.kind.as_str(),
                "flag" | "number" | "text" | "choice" | "note" | "colour"
            ) {
                return Err(format!(
                    "setting '{k}': type '{}' should be flag, number, text, choice, note or colour",
                    d.kind
                ));
            }
            if d.kind == "choice" && d.choices.is_empty() {
                return Err(format!("setting '{k}': a choice needs choices = [...]"));
            }
        }
        for h in &self.hooks {
            // A plugin's point (`publish.before`) is only known once plugins are installed, so
            // only the core's are checked here; an unknown one is reported when hooks install.
            match lorewright_core::hook::point(h) {
                Some(p) if p.kind == lorewright_core::hook::Kind::Collect => {
                    return Err(format!(
                        "hook '{h}' is a list plugins add to, not a hook point: declare it as its own table"
                    ));
                }
                _ if h.is_empty() || h.contains(char::is_whitespace) => {
                    return Err(format!("hook '{h}' isn't a hook point name"));
                }
                _ => {}
            }
        }
        for h in &self.hide {
            if h.callout.is_none() && h.title.is_none() {
                return Err("a [[hide]] rule needs a callout or a title".into());
            }
            if !matches!(h.from.as_str(), "public" | "players" | "gm") {
                return Err(format!("[[hide]] from = '{}': public, players or gm", h.from));
            }
        }
        for c in &self.capabilities {
            if !CAPABILITIES.iter().any(|(k, _)| k == c) {
                return Err(format!(
                    "capability '{c}' isn't one this Lorewright grants ({})",
                    CAPABILITIES
                        .iter()
                        .map(|(k, _)| *k)
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
        Ok(())
    }

    pub fn wants(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|c| c == capability)
    }

    /// The text of each `types/*.toml` file: traits the extension brings.
    pub fn types(&self, dir: &Path) -> Vec<String> {
        let mut files: Vec<_> = std::fs::read_dir(dir.join("types"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        files.sort();
        files
            .into_iter()
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .collect()
    }
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.ends_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_example() {
        let m = Manifest::parse(include_str!("../../../extensions/status-checks/extension.toml")).unwrap();
        assert_eq!(m.id, "status-checks");
        assert_eq!(m.checks["empty-canon"].kind, "canon note with no text");
        assert_eq!(m.checks["grown-stub"].level, Level::Warning);
        assert!(m.commands.contains_key("stubs"));
    }

    #[test]
    fn refuses_bad_ids_and_newer_schemas() {
        assert!(Manifest::parse("id = \"Bad Id\"\nname = \"x\"\nversion = \"1\"").is_err());
        assert!(Manifest::parse("id = \"ok\"\nname = \"x\"\nversion = \"1\"\nschema_version = 99").is_err());
        assert!(Manifest::parse("id = \"ok\"\nname = \"x\"\nversion = \"1\"").is_ok());
    }
}
