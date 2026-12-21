//! Every plugin built into Lorewright, listed once. The CLI and the app both take their plugins
//! from here, so a plugin added to [`list`] is a command, a check, a build step and (with the
//! `ui` feature) a panel everywhere at once.

use lorewright_plugin::{Plugin, Plugins};

/// What a plugin with panels is listed as. Without the `ui` feature its panels aren't built, so it
/// is a plugin like the rest.
#[cfg(feature = "ui")]
type WithPanels = dyn lorewright_plugin_ui::UiPlugin;
#[cfg(not(feature = "ui"))]
type WithPanels = dyn Plugin;

/// One line of the list: a plugin, and whether it has panels.
enum Entry {
    Plain(&'static dyn Plugin),
    Panels(&'static WithPanels),
}

/// The one list of built-in plugins. Its order is the order everything runs and is shown in: checks,
/// build steps, commands, and the panels' buttons. (A plugin's own `order` and `requires` can still
/// move it, see [`lorewright_plugin::ordered`]; the buttons keep this order.)
fn list() -> Vec<Entry> {
    use Entry::{Panels, Plain};
    vec![
        // The structural checks first, so their findings head the report.
        Plain(&lorewright_vault_rules::VAULT_RULES),
        // The core panels: plugins like the rest, so a vault can switch any of them off. Before the
        // other panels, as the ☰ menu's Panels list keeps them at its head, after the note.
        Panels(&lorewright_outliner::OUTLINER),
        Panels(&lorewright_details::DETAILS),
        Panels(&lorewright_browser::BROWSER),
        // Before the other build steps, so its map steps run first in `lorewright build`.
        Panels(&lorewright_map::MAP),
        Plain(&lorewright_lore_rules::LORE_RULES),
        Plain(&lorewright_gm_notes::GM_NOTES),
        Panels(&lorewright_graph::GRAPH),
        Plain(&lorewright_ties::TIES),
        Panels(&lorewright_lineage::LINEAGE),
        Plain(&lorewright_roles::ROLES),
        Panels(&lorewright_knowledge::KNOWLEDGE),
        Plain(&lorewright_knowledge::CLAIM_TOOLS),
        Panels(&lorewright_generate::GENERATE),
        Panels(&lorewright_timeline::TIMELINE),
        Panels(&lorewright_handout::HANDOUT),
        Panels(&lorewright_calendar::CALENDAR),
        Panels(&lorewright_publish::PUBLISH),
        Panels(&lorewright_publish::HISTORY),
        Plain(&lorewright_export::EXPORT),
        Plain(&lorewright_import::IMPORT),
        Plain(&lorewright_site_plugin::SITE),
        Plain(&lorewright_rpg_pack::RPG_PACK),
        // Experimental, off by default.
        Plain(&lorewright_stamp::STAMP),
        Plain(&lorewright_writing_aids::WRITING_AIDS),
        Panels(&lorewright_ext_panels::EXT_PANELS),
    ]
}

/// The built-in plugins, in the list's order.
pub fn built_in() -> Vec<&'static dyn Plugin> {
    list()
        .into_iter()
        .map(|e| match e {
            Entry::Plain(p) => p,
            Entry::Panels(p) => p as &'static dyn Plugin,
        })
        .collect()
}

/// Every plugin: the built-in ones, then each extension installed on this computer.
pub fn all() -> Plugins {
    let mut list = built_in();
    list.extend(
        lorewright_extension_host::all()
            .into_iter()
            .map(|e| e as &'static dyn Plugin),
    );
    Plugins::new(list)
}

/// The plugins with panels, in the order their buttons appear.
#[cfg(feature = "ui")]
pub fn with_views() -> Vec<&'static dyn lorewright_plugin_ui::UiPlugin> {
    list()
        .into_iter()
        .filter_map(|e| match e {
            Entry::Plain(_) => None,
            Entry::Panels(p) => Some(p),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_plugin::Kind;

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = built_in().iter().map(|p| p.info().id).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }

    #[test]
    fn view_plugins_are_listed_with_their_panels() {
        for e in list() {
            if let Entry::Plain(p) = e {
                let info = p.info();
                assert!(
                    info.kind != Kind::View,
                    "{} is a view, so list it as Panels",
                    info.id
                );
            }
        }
    }

    #[cfg(feature = "ui")]
    #[test]
    fn every_panel_plugin_has_a_view() {
        for p in with_views() {
            assert!(
                !p.views().is_empty(),
                "{} is listed as Panels but has none",
                p.info().id
            );
        }
    }

    /// The views that take hand-offs are named by constants: each must be a real panel.
    #[cfg(feature = "ui")]
    #[test]
    fn hand_off_views_exist() {
        use lorewright_plugin_ui::views;
        let panels: Vec<_> = with_views()
            .iter()
            .flat_map(|p| p.views())
            .map(|v| v.panel)
            .collect();
        for v in [views::CONTENT_BROWSER, views::TIMELINE, views::GRAPH] {
            assert!(panels.contains(&v.0), "no plugin has the panel {}", v.0);
        }
    }

    /// A plugin crate that depends on another plugin crate either requires that plugin (and is
    /// off while it is off) or lists the crate under `[package.metadata.lorewright] uses`: it
    /// uses the code as a library and leaves that part out while the plugin is off
    /// (`lorewright_plugin::is_running`). Dev-dependencies don't count.
    #[test]
    fn plugin_crates_depend_on_each_other_openly() {
        use std::collections::BTreeMap;
        let plugins_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../plugins");
        // Which plugin ids each crate brings, from the plugins' type paths.
        let mut ids: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        let mut requires: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for p in built_in() {
            let krate = p.type_path().split("::").next().unwrap().replace('_', "-");
            ids.entry(krate.clone()).or_default().push(p.info().id);
            requires.entry(krate).or_default().extend(p.requires());
        }
        let mut wrong = Vec::new();
        for dir in std::fs::read_dir(&plugins_dir).unwrap().flatten() {
            let Ok(text) = std::fs::read_to_string(dir.path().join("Cargo.toml")) else {
                continue;
            };
            let manifest: toml::Table = text.parse().unwrap();
            let name = manifest["package"]["name"].as_str().unwrap().to_string();
            let uses: Vec<&str> = manifest["package"]
                .get("metadata")
                .and_then(|m| m.get("lorewright"))
                .and_then(|l| l.get("uses"))
                .and_then(|u| u.as_array())
                .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
                .unwrap_or_default();
            let deps = manifest.get("dependencies").and_then(|d| d.as_table());
            for dep in deps.into_iter().flat_map(|d| d.keys()) {
                let Some(dep_ids) = ids.get(dep) else {
                    continue; // not a plugin crate: the core, an engine, a model crate
                };
                if dep == &name || uses.contains(&dep.as_str()) {
                    continue;
                }
                let req = requires.get(&name).cloned().unwrap_or_default();
                if !dep_ids.iter().any(|id| req.contains(id)) {
                    wrong.push(format!(
                        "{name} depends on {dep} but neither requires {dep_ids:?} nor lists it in [package.metadata.lorewright] uses"
                    ));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
