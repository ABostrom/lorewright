//! Every control of the Map panel, driven as the app drives it.

use std::collections::BTreeMap;
use std::path::Path;

use lorewright_core::{Schema, Vault};
use lorewright_map::MAP;
use lorewright_map::map::{self, Feature};
use lorewright_panel::{Camera, Click, Drag, Driver, Event, Mods, Point, Request, Saved, Shape, at};
use lorewright_plugin::{Applied, JobCx, Plugin as _, Terms, Writer};

/// The world is 200 by 100: green land on the left, sea on the right. Town has a map of its own with
/// Old Gate on it. Edda lives in Town. Nowhere has no note, and Hill isn't on a map.
const WORLD: &str = r#"{
  "image": "../images/maps/world.png",
  "features": {
    "Town": {"kind": "point", "at": [0.2, 0.5]},
    "River": {"kind": "line", "parts": [[[0.1, 0.1], [0.3, 0.1], [0.4, 0.3]]]},
    "Vale": {"kind": "area", "parts": [[[0.1, 0.4], [0.4, 0.4], [0.4, 0.8], [0.1, 0.8]]]},
    "Nowhere": {"kind": "point", "at": [0.8, 0.2]}
  }
}
"#;
const TOWN: &str = r#"{"of": "Town", "image": "../images/maps/Town.png", "features": {
    "Old Gate": {"kind": "point", "at": [0.5, 0.5]}}}"#;

/// The traits that are places.
const PLACES: &[&str] = &["settlement", "landmark", "region", "waterway", "range"];

fn root() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let put = |rel: &str, text: &str| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    let note = |kind: &str, rest: &str| format!("---\ncomponents: [{kind}]\n{rest}");
    put(
        "docs/Town.md",
        &note("settlement", "---\nA quiet place on the [[River]]."),
    );
    put("docs/River.md", &note("waterway", "---\n"));
    put("docs/Vale.md", &note("region", "---\n"));
    put("docs/Hill.md", &note("range", "---\n"));
    put("docs/Old Gate.md", &note("landmark", "---\n"));
    put("docs/Edda.md", &note("character", "home: \"[[Town]]\"\n---\n"));
    put("maps/world.json", WORLD);
    put("maps/Town.json", TOWN);
    for t in PLACES {
        put(
            &format!(".types/{t}.toml"),
            &format!("name = \"{t}\"\nplace = true\n"),
        );
    }
    put(
        ".types/character.toml",
        "name = \"character\"\n[fields]\nhome = { type = \"link\", to = [\"settlement\"], place = true }\n",
    );
    std::fs::create_dir_all(dir.path().join("images/maps")).unwrap();
    let mut img = image::RgbImage::from_pixel(200, 100, image::Rgb([90, 140, 70]));
    for (x, _, p) in img.enumerate_pixels_mut() {
        if x >= 120 {
            *p = image::Rgb([40, 90, 170]);
        }
    }
    for name in ["world", "Town"] {
        img.save(dir.path().join(format!("images/maps/{name}.png")))
            .unwrap();
    }
    dir
}

fn schema(root: &Path) -> Option<Schema> {
    Some(Schema::load(&root.join(".types")).unwrap())
}

fn reopen(root: &Path, saved: Saved) -> Driver {
    let vault = Vault::open(root).unwrap();
    let mut d = Driver::reopen(MAP.panels()[0].make, saved, vault, schema(root));
    look(&mut d, 1.);
    d
}

fn open(root: &Path) -> Driver {
    reopen(root, Saved::default())
}

fn canvas(d: &Driver) -> String {
    let c = d.tree().walk().find(|n| n.kind == "canvas");
    c.expect("a map").key.clone()
}

/// The canvas has come to rest, with a unit this many pixels wide.
fn look(d: &mut Driver, zoom: f64) {
    let canvas = canvas(d);
    let camera = Camera {
        x: 500.,
        y: 250.,
        zoom_x: zoom,
        zoom_y: zoom,
    };
    d.send(Event::Camera {
        canvas,
        camera,
        width: 1200.,
        height: 600.,
    });
}

/// The canvas is a thousand wide, and this world half as tall.
fn spot(x: f64, y: f64) -> Point {
    at(x * 1000., y * 500.)
}

fn click_at(d: &mut Driver, shape: &str, x: f64, y: f64, count: u8) {
    d.send(Event::Clicked(Click {
        key: canvas(d),
        shape: shape.into(),
        at: spot(x, y),
        count,
        ..Default::default()
    }));
}

/// Click bare map, and let what it starts be done.
fn tap(d: &mut Driver, x: f64, y: f64) {
    click_at(d, "", x, y, 1);
    settle(d);
}

/// Send the ticks that were asked for.
fn settle(d: &mut Driver) {
    for r in d.asked() {
        if let Request::After { key, .. } = r {
            d.send(Event::Tick { key });
        }
    }
}

fn command(d: &mut Driver, name: &str) {
    d.send(Event::Command {
        name: name.into(),
        key: canvas(d),
        shape: String::new(),
    });
}

fn shapes(d: &Driver) -> Vec<Shape> {
    d.shapes(&canvas(d)).into_iter().cloned().collect()
}

fn names(d: &Driver) -> Vec<String> {
    let mut all: Vec<_> = shapes(d)
        .into_iter()
        .map(|s| s.text)
        .filter(|t| !t.is_empty())
        .collect();
    all.sort();
    all.dedup();
    all
}

fn opened(d: &mut Driver) -> Vec<String> {
    d.asked()
        .into_iter()
        .filter_map(|r| match r {
            Request::OpenNote { note, .. } => Some(note),
            _ => None,
        })
        .collect()
}

/// The marked place's outline.
fn outline(d: &Driver) -> Vec<Point> {
    shapes(d)
        .into_iter()
        .find(|s| s.colour == "accent" && matches!(s.kind.as_str(), "line" | "area"))
        .map(|s| s.points)
        .unwrap_or_default()
}

/// Writes changes to the disk, as the app does.
struct Disk;
impl Writer for Disk {
    fn apply(
        &self,
        vault: &Vault,
        _: Option<&Schema>,
        change: lorewright_core::ops::Change,
        _: Terms,
    ) -> Result<Applied, String> {
        for e in &change.edits {
            std::fs::write(vault.docs.join(&e.rel), e.after.as_deref().unwrap()).unwrap();
        }
        Ok(Applied::default())
    }
}

/// Do the job the panel started, on the disk, and tell it how it went.
fn work(d: &mut Driver, root: &Path, picked: &[std::path::PathBuf]) {
    let (key, name, json) = d
        .asked()
        .into_iter()
        .find_map(|r| match r {
            Request::Start { key, job, json, .. } => Some((key, job, json)),
            _ => None,
        })
        .expect("a job");
    let vault = Vault::open(root).unwrap();
    let schema = schema(root);
    let cx = JobCx {
        vault: &vault,
        schema: schema.as_ref(),
        job: &name,
        writer: &Disk,
        picked,
        tell: &|_, _| true,
    };
    let job = MAP.jobs().into_iter().find(|j| j.name == name).unwrap();
    let result = job.call(&cx, &json);
    d.change_vault(Vault::open(root).unwrap());
    d.send(Event::Done { key, result });
}

fn on_disk(root: &Path) -> BTreeMap<String, Feature> {
    map::load(&root.join("maps/world.json")).unwrap()
}

#[test]
fn a_vault_without_maps_says_so() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("docs")).unwrap();
    let d = Driver::open(MAP.panels()[0].make, Vault::open(dir.path()).unwrap(), None);
    assert!(d.shows("This vault has no map"));
}

#[test]
fn names_come_with_room_for_them() {
    let dir = root();
    let mut d = open(dir.path());
    let hidden = |d: &Driver, layer: &str| d.node(layer).props.flag("hidden");
    look(&mut d, 0.05);
    assert!(hidden(&d, "point-names") && hidden(&d, "shape-names"));
    // Its picture is 200 pixels wide: drawn at half that, and then at all of it.
    look(&mut d, 0.1);
    assert!(!hidden(&d, "point-names") && hidden(&d, "shape-names"));
    look(&mut d, 0.2);
    assert!(!hidden(&d, "point-names") && !hidden(&d, "shape-names"));
    d.click("names");
    assert!(hidden(&d, "point-names") && d.shows("Show names"));
    d.click("names");
    // One with no note yet is fainter, and the name of a line or an area in italics.
    let label = |n: &str| shapes(&d).into_iter().find(|s| s.text == n).unwrap();
    assert_ne!(label("Nowhere").colour, label("Town").colour);
    assert!(label("River").props.flag("italic") && !label("Town").props.flag("italic"));
    assert!(d.shows("4 places  ·  100%"), "{:?}", d.words());
}

#[test]
fn a_click_opens_the_note_and_a_card_by_the_place() {
    let dir = root();
    let mut d = open(dir.path());
    d.click_shape("map:World", "place:Town");
    assert_eq!(opened(&mut d), ["Town.md"]);
    d.open_note("Town");
    assert!(d.shows("A quiet place on the River.") && d.shows("settlement"));
    d.click("card-read");
    let front = Request::OpenNote {
        note: "Town.md".into(),
        tab: false,
        front: true,
    };
    assert!(d.asked().contains(&front));
    assert!(d.find("card-read").is_none());

    d.click_shape("map:World", "place:River");
    d.open_note("River");
    assert!(d.shows("Nothing written yet."));
    command(&mut d, "stop");
    assert!(!d.shows("Nothing written yet."));
    // One without a note opens nothing.
    d.asked();
    d.click_shape("map:World", "place:Nowhere");
    assert_eq!(opened(&mut d), [""; 0]);
    // A note opened somewhere else takes the card away.
    d.click_shape("map:World", "place:Town");
    d.open_note("Town");
    d.open_note("Vale");
    assert!(d.find("card-close").is_none());
}

#[test]
fn the_open_note_is_marked_or_where_it_happened_is() {
    let dir = root();
    let mut d = open(dir.path());
    d.open_note("Vale");
    assert_eq!(outline(&d).len(), 4);
    let shown = |d: &mut Driver| {
        d.asked().into_iter().find_map(|r| match r {
            Request::Show { points, .. } => Some(points),
            _ => None,
        })
    };
    assert!(shown(&mut d).is_some());
    // Edda isn't on a map, but home is.
    d.open_note("Edda");
    assert_eq!(shown(&mut d), Some(vec![spot(0.2, 0.5)]));
    let town = shapes(&d)
        .into_iter()
        .find(|s| s.key == "place:Town" && s.kind == "circle");
    assert!(town.is_some());
}

#[test]
fn the_key_hides_kinds_but_never_the_open_place() {
    let dir = root();
    let mut d = open(dir.path());
    assert_eq!(names(&d), ["Nowhere", "River", "Town", "Vale"]);
    d.click("kind:waterway");
    d.click("kind:unwritten");
    assert_eq!(names(&d), ["Town", "Vale"]);
    d.open_note("River");
    assert_eq!(names(&d), ["River", "Town", "Vale"]);
    d.click("kind:unwritten");
    assert_eq!(names(&d), ["Nowhere", "River", "Town", "Vale"]);
    d.click("key");
    assert!(d.find("kind:region").is_none());
}

#[test]
fn a_query_narrows_the_map() {
    let dir = root();
    let mut d = open(dir.path());
    d.send(Event::Query("settlement".into()));
    assert_eq!(names(&d), ["Town"]);
    assert!(d.shows("1 of 4 places"));
    let saved = d.panel().save();
    assert_eq!(saved.shared.text("query"), Some("settlement"));
    assert_eq!(
        lorewright_panel::roles::known("map").unwrap().problems(&saved),
        [""; 0]
    );
    assert_eq!(names(&reopen(dir.path(), saved)), ["Town"]);
    d.typing("narrow", "settlement &&");
    assert_eq!(names(&d).len(), 4, "a query that isn't one yet hides nothing");
    assert!(d.node("narrow").props.text("error").is_some());
    d.enter("narrow", "");
    assert!(d.shows("4 places"));
}

#[test]
fn maps_nest() {
    let dir = root();
    let mut d = open(dir.path());
    assert!(d.shows("Maps here (1)"));
    d.send(Event::Clicked(Click {
        key: "map:World".into(),
        shape: "place:Town".into(),
        count: 2,
        ..Default::default()
    }));
    assert_eq!(canvas(&d), "map:Town");
    assert_eq!(names(&d), ["Old Gate"]);
    // Shut and opened again, it shows the same map.
    let again = reopen(dir.path(), d.panel().save());
    assert_eq!(canvas(&again), "map:Town");
    d.click("open-map:0");
    assert_eq!(canvas(&d), "map:World");
    // Opening a note goes to the map that has it, and one with a map of its own offers it.
    d.open_note("Old Gate");
    assert_eq!(canvas(&d), "map:Town");
    d.open_note("Town");
    assert_eq!(canvas(&d), "map:Town", "its own map is a good place for it");
    d.click("open-map:0");
    d.click("into-map:1");
    assert_eq!(canvas(&d), "map:Town");
}

#[test]
fn zooming_keeps_what_it_is_about_in_place() {
    let dir = root();
    let mut d = open(dir.path());
    d.click("zoom-in");
    let camera = |d: &mut Driver| {
        d.asked().into_iter().find_map(|r| match r {
            Request::Show { camera, .. } => camera,
            _ => None,
        })
    };
    let c = camera(&mut d).unwrap();
    assert_eq!((c.x, c.y, c.zoom_x), (500., 250., 1.4));
    // A double click goes twice as near, round where it was.
    click_at(&mut d, "", 0.1, 0.1, 2);
    let c = camera(&mut d).unwrap();
    assert_eq!((c.x, c.y, c.zoom_x), (300., 150., 2.));
    d.click("fit");
    let whole = Request::Show {
        canvas: "map:World".into(),
        points: vec![at(0., 0.), at(1000., 500.)],
        camera: None,
    };
    assert!(d.asked().contains(&whole));
}

#[test]
fn a_click_on_bare_map_is_shared_with_the_map_it_was_on() {
    let dir = root();
    let mut d = open(dir.path());
    let shared = |d: &mut Driver| {
        d.asked().into_iter().rev().find_map(|r| match r {
            Request::Share { topic, json } => Some((topic, json)),
            _ => None,
        })
    };
    let topic = lorewright_map_api::places::POINT.to_string();
    click_at(&mut d, "", 0.25, 0.5, 1);
    let json = r#"{"map":null,"at":[0.25,0.5]}"#.to_string();
    assert_eq!(shared(&mut d), Some((topic.clone(), Some(json))));
    d.open_note("Old Gate");
    assert_eq!(
        shared(&mut d),
        Some((topic, None)),
        "that spot was on the other map"
    );
    click_at(&mut d, "", 0.5, 0.5, 1);
    assert!(shared(&mut d).unwrap().1.unwrap().contains(r#""map":"Town""#));
}

fn editing(root: &Path, note: &str) -> Driver {
    let mut d = open(root);
    d.open_note(note);
    d.click("edit");
    d.asked();
    d
}

fn drag(d: &mut Driver, shape: &str, to: Point, shift: bool, ended: bool) {
    let canvas = canvas(d);
    let from = d.shape(&canvas, shape).points[0];
    d.send(Event::Dragged(Drag {
        canvas,
        shape: shape.into(),
        from,
        to,
        ended,
        mods: Mods {
            shift,
            ..Default::default()
        },
    }));
}

#[test]
fn places_are_dragged_only_while_editing_and_saved_as_one_change() {
    let dir = root();
    let mut d = open(dir.path());
    let can = |d: &Driver| d.shape("map:World", "place:Town").props.get("drag").is_some();
    assert!(!can(&d));
    d.click("edit");
    assert!(can(&d) && d.shows("Editing") && d.shows("Saved"));
    d.drag_shape("map:World", "place:Town", spot(0.25, 0.6));
    assert!(d.shows("Save (1)") && d.panel().unsaved());
    // Going to another map would lose that.
    d.open_note("Town");
    d.click("into-map:1");
    assert_eq!(canvas(&d), "map:World");
    assert!(d.shows("Save (or undo) your edits"));
    // What else changes in the file meanwhile stays as it is there.
    let mut meanwhile = on_disk(dir.path());
    assert!(meanwhile.contains_key("River"));
    let moved = Feature::Line {
        parts: vec![vec![[0.8, 0.1], [0.9, 0.2]]],
        label: None,
    };
    meanwhile.insert("River".into(), moved.clone());
    meanwhile.insert("Inn".into(), Feature::Point { at: [0.3, 0.3] });
    map::save(&dir.path().join("maps/world.json"), &meanwhile).unwrap();
    d.asked();
    command(&mut d, "save");
    assert!(d.panel().unsaved() && d.shows("Saving the map"));
    work(&mut d, dir.path(), &[]);
    assert!(!d.panel().unsaved());
    assert!(d.shows("Saved 1 place(s); 2 note(s) redrawn"), "{:?}", d.words());
    let now = on_disk(dir.path());
    assert_eq!(now["Town"], Feature::Point { at: [0.25, 0.6] });
    assert_eq!(now["River"], moved);
    assert!(now.contains_key("Inn") && names(&d).contains(&"Inn".to_string()));
    assert!(dir.path().join("images/maps/places/Town map.jpg").is_file());
    let note = std::fs::read_to_string(dir.path().join("docs/Town.md")).unwrap();
    assert!(note.contains("![[Town map.jpg]]"));
    let world = std::fs::read_to_string(dir.path().join("docs/World Map.md")).unwrap();
    assert!(
        world.contains("40.00, 33.33, [[Town]]"),
        "drawn from the map as saved: {world}"
    );
}

#[test]
fn a_failed_save_leaves_the_edits_unsaved() {
    let dir = root();
    let mut d = editing(dir.path(), "Town");
    d.drag_shape("map:World", "place:Town", spot(0.25, 0.6));
    d.click("save");
    d.done("save", Err("the disk is full"));
    assert!(d.shows("Couldn't save the map: the disk is full"));
    assert!(d.shows("Save (1)") && d.panel().unsaved());
}

#[test]
fn a_name_is_dragged_alone_and_with_shift_the_whole_shape() {
    let dir = root();
    let mut d = editing(dir.path(), "River");
    let before = outline(&d);
    drag(&mut d, "place:River", spot(0.5, 0.5), false, true);
    assert_eq!(outline(&d), before);
    assert_eq!(d.shape("map:World", "place:River").points, [spot(0.5, 0.5)]);
    d.click("centre-name");
    assert_ne!(d.shape("map:World", "place:River").points, [spot(0.5, 0.5)]);

    let from = d.shape("map:World", "place:River").points[0];
    let to = at(from.x + 100., from.y + 50.);
    // The outline goes along while it is still being dragged.
    drag(&mut d, "place:River", to, true, false);
    let near = |a: Point, b: Point| (a.x - b.x).abs() < 0.2 && (a.y - b.y).abs() < 0.2;
    assert!(near(outline(&d)[0], spot(0.2, 0.2)), "{:?}", outline(&d));
    drag(&mut d, "place:River", from, true, false);
    d.send(Event::Dragged(Drag {
        canvas: "map:World".into(),
        shape: "place:River".into(),
        from,
        to,
        ended: true,
        mods: Mods {
            shift: true,
            ..Default::default()
        },
    }));
    assert!(near(outline(&d)[0], spot(0.2, 0.2)));
    command(&mut d, "undo");
    assert!(near(outline(&d)[0], before[0]));
    command(&mut d, "redo");
    assert!(near(outline(&d)[0], spot(0.2, 0.2)));
}

#[test]
fn corners_are_moved_added_and_removed() {
    let dir = root();
    let mut d = editing(dir.path(), "River");
    drag(&mut d, "corner:0:1", spot(0.35, 0.15), false, false);
    assert_eq!(outline(&d)[1], spot(0.35, 0.15));
    d.drag_shape("map:World", "corner:0:1", spot(0.3, 0.2));
    assert_eq!(outline(&d)[1], spot(0.3, 0.2));
    assert!(d.shows("Delete corner"));

    // The dot half way along a side becomes a corner, and is the same dot until it is let go.
    drag(&mut d, "side:0:0", spot(0.2, 0.3), false, false);
    assert_eq!(outline(&d).len(), 4);
    assert_eq!(d.shape("map:World", "side:0:0").points, [spot(0.2, 0.3)]);
    let middle = spot(0.2, 0.15);
    d.send(Event::Dragged(Drag {
        canvas: "map:World".into(),
        shape: "side:0:0".into(),
        from: middle,
        to: middle,
        ended: true,
        ..Default::default()
    }));
    assert_eq!(outline(&d).len(), 3, "Escape takes it back");
    d.drag_shape("map:World", "side:0:0", spot(0.2, 0.3));
    assert_eq!(outline(&d).len(), 4);

    command(&mut d, "remove");
    assert_eq!(outline(&d).len(), 3);
    let (a, b) = (outline(&d)[0], outline(&d)[1]);
    d.click_shape("map:World", "side:0:0");
    assert_eq!(
        outline(&d)[1],
        at((a.x + b.x) / 2., (a.y + b.y) / 2.),
        "or clicked"
    );
    command(&mut d, "remove");
    d.send(Event::Clicked(Click {
        key: "map:World".into(),
        shape: "corner:0:1".into(),
        count: 1,
        right: true,
        ..Default::default()
    }));
    assert_eq!(outline(&d).len(), 2);
    d.click_shape("map:World", "corner:0:1");
    d.click("delete-corner");
    assert_eq!(outline(&d).len(), 2, "a line keeps two");
}

#[test]
fn a_line_is_drawn_on_branched_and_redrawn() {
    let dir = root();
    let mut d = editing(dir.path(), "River");
    d.click_shape("map:World", "corner:0:2");
    d.click("draw-on");
    d.click("follow");
    assert!(d.shows("Adding a branch to River"));
    tap(&mut d, 0.5, 0.5);
    command(&mut d, "finish");
    assert_eq!(outline(&d).len(), 4);

    d.click("branch");
    tap(&mut d, 0.2, 0.101);
    tap(&mut d, 0.2, 0.6);
    // The first click of a double click adds a corner, and the second finishes.
    tap(&mut d, 0.25, 0.7);
    click_at(&mut d, "", 0.25, 0.7, 2);
    assert_eq!(
        outline(&d).len(),
        5,
        "the side it starts on has a corner there too"
    );
    let lines = shapes(&d).into_iter().filter(|s| s.kind == "line").count();
    assert_eq!(lines, 2);
    d.click_shape("map:World", "corner:1:1");
    d.click("remove-piece");
    assert!(d.find("remove-piece").is_none());

    d.click("redraw");
    tap(&mut d, 0.1, 0.1);
    tap(&mut d, 0.5, 0.1);
    tap(&mut d, 0.5, 0.2);
    command(&mut d, "remove");
    command(&mut d, "finish");
    assert_eq!(outline(&d), [spot(0.1, 0.1), spot(0.5, 0.1)]);
}

#[test]
fn drawing_can_follow_the_painting() {
    let dir = root();
    let mut d = editing(dir.path(), "River");
    d.click("redraw");
    settle(&mut d);
    tap(&mut d, 0.1, 0.1);
    click_at(&mut d, "", 0.5, 0.8, 1);
    assert!(d.shows("Following the map…"));
    settle(&mut d);
    assert!(d.shows("Follow the map") && d.panel().unsaved());
    command(&mut d, "finish");
    let line = outline(&d);
    assert_eq!((line[0], *line.last().unwrap()), (spot(0.1, 0.1), spot(0.5, 0.8)));
}

#[test]
fn a_note_is_put_on_the_map_and_taken_off() {
    let dir = root();
    let mut d = editing(dir.path(), "Hill");
    assert!(d.shows("Place Hill as a point"));
    d.click("place-point");
    assert!(d.shows("Click where Hill goes"));
    // A click on another place is a click on the map while drawing.
    assert!(shapes(&d).iter().all(|s| !s.key.starts_with("place:")));
    tap(&mut d, 0.3, 0.3);
    assert_eq!(d.shape("map:World", "place:Hill").points, [spot(0.3, 0.3)]);
    d.click("take-off");
    assert!(d.shows("Place Hill as a point"));
    d.click("place-area");
    command(&mut d, "stop");
    assert!(d.shows("Place Hill as a point"), "Esc stops the drawing first");
    command(&mut d, "stop");
    assert!(!d.shows("Place Hill as a point"), "and then lets go of the note");
}

#[test]
fn a_painted_region_is_filled_from_a_click() {
    let dir = root();
    let mut d = editing(dir.path(), "Vale");
    d.click("fill");
    settle(&mut d);
    d.click("spread-more");
    assert!(d.shows("Spread 35"));
    tap(&mut d, 0.9, 0.5);
    assert!(d.shows("that's water"));
    tap(&mut d, 0.3, 0.5);
    // Too much of this little world is one colour: it says so, and nothing changes.
    assert!(!d.panel().unsaved(), "{:?}", d.words());
    d.click("stop");
    assert!(!d.shows("Spread"));
}

#[test]
fn a_place_is_given_a_map() {
    let dir = root();
    let mut d = editing(dir.path(), "Vale");
    d.click("give-map");
    assert!(matches!(d.asked()[..], [Request::Pick { save: false, .. }]));
    d.done("picture", Ok("picked"));
    let picture = dir.path().join("plan.png");
    std::fs::copy(dir.path().join("images/maps/world.png"), &picture).unwrap();
    work(&mut d, dir.path(), &[picture]);
    assert_eq!(canvas(&d), "map:Vale");
    assert!(d.shows("Vale has a map of its own"));
    assert!(dir.path().join("images/maps/Vale.png").is_file());
}
