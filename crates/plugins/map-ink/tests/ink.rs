//! The Ink map beside the Map plugin: the same answers to the contract, and a chart that works.

use std::path::Path;

use lorewright_core::{Schema, Vault};
use lorewright_map_api::places::{All, Around, MAPS, Map, New, PICTURE, POINT, PUT, Put, Spot};
use lorewright_map_ink::INK;
use lorewright_panel::{Click, Driver, Event, Node, Request, at};
use lorewright_plugin::contract::Seat;
use lorewright_plugin::{Plugin, Plugins, Settings, Trust};

/// A world 200 by 100 with a town, a river, a range and a region, and a map of the town that has one
/// of its gate in turn.
fn root() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let put = |rel: &str, text: &str| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    for (name, kind) in [
        ("Town", "settlement"),
        ("River", "waterway"),
        ("Hills & Dales", "range"),
        ("Vale", "region"),
        ("Gate", "landmark"),
        ("Arch", "landmark"),
    ] {
        put(
            &format!("docs/{name}.md"),
            &format!("---\ncomponents: [{kind}]\n---\n"),
        );
        put(
            &format!(".types/{kind}.toml"),
            &format!("name = \"{kind}\"\nplace = true\n"),
        );
    }
    put(
        "docs/Edda.md",
        "---\ncomponents: [person]\nhome: \"[[Gate]]\"\n---\n",
    );
    put(
        ".types/person.toml",
        "name = \"person\"\n[fields]\nhome = { type = \"link\", to = [\"landmark\"], place = true }\n",
    );
    put(
        "docs/Secret.md",
        "---\ncomponents: [landmark]\npublish: false\n---\n",
    );
    put(
        "maps/world.json",
        r#"{"image": "../images/world.png", "features": {
            "Town": {"kind": "point", "at": [0.4, 0.5]},
            "Secret": {"kind": "point", "at": [0.6, 0.5]},
            "Nowhere": {"kind": "point", "at": [0.9, 0.9]},
            "River": {"kind": "line", "parts": [[[0.1, 0.1], [0.3, 0.2], [0.3, 0.4]]]},
            "Hills & Dales": {"kind": "line", "parts": [[[0.5, 0.1], [0.7, 0.1]]], "label": [0.6, 0.2]},
            "Vale": {"kind": "area", "parts": [[[0.2, 0.6], [0.5, 0.6], [0.5, 0.9]]]}}}"#,
    );
    put(
        "maps/Town.json",
        r#"{"of": "Town", "image": "../images/town.png", "features": {"Gate": {"kind": "point", "at": [0.5, 0.5]}}}"#,
    );
    put(
        "maps/deep/Gate.json",
        r#"{"of": "Gate", "image": "../../images/town.png", "features": {"Arch": {"kind": "point", "at": [0.2, 0.2]}}}"#,
    );
    put("maps/notes.json", r#"{"something": "else"}"#);
    std::fs::create_dir_all(dir.path().join("images")).unwrap();
    for (name, h) in [("world", 100), ("town", 200)] {
        let img = image::RgbImage::new(200, h);
        img.save(dir.path().join(format!("images/{name}.png"))).unwrap();
    }
    dir
}

fn ask<R>(plugin: &'static dyn Plugin, root: &Path, reader: Trust, f: impl FnOnce(&Seat) -> R) -> R {
    let vault = Vault::open(root).unwrap();
    let mut on = Settings::default();
    on.set(&plugin.info(), true);
    let seat = Seat::new(&vault, None).reader(reader);
    Plugins::new(vec![plugin]).installed(&on, None).with(|| f(&seat))
}

#[test]
fn both_map_plugins_give_the_same_maps() {
    let dir = root();
    for reader in [Trust::Full, Trust::Public] {
        let maps = |p| -> Vec<Map> { ask(p, dir.path(), reader, |s| MAPS.ask(s, &All {}).unwrap()) };
        let (theirs, ours) = (maps(&lorewright_map::MAP), maps(&INK));
        assert_eq!(theirs, ours);
        assert_eq!(
            ours.iter().map(|m| m.parent).collect::<Vec<_>>(),
            [None, Some(0), Some(1)]
        );
        assert_eq!((ours[0].width, ours[0].height), (200, 100));
        assert_eq!(ours[0].places.contains_key("Nowhere"), reader == Trust::Full);
    }
}

#[test]
fn both_put_a_place_on_the_maps_alike_and_write_nothing() {
    let dir = root();
    let new = |name: &str, map: Option<&str>, at| New {
        name: name.into(),
        map: map.map(String::from),
        at,
    };
    let want = Put {
        places: vec![
            new("Inn", None, Some([0.2, 0.3])),
            new("Town", None, Some([0.45, 0.5])),
            new("Smithy", Some("Town"), None),
            new("Gate", Some("Town"), None),
        ],
    };
    let before = std::fs::read_to_string(dir.path().join("maps/world.json")).unwrap();
    let put = |p, reader| ask(p, dir.path(), reader, |s| PUT.ask(s, &want));
    let change = put(&INK, Trust::Full).unwrap();
    assert_eq!(change, put(&lorewright_map::MAP, Trust::Full).unwrap());
    let files: Vec<_> = change.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(files, ["maps/Town.json", "maps/world.json"]);
    assert_eq!(change.spots[1].at, [0.45, 0.5]);
    assert_eq!(
        change.spots[3].at,
        [0.5, 0.5],
        "a place with no spot asked for stays"
    );
    assert_eq!(
        before,
        std::fs::read_to_string(dir.path().join("maps/world.json")).unwrap()
    );

    std::fs::write(dir.path().join(&change.files[1].path), &change.files[1].text).unwrap();
    let maps = ask(&INK, dir.path(), Trust::Full, |s| MAPS.ask(s, &All {}).unwrap());
    assert_eq!(maps[0].places["Inn"].at, Some([0.2, 0.3]));
    assert_eq!(maps[0].places.len(), 7);

    for p in [&INK as &'static dyn Plugin, &lorewright_map::MAP] {
        assert!(put(p, Trust::Public).is_err());
    }
}

#[test]
fn a_handout_gets_an_inked_picture_of_only_what_it_asks_for() {
    let dir = root();
    let picture = |places: &[&str]| {
        let around = Around {
            places: places.iter().map(|p| p.to_string()).collect(),
            size: 0,
        };
        ask(&INK, dir.path(), Trust::Full, |s| PICTURE.ask(s, &around))
    };
    let p = picture(&["Town", "Hills & Dales", "Not there"]).unwrap();
    assert_eq!(p.mime, "image/svg+xml");
    let svg = String::from_utf8(p.file().unwrap()).unwrap();
    assert!(
        svg.contains(">Town<") && svg.contains(">Hills &amp; Dales<"),
        "{svg}"
    );
    assert!(!svg.contains("River") && !svg.contains("Secret") && !svg.contains("Not there"));
    assert!(picture(&["Not there"]).is_err());
}

fn open(root: &Path) -> Driver {
    let types = Schema::load(&root.join(".types")).ok();
    Driver::open(INK.panels()[0].make, Vault::open(root).unwrap(), types)
}

fn chart(d: &Driver) -> String {
    d.tree()
        .walk()
        .find(|n: &&Node| n.kind == "canvas")
        .unwrap()
        .key
        .clone()
}

fn click(d: &mut Driver, shape: &str, count: u8) {
    d.send(Event::Clicked(Click {
        key: chart(d),
        shape: shape.into(),
        at: at(250., 125.),
        count,
        ..Default::default()
    }));
}

#[test]
fn the_chart_opens_notes_and_the_maps_inside() {
    let dir = root();
    let mut d = open(dir.path());
    assert_eq!(chart(&d), "ink:World");
    assert!(
        d.shapes("ink:World").iter().all(|s| s.kind != "image"),
        "no painted picture"
    );
    click(&mut d, "place:Town", 1);
    let opened = |d: &mut Driver, note: &str| {
        let asked = d.asked();
        (asked.iter()).any(|r| matches!(r, Request::OpenNote { note: n, .. } if n == note))
    };
    assert!(opened(&mut d, "Town.md"), "a click opens the note");
    click(&mut d, "place:Town", 2);
    assert_eq!(chart(&d), "ink:Town");
    d.click("turn:0");
    assert_eq!(chart(&d), "ink:World");
}

#[test]
fn an_opened_note_is_found_on_whichever_map_has_it() {
    let dir = root();
    let mut d = open(dir.path());
    d.open_note("Arch");
    assert_eq!(chart(&d), "ink:Gate");
    assert!(d.asked().iter().any(|r| matches!(r, Request::Show { .. })));
    // A person is where they live.
    d.open_note("Edda");
    assert_eq!(chart(&d), "ink:Town");
}

#[test]
fn a_spot_is_shared_as_any_map_shares_it() {
    let dir = root();
    let mut d = open(dir.path());
    click(&mut d, "", 1);
    let json = d.asked().into_iter().find_map(|r| match r {
        Request::Share { topic, json } if topic == POINT => json,
        _ => None,
    });
    let spot: Spot = serde_json::from_str(&json.unwrap()).unwrap();
    assert_eq!(
        spot,
        Spot {
            map: None,
            at: [0.25, 0.25]
        }
    );
}

#[test]
fn show_on_map_leaves_the_places_asked_for() {
    let dir = root();
    let mut d = open(dir.path());
    let places = |d: &Driver| -> usize {
        let shapes = d.shapes("ink:World");
        let keys: std::collections::BTreeSet<&str> = shapes
            .iter()
            .map(|s| s.key.as_str())
            .filter(|k| k.starts_with("place:"))
            .collect();
        keys.len()
    };
    assert_eq!(places(&d), 6);
    d.send(Event::Query("settlement".into()));
    assert_eq!(places(&d), 1);
    assert_eq!(d.panel().save().shared.text("query"), Some("settlement"));
    d.click("all");
    assert_eq!(places(&d), 6);
}
