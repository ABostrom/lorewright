//! What a run makes goes on the maps in the same change, through whichever map plugin is on.

use lorewright_core::ops::Ops;
use lorewright_core::{Schema, Vault};
use lorewright_gen::Generators;
use lorewright_gen::pipeline::Request;
use lorewright_generate::GENERATE;
use lorewright_plugin::{Plugin, Plugins, Settings};

fn root() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let put = |rel: &str, text: &str| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    put(
        ".types/region.toml",
        "name = \"region\"\nplace = true\n[fields]\n",
    );
    put(
        ".types/landmark.toml",
        "name = \"landmark\"\nplace = true\n[fields]\ninside = { type = \"link\", to = [\"region\"], place = true }\n",
    );
    put(
        ".types/character.toml",
        "name = \"character\"\n[fields]\nlocation = { type = \"link\", to = [\"region\"], place = true }\n",
    );
    put("docs/Vale.md", "---\ncomponents: [region]\n---\n");
    put(
        ".lorewright/generators/inn.toml",
        "makes = [\"landmark\"]\ndescription = \"An inn\"\n[from.region]\ninside = \"it\"\n[fields]\ninside = { copy = \"here.region\" }\nname = { names = \"inns\" }\n",
    );
    put(
        ".lorewright/names/inns.toml",
        "[parts]\na = [\"Old Oak\"]\n[patterns]\nlandmark = [\"{a}\"]\nplace = [\"{a}\"]\n",
    );
    put(
        ".lorewright/generators/keeper.toml",
        "makes = [\"character\"]\ndescription = \"An innkeeper\"\n[fields]\nlocation = { copy = \"here.region\" }\nname = { names = \"keepers\" }\n",
    );
    put(
        ".lorewright/names/keepers.toml",
        "[parts]\na = [\"Odo Fenn\"]\n[patterns]\nperson = [\"{a}\"]\n",
    );
    // Somebody first, then the place they keep.
    put(
        ".lorewright/pipelines/keeper-and-inn.toml",
        "description = \"An innkeeper and an inn\"\n[[stage]]\nid = \"keeper\"\ngenerator = \"keeper\"\n[[stage]]\nid = \"inn\"\ngenerator = \"inn\"\nfrom = \"start\"\n",
    );
    put(
        "maps/world.json",
        r#"{"image": "../images/none.png", "features": {
            "Vale": {"kind": "area", "parts": [[[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]]]}}}"#,
    );
    put(
        "maps/Vale.json",
        r#"{"of": "Vale", "image": "../images/none.png", "features": {}}"#,
    );
    dir
}

/// Run `run` with this map plugin on and stage it: what was placed, and both maps' files as they would be.
fn made(
    run: &str,
    map: Option<&'static dyn Plugin>,
    from: Option<&str>,
    at: Option<[f64; 2]>,
) -> Result<(Vec<String>, [String; 2]), String> {
    let dir = root();
    let vault = Vault::open(dir.path()).unwrap();
    let schema = Schema::load(&dir.path().join(".types")).unwrap();
    let mut all: Vec<&'static dyn Plugin> = vec![&GENERATE];
    all.extend(map);
    let mut on = Settings::default();
    all.iter().for_each(|p| on.set(&p.info(), true));
    Plugins::new(all).installed(&on, None).with(|| {
        let mut ops = Ops::new(&vault, Some(&schema), run);
        let req = Request {
            run: run.into(),
            from: from.map(String::from),
            at,
            seed: 1,
            ..Default::default()
        };
        let g = Generators::new(dir.path());
        let out = g.run(&mut ops, &req)?;
        let placed = g.place(&mut ops, &req, &out)?;
        let maps = ["maps/world.json", "maps/Vale.json"].map(|m| ops.text(&format!("../{m}")).unwrap());
        Ok((placed, maps))
    })
}

const MAPS: [&dyn Plugin; 2] = [&lorewright_map::MAP, &lorewright_map_ink::INK];

#[test]
fn a_run_at_a_point_knows_the_land_and_goes_there_on_the_world_map() {
    for map in MAPS {
        let (placed, files) = made("inn", Some(map), None, Some([0.3, 0.4])).unwrap();
        assert_eq!(placed, ["Old Oak"], "{}", map.info().id);
        let world: serde_json::Value = serde_json::from_str(&files[0]).unwrap();
        assert_eq!(world["features"]["Old Oak"]["at"], serde_json::json!([0.3, 0.4]));
    }
}

#[test]
fn only_a_place_made_at_a_point_is_pinned() {
    for map in MAPS {
        let (placed, files) = made("keeper", Some(map), None, Some([0.3, 0.4])).unwrap();
        assert!(placed.is_empty(), "{}: {placed:?}", map.info().id);
        assert!(files.iter().all(|f| !f.contains("Odo Fenn")));

        // A place made beside them still goes on the map of the region it sits in.
        let (placed, files) = made("keeper-and-inn", Some(map), None, Some([0.3, 0.4])).unwrap();
        assert_eq!(placed, ["Old Oak (Vale)"], "{}", map.info().id);
        assert!(files.iter().all(|f| !f.contains("Odo Fenn")));
    }
}

#[test]
fn a_place_made_inside_another_goes_on_that_ones_own_map() {
    let mut told = Vec::new();
    for map in MAPS {
        let (placed, files) = made("inn", Some(map), Some("Vale"), None).unwrap();
        assert_eq!(placed, ["Old Oak (Vale)"], "{}", map.info().id);
        assert!(!files[0].contains("Old Oak") && files[1].contains("Old Oak"));
        told.push(files);
    }
    assert_eq!(told[0], told[1]);
}

#[test]
fn without_a_map_plugin_only_a_run_at_a_point_is_refused() {
    let (placed, _) = made("inn", None, Some("Vale"), None).unwrap();
    assert!(placed.is_empty());
    let why = made("inn", None, None, Some([0.3, 0.4])).unwrap_err();
    assert!(why.contains("map"), "{why}");
}
