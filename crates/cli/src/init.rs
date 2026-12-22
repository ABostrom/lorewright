//! `lorewright init`: a folder of notes made into a typed vault, with a few traits to start from.

use std::path::{Path, PathBuf};

use lorewright_plugin::Settings;

struct Preset {
    name: &'static str,
    types: &'static [(&'static str, &'static str)],
    /// Plugins of no use to such a vault.
    off: &'static [&'static str],
}

const PRESETS: &[Preset] = &[
    Preset {
        name: "lore",
        types: &[
            ("_common", include_str!("../presets/lore/_common.toml")),
            ("character", include_str!("../presets/lore/character.toml")),
            ("event", include_str!("../presets/lore/event.toml")),
            ("faction", include_str!("../presets/lore/faction.toml")),
            ("region", include_str!("../presets/lore/region.toml")),
            ("settlement", include_str!("../presets/lore/settlement.toml")),
        ],
        off: &[],
    },
    Preset {
        name: "wiki",
        types: &[
            ("_common", include_str!("../presets/wiki/_common.toml")),
            ("decision", include_str!("../presets/wiki/decision.toml")),
            ("guide", include_str!("../presets/wiki/guide.toml")),
            ("page", include_str!("../presets/wiki/page.toml")),
        ],
        off: &[
            "calendar",
            "generate",
            "handout",
            "knowledge",
            "lineage",
            "map",
            "print",
            "roles",
            "ties",
            "timeline",
        ],
    },
];

/// Write a preset's traits and plugin switches into `root`, and give the files, from `root`. A vault that
/// has traits is left alone, and so are switches it already has.
pub fn write(root: &Path, preset: &str, dry_run: bool) -> Result<Vec<String>, String> {
    let p = (PRESETS.iter().find(|p| p.name == preset))
        .ok_or_else(|| format!("no preset '{preset}': lore or wiki"))?;
    let types = root.join(".types");
    if types.exists() {
        return Err(format!(
            "{} is there already: this vault has traits. Change them there",
            types.display()
        ));
    }
    let why = |at: PathBuf| move |e: std::io::Error| format!("{}: {e}", at.display());
    let mut files = Vec::new();
    if !dry_run {
        std::fs::create_dir_all(&types).map_err(why(types.clone()))?;
    }
    for (name, text) in p.types {
        let at = types.join(format!("{name}.toml"));
        if !dry_run {
            std::fs::write(&at, text).map_err(why(at.clone()))?;
        }
        files.push(format!(".types/{name}.toml"));
    }
    if !p.off.is_empty() && !lorewright_plugin::settings_path(root).exists() {
        let settings = Settings {
            plugins: p.off.iter().map(|id| (id.to_string(), false)).collect(),
            ..Settings::default()
        };
        if !dry_run {
            settings.save(root)?;
        }
        files.push(".lorewright/plugins.toml".into());
    }
    Ok(files)
}

/// The traits a preset has.
pub fn traits(preset: &str) -> Vec<&'static str> {
    let types = PRESETS.iter().filter(|p| p.name == preset).flat_map(|p| p.types);
    types.map(|(n, _)| *n).filter(|n| *n != "_common").collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_is_a_whole_schema_and_its_plugins_exist() {
        for p in PRESETS {
            let d = tempfile::tempdir().unwrap();
            assert!(!write(d.path(), p.name, true).unwrap().is_empty());
            assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0, "a dry run");
            write(d.path(), p.name, false).unwrap();
            assert!(write(d.path(), p.name, false).unwrap_err().contains("already"));

            let schema = lorewright_core::Schema::load(&d.path().join(".types")).unwrap();
            assert_eq!(schema.traits.keys().collect::<Vec<_>>(), traits(p.name));
            assert!(schema.common.contains_key("status"));
            for (name, t) in &schema.traits {
                for to in t.fields.values().flat_map(|f| &f.to) {
                    assert!(schema.traits.contains_key(to), "{name} links to {to}");
                }
                for (field, r) in &t.relations {
                    let (there, inverse) = r.inverse.split_once('.').unwrap();
                    assert!(t.fields.contains_key(field), "{name}.{field}");
                    assert!(schema.traits[there].fields.contains_key(inverse), "{}", r.inverse);
                }
            }

            let all = lorewright_plugin::Plugins::new(lorewright_registry::built_in());
            for id in p.off {
                assert!(all.get(id).is_some_and(|p| p.info().on_by_default), "{id}");
            }
        }
    }
}
