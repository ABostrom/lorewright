//! The contract `lorewright.places`, asked as another plugin would.

use std::path::Path;

use lorewright_core::Vault;
use lorewright_map_api::places::{All, Around, MAPS, PICTURE, Picture};
use lorewright_plugin::contract::{Problem, Seat};
use lorewright_plugin::{Plugins, Settings, Trust};
use serde_json::json;

const WORLD: &str = r#"{"image": "../images/maps/world.png", "features": {
  "Aldgate": {"kind": "point", "at": [0.25, 0.5]},
  "Long Water": {"kind": "line", "parts": [[[0.1, 0.1], [0.4, 0.2]]], "label": [0.2, 0.2]},
  "Hidden Keep": {"kind": "point", "at": [0.7, 0.7]}}}"#;

fn vault() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let put = |rel: &str, text: &str| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    let note = |fm: &str| format!("---\ncomponents: [settlement]\n{fm}---\n");
    put("docs/Aldgate.md", &note(""));
    put("docs/Hidden Keep.md", &note("publish: false\n"));
    put("maps/world.json", WORLD);
    put(
        "maps/Aldgate.json",
        r#"{"of": "Aldgate", "image": "../images/maps/Aldgate.png", "features": {"Old Gate": {"kind": "point", "at": [0.5, 0.5]}}}"#,
    );
    std::fs::create_dir_all(dir.path().join("images/maps")).unwrap();
    for name in ["world", "Aldgate"] {
        image::RgbImage::from_pixel(200, 150, image::Rgb([90, 140, 70]))
            .save(dir.path().join(format!("images/maps/{name}.png")))
            .unwrap();
    }
    dir
}

fn with_map<R>(root: &Path, reader: Trust, f: impl FnOnce(&Seat) -> R) -> R {
    let vault = Vault::open(root).unwrap();
    let seat = Seat {
        vault: &vault,
        schema: None,
        reader,
    };
    Plugins::new(vec![&lorewright_map::MAP])
        .installed(&Settings::default(), None)
        .with(|| f(&seat))
}

#[test]
fn every_map_with_what_is_on_it() {
    let dir = vault();
    let maps = with_map(dir.path(), Trust::Full, |s| MAPS.ask(s, &All {}).unwrap());
    let heads: Vec<_> = maps
        .iter()
        .map(|m| (m.name.as_str(), m.of.as_deref(), m.parent, m.image.as_str()))
        .collect();
    assert_eq!(
        heads,
        [
            ("World", None, None, "images/maps/world.png"),
            ("Aldgate", Some("Aldgate"), Some(0), "images/maps/Aldgate.png"),
        ]
    );
    // Word for word what the map file says, which the website hands to the browser app.
    let file: serde_json::Value = serde_json::from_str(WORLD).unwrap();
    assert_eq!(json!(maps[0].places), file["features"]);
}

#[test]
fn a_lesser_reader_gets_no_name_they_may_not_see() {
    let dir = vault();
    let maps = with_map(dir.path(), Trust::Public, |s| MAPS.ask(s, &All {}).unwrap());
    let names: Vec<_> = maps[0].places.keys().collect();
    assert_eq!(names, ["Aldgate"]);
    let ask = Around {
        places: vec!["Hidden Keep".into()],
        size: 200,
    };
    let why = with_map(dir.path(), Trust::Public, |s| PICTURE.ask(s, &ask)).unwrap_err();
    assert!(why.to_string().contains("on the map"), "{why}");
}

#[test]
fn a_picture_round_some_places() {
    let dir = vault();
    let ask = Around {
        places: vec!["Aldgate".into(), "Nowhere".into()],
        size: 200,
    };
    let p: Picture = with_map(dir.path(), Trust::Full, |s| PICTURE.ask(s, &ask)).unwrap();
    assert!(p.data_url().starts_with("data:image/jpeg;base64,/9j/"));
    let img = image::load_from_memory(&p.file().unwrap()).unwrap();
    assert_eq!((img.width(), img.height()), (200, 200));

    let nowhere = Around {
        places: vec!["Nowhere".into()],
        size: 0,
    };
    let why = with_map(dir.path(), Trust::Full, |s| PICTURE.ask(s, &nowhere)).unwrap_err();
    assert!(matches!(why, Problem::Failed(_)), "{why}");
}
