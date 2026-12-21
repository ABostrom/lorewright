//! Every plugin built into Lorewright, listed once. The CLI and the app both take their plugins
//! from here, so a plugin added to [`BUILT_IN`] is a command, a check, a build step and (with the
//! `ui` feature) a panel everywhere at once.

use lorewright_plugin::{Plugin, Plugins};

/// The built-in plugins, in the order their build steps run.
pub fn built_in() -> Vec<&'static dyn Plugin> {
    vec![
        // The structural checks first, so their findings head the report.
        &lorewright_vault_rules::VAULT_RULES,
        // Before the other build steps, so its map steps run first in `lorewright build`.
        &lorewright_map::MAP,
        &lorewright_lore_rules::LORE_RULES,
        &lorewright_gm_notes::GM_NOTES,
        &lorewright_publish::PUBLISH,
        &lorewright_publish::HISTORY,
        &lorewright_lineage::LINEAGE,
        &lorewright_ties::TIES,
        &lorewright_graph::GRAPH,
        &lorewright_roles::ROLES,
        &lorewright_knowledge::KNOWLEDGE,
        &lorewright_knowledge::CLAIM_TOOLS,
        &lorewright_generate::GENERATE,
        &lorewright_timeline::TIMELINE,
        &lorewright_export::EXPORT,
        &lorewright_import::IMPORT,
        &lorewright_site_plugin::SITE,
        &lorewright_handout::HANDOUT,
        &lorewright_calendar::CALENDAR,
        &lorewright_rpg_pack::RPG_PACK,
        // Experimental, off by default.
        &lorewright_stamp::STAMP,
        &lorewright_writing_aids::WRITING_AIDS,
        &lorewright_ext_panels::EXT_PANELS,
        // The core panels: plugins like the rest, so a vault can switch any of them off.
        &lorewright_outliner::OUTLINER,
        &lorewright_details::DETAILS,
        &lorewright_browser::BROWSER,
    ]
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
    vec![
        // The core panels first: the ☰ menu's Panels list keeps them at its head, after the note.
        &lorewright_outliner::OUTLINER,
        &lorewright_details::DETAILS,
        &lorewright_browser::BROWSER,
        &lorewright_map::MAP,
        &lorewright_graph::GRAPH,
        &lorewright_lineage::LINEAGE,
        &lorewright_knowledge::KNOWLEDGE,
        &lorewright_generate::GENERATE,
        &lorewright_timeline::TIMELINE,
        &lorewright_handout::HANDOUT,
        &lorewright_calendar::CALENDAR,
        &lorewright_publish::PUBLISH,
        &lorewright_publish::HISTORY,
        &lorewright_ext_panels::EXT_PANELS,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = built_in().iter().map(|p| p.info().id).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }

    #[cfg(feature = "ui")]
    #[test]
    fn every_panel_plugin_is_listed() {
        let ids: Vec<_> = built_in().iter().map(|p| p.info().id).collect();
        for p in with_views() {
            assert!(
                ids.contains(&p.info().id),
                "{} has panels but is not built in",
                p.info().id
            );
        }
    }
}
