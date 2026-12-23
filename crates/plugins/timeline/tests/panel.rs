//! Every control of the Timeline panel, driven as the app drives it.

use std::path::{Path, PathBuf};

use lorewright_core::{Schema, Vault};
use lorewright_panel::{
    Camera, Click, Driver, Drop as Dropped, Event, Mods, Request, Saved, Shape, Taker, Takes, at,
};
use lorewright_plugin::Plugin as _;
use lorewright_timeline::TIMELINE;

/// Two ages with years and one without. The Siege is part of the War, and the Empire tells it later.
const NOTES: &[(&str, &str)] = &[
    ("Ages/The First Age", "components: [era]\n"),
    ("Ages/The Second Age", "components: [era]\n"),
    ("Ages/The Third Age", "components: [era]\n"),
    (
        "Events/The War",
        "components: [event]\ndate: 2A 100\nend: 2A 200\ntimelines: [wars]\nlocation: \"[[Vale]]\"\n",
    ),
    (
        "Events/The Siege",
        "components: [event]\ndate: 2A 150\npart_of: \"[[The War]]\"\ntimelines: [wars]\n---\n\
         > [!account] [[The Empire]]\n> date: 2A 170\n> It held for a winter.\n",
    ),
    (
        "Events/The Flood",
        "components: [event]\ndate: 300\ntimelines: [wars, waters]\n",
    ),
    ("Events/The Thaw", "components: [event]\ndate: 2A late\n"),
    (
        "Lost/The Quiet",
        "components: [event]\nera: \"[[The Third Age]]\"\n",
    ),
    ("Lost/The Omen", "components: [event]\n"),
    (
        "People/Edda Vey",
        "components: [character]\nborn: 2A 120\ndied: 2A 190\naffiliation: \"[[The Empire]]\"\n",
    ),
    ("People/Old Ash", "components: [character]\nborn: 2A 300\n"),
    ("The Empire", "components: [faction]\nfounded: 1A 900\n"),
    ("Vale", "components: [region]\n"),
];

const CALENDAR: &str = r#"
numbering = "age"
present = "2A 480"
[[age]]
note = "The First Age"
tag = "1A"
start = 1
end = 1000
[[age]]
note = "The Second Age"
tag = "2A"
start = 1001
end = 1500
[[age]]
note = "The Third Age"
vague = true
"#;

const MONTHS: &str = r#"
[[month]]
name = "Thaw"
days = 100
[[month]]
name = "Elderfall"
days = 100
[[festival]]
name = "Night of Ash"
month = "Elderfall"
day = 1
"#;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn dir(name: &str) -> Dir {
    let root = std::env::temp_dir().join(format!("lw-timeline-panel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (name, text) in NOTES {
        let end = if text.contains("---\n") { "" } else { "---\n" };
        write(&root, &format!("docs/{name}.md"), &format!("---\n{text}{end}"));
    }
    write(&root, ".lorewright/calendar.toml", CALENDAR);
    let types = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/e2e/types");
    for t in std::fs::read_dir(types).unwrap().map(|t| t.unwrap()) {
        let to = format!(".types/{}", t.file_name().to_string_lossy());
        write(&root, &to, &std::fs::read_to_string(t.path()).unwrap());
    }
    Dir(root)
}

fn open(d: &Dir, saved: Saved) -> Driver {
    let vault = Vault::open(&d.0).unwrap();
    let schema = Schema::load(&d.0.join(".types")).ok();
    Driver::reopen(TIMELINE.panels()[0].make, saved, vault, schema)
}

fn strip(d: &Dir) -> Driver {
    open(d, Saved::default())
}

fn shape<'a>(d: &'a Driver, kind: &str, key: &str) -> Option<&'a Shape> {
    let all = d.shapes("strip");
    all.into_iter().find(|s| s.kind == kind && s.key == key)
}

/// The lanes from the top, as they are written.
fn lanes(d: &Driver) -> Vec<String> {
    d.shapes("strip")
        .iter()
        .filter(|s| s.kind == "label" && s.key.starts_with("lane:"))
        .map(|s| s.text.clone())
        .collect()
}

/// The names on the marks.
fn names(d: &Driver) -> Vec<String> {
    d.shapes("strip")
        .iter()
        .filter(|s| s.kind == "label" && s.key.ends_with(".md") && !s.key.starts_with("age:"))
        .map(|s| s.text.clone())
        .collect()
}

/// The strip came to rest here.
fn camera(d: &mut Driver, x: f64, zoom: f64) {
    d.send(Event::camera(
        "strip",
        Camera {
            x,
            y: 100.,
            zoom_x: zoom,
            zoom_y: 1.,
        },
        1150.,
        600.,
    ));
}

fn click(shape: &str, x: f64, y: f64, count: u8) -> Event {
    Event::Clicked(Click::on("strip").count(count).shape(shape).at(at(x, y)))
}

/// The middle of a lane, down the strip.
fn lane_y(d: &Driver, lane: &str) -> f64 {
    let back = shape(d, "rect", &format!("lane:{lane}")).unwrap();
    (back.points[0].y + back.points[1].y) / 2.
}

/// Where on the strip a mark starts.
fn x(d: &Driver, note: &str) -> f64 {
    d.shape("strip", note).points[0].x
}

/// The one change asked for, as the note's new text.
fn changed(d: &mut Driver) -> (String, String) {
    for r in d.asked() {
        if let Request::Change { change, .. } = r {
            let e = &change.edits[0];
            return (e.rel.clone(), e.after.clone().unwrap());
        }
    }
    panic!("no change asked for; it shows {:?}", d.words());
}

const WAR: &str = "Events/The War.md";
const SIEGE: &str = "Events/The Siege.md";
const FLOOD: &str = "Events/The Flood.md";

#[test]
fn everything_dated_is_on_the_strip() {
    let dir = dir("all");
    let d = strip(&dir);
    assert!(d.shows("8 on the strip"), "{:?}", d.words());
    assert!(d.shows("The First Age") && d.shows("The Third Age  ·  order only"));
    assert!(d.shows("Present day · 2A 480"));
    assert!(d.shows("Undated: 1"));
    assert_eq!(
        d.node("loose:Lost/The Omen.md").props.text("tip"),
        Some("no date or age")
    );
    // A moment is a dot, a span a bar; a rough date fades, and so does a life still going.
    assert!(shape(&d, "circle", FLOOD).is_some());
    let fade = |note| {
        shape(&d, "rect", note)
            .unwrap()
            .props
            .text("fade")
            .map(str::to_string)
    };
    assert_eq!(fade(WAR), None);
    assert_eq!(fade("Events/The Thaw.md").as_deref(), Some("both"));
    assert_eq!(fade("People/Old Ash.md").as_deref(), Some("end"));
    // Order only: a ring, not a dot.
    let quiet = shape(&d, "circle", "Lost/The Quiet.md").unwrap();
    assert!(quiet.props.get("fill").is_none() && quiet.colour == "trait:event");
    // The ages without years are hatched.
    let hatched = d.shapes("strip").iter().filter(|s| s.props.flag("hatch")).count();
    assert_eq!(hatched, 2, "its band, and down the lanes");
}

#[test]
fn a_mark_says_what_is_known_of_it() {
    let dir = dir("tips");
    let mut d = strip(&dir);
    let tip = |d: &Driver, key: &str| d.shape("strip", key).props.text("tip").unwrap().to_string();
    assert_eq!(
        tip(&d, WAR),
        "The War\n2A 100 – 2A 200\nThe Second Age\nat Vale\nwars"
    );
    assert!(tip(&d, "Events/The Thaw.md").contains("roughly"));
    assert!(tip(&d, "Lost/The Quiet.md").contains("order only: this age keeps no years"));
    // The Empire's own date for the Siege is a ghost beside it, once the War is open.
    camera(&mut d, 1150., 4.);
    assert!(tip(&d, SIEGE).contains("The Empire tells it: 2A 170"));
    assert_eq!(
        tip(&d, &format!("told:{SIEGE}#0")),
        "The Siege\nAs The Empire tells it: 2A 170\nElsewhere: 2A 150"
    );
}

#[test]
fn an_event_inside_another_shows_when_there_is_room() {
    let dir = dir("inside");
    let mut d = strip(&dir);
    assert!(names(&d).contains(&"The War  +1".into()), "{:?}", names(&d));
    assert!(!names(&d).contains(&"↳ The Siege".into()));
    camera(&mut d, 1150., 4.);
    assert!(names(&d).contains(&"The War".into()) && names(&d).contains(&"↳ The Siege".into()));
    let y = |key| d.shape("strip", key).points[0].y;
    assert!(y(SIEGE) > y(WAR), "beneath it");
}

#[test]
fn lanes_fold_and_move() {
    let dir = dir("lanes");
    let mut d = strip(&dir);
    assert_eq!(lanes(&d), ["▾ wars  3", "▾ waters  1", "▾ Other  5"]);
    assert!(d.asked().is_empty());

    d.send(click("lane:wars", 0., 0., 1));
    assert_eq!(lanes(&d)[0], "▸ wars  3");
    assert!(!names(&d).contains(&"The War  +1".into()));
    d.send(click("lane:wars", 0., 0., 1));
    assert!(names(&d).contains(&"The War  +1".into()));

    d.send(click("down:wars", 0., 0., 1));
    assert_eq!(lanes(&d)[..2], ["▾ waters  1", "▾ wars  3"]);
    d.send(click("up:waters", 0., 0., 1));
    d.send(click("down:Other", 0., 0., 1));
    assert_eq!(lanes(&d)[..2], ["▾ waters  1", "▾ wars  3"], "the ends stay put");
    d.send(click("up:wars", 0., 0., 1));
    assert_eq!(lanes(&d)[..2], ["▾ wars  3", "▾ waters  1"]);

    for (by, first) in [
        ("Kind", "▾ Events  5"),
        ("Place", "▾ Vale  1"),
        ("Group", "▾ The Empire  1"),
        ("One lane", "▾ Everything  8"),
        ("Tag", "▾ wars  3"),
    ] {
        d.set("lanes", by);
        assert_eq!(lanes(&d)[0], first, "{by}");
    }
}

#[test]
fn no_two_names_in_a_lane_lie_on_each_other() {
    let dir = dir("rows");
    let mut d = strip(&dir);
    for zoom in [0.4, 1., 4., 50.] {
        camera(&mut d, 1200., zoom);
        d.set("lanes", "One lane");
        let mut taken: Vec<(f64, f64, f64)> = Vec::new();
        for s in d.shapes("strip") {
            if s.kind != "label" || !s.key.ends_with(".md") || s.key.starts_with("age:") {
                continue;
            }
            let from = s.points[0].x * zoom;
            let to = from + s.text.chars().count() as f64 * 6.;
            if to < 1200. * zoom - 500. || from > 1200. * zoom + 500. {
                continue;
            }
            let y = s.points[0].y.div_euclid(22.);
            assert!(
                taken.iter().all(|(y1, a, b)| *y1 != y || to < *a || from > *b),
                "{} at {zoom}",
                s.text
            );
            taken.push((y, from, to));
        }
    }
}

#[test]
fn the_query_narrows_and_is_handed_on() {
    let dir = dir("query");
    let mut d = strip(&dir);
    d.set_takers(vec![Taker::new(
        "content-browser",
        Takes::new("in browser", "Show these notes"),
    )]);
    assert!(d.find("to:content-browser").is_none(), "nothing to hand on yet");
    d.typing("query", "character");
    assert!(d.shows("2 on the strip"));
    assert_eq!(names(&d).len(), 2);
    d.click("to:content-browser");
    assert_eq!(
        d.asked(),
        [Request::Hand {
            to: "content-browser".into(),
            query: "character".into()
        }]
    );
    // One that isn't a query yet hides nothing, and says why.
    d.typing("query", "character &&");
    assert!(d.shows("8 on the strip"));
    assert!(d.node("query").props.text("error").is_some());
    // Handed over by another panel.
    d.send(Event::Query("event".into()));
    assert!(d.shows("5 on the strip"));
    assert_eq!(d.node("query").props.text("value"), Some("event"));
    d.set("query", "");
    assert!(d.shows("8 on the strip"));
}

#[test]
fn a_click_opens_the_note() {
    let dir = dir("click");
    let mut d = strip(&dir);
    let opened = |d: &mut Driver| match &d.asked()[..] {
        [Request::OpenNote { note, tab, .. }] => (note.clone(), *tab),
        other => panic!("{other:?}"),
    };
    d.click_shape("strip", WAR);
    assert_eq!(opened(&mut d), (WAR.into(), false));
    d.click_shape("strip", "age:Ages/The First Age.md");
    assert_eq!(opened(&mut d), ("Ages/The First Age.md".into(), false));
    d.send(Event::Clicked(Click::on("strip").shape(WAR).mods(Mods {
        ctrl: true,
        ..Default::default()
    })));
    assert_eq!(opened(&mut d), (WAR.into(), true));
    d.click("loose:Lost/The Omen.md");
    assert_eq!(opened(&mut d), ("Lost/The Omen.md".into(), false));

    // The open note is ringed.
    assert_eq!(shape(&d, "circle", FLOOD).unwrap().colour, "");
    d.open_note("The Flood");
    assert_eq!(shape(&d, "circle", FLOOD).unwrap().colour, "accent");
}

#[test]
fn dragging_a_mark_changes_its_date() {
    let dir = dir("drag");
    let mut d = strip(&dir);
    camera(&mut d, 300., 1.);
    let from = x(&d, FLOOD);
    d.drag_shape("strip", FLOOD, at(from + 103., 0.));
    // To the ten years this zoom can show, in the words of the age.
    let (note, text) = changed(&mut d);
    assert_eq!(note, FLOOD);
    assert!(text.contains("date: 1A 400\n"), "{text}");

    // And its end alone.
    let end = format!("end:{WAR}");
    let from = x(&d, &end);
    d.drag_shape("strip", &end, at(from + 50., 0.));
    let (_, text) = changed(&mut d);
    assert!(
        text.contains("date: 2A 100\n") && text.contains("end: 2A 250\n"),
        "{text}"
    );

    // One in an age without years only changes in the note.
    assert!(d.shape("strip", "Lost/The Quiet.md").props.get("drag").is_none());
    // An age that keeps no years takes no date.
    let vague = x(&d, "Lost/The Quiet.md");
    d.drag_shape("strip", FLOOD, at(vague, 0.));
    assert!(d.asked().is_empty());
    assert!(d.shows("The Third Age keeps no years: set this one by its age or order instead."));
    // Let go where it was, as Escape does: nothing to change.
    let from = x(&d, FLOOD);
    d.drag_shape("strip", FLOOD, at(from, 0.));
    assert!(d.asked().is_empty());
}

#[test]
fn a_change_is_reported_and_taken_back() {
    let dir = dir("undo");
    let mut d = strip(&dir);
    camera(&mut d, 300., 1.);
    let from = x(&d, FLOOD);
    d.drag_shape("strip", FLOOD, at(from + 100., 0.));
    d.make_changes();
    assert!(
        d.shows("The Flood: now 1A 400 (Ctrl Z takes it back)"),
        "{:?}",
        d.words()
    );
    assert!((x(&d, FLOOD) - from - 100.).abs() < 0.01);

    let command = |name: &str| Event::command(name, "strip", String::new());
    d.send(command("undo"));
    assert_eq!(d.asked(), [Request::Undo { key: "undo".into() }]);
    d.done("undo", Ok("date The Flood"));
    assert!(d.shows("Undid: date The Flood"));
    d.done("undo", Err("nothing to undo"));
    assert!(d.shows("Nothing undone: nothing to undo"));
    // One that is refused says why.
    d.drag_shape("strip", FLOOD, at(from + 50., 0.));
    d.asked();
    d.done("date", Err("it is locked"));
    assert!(d.shows("it is locked"));
}

#[test]
fn an_undated_event_is_dropped_on_the_strip() {
    let dir = dir("tray");
    let mut d = strip(&dir);
    camera(&mut d, 500., 1.);
    let carried = d
        .node("loose:Lost/The Omen.md")
        .props
        .text("drag")
        .unwrap()
        .to_string();
    let accepts = d.node("strip").props.texts("accept");
    assert_eq!(accepts, [carried.split(':').next().unwrap()]);
    let year_500 = x(&d, FLOOD) + 200.;
    d.send(Event::Dropped(
        Dropped::on("strip", vec![carried]).at(at(year_500, 10.)),
    ));
    d.make_changes();
    assert!(d.shows("The Omen: now 1A 500"), "{:?}", d.words());
    assert!(d.find("tray").is_none(), "the last one is placed");
    assert!(d.shows("9 on the strip"));
}

#[test]
fn a_double_click_starts_an_event() {
    let dir = dir("new");
    let mut d = strip(&dir);
    camera(&mut d, 1150., 1.);
    let (war, y) = (x(&d, WAR), lane_y(&d, "wars"));
    d.send(click("", war + 50., y, 1));
    assert!(d.find("new-name").is_none(), "one click does nothing");
    d.send(click("", war + 50., y, 2));
    assert!(d.shows("New event, 2A 150, wars:"), "{:?}", d.words());

    // It needs a name.
    d.click("create");
    assert!(d.asked().iter().all(|r| !matches!(r, Request::Change { .. })));
    assert!(d.shows("Give the new event a name."));
    d.enter("new-name", "The Truce");
    let asked = d.asked();
    let Some(Request::Change { change, key, .. }) = asked.last() else {
        panic!("{:?}", d.words())
    };
    // Dated, in its lane, and filed beside the event nearest in time.
    let new = change
        .edits
        .iter()
        .find(|e| e.rel == "Events/The Truce.md")
        .unwrap();
    let text = new.after.as_deref().unwrap();
    assert!(text.contains("date: 2A 150") && text.contains("wars"), "{text}");
    assert!(d.find("new-name").is_some(), "until it is made");
    d.done(key, Ok("created"));
    assert!(d.find("new-name").is_none());
    assert!(d.shows("Made The Truce (2A 150)."));

    // In an age without years it belongs to the age.
    let quiet = x(&d, "Lost/The Quiet.md");
    let other = lane_y(&d, "Other");
    d.send(click("", quiet, other, 2));
    assert!(d.shows("New event, The Third Age:"));
    d.enter("new-name", "The Hush");
    let (note, text) = changed(&mut d);
    assert_eq!(note, "Lost/The Hush.md");
    assert!(
        text.contains("[[The Third Age]]") && !text.contains("date: 2"),
        "{text}"
    );

    // Given up with the button, or with Escape.
    d.click("cancel");
    assert!(d.find("new-name").is_none());
    d.send(click("", war, y, 2));
    d.send(Event::command("cancel", "new-name", String::new()));
    assert!(d.find("new-name").is_none());
    // The ages have the pointer to themselves.
    d.send(click("head", war, y, 2));
    assert!(d.find("new-name").is_none());
}

#[test]
fn the_scale_follows_the_view() {
    let dir = dir("scale");
    write(
        &dir.0,
        ".lorewright/calendar.toml",
        &format!("{CALENDAR}{MONTHS}"),
    );
    let mut d = strip(&dir);
    let dates = |d: &Driver| -> Vec<String> {
        let all = d.shapes("strip").into_iter();
        all.filter(|s| s.kind == "label" && s.key.is_empty() && s.colour == "muted")
            .map(|s| s.text.clone())
            .collect()
    };
    camera(&mut d, 1150., 1.);
    assert!(dates(&d).contains(&"2A 100".into()), "{:?}", dates(&d));
    // The present day's own label has its place to itself.
    assert!(!dates(&d).contains(&"2A 500".into()));
    let festivals = |d: &Driver| {
        let all = d.shapes("strip").into_iter();
        all.filter(|s| s.kind == "line" && s.colour == "accent" && s.size == 1.)
            .count()
    };
    assert_eq!(festivals(&d), 0, "years are too narrow");
    camera(&mut d, 1150., 100.);
    assert!(festivals(&d) > 10);
    let near = dates(&d);
    camera(&mut d, 1250., 100.);
    assert_ne!(dates(&d), near);
}

#[test]
fn a_lane_is_as_high_as_what_is_in_view_needs() {
    let dir = dir("heights");
    let mut d = strip(&dir);
    camera(&mut d, 0., 0.4);
    d.set("lanes", "One lane");
    let height = |d: &Driver| {
        let back = shape(d, "rect", "lane:Everything").unwrap();
        back.points[1].y - back.points[0].y
    };
    let all = height(&d);
    let flood = x(&d, FLOOD);
    camera(&mut d, flood, 50.);
    assert!(
        height(&d) < all,
        "only the flood is there: {} of {all}",
        height(&d)
    );
    // What is out of view waits in the same rows, inside the lane.
    let marks = d.shapes("strip");
    let marks = marks
        .iter()
        .filter(|s| s.key.ends_with(".md") && s.kind == "circle");
    assert!(marks.clone().count() > 1);
    assert!(marks.flat_map(|s| &s.points).all(|p| p.y < height(&d)));
}

#[test]
fn a_broken_calendar_is_said_and_done_without() {
    let dir = dir("broken");
    write(&dir.0, ".lorewright/calendar.toml", "numbering = 3");
    let d = strip(&dir);
    assert!(d.shows("calendar: "));
    assert!(d.shows("on the strip"));
}

#[test]
fn an_empty_vault_says_so() {
    let d = Driver::open(TIMELINE.panels()[0].make, Vault::empty(), None);
    assert!(d.shows("No dated notes"));
}

#[test]
fn it_opens_as_it_was_left() {
    let dir = dir("saved");
    let mut d = strip(&dir);
    d.set("lanes", "Kind");
    d.send(click("down:Events", 0., 0., 1));
    d.send(click("lane:People", 0., 0., 1));
    d.set("query", "event || character");
    let was = (lanes(&d), names(&d));
    let again = open(&dir, d.panel().save());
    assert_eq!((lanes(&again), names(&again)), was);
    assert_eq!(
        again.node("query").props.text("value"),
        Some("event || character")
    );
}

#[test]
fn fit_shows_it_all_again() {
    let dir = dir("fit");
    let mut d = strip(&dir);
    d.click("fit");
    let asked = d.asked();
    let [Request::Show { points, .. }] = &asked[..] else {
        panic!("{asked:?}")
    };
    let first = |p: &str| d.node("strip").props.number(p).unwrap();
    let corner = |i: usize| (points[i].x, points[i].y);
    assert_eq!(corner(0), (first("x0"), first("y0")));
    assert_eq!(corner(1), (first("x1"), first("y1")));
}

#[test]
fn every_name_is_in_view_when_the_whole_strip_is() {
    let dir = dir("room");
    write(
        &dir.0,
        "docs/Events/The Relighting of the Harbour Lamps.md",
        "---\ncomponents: [event]\ndate: 2A 470\n---\n",
    );
    let mut d = strip(&dir);
    // Once for the strip to learn how wide it is.
    camera(&mut d, 700., 1.);
    let number = |p: &str| d.node("strip").props.number(p).unwrap();
    let (from, to, room) = (number("x0"), number("x1"), number("inset-right"));
    let wide = 1150. - number("inset-left");
    assert!(room > 0. && room < wide / 2., "{room}");
    let scale = (wide - room) / (to - from);
    let mut seen = 0;
    for s in d.shapes("strip") {
        if s.kind == "label" && s.key.ends_with(".md") && !s.key.starts_with("age:") {
            let end = (s.points[0].x - from) * scale + 9. + s.text.chars().count() as f64 * 6.;
            assert!(end <= wide, "{} ends at {end} of {wide}", s.text);
            seen += 1;
        }
    }
    assert!(seen > 3);
}
