//! Plugin settings: each plugin lists what can be tweaked ([`Setting`]), the Settings page and
//! `lorewright settings` draw and change them, and the values live in the vault, one file per
//! plugin: `.lorewright/plugins/<id>.toml`. Only values that differ from the default are written.
//!
//! A plugin reads its values with [`value`] (or [`flag`], [`number`]): the registry loads them
//! for the open vault with [`crate::Plugins::install_settings`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// What kind of value a setting takes, which decides how the Settings page draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettingKind {
    /// On or off: `true` / `false`.
    Flag,
    /// A number, optionally bounded.
    Number { min: Option<f64>, max: Option<f64> },
    /// Any text.
    Text,
    /// One of these words.
    Choice(&'static [&'static str]),
    /// A note's name.
    Note,
    /// `#RRGGBB`.
    Colour,
}

impl SettingKind {
    pub fn word(&self) -> &'static str {
        match self {
            SettingKind::Flag => "flag",
            SettingKind::Number { .. } => "number",
            SettingKind::Text => "text",
            SettingKind::Choice(_) => "choice",
            SettingKind::Note => "note",
            SettingKind::Colour => "colour",
        }
    }

    /// The value as it should be stored, or why it won't do.
    pub fn check(&self, value: &str) -> Result<String, String> {
        let v = value.trim();
        match self {
            SettingKind::Flag => match v.to_ascii_lowercase().as_str() {
                "true" | "on" | "yes" => Ok("true".into()),
                "false" | "off" | "no" => Ok("false".into()),
                _ => Err(format!("'{v}' should be true or false")),
            },
            SettingKind::Number { min, max } => {
                let n: f64 = v.parse().map_err(|_| format!("'{v}' isn't a number"))?;
                if min.is_some_and(|m| n < m) || max.is_some_and(|m| n > m) {
                    return Err(format!(
                        "{n} should be between {} and {}",
                        min.map_or("any".into(), |m| m.to_string()),
                        max.map_or("any".into(), |m| m.to_string())
                    ));
                }
                Ok(v.to_string())
            }
            SettingKind::Text | SettingKind::Note => Ok(v.to_string()),
            SettingKind::Choice(list) => list
                .iter()
                .find(|c| c.eq_ignore_ascii_case(v))
                .map(|c| c.to_string())
                .ok_or_else(|| format!("'{v}' should be one of: {}", list.join(", "))),
            SettingKind::Colour => {
                let hex = v.strip_prefix('#').unwrap_or("");
                if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    Ok(v.to_string())
                } else {
                    Err(format!("'{v}' should be a colour like #A23A2B"))
                }
            }
        }
    }
}

/// One thing a plugin lets the user tweak.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    /// Stable key in the plugin's file: lowercase, `-` or `_`.
    pub key: &'static str,
    /// What the Settings page calls it.
    pub label: &'static str,
    /// One line under it.
    pub help: &'static str,
    pub kind: SettingKind,
    /// The value when the vault says nothing, as text (`"true"`, `"12"`, `"updated"`).
    pub default: &'static str,
}

/// One plugin's values as its file holds them: only those set away from the default.
pub type Values = BTreeMap<String, String>;

/// `.lorewright/plugins/<id>.toml`.
pub fn path(root: &Path, plugin: &str) -> PathBuf {
    root.join(".lorewright")
        .join("plugins")
        .join(format!("{plugin}.toml"))
}

/// A plugin's file, read: flat `key = value`, any TOML scalar. Missing is empty.
pub fn load(root: &Path, plugin: &str) -> Result<Values, String> {
    let p = path(root, plugin);
    let text = match std::fs::read_to_string(&p) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Values::new()),
        Err(e) => return Err(format!("{}: {e}", p.display())),
    };
    let table: toml::Table = toml::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(table
        .into_iter()
        .map(|(k, v)| {
            let s = match v {
                toml::Value::String(s) => s,
                other => other.to_string(),
            };
            (k, s)
        })
        .collect())
}

/// Write a plugin's file (only values unlike their default); no values removes it.
pub fn save(root: &Path, plugin: &str, schema: &[Setting], values: &Values) -> Result<(), String> {
    let p = path(root, plugin);
    let mut table = toml::Table::new();
    for (k, v) in values {
        let s = schema.iter().find(|s| s.key == k);
        if s.is_some_and(|s| s.default == v) {
            continue;
        }
        let tv = match s.map(|s| s.kind) {
            Some(SettingKind::Flag) => toml::Value::Boolean(v == "true"),
            Some(SettingKind::Number { .. }) => v
                .parse::<i64>()
                .map(toml::Value::Integer)
                .or_else(|_| v.parse::<f64>().map(toml::Value::Float))
                .unwrap_or_else(|_| toml::Value::String(v.clone())),
            _ => toml::Value::String(v.clone()),
        };
        table.insert(k.clone(), tv);
    }
    if table.is_empty() {
        return match std::fs::remove_file(&p) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {e}", p.display())),
        };
    }
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = toml::to_string(&table).map_err(|e| e.to_string())?;
    std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))
}

/// Set one value in a plugin's file, checked against its setting. Returns the stored value.
pub fn set(root: &Path, plugin: &str, schema: &[Setting], key: &str, value: &str) -> Result<String, String> {
    let s = schema.iter().find(|s| s.key == key).ok_or_else(|| {
        let keys: Vec<&str> = schema.iter().map(|s| s.key).collect();
        format!("{plugin} has no setting '{key}' ({})", keys.join(", "))
    })?;
    let v = s.kind.check(value)?;
    let mut values = load(root, plugin)?;
    values.insert(key.to_string(), v.clone());
    save(root, plugin, schema, &values)?;
    INSTALLED
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .entry(plugin.to_string())
        .or_default()
        .insert(key.to_string(), v.clone());
    lorewright_core::render::changed();
    Ok(v)
}

/// Put a plugin back to its defaults (removes its file).
pub fn reset(root: &Path, plugin: &str) -> Result<(), String> {
    save(root, plugin, &[], &Values::new())?;
    INSTALLED
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .remove(plugin);
    lorewright_core::render::changed();
    Ok(())
}

/// Every installed plugin's settings (schema) and the vault's values, by plugin id.
static SCHEMAS: RwLock<BTreeMap<String, Vec<Setting>>> = RwLock::new(BTreeMap::new());
static INSTALLED: RwLock<BTreeMap<String, Values>> = RwLock::new(BTreeMap::new());

pub(crate) fn install(list: Vec<(&'static str, Vec<Setting>, Values)>) {
    let mut schemas = BTreeMap::new();
    let mut values = BTreeMap::new();
    for (id, s, v) in list {
        schemas.insert(id.to_string(), s);
        values.insert(id.to_string(), v);
    }
    *SCHEMAS.write().unwrap_or_else(|e| e.into_inner()) = schemas;
    *INSTALLED.write().unwrap_or_else(|e| e.into_inner()) = values;
    lorewright_core::render::changed();
}

/// A plugin's setting for the open vault: its value, else its default. None for an unknown key.
pub fn value(plugin: &str, key: &str) -> Option<String> {
    if let Some(v) = INSTALLED
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(plugin)
        .and_then(|vals| vals.get(key))
    {
        return Some(v.clone());
    }
    SCHEMAS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(plugin)?
        .iter()
        .find(|s| s.key == key)
        .map(|s| s.default.to_string())
}

/// A flag setting: on when it says true (its value, else its default).
pub fn flag(plugin: &str, key: &str) -> bool {
    value(plugin, key).is_some_and(|v| v == "true")
}

/// A number setting.
pub fn number(plugin: &str, key: &str) -> Option<f64> {
    value(plugin, key)?.parse().ok()
}

/// A plugin's own settings, read through its id: `config::of("stamp").text("field")`. A plugin
/// reads only its own; another plugin's settings are that plugin's business, offered through a
/// service if at all.
#[derive(Clone, Copy, Debug)]
pub struct Of(pub &'static str);

/// The settings of plugin `id` (pass your own [`crate::Info::id`]).
pub fn of(id: &'static str) -> Of {
    Of(id)
}

impl Of {
    /// A text setting, or its default; None for a key the plugin doesn't declare.
    pub fn text(self, key: &str) -> Option<String> {
        value(self.0, key)
    }
    pub fn flag(self, key: &str) -> bool {
        flag(self.0, key)
    }
    pub fn number(self, key: &str) -> Option<f64> {
        number(self.0, key)
    }
    /// Any setting parsed as `T` (a whole number, a choice's own enum...).
    pub fn get<T: std::str::FromStr>(self, key: &str) -> Option<T> {
        value(self.0, key)?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMA: &[Setting] = &[
        Setting {
            key: "field",
            label: "Field",
            help: "",
            kind: SettingKind::Text,
            default: "updated",
        },
        Setting {
            key: "loud",
            label: "Loud",
            help: "",
            kind: SettingKind::Flag,
            default: "false",
        },
        Setting {
            key: "size",
            label: "Size",
            help: "",
            kind: SettingKind::Number {
                min: Some(1.0),
                max: Some(10.0),
            },
            default: "3",
        },
        Setting {
            key: "mode",
            label: "Mode",
            help: "",
            kind: SettingKind::Choice(&["day", "night"]),
            default: "day",
        },
    ];

    #[test]
    fn values_are_checked_saved_and_read_back() {
        let d = tempfile::tempdir().unwrap();
        install(vec![("p", SCHEMA.to_vec(), Values::new())]);
        assert_eq!(value("p", "field").as_deref(), Some("updated"));
        assert_eq!(value("p", "nope"), None);
        assert!(set(d.path(), "p", SCHEMA, "size", "11").is_err());
        assert!(set(d.path(), "p", SCHEMA, "mode", "dusk").is_err());
        assert!(set(d.path(), "p", SCHEMA, "nope", "x").is_err());
        assert_eq!(set(d.path(), "p", SCHEMA, "loud", "on").unwrap(), "true");
        assert_eq!(set(d.path(), "p", SCHEMA, "mode", "Night").unwrap(), "night");
        set(d.path(), "p", SCHEMA, "size", "4").unwrap();
        // Back to its default: dropped from the file.
        set(d.path(), "p", SCHEMA, "field", "updated").unwrap();
        let text = std::fs::read_to_string(path(d.path(), "p")).unwrap();
        assert!(
            text.contains("loud = true") && text.contains("size = 4") && text.contains("mode = \"night\"")
        );
        assert!(!text.contains("field"));
        assert!(flag("p", "loud"));
        assert_eq!(number("p", "size"), Some(4.0));
        assert_eq!(of("p").get::<u32>("size"), Some(4));
        assert_eq!(of("p").text("mode").as_deref(), Some("night"));
        let back = load(d.path(), "p").unwrap();
        assert_eq!(back.get("loud").map(String::as_str), Some("true"));
        reset(d.path(), "p").unwrap();
        assert!(!path(d.path(), "p").exists());
        assert!(!flag("p", "loud"));
    }
}
