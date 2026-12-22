//! The views a kind of note carries, on the website: of what its readers may see, and nowhere in the
//! notes themselves.

use lorewright_core::Vault;
use lorewright_plugin::{Plugins, Settings};
use lorewright_site::{Options, export};

const HOUSE: &str = r#"
name = "house"
[[views]]
title = "Members"
table = """
from: character
via: house
"""
[[views]]
title = "Deeds"
dataview = """
TABLE WITHOUT ID file.link AS Deed, day AS Day
FROM #deed
WHERE contains(who, this.file.link)
"""
[[views]]
title = "Cousins"
table = """
from: character
via: cousin
"""
"#;

const CHARACTER: &str = r#"
name = "character"
[fields]
age = { type = "number" }
house = { type = "link", to = ["house"] }
"#;

/// The page of a house on a website, public or for its keeper alone.
fn page(public: bool) -> String {
    let plugins = Plugins::new(vec![&lorewright_tables::TABLES]);
    let mut on = Settings::default();
    on.plugins.insert("tables".into(), true);
    plugins.install(&on, None);

    let dir = tempfile::tempdir().unwrap();
    let member =
        |age: u8| format!("---\ncomponents: [character]\nhouse: \"[[House Vey]]\"\nage: {age}\n---\n");
    for (rel, text) in [
        (".types/house.toml", HOUSE.to_string()),
        (".types/character.toml", CHARACTER.into()),
        (
            "docs/House Vey.md",
            "---\ncomponents: [house]\n---\nBoatwrights.\n".into(),
        ),
        ("docs/Edda.md", member(41)),
        ("docs/Story/Vex.md", member(77)),
        (
            "docs/The Launch.md",
            "---\ntags: [deed]\nday: 3 May\nwho: \"[[House Vey]]\"\n---\n".into(),
        ),
    ] {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let vault = Vault::open(dir.path()).unwrap();
    let out = dir.path().join("site");
    let opts = Options {
        public,
        title: "Test".into(),
        repo: None,
        branch: "main".into(),
        thumbnail: None,
        extras: None,
    };
    export(&vault, &out, &opts, Vec::new()).unwrap();
    let site = std::fs::read_to_string(out.join("vault.json")).unwrap();
    let site: serde_json::Value = serde_json::from_str(&site).unwrap();
    let notes = site["notes"].as_array().unwrap();
    let house = notes.iter().find(|n| n["n"] == "House Vey").unwrap();
    house["h"].as_str().unwrap().to_string()
}

#[test]
fn a_house_shows_its_members_to_those_who_may_know_them() {
    let all = page(false);
    let (words, views) = all.split_once("Members").expect("the view has its title");
    assert!(words.contains("Boatwrights."), "{all}");
    assert!(views.contains("#/n/Edda") && views.contains(">41<"), "{all}");
    assert!(views.contains("Vex") && views.contains(">77<"), "{all}");
    assert!(views.contains("Deeds") && views.contains(">3 May<"), "{all}");
    assert!(
        !all.contains("Cousins"),
        "a view with nothing in it isn't shown: {all}"
    );

    let public = page(true);
    assert!(public.contains("#/n/Edda") && public.contains(">41<"), "{public}");
    assert!(!public.contains("Vex") && !public.contains("77"), "{public}");
}
