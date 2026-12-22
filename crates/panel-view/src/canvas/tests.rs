//! The canvas in a window: what the pointer, the wheel, the keys and time do to it.

use std::cell::RefCell;
// The plain one, which `gpui_kit::test` turns into and its glob import would otherwise hide.
use std::prelude::v1::test;

use lorewright_panel as panel;
use lorewright_panel::{at, canvas, circle, label, layer, pin, text};

use super::*;

/// Keeps what the canvas sends, and answers each event as the panel round it would.
#[derive(Default)]
struct Heard {
    events: RefCell<Vec<Event>>,
    #[allow(clippy::type_complexity)]
    answer: RefCell<Option<Box<dyn Fn(&Event, &mut App)>>>,
}

impl Host for Heard {
    fn send(&self, event: Event, _: &mut Window, cx: &mut App) {
        if let Some(answer) = &*self.answer.borrow() {
            answer(&event, cx);
        }
        self.events.borrow_mut().push(event);
    }

    fn colour(&self, _: &str, _: &App) -> Hsla {
        gpui_kit::black()
    }

    fn widget(&self, _: &Node, _: &mut Window, _: &mut App) -> AnyElement {
        div().w(px(60.)).h(px(40.)).into_any_element()
    }

    fn picture(&self, _: &str, _: bool, _: &mut App) -> Option<ImageSource> {
        None
    }
}

impl Heard {
    fn take(&self) -> Vec<Event> {
        self.events.take()
    }
}

/// A strip of things to drag at the top, and the canvas under it.
struct Desk(Entity<Canvas>);

const STRIP: f32 = 40.;

impl Render for Desk {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let items = vec!["note:Edda".to_string(), "tag:lost".to_string()];
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("strip")
                    .h(px(STRIP))
                    .w_full()
                    .on_drag(Carried { items }, |_, _, _, cx| cx.new(|_| Empty)),
            )
            .child(div().flex_1().w_full().child(self.0.clone()))
    }
}

struct Bench<'a> {
    canvas: Entity<Canvas>,
    heard: Rc<Heard>,
    cx: &'a mut VisualTestContext,
}

/// Two dots, `a` and `b`; `a` can be dragged and has a tip.
fn dots() -> Vec<Shape> {
    vec![
        circle(at(100., 100.), 8.)
            .key("a")
            .fill("accent")
            .prop("drag", "free")
            .prop("tip", "The first"),
        circle(at(300., 100.), 8.).key("b").fill("accent"),
    ]
}

fn board(children: Vec<Node>) -> Node {
    canvas("c", at(0., 0.), at(400., 200.), children)
}

fn bench(node: Node, cx: &mut TestAppContext) -> Bench<'_> {
    bench_of(node, dots(), cx)
}

fn bench_of(node: Node, shapes: Vec<Shape>, cx: &mut TestAppContext) -> Bench<'_> {
    let heard = Rc::new(Heard::default());
    let host = heard.clone();
    cx.update(gpui_kit::init);
    let mut canvas = None;
    // In the root that the app's windows have, which has uses of its own for some keys.
    let (_, cx) = cx.add_window_view(|window, cx| {
        let c = cx.new(|cx| Canvas::new("c", host, cx));
        canvas = Some(c.clone());
        gpui_kit::component::Root::new(cx.new(|_| Desk(c)), window, cx)
    });
    let canvas = canvas.unwrap();
    canvas.update(cx, |c, cx| {
        c.set_node(&node, cx);
        for l in c.wants() {
            c.set_layer(&l, Some("1".into()), shapes.clone(), cx);
        }
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.run_until_parked();
    Bench { canvas, heard, cx }
}

impl Bench<'_> {
    /// Where a point of the canvas is in the window.
    fn at(&mut self, x: f64, y: f64) -> Point<Pixels> {
        self.canvas.read_with(self.cx, |c, _| {
            let p = c.board.view.map(camera::Space::World).px([x, y]);
            c.board.bounds.origin + point(px(p[0] as f32), px(p[1] as f32))
        })
    }

    fn camera(&mut self) -> Camera {
        self.canvas.read_with(self.cx, |c, _| c.board.view.camera())
    }

    fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
        let none = Modifiers::default();
        let half = point((from.x + to.x) / 2., (from.y + to.y) / 2.);
        self.cx.simulate_mouse_down(from, MouseButton::Left, none);
        self.cx.simulate_mouse_move(half, MouseButton::Left, none);
        self.cx.simulate_mouse_move(to, MouseButton::Left, none);
        self.cx.simulate_mouse_up(to, MouseButton::Left, none);
    }

    fn wait(&mut self, ms: u64) {
        self.cx.executor().advance_clock(Duration::from_millis(ms));
        self.cx.run_until_parked();
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[gpui_kit::test]
fn a_click_names_the_shape_and_the_place(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let on = b.at(300., 100.);
    b.cx.simulate_click(on, Modifiers::control());
    let bare = b.at(200., 150.);
    b.cx.simulate_mouse_down(bare, MouseButton::Right, Modifiers::default());
    b.cx.simulate_mouse_up(bare, MouseButton::Right, Modifiers::default());
    match b.heard.take().as_slice() {
        [Event::Clicked(first), Event::Clicked(second)] => {
            assert_eq!((first.shape.as_str(), first.right), ("b", false));
            assert!(first.mods.ctrl && near(first.at.x, 300.) && near(first.at.y, 100.));
            assert_eq!((second.shape.as_str(), second.right), ("", true));
        }
        other => panic!("{other:?}"),
    }
}

#[gpui_kit::test]
fn dragging_bare_canvas_moves_the_view_and_says_nothing(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let (from, before) = (b.at(200., 150.), b.camera());
    b.drag(from, from + point(px(50.), px(20.)));
    assert_eq!(b.heard.take(), []);
    assert!(b.camera().x < before.x && b.camera().y < before.y);
    assert_eq!(b.at(200., 150.), from + point(px(50.), px(20.)));
}

#[gpui_kit::test]
fn a_shape_is_dragged_on_past_the_edge(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let from = b.at(100., 100.);
    b.drag(from, point(px(20.), px(5.)));
    let events = b.heard.take();
    let drags: Vec<&panel::Drag> = events
        .iter()
        .filter_map(|e| if let Event::Dragged(d) = e { Some(d) } else { None })
        .collect();
    assert_eq!(drags.len(), events.len(), "a drag isn't also a click: {events:?}");
    assert_eq!(drags.iter().filter(|d| d.ended).count(), 1);
    let last = drags.last().unwrap();
    assert!(last.ended && last.shape == "a" && near(last.from.x, 100.));
    assert!(last.to.y < 0., "over the strip above the canvas: {:?}", last.to);
}

#[gpui_kit::test]
fn a_dropped_shape_goes_back_if_the_panel_says_nothing(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let (from, to) = (b.at(100., 100.), b.at(150., 150.));
    b.drag(from, to);
    let under = |b: &mut Bench, at| {
        b.heard.take();
        b.cx.simulate_click(at, Modifiers::default());
        match b.heard.take().pop() {
            Some(Event::Clicked(c)) => c.shape,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!((under(&mut b, to), under(&mut b, from)), ("a".into(), "".into()));
    b.wait(2100);
    assert_eq!((under(&mut b, to), under(&mut b, from)), ("".into(), "a".into()));
}

#[gpui_kit::test]
fn the_panel_may_change_the_canvas_while_it_hears_an_event(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let canvas = b.canvas.clone();
    *b.heard.answer.borrow_mut() = Some(Box::new(move |_, cx| {
        canvas.update(cx, |c, cx| {
            c.set_node(&board(vec![layer("dots", 2)]), cx);
            c.set_layer("dots", Some("2".into()), Vec::new(), cx);
        });
    }));
    let on = b.at(300., 100.);
    b.cx.simulate_click(on, Modifiers::default());
    b.cx.simulate_click(on, Modifiers::default());
    match b.heard.take().as_slice() {
        [Event::Clicked(first), Event::Clicked(second)] => {
            assert_eq!((first.shape.as_str(), second.shape.as_str()), ("b", ""));
        }
        other => panic!("{other:?}"),
    }
}

#[gpui_kit::test]
fn the_wheel_zooms_about_the_pointer(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let on = b.at(300., 100.);
    let zoom = b.camera().zoom_x;
    let notch = if cfg!(windows) { 3. } else { 1. };
    b.cx.simulate_event(ScrollEvent {
        position: on,
        delta: ScrollDelta::Lines(point(0., notch)),
        ..Default::default()
    });
    assert!(near(b.camera().zoom_x, zoom * 1.25));
    let now = b.at(300., 100.);
    assert!(near(now.x.into(), on.x.into()) && near(now.y.into(), on.y.into()));
}

#[gpui_kit::test]
fn keys_work_once_the_canvas_has_been_clicked(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let first = b.camera();
    b.cx.simulate_keystrokes("+");
    assert_eq!(b.camera(), first);
    let bare = b.at(200., 150.);
    b.cx.simulate_click(bare, Modifiers::default());
    b.cx.simulate_keystrokes("+");
    assert!(b.camera().zoom_x > first.zoom_x);
    b.cx.simulate_keystrokes("0");
    assert_eq!(b.camera(), first);
    assert_eq!(b.canvas.read_with(b.cx, |c, _| c.camera()), None);
}

#[gpui_kit::test]
fn the_first_view_follows_the_window_until_it_is_moved(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let zoom = b.camera().zoom_x;
    b.cx.simulate_resize(size(px(400.), px(600.)));
    b.cx.run_until_parked();
    let small = b.camera().zoom_x;
    assert!(small < zoom);
    let from = b.at(200., 150.);
    b.drag(from, from + point(px(30.), px(0.)));
    b.cx.simulate_resize(size(px(800.), px(600.)));
    b.cx.run_until_parked();
    assert!(near(b.camera().zoom_x, small));
}

#[gpui_kit::test]
fn things_dropped_are_only_those_accepted(cx: &mut TestAppContext) {
    let node = board(vec![layer("dots", 1)]).prop("accept", vec!["note".to_string()]);
    let mut b = bench(node, cx);
    let to = b.at(200., 150.);
    b.drag(point(px(100.), px(STRIP / 2.)), to);
    match b.heard.take().as_slice() {
        [Event::Dropped(d)] => {
            assert_eq!((d.key.as_str(), d.shape.as_str()), ("c", ""));
            assert_eq!(d.items, ["note:Edda"]);
            assert!(near(d.at.x, 200.) && near(d.at.y, 150.), "{:?}", d.at);
        }
        other => panic!("{other:?}"),
    }
}

#[gpui_kit::test]
fn a_canvas_that_accepts_nothing_hears_of_no_drop(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let to = b.at(200., 150.);
    b.drag(point(px(100.), px(STRIP / 2.)), to);
    assert_eq!(b.heard.take(), []);
}

#[gpui_kit::test]
fn a_pin_keeps_the_pointer_from_what_is_under_it(cx: &mut TestAppContext) {
    let node = board(vec![
        layer("dots", 1),
        pin(at(300., 100.), [text("Edda")]).prop("at", "center"),
    ]);
    let mut b = bench(node, cx);
    let on = b.at(300., 100.);
    b.cx.simulate_mouse_move(on, None, Modifiers::default());
    b.cx.simulate_click(on, Modifiers::default());
    assert_eq!(b.heard.take(), []);
}

#[gpui_kit::test]
fn hovering_is_told_once_a_shape_and_once_on_leaving(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]).prop("hover", "shapes"), cx);
    let on = b.at(300., 100.);
    for p in [
        on,
        on + point(px(2.), px(0.)),
        point(px(300.), px(5.)),
        point(px(310.), px(5.)),
    ] {
        b.cx.simulate_mouse_move(p, None, Modifiers::default());
        b.wait(20);
    }
    let shapes: Vec<String> = b
        .heard
        .take()
        .into_iter()
        .map(|e| match e {
            Event::Hovered { shape, .. } => shape,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(shapes, ["b", ""]);
}

#[gpui_kit::test]
fn a_tip_waits_for_the_pointer_to_rest(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let shows = |b: &mut Bench| {
        b.canvas
            .read_with(b.cx, |c, _| c.tip.is_some_and(|(_, shows)| shows))
    };
    let on = b.at(100., 100.);
    b.cx.simulate_mouse_move(on, None, Modifiers::default());
    b.wait(400);
    assert!(!shows(&mut b));
    b.wait(200);
    assert!(shows(&mut b));
    let off = b.at(200., 150.);
    b.cx.simulate_mouse_move(off, None, Modifiers::default());
    assert!(!shows(&mut b));
}

#[gpui_kit::test]
fn the_camera_is_told_once_it_rests_and_only_when_watched(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]).prop("watch-camera", true), cx);
    b.wait(200);
    assert_eq!(b.heard.take().len(), 1, "where it starts");
    let from = b.at(200., 150.);
    b.drag(from, from + point(px(50.), px(20.)));
    assert_eq!(b.heard.take(), []);
    b.wait(200);
    let now = b.camera();
    match b.heard.take().as_slice() {
        [Event::Camera { camera, .. }] => assert_eq!(*camera, now),
        other => panic!("{other:?}"),
    }
    b.wait(1000);
    assert_eq!(b.heard.take(), []);
}

#[gpui_kit::test]
fn a_watched_canvas_tells_its_size_and_a_new_one(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]).prop("watch-camera", true), cx);
    b.wait(200);
    let size_told = |b: &Bench| match b.heard.take().as_slice() {
        [Event::Camera { width, height, .. }] => (*width, *height),
        other => panic!("{other:?}"),
    };
    let (wide, high) = size_told(&b);
    assert!(wide > 700. && high > 500., "{wide} x {high}");
    b.cx.simulate_resize(size(px(400.), px(600.)));
    b.cx.run_until_parked();
    b.wait(200);
    assert_eq!(size_told(&b), (wide - 400., high));
}

#[gpui_kit::test]
fn a_drag_is_told_once_a_frame_and_its_end_always(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let told = |b: &Bench| -> Vec<(bool, i32)> {
        let place = |e| match e {
            Event::Dragged(d) => (d.ended, d.to.x.round() as i32),
            other => panic!("{other:?}"),
        };
        b.heard.take().into_iter().map(place).collect()
    };
    let none = Modifiers::default();
    let from = b.at(100., 100.);
    b.cx.simulate_mouse_down(from, MouseButton::Left, none);
    for x in [110., 120., 130.] {
        let to = b.at(x, 100.);
        b.cx.simulate_mouse_move(to, MouseButton::Left, none);
    }
    assert_eq!(told(&b), [(false, 110)]);
    b.wait(20);
    assert_eq!(told(&b), [(false, 130)], "the newest, once the frame is over");
    let to = b.at(140., 100.);
    b.cx.simulate_mouse_move(to, MouseButton::Left, none);
    b.cx.simulate_mouse_up(to, MouseButton::Left, none);
    assert_eq!(told(&b), [(true, 140)]);
    b.wait(100);
    assert_eq!(told(&b), []);
}

#[gpui_kit::test]
fn tab_reaches_the_shapes_in_an_app_window(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("dots", 1)]), cx);
    let bare = b.at(200., 150.);
    b.cx.simulate_click(bare, Modifiers::default());
    b.heard.take();
    b.cx.simulate_keystrokes("tab tab enter");
    match b.heard.take().as_slice() {
        [Event::Clicked(c)] => assert_eq!(c.shape, "b"),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        b.canvas.read_with(b.cx, |c, _| c.focused().map(str::to_string)),
        Some("b".into())
    );
}

#[gpui_kit::test]
fn a_label_with_no_room_shows_while_it_is_lit(cx: &mut TestAppContext) {
    let mut b = bench(board(vec![layer("names", 1)]), cx);
    let name = |x: f32, text: &str, of: &str| {
        label(at(x, 100.), text)
            .prop("cull", true)
            .prop("near", vec![of.to_string()])
    };
    let shapes = vec![
        circle(at(20., 20.), 8.).key("a"),
        circle(at(300., 20.), 8.).key("b"),
        name(100., "Edda Vey", "a"),
        name(104., "Orm Stonehand", "b"),
    ];
    b.canvas
        .update(b.cx, |c, cx| c.set_layer("names", Some("1".into()), shapes, cx));
    b.cx.run_until_parked();
    let drawn = |b: &mut Bench| {
        let mut on: Vec<_> = b
            .canvas
            .read_with(b.cx, |c, _| c.board.labels.keys().map(|(_, i)| *i).collect());
        on.sort();
        on
    };
    assert_eq!(drawn(&mut b), [2]);
    let dot = b.at(300., 20.);
    b.cx.simulate_mouse_move(dot, None, Modifiers::default());
    b.cx.run_until_parked();
    assert_eq!(drawn(&mut b), [2, 3], "and the other keeps its place");
    let away = b.at(200., 180.);
    b.cx.simulate_mouse_move(away, None, Modifiers::default());
    b.cx.run_until_parked();
    assert_eq!(drawn(&mut b), [2]);
}

#[gpui_kit::test]
fn a_long_bars_name_lies_along_what_shows_of_it(cx: &mut TestAppContext) {
    let name = |key: &str, y: f64, anchor: &str| {
        let mut l = label(at(0., y), "Name").key(key).prop("anchor", anchor);
        l.points.push(at(1000., y));
        l
    };
    let node = canvas("c", at(0., 0.), at(1000., 100.), [layer("names", 1)])
        .prop("zoom", "x")
        .prop("inset-left", 100);
    let shapes = vec![
        name("left", 20., "left"),
        name("middle", 40., "center"),
        name("right", 60., "right"),
        name("cut", 80., "left").prop("width", 20),
    ];
    let b = bench_of(node, shapes, cx);
    let wide = b.canvas.read_with(b.cx, |c, _| c.board.view.size[0]);
    let labels = b.canvas.read_with(b.cx, |c, _| c.board.labels.clone());
    let found = |i: usize| labels[&(0, i)];
    assert_eq!(found(0).x0, 100., "clear of the ruler");
    assert_eq!(found(1).middle()[0], (100. + wide) / 2.);
    assert_eq!(found(2).x1, wide);
    assert!(found(3).w() <= 20.);
}

#[gpui_kit::test]
fn a_name_can_keep_off_other_dots(cx: &mut TestAppContext) {
    let name = |x: f64, cull: &str| label(at(x, 100.), "Name").key("a").prop("cull", cull);
    let mut shapes = dots();
    shapes.extend([name(100., "dots"), name(300., "dots")]);
    let b = bench_of(board(vec![layer("l", 1)]), shapes.clone(), cx);
    let shown = |b: &Bench, i: usize| {
        b.canvas
            .read_with(b.cx, |c, _| c.board.labels.contains_key(&(0, i)))
    };
    assert!(shown(&b, 2), "its own dot is no matter");
    assert!(!shown(&b, 3), "another's is");
}
