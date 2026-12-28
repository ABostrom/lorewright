//! Panels in a window: what the mouse and the keyboard do to them, and what they hear of it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::prelude::v1::test;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use gpui_kit::component::{Root, ThemeMode};
use gpui_kit::*;
use lorewright_core::check::{self, Finding, Rule};
use lorewright_core::snapshot::{self, Snapshot};
use lorewright_panel::{
    Camera, Cx, Dock, Event, Node, Panel, PanelSpec, Shape, Value, at as pt, button, canvas, card, column,
    input, layer, list, option, rect, row, scroll, select, space, stack, text,
};
use lorewright_panel_view::PanelView;
use lorewright_plugin::Plugin;
use lorewright_plugin_host::{Package, pack};

mod desk;

struct Bench<'a> {
    view: Entity<PanelView>,
    desk: Rc<desk::Desk>,
    cx: &'a mut VisualTestContext,
}

fn open(spec: PanelSpec, cx: &mut TestAppContext) -> Bench<'_> {
    open_keeping(spec, None, cx)
}

fn open_keeping(spec: PanelSpec, keeps: Option<PathBuf>, cx: &mut TestAppContext) -> Bench<'_> {
    // Panels answer from threads of their own.
    cx.executor().allow_parking();
    cx.update(|cx| desk::init(ThemeMode::Dark, cx));
    let desk = desk::Desk::new();
    let mut view = None;
    let shown = desk.clone();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let (bare, v) = desk::panel(spec, shown, keeps, window, cx);
        view = Some(v);
        Root::new(bare, window, cx)
    });
    cx.simulate_resize(size(px(1000.), px(800.)));
    let mut b = Bench {
        view: view.unwrap(),
        desk,
        cx,
    };
    b.settle();
    b
}

fn gallery<'a>(tab: &str, cx: &'a mut TestAppContext) -> Bench<'a> {
    let mut b = open(lorewright_widget_gallery::spec(), cx);
    b.show_tab(tab);
    b
}

impl Bench<'_> {
    /// Let the panel answer and the window catch up.
    fn settle(&mut self) {
        let start = Instant::now();
        let mut quiet = 0;
        while quiet < 3 {
            assert!(start.elapsed() < Duration::from_secs(10), "it never settled");
            self.cx.run_until_parked();
            let busy = |v: &PanelView, _: &App| !v.idle() && v.failed().is_none();
            match self.view.read_with(self.cx, busy) {
                true => quiet = 0,
                false => quiet += 1,
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Wait until the panel has heard that a canvas came to rest.
    fn rest(&mut self) {
        self.cx.executor().advance_clock(Duration::from_secs(1));
        self.settle();
    }

    /// Go to a tab of the gallery.
    fn show_tab(&mut self, tab: &str) {
        let event = Event::changed("tabs", tab.into(), true);
        let view = self.view.clone();
        self.cx.update(|_, cx| view.update(cx, |v, cx| v.send(event, cx)));
        self.settle();
    }

    fn at(&mut self, key: &str) -> Point<Pixels> {
        let found = self.cx.debug_bounds(key.to_string().leak());
        found
            .unwrap_or_else(|| panic!("'{key}' isn't on screen"))
            .center()
    }

    fn click(&mut self, key: &str) {
        self.click_with(key, Modifiers::default());
    }

    fn click_with(&mut self, key: &str, mods: Modifiers) {
        let at = self.at(key);
        self.cx.simulate_click(at, mods);
        self.settle();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.settle();
    }

    fn shows(&mut self, words: &str) -> bool {
        self.view.read_with(self.cx, |v, _| {
            let has = |n: &Node| n.props.text("text").is_some_and(|t| t.contains(words));
            v.tree().walk().any(has)
        })
    }

    /// The gallery and the sheet say at their foot what they heard last.
    fn heard(&mut self, words: &str) {
        assert_eq!(self.foot(), words);
    }

    fn foot(&mut self) -> String {
        self.view.read_with(self.cx, |v, _| {
            let last = v.tree().walk().last().unwrap();
            last.props.text("text").unwrap_or_default().to_string()
        })
    }
}

#[gpui_kit::test]
fn typing(cx: &mut TestAppContext) {
    let mut b = gallery("controls", cx);
    b.click("live");
    // Faster than the panel answers: nothing typed is lost to an older tree.
    b.cx.simulate_input("abcdef");
    b.keys("backspace");
    assert!(b.shows("5 letters"));
    b.heard("live is 'abcde' so far");

    // A panel's letter keys are letters while the user types, and its other keys still work.
    b.click("live");
    b.keys("n");
    assert!(b.shows("6 letters"));
    b.keys(if cfg!(target_os = "macos") {
        "cmd-g"
    } else {
        "ctrl-g"
    });
    assert!(b.shows("A tree"), "on the next tab");
    // What was in the box came first.
    b.heard("Command next-tab");

    // One that goes as its tab is left still sends what was in it.
    b.show_tab("controls");
    b.click("live");
    b.keys("o");
    b.show_tab("lists");
    let sent = b.view.read_with(b.cx, |v, _| {
        v.tree()
            .walk()
            .last()
            .unwrap()
            .props
            .text("text")
            .map(str::to_string)
    });
    assert!(sent.is_some_and(|t| t.starts_with("live is 'abcden") && t.contains('o')));
}

#[gpui_kit::test]
fn enter_adds_and_empties_the_box(cx: &mut TestAppContext) {
    let mut b = gallery("controls", cx);
    b.click("add");
    b.cx.simulate_input("bone");
    b.keys("enter");
    assert!(b.shows("bone"));
    b.cx.simulate_input("brass");
    b.keys("enter");
    assert!(b.shows("brass") && !b.shows("bonebrass"));
    // The button beside it is pressed too.
    b.heard("Clicked add-it");
    // With the mouse it does the same.
    b.cx.simulate_input("chalk");
    b.click("add-it");
    assert!(b.shows("chalk") && !b.shows("brasschalk"));
}

/// A small drop-down against the window's right edge, with an option longer than what it shows.
struct Edge;

impl Panel for Edge {
    fn view(&mut self, _: &Cx) -> Node {
        let long = option("location", "Location").prop("about", "a place with a pin on the map");
        let state = select("state", "x", [option("x", "x"), long]).small();
        row([space().grow(), state])
    }

    fn event(&mut self, _: Event, _: &mut Cx) {}
}

#[gpui_kit::test]
fn a_menu_is_as_wide_as_its_words_and_stays_in_the_window(cx: &mut TestAppContext) {
    let spec = {
        let mut spec = SPOILER;
        spec.role = "edge";
        spec.make = &|_, _| Box::new(Edge);
        spec
    };
    let mut b = open(spec, cx);
    let shut = b.cx.debug_bounds("state").unwrap();
    assert!(shut.size.width < px(80.), "{shut:?}");
    b.click("state");
    b.rest();
    let line = b.cx.debug_bounds("option:location").unwrap();
    assert!(line.size.width > px(200.), "{line:?}");
    assert!(line.right() < px(1000.) && line.left() > px(0.), "{line:?}");
}

/// A box beside a button, which says what it knew of the box when it was pressed.
#[derive(Default)]
struct Message {
    text: String,
    sent: String,
}

impl Panel for Message {
    fn view(&mut self, _: &Cx) -> Node {
        let sent = text(format!("sent '{}'", self.sent));
        column([input("message", self.text.clone()), button("send", "Send"), sent])
    }

    fn event(&mut self, event: Event, _: &mut Cx) {
        match event {
            Event::Changed {
                value: Value::Text(t),
                ..
            } => self.text = t,
            Event::Clicked(_) => self.sent = self.text.clone(),
            _ => {}
        }
    }
}

#[gpui_kit::test]
fn a_button_knows_what_was_just_typed(cx: &mut TestAppContext) {
    let spec = {
        let mut spec = SPOILER;
        spec.role = "message";
        spec.make = &|_, _| Box::<Message>::default();
        spec
    };
    let mut b = open(spec, cx);
    b.click("message");
    b.cx.simulate_input("The siege is over");
    b.click("send");
    assert!(b.shows("sent 'The siege is over'"));
}

#[gpui_kit::test]
fn suggestions(cx: &mut TestAppContext) {
    let mut b = gallery("controls", cx);
    b.click("suggest");
    b.cx.simulate_input("b");
    b.settle();
    // Amber, bone, brass: the second one down is the last.
    b.keys("down down enter");
    b.heard("suggest is 'brass'");
}

#[gpui_kit::test]
fn choosing_rows(cx: &mut TestAppContext) {
    let mut b = gallery("lists", cx);
    b.click("row-3");
    b.heard("Selected row-3 in rows");
    b.click_with("row-5", Modifiers::shift());
    b.heard("Selected row-3, row-4, row-5 in rows");
    let ctrl = b.cx.update(|_, cx| Modifiers::secondary_key(cx));
    b.click_with("row-4", ctrl);
    b.heard("Selected row-3, row-5 in rows");
    b.click("row-3");
    b.keys("down");
    b.heard("Selected row-4 in rows");
    b.keys("enter");
    b.heard("Opened row-4");
    // Rows that were never drawn are chosen too, and brought into sight.
    b.keys("shift-end");
    b.heard("Selected 9996 in rows");
    b.at("row-9999");
    b.keys(if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    });
    b.heard("Selected 10000 in rows");
}

#[gpui_kit::test]
fn folding_with_the_keyboard(cx: &mut TestAppContext) {
    let mut b = gallery("lists", cx);
    b.click("tree-Dwarves");
    b.keys("left");
    b.heard("Folded tree-Dwarves");
    assert!(b.cx.debug_bounds("tree-Edda Vey").is_none());
    b.keys("right");
    b.heard("Unfolded tree-Dwarves");
    b.at("tree-Edda Vey");
}

#[gpui_kit::test]
fn dragging_rows(cx: &mut TestAppContext) {
    let mut b = gallery("lists", cx);
    b.click("row-1");
    b.click_with("row-2", Modifiers::shift());
    let (from, to) = (b.at("row-2"), b.at("drop"));
    let none = Modifiers::default();
    b.cx.simulate_mouse_down(from, MouseButton::Left, none);
    b.cx.simulate_mouse_move(from + point(px(8.), px(8.)), MouseButton::Left, none);
    b.cx.simulate_mouse_move(to, MouseButton::Left, none);
    b.cx.simulate_mouse_up(to, MouseButton::Left, none);
    b.settle();
    b.heard("Dropped row:1, row:2 on drop");
}

/// Two columns of cards, as tall as what is in them.
struct Cards(Vec<&'static str>);

impl Panel for Cards {
    fn view(&mut self, _: &Cx) -> Node {
        let stack = |at: usize, cards: Vec<Node>| {
            let cards = scroll(&format!("cards-{at}"), cards).prop("fit", true);
            let foot = button(format!("foot-{at}"), "Add");
            let face = column([cards, foot]).key(format!("face-{at}")).prop("fit", true);
            column([face])
                .key(format!("column-{at}"))
                .prop("accept", vec!["note".to_string()])
                .grow()
        };
        let one = |n: usize| {
            card([text("A card")])
                .key(format!("card-{n}"))
                .prop("drag", format!("note:{n}"))
        };
        column([
            row([stack(0, vec![one(100)]), stack(1, (0..40).map(one).collect())])
                .align("stretch")
                .grow(),
            text(self.0.join(", ")),
        ])
        .grow()
    }

    fn event(&mut self, event: Event, _: &mut Cx) {
        if let Event::Dropped(d) = event {
            assert_eq!(
                (d.key.as_str(), d.items.as_slice()),
                ("column-0", &["note:0".to_string()][..])
            );
            self.0.push("dropped");
        }
    }
}

#[gpui_kit::test]
fn cards_in_columns_that_fit_them(cx: &mut TestAppContext) {
    let spec = PanelSpec::new("cards", "Cards", Dock::Centre, &|_, _| {
        Box::new(Cards(Vec::new()))
    });
    let mut b = open(spec, cx);
    let (short, long) = (b.at("foot-0"), b.at("foot-1"));
    assert!(
        short.y < px(150.),
        "one card, and the button right under it: {short:?}"
    );
    assert!(
        long.y > px(600.) && long.y < px(800.),
        "too many cards scroll, with the button in sight: {long:?}"
    );
    // Let go in the empty room under the short column.
    let (from, to) = (b.at("card-0"), short + point(px(0.), px(300.)));
    let none = Modifiers::default();
    b.cx.simulate_mouse_down(from, MouseButton::Left, none);
    b.cx.simulate_mouse_move(from + point(px(8.), px(8.)), MouseButton::Left, none);
    b.cx.simulate_mouse_move(to, MouseButton::Left, none);
    b.settle();
    b.cx.simulate_mouse_up(to, MouseButton::Left, none);
    b.settle();
    assert!(b.shows("dropped"));
}

/// A grid wider and taller than the window, with its names and its heads held in view.
struct Wide(String);

impl Panel for Wide {
    fn view(&mut self, _: &Cx) -> Node {
        let cell = |key: String| {
            let c = column([text(&key)]).key(key).prop("clicks", true);
            c.width(300.).height(100.).background("surface")
        };
        let line = |y: usize| {
            let first = cell(format!("cell-0-{y}")).prop("hold", "left");
            let rest = (1..10).map(|x| cell(format!("cell-{x}-{y}")));
            row([first].into_iter().chain(rest)).gap(0.).width(3000.)
        };
        let top = line(0).prop("hold", "top");
        let lines = [top].into_iter().chain((1..20).map(line));
        let grid = scroll("grid", [column(lines).gap(0.).width(3000.)]).prop("axis", "both");
        column([grid.grow(), text(&self.0)]).grow()
    }

    fn event(&mut self, event: Event, _: &mut Cx) {
        if let Event::Clicked(c) = event {
            self.0 = c.key;
        }
    }
}

#[gpui_kit::test]
fn names_held_beside_a_wide_grid(cx: &mut TestAppContext) {
    let spec = PanelSpec::new("wide", "Wide", Dock::Centre, &|_, _| {
        Box::new(Wide(String::new()))
    });
    let mut b = open(spec, cx);
    let (corner, head, name) = (b.at("cell-0-0"), b.at("cell-5-0"), b.at("cell-0-4"));
    let scroll = |b: &mut Bench, x: f32, y: f32| {
        b.cx.simulate_event(ScrollEvent {
            position: point(px(500.), px(400.)),
            delta: ScrollDelta::Pixels(point(px(x), px(y))),
            ..Default::default()
        });
        b.settle();
    };
    scroll(&mut b, -1200., 0.);
    scroll(&mut b, 0., -200.);
    // The corner stays, a head goes along with its column and a name with its row.
    assert_eq!(b.at("cell-0-0"), corner);
    assert_eq!(b.at("cell-5-0"), point(head.x - px(1200.), head.y));
    assert_eq!(b.at("cell-0-4"), point(name.x, name.y - px(200.)));
    // What is clicked there is what is drawn there, not the cell that passes under it.
    b.click("cell-0-4");
    b.heard("cell-0-4");
    b.click("cell-0-0");
    b.heard("cell-0-0");
    scroll(&mut b, 1200., 0.);
    scroll(&mut b, 0., 200.);
    assert_eq!((b.at("cell-5-0"), b.at("cell-0-4")), (head, name));
}

#[gpui_kit::test]
fn a_dialog(cx: &mut TestAppContext) {
    let mut b = gallery("over", cx);
    b.click("open-dialog");
    // The keyboard is in its box, and Enter presses its button.
    b.keys("end");
    b.cx.simulate_input("!");
    b.keys("enter");
    b.heard("Clicked dialog-ok");
    b.click("open-dialog");
    b.keys("escape");
    b.heard("Dismissed dialog");
    assert!(!b.shows("Enter presses the button"));
}

/// The second click of a double click comes when the dialog is there already. It isn't for it.
#[gpui_kit::test]
fn a_double_click_opens_a_dialog_and_leaves_it_open(cx: &mut TestAppContext) {
    let mut b = gallery("over", cx);
    b.click("open-dialog");
    let outside = point(px(5.), px(790.));
    b.cx.simulate_click(outside, Modifiers::default());
    b.settle();
    assert!(b.shows("Enter presses the button"));
    b.cx.executor().advance_clock(Duration::from_millis(600));
    b.settle();
    b.cx.simulate_click(outside, Modifiers::default());
    b.settle();
    b.heard("Dismissed dialog");
}

#[gpui_kit::test]
fn a_menu_opens_on_a_right_click(cx: &mut TestAppContext) {
    let mut b = gallery("over", cx);
    let at = b.at("right");
    b.cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    b.cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    b.settle();
    b.keys("down enter");
    b.heard("right-menu is 'a'");
}

#[gpui_kit::test]
fn a_command_says_which_shape_it_is_about(cx: &mut TestAppContext) {
    let mut b = gallery("canvas", cx);
    b.click("board");
    b.keys("tab n");
    b.heard("Command count on dot-0 in board");
    b.keys("tab n");
    b.heard("Command count on dot-1 in board");
}

#[gpui_kit::test]
fn a_crash_stops_only_the_panel(cx: &mut TestAppContext) {
    let mut b = gallery("trouble", cx);
    b.click("crash");
    let why = b.view.read_with(b.cx, |v, _| v.failed().map(str::to_string));
    assert_eq!(why.as_deref(), Some("It crashed: someone pressed Crash"));
    b.click("restart");
    assert!(b.view.read_with(b.cx, |v, _| v.failed().is_none()));
    assert!(b.shows("Nothing heard yet"));
}

/// The same for a plugin in a sandbox. Needs the `wasm32-wasip2` target; without it this is skipped.
#[gpui_kit::test]
fn a_crash_in_a_package_stops_only_its_panel(cx: &mut TestAppContext) {
    let target = std::process::Command::new("rustc")
        .args(["--print", "target-libdir", "--target", "wasm32-wasip2"])
        .output()
        .is_ok_and(|o| Path::new(String::from_utf8_lossy(&o.stdout).trim()).is_dir());
    if !target && std::env::var_os("CI").is_none() {
        eprintln!("skipped: rustup target add wasm32-wasip2");
        return;
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let to = tempfile::tempdir().unwrap();
    pack::build(&crates.join("plugin-host/test-plugin"), to.path()).unwrap();
    let plugin = Package::load(&to.path().join("test-plugin"), false).unwrap();

    let mut b = open(plugin.panels().remove(0), cx);
    b.click("add");
    assert!(b.shows("1 so far"));
    b.click("panic");
    let why = b.view.read_with(b.cx, |v, _| v.failed().map(str::to_string));
    let why = why.expect("it should have failed");
    assert!(
        why.starts_with("The plugin 'test-plugin' failed") && why.contains("on purpose"),
        "{why}"
    );
    b.click("restart");
    assert!(b.shows("so far"));
    b.click("add");
    assert!(b.view.read_with(b.cx, |v, _| v.failed().is_none()));
}

#[gpui_kit::test]
fn a_tab_stays_until_the_next_is_filled(cx: &mut TestAppContext) {
    let mut b = gallery("trouble", cx);
    let (slow, over) = (b.at("slow"), b.at("tabs:over"));
    b.cx.simulate_click(slow, Modifiers::default());
    // While the panel is still busy.
    b.cx.simulate_click(over, Modifiers::default());
    b.cx.run_until_parked();
    b.at("slow");
    b.settle();
    b.at("open-dialog");
}

#[gpui_kit::test]
fn quitting_keeps_how_a_panel_was_left(cx: &mut TestAppContext) {
    let folder = std::env::temp_dir().join(format!("lorewright-quit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut b = open_keeping(lorewright_widget_gallery::spec(), Some(folder.clone()), cx);
    // Quit at once, with no quiet moment to save in.
    b.click("tabs:lists");
    // The gallery's vault has no folder, whose name is always this one.
    let file = folder.join("cbf29ce484222325/widget-gallery-all.json");
    let kept = || std::fs::read_to_string(&file).is_ok_and(|t| t.contains("lists"));
    assert!(!kept());
    (**b.cx).update(|cx| cx.shutdown());
    assert!(kept());
    let _ = std::fs::remove_dir_all(&folder);
}

/// Asks for a change the checker objects to, and has a list with gaps.
struct Spoiler {
    said: String,
}

const SPOILER: PanelSpec = PanelSpec::new("spoiler", "Spoiler", lorewright_panel::Dock::Centre, &|_, _| {
    Box::new(Spoiler {
        said: "not started".into(),
    })
})
.icon("bomb");

impl Panel for Spoiler {
    fn view(&mut self, _: &Cx) -> Node {
        column([
            button("spoil", "Spoil it"),
            button("warned", "Spoil it, knowingly"),
            text(self.said.clone()),
            list("rows", 10, 20.).prop("rev", 1),
        ])
    }

    fn rows(&mut self, _: &str, range: std::ops::Range<usize>, _: &Cx) -> Vec<Node> {
        // Only the first is ready.
        range
            .take(1)
            .map(|i| lorewright_panel::item(format!("r{i}"), [text("row")]))
            .collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Started => self.said = "ready".into(),
            Event::Clicked(c) => {
                let spoil = |ops: &mut lorewright_core::ops::Ops| {
                    ops.tx_mut().write("Edda Vey.md", "bad");
                    Ok(())
                };
                if c.key == "warned" {
                    cx.change_warned("spoil", "spoil Edda", spoil).unwrap();
                } else {
                    cx.change("spoil", "spoil Edda", spoil).unwrap();
                }
            }
            Event::Done { result, .. } => {
                self.said = match result {
                    Ok(a) => format!("did {}", a.line),
                    Err(e) => format!("no: {e}"),
                }
            }
            _ => {}
        }
    }
}

struct Bad;

impl Rule for Bad {
    fn kind(&self) -> &'static str {
        "bad"
    }
    fn check(&self, cx: &check::Cx, out: &mut Vec<Finding>) {
        let bad = cx.vault.notes.iter().filter(|n| n.body.contains("bad"));
        out.extend(bad.map(|n| Finding::new(&n.rel, "it is bad")));
    }
}

#[gpui_kit::test]
fn a_change_that_adds_problems_waits_for_the_user(cx: &mut TestAppContext) {
    let _rules = snapshot::pin(
        Snapshot {
            rules: vec![&Bad],
            ..Default::default()
        }
        .into(),
    );
    let mut b = open(SPOILER, cx);
    b.at("r0");
    b.click("spoil");
    assert!(b.shows("ready"));
    b.keys("escape");
    assert!(b.shows("no: Nothing was changed"));
    assert!(b.desk.made.borrow().is_empty());

    b.click("spoil");
    b.click("anyway");
    assert!(b.shows("did spoil Edda"));
    assert_eq!(*b.desk.made.borrow(), ["spoil Edda"]);

    // The panel has asked already.
    b.click("warned");
    assert_eq!(b.desk.made.borrow().len(), 2);
}

/// Has room for less than one of its rows, and counts how often it is asked for them.
struct Low;
static LOW_ASKED: AtomicUsize = AtomicUsize::new(0);

impl Panel for Low {
    fn view(&mut self, _: &Cx) -> Node {
        list("rows", 1000, 900.).prop("rev", 1)
    }

    fn rows(&mut self, _: &str, range: std::ops::Range<usize>, _: &Cx) -> Vec<Node> {
        LOW_ASKED.fetch_add(1, Ordering::Relaxed);
        range
            .map(|i| text(format!("Row {i}")).key(format!("r{i}")))
            .collect()
    }

    fn event(&mut self, _: Event, _: &mut Cx) {}
}

#[gpui_kit::test]
fn a_list_lower_than_a_row_shows_the_first(cx: &mut TestAppContext) {
    let mut spec = SPOILER;
    spec.role = "low";
    spec.make = &|_, _| Box::new(Low);
    let mut b = open(spec, cx);
    let at = b.at("r0");
    assert_eq!(LOW_ASKED.load(Ordering::Relaxed), 1);
    let wheel = |by: f32| ScrollEvent {
        position: point(at.x, px(300.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(by))),
        ..Default::default()
    };
    // Far down, measuring by the first line doesn't take the rows on screen away.
    b.cx.simulate_event(wheel(-450_000.));
    b.settle();
    b.at("r500");
    assert_eq!(LOW_ASKED.load(Ordering::Relaxed), 2);
    b.cx.simulate_event(wheel(450_000.));
    b.settle();
    b.at("r0");
}

/// A button whose tip says what it will do next.
struct Tipped(usize);

impl Panel for Tipped {
    fn view(&mut self, _: &Cx) -> Node {
        button("go", "Go").tip(format!("{} so far", self.0))
    }

    fn event(&mut self, event: Event, _: &mut Cx) {
        if let Event::Clicked(_) = event {
            std::thread::sleep(Duration::from_millis(50));
            self.0 += 1;
        }
    }
}

#[gpui_kit::test]
fn a_tip_says_what_the_panel_says_now(cx: &mut TestAppContext) {
    let mut spec = SPOILER;
    spec.role = "tipped";
    spec.make = &|_, _| Box::new(Tipped(0));
    let mut b = open(spec, cx);
    let at = b.at("go");
    let none = Modifiers::default();
    b.cx.simulate_click(at, none);
    // Pointed at again before the panel has answered.
    b.cx.simulate_mouse_move(at + point(px(1.), px(1.)), None, none);
    b.settle();
    b.cx.executor().advance_clock(Duration::from_secs(2));
    b.settle();
    b.at("tip:1 so far");
}

/// A canvas that comes with the first press, with a card pinned over it.
#[derive(Default)]
struct Board {
    open: bool,
    camera: Camera,
}

impl Panel for Board {
    fn view(&mut self, _: &Cx) -> Node {
        let mut parts = vec![button("open", "Open")];
        if self.open {
            let board = canvas("board", pt(0., 0.), pt(100., 100.), [layer("all", 1)]);
            let tools = card([space().height(80.), button("tool", "Draw")]).prop("at", "top-left");
            parts.push(stack([
                board.prop("watch-camera", true).height(400.),
                tools.width(200.),
            ]));
        }
        let Camera { x, y, zoom_x, .. } = self.camera;
        parts.push(text(format!("at {x:.0} {y:.0}, {zoom_x:.1} to one")));
        column(parts)
    }

    fn layer(&mut self, _: &str, _: &str, _: &Cx) -> Vec<Shape> {
        vec![rect(pt(0., 0.), pt(100., 100.)).fill("muted")]
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Clicked(c) if c.key == "open" => {
                self.open = true;
                cx.show("board", vec![pt(10., 10.), pt(20., 20.)]);
            }
            Event::Camera { camera, .. } => self.camera = camera,
            _ => {}
        }
    }
}

fn board() -> PanelSpec {
    PanelSpec::new("board", "Board", lorewright_panel::Dock::Centre, &|_, _| {
        Box::<Board>::default()
    })
}

#[gpui_kit::test]
fn a_new_canvas_goes_where_it_is_asked_to(cx: &mut TestAppContext) {
    let mut b = open(board(), cx);
    b.click("open");
    b.rest();
    assert!(b.shows("at 15 15"));
}

#[gpui_kit::test]
fn a_card_over_a_canvas_keeps_the_mouse(cx: &mut TestAppContext) {
    let mut b = open(board(), cx);
    b.click("open");
    b.rest();
    let none = Modifiers::default();
    let sight = |b: &mut Bench| {
        b.view.read_with(b.cx, |v, _| {
            v.tree().children[2].props.text("text").map(str::to_string)
        })
    };
    let first = sight(&mut b);
    // On the card, clear of its button.
    let on = b.at("tool") - point(px(0.), px(50.));
    let drag = |b: &mut Bench, from: Point<Pixels>| {
        b.cx.simulate_mouse_down(from, MouseButton::Left, none);
        for i in 1..5 {
            let to = from + point(px(20. * i as f32), px(0.));
            b.cx.simulate_mouse_move(to, Some(MouseButton::Left), none);
        }
        b.cx.simulate_mouse_up(from + point(px(80.), px(0.)), MouseButton::Left, none);
        b.rest();
    };
    let wheel = |b: &mut Bench, at: Point<Pixels>| {
        b.cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Lines(point(0., 1.)),
            ..Default::default()
        });
        b.rest();
    };
    drag(&mut b, on);
    assert_eq!(sight(&mut b), first, "a drag on the card moved the canvas");
    wheel(&mut b, on);
    assert_eq!(sight(&mut b), first, "the wheel over the card zoomed the canvas");
    // Beside it, both do.
    let beside = on + point(px(400.), px(0.));
    drag(&mut b, beside);
    assert_ne!(sight(&mut b), first);
}

/// Two boxes with a button between them that Tab passes over, and one after that it doesn't.
struct Between(String);

impl Panel for Between {
    fn view(&mut self, _: &Cx) -> Node {
        column([
            input("first", ""),
            button("off", "Off").no_tab(),
            input("second", ""),
            button("go", "Go"),
            text(self.0.clone()),
        ])
    }

    fn event(&mut self, event: Event, _: &mut Cx) {
        match event {
            Event::Clicked(c) => self.0 = format!("pressed {}", c.key),
            Event::Changed { key, value, .. } => self.0 = format!("{key} is {value:?}"),
            _ => {}
        }
    }
}

#[gpui_kit::test]
fn tab_passes_over_what_says_so(cx: &mut TestAppContext) {
    let spec = PanelSpec::new("between", "Between", lorewright_panel::Dock::Centre, &|_, _| {
        Box::new(Between(String::new()))
    });
    let mut b = open(spec, cx);
    b.click("first");
    b.keys("tab");
    b.cx.simulate_input("bone");
    b.keys("enter");
    assert!(b.shows("second is Text(\"bone\")"));
    // The button after it is still a stop: Tab, and its key goes down and up.
    b.keys("tab");
    let enter = Keystroke::parse("enter").unwrap();
    b.cx.simulate_event(KeyDownEvent {
        keystroke: enter.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    b.cx.simulate_event(KeyUpEvent { keystroke: enter });
    b.settle();
    assert!(b.shows("pressed go"));
    b.click("off");
    assert!(b.shows("pressed off"), "clicking it still works");
}

/// Made for a later Lorewright, with a widget this one has never heard of.
struct Later {
    heard: String,
}

const LATER: PanelSpec = PanelSpec::new("later", "Later", lorewright_panel::Dock::Centre, &|_, _| {
    Box::new(Later {
        heard: "ready".into(),
    })
})
.icon("sparkles");

impl Panel for Later {
    fn view(&mut self, _: &Cx) -> Node {
        let mut fancy = column([input("box", ""), button("go", "Go")]);
        fancy.kind = "hologram".into();
        column([fancy, text(self.heard.clone())])
    }

    fn event(&mut self, event: Event, _: &mut Cx) {
        match event {
            Event::Clicked(c) => self.heard = format!("pressed {}", c.key),
            Event::Changed { value, .. } => self.heard = format!("typed {value:?}"),
            _ => {}
        }
    }
}

#[gpui_kit::test]
fn a_widget_from_a_later_version_shows_what_is_in_it(cx: &mut TestAppContext) {
    let mut b = open(LATER, cx);
    b.click("box");
    b.cx.simulate_input("hello");
    b.keys("enter");
    assert!(b.shows("hello"));
    b.click("go");
    assert!(b.shows("pressed go"));
}

/// A sheet of cells that takes what is typed, and says what it was told.
#[derive(Default)]
struct Sheet {
    chosen: Vec<String>,
    typing: Option<(String, String)>,
    said: BTreeMap<String, String>,
    heard: String,
}

const SHEET: PanelSpec = PanelSpec::new("sheet", "Sheet", lorewright_panel::Dock::Centre, &|_, _| {
    Box::<Sheet>::default()
});

impl Panel for Sheet {
    fn view(&mut self, _: &Cx) -> Node {
        let head = |v: &str| Node::new("column-head").prop("value", v).prop("text", v);
        let table = Node::new("table")
            .key("sheet")
            .prop("count", 6)
            .prop("row-height", 28)
            .prop("select", "cells")
            .prop("selected", self.chosen.clone())
            .child(head("#").prop("label", true))
            .children(["a", "b", "c"].map(head));
        column([table.grow(), text(self.heard.clone())])
    }

    fn rows(&mut self, _: &str, range: std::ops::Range<usize>, _: &Cx) -> Vec<Node> {
        let cell = |cell: String| match self.typing.as_ref().filter(|(at, _)| *at == cell) {
            Some((_, now)) => input(format!("edit {cell}"), now)
                .prop("style", "plain")
                .prop("focus", true),
            None => text(self.said.get(&cell).cloned().unwrap_or_default()),
        };
        let row = |i: usize| {
            let cells = ["a", "b", "c"].map(|c| cell(format!("{i}\t{c}")));
            Node::new("item")
                .key(i.to_string())
                .child(text(format!("no. {i}")))
                .children(cells)
        };
        range.map(row).collect()
    }

    fn keys(&mut self, _: &str, range: std::ops::Range<usize>, _: &Cx) -> Vec<String> {
        range.map(|i| i.to_string()).collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Selected { keys, .. } => {
                self.heard = format!("chose {}", keys.join(" to ").replace('\t', ""));
                self.chosen = keys;
                if let Some((cell, now)) = self.typing.take() {
                    self.said.insert(cell, now);
                    cx.focus("sheet");
                }
            }
            Event::Changed {
                key,
                value,
                done: true,
                ..
            } => {
                let cell = key.trim_start_matches("edit ").to_string();
                self.heard = format!("wrote {} in {}", words(&value), cell.replace('\t', ""));
                self.said.insert(cell, words(&value));
                self.typing = None;
                cx.focus("sheet");
            }
            // Still typing: the box holds what is there so far.
            Event::Changed { value, .. } => {
                if let Some((_, now)) = &mut self.typing {
                    *now = words(&value);
                }
            }
            Event::Other { name, props, .. } => {
                let said = |p: &str| props.text(p).unwrap_or_default().to_string();
                if name == "typed" {
                    self.typing = Some((said("cell"), said("text")));
                }
                let what = format!("{name} {} {}", said("cell").replace('\t', ""), said("text"));
                self.heard = what.trim().to_string();
            }
            _ => {}
        }
    }
}

fn words(v: &Value) -> String {
    match v {
        Value::Text(t) => t.clone(),
        other => format!("{other:?}"),
    }
}

#[gpui_kit::test]
fn cells_are_chosen_and_typed_in_as_in_a_spreadsheet(cx: &mut TestAppContext) {
    let mut b = open(SHEET, cx);
    b.click("1\ta");
    b.heard("chose 1a to 1a");
    b.keys("right down");
    b.heard("chose 2b to 2b");
    b.keys("shift-down shift-right");
    b.heard("chose 2b to 3c");
    b.click_with("0\ta", Modifiers::shift());
    b.heard("chose 2b to 0a");
    b.keys("secondary-end");
    b.heard("chose 5c to 5c");
    // The numbers down the side aren't cells.
    b.keys("home left");
    b.heard("chose 5a to 5a");
    b.keys("secondary-a");
    b.heard("chose 0a to 5c");

    // All that is typed goes in the cell, the letter that opened it and those typed before the box
    // was there.
    b.click("1\ta");
    b.cx.simulate_keystrokes("m i l l");
    b.settle();
    b.cx.simulate_input("er");
    b.keys("enter");
    b.heard("wrote miller in 1a");
    // Tab is done with a cell and goes on to the one beside it.
    b.click("1\ta");
    b.keys("x");
    b.keys("tab");
    b.heard("chose 1b to 1b");
    b.keys("shift-tab");
    b.heard("chose 1a to 1a");

    b.cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("a\tb".into())));
    b.keys("secondary-v");
    b.heard("pasted  a\tb");
    // The corner is dragged to the rows it should fill.
    let (from, to) = (b.at("fill"), b.at("4\ta"));
    let none = Modifiers::default();
    b.cx.simulate_mouse_down(from, MouseButton::Left, none);
    b.cx.simulate_mouse_move(from + point(px(0.), px(20.)), MouseButton::Left, none);
    b.cx.simulate_mouse_move(to, MouseButton::Left, none);
    b.cx.simulate_mouse_up(to, MouseButton::Left, none);
    b.settle();
    b.heard("filled 4a");
}
