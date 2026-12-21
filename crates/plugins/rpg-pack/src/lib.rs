//! The RPG world pack: the traits a tabletop world needs, ready to use. Places (realm, continent,
//! region, settlement, landmark, range, waterway, feature), people and groups (character, race,
//! culture, faction, house, organisation, title, deity), history and lore (era, event, myth,
//! prophecy, chronicle, artifact, item...), and play (campaign, session, scene, handout).
//!
//! It is off until a vault switches it on (`lorewright plugins --on rpg`). Then a vault with no
//! `.types` folder of its own is typed by the pack alone, and a vault that has one keeps its own
//! file for any trait both define. The traits started as Renascitur's, with its own names taken out.

use lorewright_plugin::{Info, Kind, Plugin};

pub struct RpgPack;

/// The plugin, for the app's and the CLI's lists.
pub static RPG_PACK: RpgPack = RpgPack;

impl Plugin for RpgPack {
    fn info(&self) -> Info {
        Info {
            id: "rpg",
            name: "RPG world pack",
            about: "Traits for a tabletop world: places, people, factions, history and play",
            kind: Kind::World,
            on_by_default: false,
            experimental: false,
        }
    }

    fn types(&self) -> Vec<&'static str> {
        vec![
            include_str!("../types/_common.toml"),
            include_str!("../types/artifact.toml"),
            include_str!("../types/campaign.toml"),
            include_str!("../types/celestial.toml"),
            include_str!("../types/character.toml"),
            include_str!("../types/chronicle.toml"),
            include_str!("../types/continent.toml"),
            include_str!("../types/cosmic-force.toml"),
            include_str!("../types/culture.toml"),
            include_str!("../types/deity.toml"),
            include_str!("../types/era.toml"),
            include_str!("../types/essay.toml"),
            include_str!("../types/event.toml"),
            include_str!("../types/faction.toml"),
            include_str!("../types/feature.toml"),
            include_str!("../types/handout.toml"),
            include_str!("../types/house.toml"),
            include_str!("../types/item.toml"),
            include_str!("../types/landmark.toml"),
            include_str!("../types/language.toml"),
            include_str!("../types/myth.toml"),
            include_str!("../types/organisation.toml"),
            include_str!("../types/prophecy.toml"),
            include_str!("../types/race.toml"),
            include_str!("../types/range.toml"),
            include_str!("../types/realm.toml"),
            include_str!("../types/region.toml"),
            include_str!("../types/resource.toml"),
            include_str!("../types/scene.toml"),
            include_str!("../types/session.toml"),
            include_str!("../types/settlement.toml"),
            include_str!("../types/technology.toml"),
            include_str!("../types/title.toml"),
            include_str!("../types/tradition.toml"),
            include_str!("../types/waterway.toml"),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_trait_parses_and_links_resolve() {
        let installed = lorewright_core::snapshot::Snapshot {
            types: RPG_PACK.types(),
            ..Default::default()
        };
        let _pinned = lorewright_core::snapshot::pin(installed.settled());
        let dir = std::env::temp_dir().join(format!("lw-rpg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let schema = lorewright_core::Schema::load(&dir).unwrap();
        // Every text is a trait, except the common fields.
        assert_eq!(schema.traits.len(), RPG_PACK.types().len() - 1);
        assert!(schema.common.contains_key("status"));
        assert!(!schema.traits.contains_key(lorewright_core::types::COMMON));
        // Every link field points at traits the pack has, and every inverse names a real field.
        for t in schema.traits.values() {
            for (name, f) in &t.fields {
                for to in &f.to {
                    assert!(
                        schema.traits.contains_key(to),
                        "{}.{name} links to unknown trait {to}",
                        t.name
                    );
                }
            }
        }
        for r in schema.two_way() {
            assert!(
                schema.traits[&r.parent].fields.contains_key(&r.parent_field),
                "{}.{}",
                r.parent,
                r.parent_field
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
