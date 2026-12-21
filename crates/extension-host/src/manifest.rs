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
//!
//! [exporters.csv]                # `lorewright export csv ...`
//! about = "a CSV file per trait"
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
    /// What it needs beyond reading notes. None are granted yet; they are listed so the
    /// Plugins page can show them before install.
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub checks: BTreeMap<String, CheckDecl>,
    #[serde(default)]
    pub commands: BTreeMap<String, CommandDecl>,
    #[serde(default)]
    pub exporters: BTreeMap<String, ExporterDecl>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExporterDecl {
    #[serde(default)]
    pub about: String,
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
    #[serde(default)]
    pub about: String,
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
        {
            if !valid_id(c) {
                return Err(format!("'{c}' should be lowercase letters, digits and hyphens"));
            }
        }
        Ok(())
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
