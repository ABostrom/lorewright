//! Starting a vault, for `lorewright init` and the app's first screen: a few traits to begin with,
//! which of them the notes already there look like, and an example world to try.

mod example;

pub use example::{EXAMPLE_FOLDER, example};

use std::path::{Path, PathBuf};

use lorewright_core::Vault;
use lorewright_core::vault::{WHERE_NOTES_ARE, docs_of};
use lorewright_plugin::Settings;

struct Preset {
    name: &'static str,
    types: &'static [(&'static str, &'static str)],
    /// Plugins of no use to such a vault.
    off: &'static [&'static str],
    /// Folder names that say what the notes in them are: (trait, sure, names). An unsure one is a
    /// guess to offer, never to take for granted.
    folders: &'static [(&'static str, bool, &'static [&'static str])],
}

const PRESETS: &[Preset] = &[
    Preset {
        name: "lore",
        types: &[
            ("_common", include_str!("../presets/lore/_common.toml")),
            ("character", include_str!("../presets/lore/character.toml")),
            ("event", include_str!("../presets/lore/event.toml")),
            ("faction", include_str!("../presets/lore/faction.toml")),
            ("house", include_str!("../presets/lore/house.toml")),
            ("region", include_str!("../presets/lore/region.toml")),
            ("settlement", include_str!("../presets/lore/settlement.toml")),
        ],
        off: &[],
        folders: &[
            (
                "character",
                true,
                &[
                    "people",
                    "person",
                    "characters",
                    "character",
                    "npcs",
                    "npc",
                    "pcs",
                    "heroes",
                    "villains",
                ],
            ),
            (
                "settlement",
                true,
                &[
                    "settlements",
                    "settlement",
                    "cities",
                    "city",
                    "towns",
                    "town",
                    "villages",
                ],
            ),
            ("settlement", false, &["places", "locations"]),
            (
                "region",
                true,
                &["regions", "region", "provinces", "countries", "kingdoms"],
            ),
            (
                "faction",
                true,
                &[
                    "factions",
                    "faction",
                    "organisations",
                    "organizations",
                    "guilds",
                    "orders",
                ],
            ),
            (
                "house",
                true,
                &["houses", "house", "clans", "clan", "dynasties", "families"],
            ),
            ("event", true, &["events", "event", "battles", "wars"]),
            ("event", false, &["history"]),
        ],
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
        folders: &[
            ("decision", true, &["decisions", "decision", "adr", "adrs"]),
            (
                "guide",
                true,
                &["guides", "guide", "howto", "howtos", "tutorials", "runbooks"],
            ),
        ],
    },
];

/// What the checker says of notes without a trait, in a vault that may have some.
const RULES: &str = "\
# How loud each checker rule is here: \"error\", \"warning\" or \"off\".
[rules]
# A note with no trait is fine in this vault. Take the line out once every note should have one.
no-components = \"off\"
";

/// Written for a vault with a `docs` folder that isn't where its notes are.
const PLACE: &str = "\
# Where the notes are: \".\" for this whole folder, \"docs\" for the docs folder alone.
notes = \".\"
";

/// Whether the folder has traits of its own.
pub fn has_traits(root: &Path) -> bool {
    root.join(".types").exists()
}

/// Write a preset's traits and plugin switches into `root`, and give the files, from `root`. A vault that
/// has traits is left alone, and so are switches it already has. `plain_notes`: some
/// notes will have no trait, so the checker is told to leave them be.
pub fn write(root: &Path, preset: &str, plain_notes: bool, dry_run: bool) -> Result<Vec<String>, String> {
    let p = (PRESETS.iter().find(|p| p.name == preset))
        .ok_or_else(|| format!("no preset '{preset}': lore or wiki"))?;
    let types = root.join(".types");
    if has_traits(root) {
        return Err(format!(
            "{} is there already: this vault has traits. Change them there",
            types.display()
        ));
    }
    let why = |at: PathBuf| move |e: std::io::Error| format!("{}: {e}", at.display());
    let mut files = Vec::new();
    let place = root.join(WHERE_NOTES_ARE);
    if root.join("docs").is_dir() && docs_of(root) == root && !place.exists() {
        if !dry_run {
            let dir = root.join(".lorewright");
            std::fs::create_dir_all(&dir).map_err(why(dir))?;
            std::fs::write(&place, PLACE).map_err(why(place.clone()))?;
        }
        files.push(WHERE_NOTES_ARE.into());
    }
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
    let rules = lorewright_core::check::levels_path(root);
    if plain_notes && !rules.exists() {
        if !dry_run {
            let dir = root.join(".lorewright");
            std::fs::create_dir_all(&dir).map_err(why(dir))?;
            std::fs::write(&rules, RULES).map_err(why(rules.clone()))?;
        }
        files.push(".lorewright/rules.toml".into());
    }
    Ok(files)
}

/// The traits a preset has.
pub fn traits(preset: &str) -> Vec<&'static str> {
    let types = PRESETS.iter().filter(|p| p.name == preset).flat_map(|p| p.types);
    types.map(|(n, _)| *n).filter(|n| *n != "_common").collect()
}

/// Notes without a trait that share a folder, and what the folder's name says they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    /// The folder, as the vault has it.
    pub folder: String,
    pub trait_: &'static str,
    /// Whether the name leaves little doubt.
    pub sure: bool,
    /// The notes' paths.
    pub notes: Vec<String>,
}

/// What a preset's traits could be given to: each folder of plain notes with a telling name. The
/// nearest folder with such a name speaks for a note.
pub fn suggest(vault: &Vault, preset: &str) -> Vec<Suggestion> {
    let Some(p) = PRESETS.iter().find(|p| p.name == preset) else {
        return Vec::new();
    };
    let plain = |s: &str| -> String {
        (s.chars().filter(|c| c.is_alphanumeric()))
            .flat_map(char::to_lowercase)
            .collect()
    };
    let mut out: Vec<Suggestion> = Vec::new();
    for n in vault.notes.iter().filter(|n| n.traits.is_empty()) {
        let Some((dir, _)) = n.rel.rsplit_once('/') else {
            continue;
        };
        // A template for a person isn't a person.
        if dir
            .split('/')
            .any(|d| matches!(plain(d).as_str(), "templates" | "template" | "archive"))
        {
            continue;
        }
        let mut at = Some(dir);
        while let Some(d) = at {
            let name = plain(d.rsplit('/').next().unwrap_or(d));
            if let Some((t, sure, _)) = p
                .folders
                .iter()
                .find(|(_, _, names)| names.contains(&name.as_str()))
            {
                match out.iter_mut().find(|s| s.folder == d) {
                    Some(s) => s.notes.push(n.rel.clone()),
                    None => out.push(Suggestion {
                        folder: d.to_string(),
                        trait_: t,
                        sure: *sure,
                        notes: vec![n.rel.clone()],
                    }),
                }
                break;
            }
            at = d.rsplit_once('/').map(|(up, _)| up);
        }
    }
    out.sort_by(|a, b| a.folder.cmp(&b.folder));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault(notes: &[&str]) -> (tempfile::TempDir, Vault) {
        let d = tempfile::tempdir().unwrap();
        for rel in notes {
            let at = d.path().join(rel);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, "Words.\n").unwrap();
        }
        let v = Vault::open(d.path()).unwrap();
        (d, v)
    }

    #[test]
    fn folders_say_what_plain_notes_are() {
        let (_d, v) = vault(&[
            "People/Mira.md",
            "People/Dead/Tobin.md",
            "World/NPCs/Ash.md",
            "Places/Ashford.md",
            "Templates/People/New person.md",
            "Daily/2026-12-22.md",
            "Top.md",
        ]);
        let got: Vec<_> = (suggest(&v, "lore").into_iter())
            .map(|s| (s.folder, s.trait_, s.sure, s.notes.len()))
            .collect();
        assert_eq!(
            got,
            [
                ("People".to_string(), "character", true, 2),
                ("Places".to_string(), "settlement", false, 1),
                ("World/NPCs".to_string(), "character", true, 1),
            ]
        );
        assert!(suggest(&v, "wiki").is_empty());
    }

    #[test]
    fn plain_notes_are_left_in_peace_unless_the_vault_says_otherwise() {
        let (d, _) = vault(&["Mira.md"]);
        let files = write(d.path(), "lore", true, false).unwrap();
        assert!(files.contains(&".lorewright/rules.toml".to_string()));
        let levels = lorewright_core::check::levels(d.path()).unwrap();
        assert_eq!(
            levels.get("no-components"),
            Some(&lorewright_core::check::Level::Off)
        );

        // A vault's own levels stay as they are.
        let (d, _) = vault(&["Mira.md"]);
        std::fs::create_dir(d.path().join(".lorewright")).unwrap();
        std::fs::write(d.path().join(".lorewright/rules.toml"), "[rules]\n").unwrap();
        write(d.path(), "lore", true, false).unwrap();
        assert!(lorewright_core::check::levels(d.path()).unwrap().is_empty());
    }

    #[test]
    fn a_preset_is_a_whole_schema_and_its_plugins_exist() {
        for p in PRESETS {
            let d = tempfile::tempdir().unwrap();
            assert!(!write(d.path(), p.name, true, true).unwrap().is_empty());
            assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0, "a dry run");
            write(d.path(), p.name, false, false).unwrap();
            assert!(
                write(d.path(), p.name, false, false)
                    .unwrap_err()
                    .contains("already")
            );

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

            // The lists each kind comes with find notes, and show fields those have.
            for (name, t) in &schema.traits {
                for v in &t.views {
                    let spec = lorewright_note_block::Spec::read(&v.blocks["table"], &["columns"])
                        .unwrap_or_else(|e| panic!("{name}, {}: {e}", v.title));
                    let what = format!("{name}, {}", v.title);
                    for from in &spec.from {
                        let from = schema.traits.get(from).unwrap_or_else(|| panic!("{what}"));
                        for via in &spec.via {
                            assert!(from.fields[via].to.contains(name), "{what}: {via}");
                        }
                        let shown = lorewright_note_block::words(spec.own("columns"));
                        for f in shown.iter().chain(spec.sort.iter().map(|s| &s.field)) {
                            let known = from.fields.contains_key(f) || schema.common.contains_key(f);
                            assert!(known, "{what}: {f}");
                        }
                    }
                }
            }

            let all = lorewright_plugin::Plugins::new(lorewright_registry::built_in());
            for (t, _, names) in p.folders {
                assert!(schema.traits.contains_key(*t), "{t}");
                assert!(names.iter().all(|n| n.chars().all(|c| c.is_ascii_lowercase())));
            }
            for id in p.off {
                assert!(all.get(id).is_some_and(|p| p.info().on_by_default), "{id}");
            }
        }
    }

    #[test]
    fn notes_stay_where_they_were_found() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("docs")).unwrap();
        std::fs::write(d.path().join("docs/index.html"), "").unwrap();
        std::fs::write(d.path().join("Soup.md"), "").unwrap();
        let files = write(d.path(), "wiki", true, false).unwrap();
        assert!(files.iter().any(|f| f == WHERE_NOTES_ARE), "{files:?}");
        // Not even once a note lands in docs/.
        std::fs::write(d.path().join("docs/README.md"), "").unwrap();
        assert_eq!(docs_of(d.path()), d.path());

        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("docs")).unwrap();
        let files = write(d.path(), "wiki", true, false).unwrap();
        assert!(!files.iter().any(|f| f == WHERE_NOTES_ARE), "{files:?}");
    }
}
