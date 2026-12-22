use lorewright_panel::{area, at, canvas, circle, handle, label, layer, line, rect};

use super::*;

const NONE: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
};

/// A board 100 pixels square where a unit is a pixel, with one layer of these shapes.
fn board(node: impl FnOnce(Node) -> Node, shapes: Vec<Shape>) -> Board {
    let mut b = Board::new("c");
    b.set_node(&node(canvas("c", at(0., 0.), at(100., 100.), [layer("l", 1)])));
    b.view.resize([100., 100.]);
    assert_eq!(b.wants().collect::<Vec<_>>(), ["l"]);
    b.set_layer("l", "1", shapes);
    assert_eq!(b.wants().count(), 0);
    b
}

fn press(b: &mut Board, p: P) -> Vec<Event> {
    b.down(p, Button::Left, 1, NONE)
}

fn drag(b: &mut Board, from: P, to: P) -> Vec<Event> {
    let mut out = press(b, from);
    out.extend(b.moved(to, true, NONE));
    out.extend(b.up(to, Button::Left, NONE));
    out
}

/// The events of drags as (shape, from, to, ended).
fn drags(events: &[Event]) -> Vec<(&str, Point, Point, bool)> {
    events
        .iter()
        .map(|e| match e {
            Event::Dragged(d) => (d.shape.as_str(), d.from, d.to, d.ended),
            e => panic!("not a drag: {e:?}"),
        })
        .collect()
}

fn shape_clicked(b: &mut Board, p: P) -> String {
    press(b, p);
    match b.up(p, Button::Left, NONE).as_slice() {
        [Event::Clicked(c)] => {
            assert_eq!(
                (c.key.as_str(), c.at, c.count, c.right),
                ("c", point(p), 1, false)
            );
            c.shape.clone()
        }
        e => panic!("not one click: {e:?}"),
    }
}

/// Where the first shape called `key` is drawn, in pixels.
fn drawn(b: &Board, key: &str) -> Vec<P> {
    b.shown()
        .flat_map(|(_, l, m)| l.items.iter().map(move |i| (l, i, m)))
        .find(|(_, i, _)| i.key.as_ref() == key)
        .map(|(l, i, m)| i.points_px(&m, b.shift(l, i)))
        .unwrap()
}

#[test]
fn clicks_find_the_topmost_shape_or_the_nearest() {
    let square = area([at(0., 0.), at(50., 0.), at(50., 50.), at(0., 50.)]);
    let mut b = board(
        |n| n,
        vec![
            square.clone().fill("accent").key("land"),
            circle(at(20., 20.), 5.).fill("text").key("town"),
            circle(at(20., 20.), 2.).fill("text"),
            line([at(60., 0.), at(60., 100.)], 1.).key("river"),
            area([at(70., 70.), at(90., 70.), at(90., 90.), at(70., 90.)]).key("lake"),
        ],
    );
    assert_eq!(
        shape_clicked(&mut b, [20., 20.]),
        "town",
        "one without a key is not in the way"
    );
    assert_eq!(
        shape_clicked(&mut b, [28., 20.]),
        "town",
        "missed by a hair, over a big shape"
    );
    assert_eq!(shape_clicked(&mut b, [40., 40.]), "land");
    assert_eq!(
        shape_clicked(&mut b, [63., 40.]),
        "river",
        "a thin line needn't be hit exactly"
    );
    assert_eq!(
        shape_clicked(&mut b, [80., 80.]),
        "",
        "an unfilled area is only its outline"
    );
    assert_eq!(shape_clicked(&mut b, [71., 80.]), "lake");
}

#[test]
fn an_outline_lets_clicks_through() {
    let mut b = board(
        |n| n,
        vec![
            rect(at(0., 0.), at(50., 50.)).fill("surface").key("under"),
            rect(at(0., 0.), at(50., 50.)).colour("border").key("over"),
        ],
    );
    assert_eq!(shape_clicked(&mut b, [25., 25.]), "under");
    assert_eq!(shape_clicked(&mut b, [1., 25.]), "over");
}

#[test]
fn a_right_click_is_sent_on_the_press() {
    let mut b = board(|n| n, vec![circle(at(20., 20.), 5.).key("town")]);
    let events = b.down([20., 20.], Button::Right, 1, NONE);
    assert!(matches!(&events[..], [Event::Clicked(c)] if c.right && c.shape == "town"));
    assert!(b.up([20., 20.], Button::Right, NONE).is_empty());
}

#[test]
fn dragging_a_shape_says_where_its_first_point_goes() {
    let mut b = board(
        |n| n,
        vec![
            circle(at(20., 20.), 5.)
                .key("a")
                .prop("drag", "free")
                .prop("with", vec!["b".to_string()]),
            circle(at(50., 50.), 5.).key("b"),
            circle(at(80., 20.), 5.).key("x").prop("drag", "x"),
        ],
    );
    // Taken hold of off its middle, which mustn't make it jump.
    let events = drag(&mut b, [22., 21.], [42., 31.]);
    let (from, to) = (at(20., 20.), at(40., 30.));
    assert_eq!(drags(&events), [("a", from, to, false), ("a", from, to, true)]);
    assert_eq!(drawn(&b, "a"), [[40., 30.]], "it stays where it was dropped");
    assert_eq!(drawn(&b, "b"), [[70., 60.]], "and what goes with it");
    // Until the panel says where it is.
    b.set_layer(
        "l",
        "1",
        vec![circle(at(41., 30.), 5.).key("a").prop("drag", "free")],
    );
    assert_eq!(drawn(&b, "a"), [[41., 30.]]);

    let mut b = board(|n| n, vec![circle(at(80., 20.), 5.).key("x").prop("drag", "x")]);
    let events = drag(&mut b, [80., 20.], [60., 90.]);
    assert_eq!(drags(&events)[1], ("x", at(80., 20.), at(60., 20.), true));
    b.give_up_waiting();
    assert_eq!(
        drawn(&b, "x"),
        [[80., 20.]],
        "a panel that says nothing lets it go back"
    );
}

#[test]
fn a_name_drags_its_dot() {
    let mut b = board(
        |n| n,
        vec![
            circle(at(20., 20.), 5.).key("a").prop("drag", "free"),
            label(at(26., 20.), "Lion's Rest").key("a").prop("anchor", "left"),
        ],
    );
    b.labels.insert(
        (0, 1),
        Rect {
            x0: 26.,
            y0: 14.,
            x1: 80.,
            y1: 26.,
        },
    );
    let events = drag(&mut b, [60., 20.], [60., 40.]);
    assert_eq!(drags(&events)[1], ("a", at(20., 20.), at(20., 40.), true));
}

#[test]
fn a_panel_can_snap_a_shape_while_it_is_dragged() {
    let dot = |x| vec![circle(at(x, 20.), 5.).key("a").prop("drag", "free")];
    let mut b = board(|n| n, dot(20.));
    press(&mut b, [20., 20.]);
    b.moved([33., 20.], true, NONE);
    assert_eq!(drawn(&b, "a"), [[33., 20.]]);
    b.set_layer("l", "1", dot(20.));
    assert_eq!(
        drawn(&b, "a"),
        [[33., 20.]],
        "sent again as it was, it stays with the pointer"
    );
    b.set_layer("l", "1", dot(30.));
    assert_eq!(drawn(&b, "a"), [[30., 20.]], "sent somewhere new, it goes there");
    let events = b.moved([44., 20.], true, NONE);
    assert_eq!(drags(&events), [("a", at(20., 20.), at(44., 20.), false)]);
}

#[test]
fn a_handle_takes_its_point_along() {
    let river = line([at(10., 10.), at(50., 10.), at(90., 10.)], 2.).key("river");
    let hold = |i: usize, x| {
        handle(at(x, 10.))
            .key(format!("h{i}"))
            .prop("drag", "free")
            .prop("of", "river")
            .prop("vertex", i)
    };
    let mut b = board(
        |n| n,
        vec![
            river.prop("drag", "free"),
            hold(0, 10.),
            hold(1, 50.),
            hold(2, 90.),
        ],
    );
    press(&mut b, [50., 10.]);
    b.moved([50., 40.], true, NONE);
    assert_eq!(drawn(&b, "river"), [[10., 10.], [50., 40.], [90., 10.]]);
    assert_eq!(drawn(&b, "h1"), [[50., 40.]]);
    assert_eq!(drawn(&b, "h2"), [[90., 10.]]);
    let events = b.cancel();
    assert_eq!(
        drags(&events),
        [("h1", at(50., 10.), at(50., 10.), true)],
        "Escape puts it back"
    );
    assert_eq!(drawn(&b, "river")[1], [50., 10.]);

    // The whole river moves, and its handles with it.
    press(&mut b, [30., 10.]);
    b.moved([30., 30.], true, NONE);
    assert_eq!(drawn(&b, "h2"), [[90., 30.]]);
}

#[test]
fn bare_canvas_pans_chooses_or_draws() {
    let dots = || {
        vec![
            circle(at(20., 20.), 5.).key("a"),
            circle(at(80., 80.), 5.).key("b"),
            circle(at(24., 24.), 5.).key("a"),
            line([at(0., 40.), at(100., 40.)], 1.).key("l"),
        ]
    };
    let mut b = board(|n| n, dots());
    assert!(drag(&mut b, [50., 50.], [60., 55.]).is_empty());
    assert_eq!(b.units([60., 55.]), at(50., 50.), "the canvas came along");

    let mut b = board(|n| n.prop("pick", "box"), dots());
    press(&mut b, [40., 45.]);
    assert!(b.moved([5., 5.], true, NONE).is_empty());
    assert_eq!(
        b.rubber(),
        Some(Rect {
            x0: 5.,
            y0: 5.,
            x1: 40.,
            y1: 45.
        })
    );
    assert_eq!(
        b.up([5., 5.], Button::Left, NONE),
        [Event::Selected {
            key: "c".into(),
            keys: vec!["a".into(), "l".into()],
        }]
    );
    assert_eq!(b.rubber(), None);

    let mut b = board(|n| n.prop("pick", "draw"), dots());
    let events = drag(&mut b, [50., 50.], [60., 70.]);
    assert_eq!(drags(&events)[1], ("", at(50., 50.), at(60., 70.), true));
    // The middle button pans whatever the left one does.
    b.down([50., 50.], Button::Middle, 1, NONE);
    b.moved([60., 50.], true, NONE);
    b.up([60., 50.], Button::Middle, NONE);
    assert_eq!(b.units([60., 50.]), at(50., 50.));
}

#[test]
fn hovering_is_told_once_for_shapes_that_share_a_key() {
    let hovered = |events: Vec<Event>| match events.as_slice() {
        [] => None,
        [Event::Hovered { shape, .. }] => Some(shape.clone()),
        e => panic!("{e:?}"),
    };
    let mut b = board(
        |n| n.prop("hover", "shapes"),
        vec![
            circle(at(20., 20.), 5.).key("a"),
            circle(at(30., 20.), 5.).key("a"),
            circle(at(60., 20.), 5.).key("b"),
        ],
    );
    assert_eq!(hovered(b.moved([50., 50.], false, NONE)), None);
    assert_eq!(hovered(b.moved([20., 20.], false, NONE)), Some("a".into()));
    assert_eq!(hovered(b.moved([30., 20.], false, NONE)), None);
    assert_eq!(b.pointer(), CursorStyle::PointingHand);
    // Its layer drawn again under the pointer (a highlight) changes nothing.
    b.set_layer("l", "1", vec![circle(at(30., 20.), 6.).key("a")]);
    assert_eq!(hovered(b.moved([30., 21.], false, NONE)), None);
    assert_eq!(hovered(b.left([-5., 21.])), Some(String::new()));
    assert_eq!(hovered(b.left([-6., 21.])), None);
}

#[test]
fn the_wheel_zooms_scrolls_or_is_left_alone() {
    let mut b = board(|n| n, vec![]);
    assert!(b.scroll([50., 50.], [0., 1.], true, NONE).is_some());
    assert!((b.view.times() - 1.25).abs() < 1e-9);
    // A touchpad pans, and zooms with Ctrl.
    let before = b.view.look;
    b.scroll([50., 50.], [10., 0.], false, NONE);
    assert_eq!(b.view.look.zoom, before.zoom);
    assert_ne!(b.view.look.at, before.at);
    let ctrl = Mods { ctrl: true, ..NONE };
    b.scroll([50., 50.], [0., 10.], false, ctrl);
    assert!(b.view.look.zoom[0] > before.zoom[0]);

    // One that doesn't zoom scrolls, and at its edge lets the panel round it scroll.
    let mut b = board(|n| n.prop("zoom", "none").prop("keep-inside", true), vec![]);
    assert!(b.scroll([50., 50.], [0., 1.], true, NONE).is_none());
    assert!(b.press("+", NONE).is_none());
}

#[test]
fn a_shape_follows_the_pointer_through_a_zoom() {
    let mut b = board(
        |n| n,
        vec![circle(at(20., 20.), 5.).key("a").prop("drag", "free")],
    );
    press(&mut b, [20., 20.]);
    b.moved([50., 50.], true, NONE);
    b.scroll([50., 50.], [0., 3.], true, NONE);
    let [p] = drawn(&b, "a")[..] else { panic!() };
    assert!(dist(p, [50., 50.]) < 1e-6, "{p:?}");
}

#[test]
fn notes_are_dropped_on_what_accepts_them() {
    let takes = |kinds: &[&str]| kinds.iter().map(|k| k.to_string()).collect::<Vec<_>>();
    let shapes = || {
        vec![
            circle(at(20., 20.), 5.)
                .key("town")
                .prop("accept", takes(&["note"])),
            circle(at(20., 20.), 2.).key("on top"),
        ]
    };
    let items = ["note:Edda Vey".to_string(), "folder:People".to_string()];
    let mut b = board(|n| n, shapes());
    b.carried_over([20., 20.], &items);
    assert_eq!(b.target, Some(Some((0, 0))));
    b.carried_over([80., 80.], &items);
    assert_eq!((b.target, b.dropped([80., 80.], &items)), (None, None));
    let Some(Event::Dropped(d)) = b.dropped([21., 20.], &items) else {
        panic!()
    };
    assert_eq!(
        (d.shape.as_str(), d.items.as_slice(), d.at),
        ("town", &items[..1], at(21., 20.))
    );

    let mut b = board(|n| n.prop("accept", takes(&["folder"])), shapes());
    b.carried_over([80., 80.], &items);
    assert_eq!(b.target, Some(None), "the canvas itself takes folders");
    let Some(Event::Dropped(d)) = b.dropped([80., 80.], &items) else {
        panic!()
    };
    assert_eq!(
        (d.key.as_str(), d.shape.as_str(), d.items.as_slice()),
        ("c", "", &items[1..])
    );
}

#[test]
fn layers_are_asked_for_when_their_rev_changes() {
    let tree = |a: u64, b: Option<u64>, hidden: bool| {
        let second = match b {
            Some(r) => layer("b", r),
            None => Node::new("layer").key("b"),
        };
        canvas(
            "c",
            at(0., 0.),
            at(1., 1.),
            [layer("a", a), second.prop("hidden", hidden)],
        )
    };
    let mut b = Board::new("c");
    let wants = |b: &Board| b.wants().map(str::to_string).collect::<Vec<_>>();
    b.set_node(&tree(1, Some(1), true));
    assert_eq!(wants(&b), ["a"], "a hidden layer can wait");
    b.set_layer("a", "1", vec![circle(at(0., 0.), 1.)]);
    b.set_node(&tree(2, Some(1), false));
    assert_eq!(wants(&b), ["a", "b"]);
    assert_eq!(b.layers[0].items.len(), 1, "the old shapes stay meanwhile");
    // An answer to the last tree, after a newer one.
    b.set_layer("a", "1", vec![]);
    assert_eq!(wants(&b), ["a", "b"]);
    b.set_layer("a", "2", vec![]);
    b.set_layer("b", "1", vec![]);
    b.set_node(&tree(2, None, false));
    assert_eq!(wants(&b), ["b"], "one with no rev is asked for with every tree");
    b.set_layer("b", "", vec![]);
    assert!(wants(&b).is_empty());
}

#[test]
fn shapes_show_only_at_their_zooms() {
    let mut b = board(
        |n| n,
        vec![
            circle(at(50., 50.), 5.).key("far").prop("max-zoom", 1),
            circle(at(50., 50.), 5.).key("near").prop("min-zoom", 2),
        ],
    );
    assert_eq!(b.key_at([50., 50.]), "far");
    b.view.zoom_by(2., [50., 50.]);
    assert_eq!(b.key_at([50., 50.]), "near");
}

fn ring(b: &mut Board, back: bool) -> Option<String> {
    let used = b.step(back);
    assert_eq!(used, b.ringed().is_some());
    b.ringed().map(str::to_string)
}

#[test]
fn tab_goes_through_the_shapes_and_on() {
    let dot = |x, key: &str| circle(at(x, 50.), 3.).key(key);
    let shapes = vec![
        dot(10., "a"),
        label(at(10., 60.), "A").key("a"),
        dot(30., ""),
        dot(50., "b"),
        dot(250., "far"),
    ];
    let mut b = board(|n| n, shapes);
    assert_eq!(ring(&mut b, false).as_deref(), Some("a"));
    assert_eq!(ring(&mut b, false).as_deref(), Some("b"));
    match b.press("enter", NONE).unwrap().as_slice() {
        [Event::Clicked(c)] => assert_eq!((c.shape.as_str(), c.at), ("b", at(50., 50.))),
        e => panic!("{e:?}"),
    }
    assert_eq!(ring(&mut b, false).as_deref(), Some("far"));
    assert_eq!(drawn(&b, "far"), [[50., 50.]], "brought into view");
    assert_eq!(ring(&mut b, true).as_deref(), Some("b"));
    assert_eq!(ring(&mut b, false).as_deref(), Some("far"));
    assert_eq!(ring(&mut b, false), None, "past the last, Tab is the window's");
    assert!(ring(&mut b, false).is_some());
    assert!(b.press("escape", NONE).is_some());
    assert_eq!(ring(&mut b, false), None, "after Escape it goes on at once");
}

#[test]
fn keys_are_about_the_shape_last_clicked_while_it_is_there() {
    let mut b = board(|n| n, vec![circle(at(10., 10.), 3.).key("a")]);
    assert_eq!(b.focused(), None);
    shape_clicked(&mut b, [10., 10.]);
    assert_eq!((b.focused(), b.ringed()), (Some("a"), None));
    b.set_layer("l", "1", vec![circle(at(10., 10.), 3.).key("z")]);
    assert_eq!(b.focused(), None);
}

#[test]
fn pointing_at_a_shape_changes_how_it_and_those_near_it_look() {
    let of = |keys: &[&str]| keys.iter().map(|k| k.to_string()).collect::<Vec<_>>();
    let shapes = vec![
        circle(at(10., 10.), 3.)
            .key("a")
            .fill("muted")
            .prop("hover-fill", "accent"),
        line([at(10., 10.), at(90., 10.)], 1.)
            .prop("near", of(&["a", "b"]))
            .prop("hover-size", 2),
        label(at(50., 20.), "kin")
            .prop("near", of(&["a"]))
            .prop("only-near", true),
        circle(at(10., 10.), 9.)
            .key("ring")
            .prop("near", of(&["a"]))
            .prop("only-near", true),
        circle(at(90., 10.), 3.).key("b").prop("hover-colour", "text"),
    ];
    let mut b = board(|n| n, shapes);
    let looks = |b: &Board| -> Vec<_> {
        let l = &b.layers[0];
        let name = |i: Option<shape::Ink>| i.map(|i| l.inks[i as usize].to_string()).unwrap_or_default();
        l.items
            .iter()
            .filter(|i| b.draws(i))
            .map(|i| b.look(i))
            .map(|i| (i.size, name(i.colour), name(i.fill)))
            .collect()
    };
    let (none, muted, accent) = (String::new, || "muted".to_string(), || "accent".to_string());
    let plain = [(3., none(), muted()), (1., none(), none()), (3., none(), none())];
    assert_eq!(looks(&b), plain);
    // What isn't drawn can't be pointed at either.
    b.moved([10., 18.], false, NONE);
    assert_eq!(looks(&b), plain);

    b.moved([10., 10.], false, NONE);
    let lit = [
        (3., none(), accent()),
        (2., none(), none()),
        (12., none(), none()),
        (9., none(), none()),
        (3., none(), none()),
    ];
    assert_eq!(looks(&b), lit);
    assert!(b.layers[0].items.iter().all(|i| !b.faded(i)));
    b.moved([90., 10.], false, NONE);
    assert_eq!(
        looks(&b)[1..],
        [(2., none(), none()), (3., "text".into(), none())]
    );
    b.moved([50., 60.], false, NONE);
    assert_eq!(looks(&b), plain);
}

#[test]
fn pointing_at_a_shape_fades_those_not_near_it() {
    let near = |s: Shape, keys: &[&str]| {
        let keys: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
        s.prop("near", keys)
    };
    let shapes = vec![
        near(line([at(10., 10.), at(50., 10.)], 1.), &["a", "b"]),
        near(line([at(50., 10.), at(90., 10.)], 1.), &["b", "c"]),
        near(circle(at(10., 10.), 3.).key("a"), &["b"]),
        circle(at(50., 10.), 3.).key("b"),
        circle(at(90., 10.), 3.).key("c"),
        label(at(50., 20.), "B").key("b"),
    ];
    let faded = |b: &Board| -> Vec<bool> { b.layers[0].items.iter().map(|i| b.faded(i)).collect() };
    let mut b = board(|n| n.prop("focus-hover", true), shapes.clone());
    assert_eq!(faded(&b), [false; 6]);
    b.moved([10., 10.], false, NONE);
    assert_eq!(faded(&b), [false, true, false, false, true, false]);
    b.moved([10., 40.], false, NONE);
    assert_eq!(faded(&b), [false; 6]);

    let mut plain = board(|n| n, shapes);
    plain.moved([10., 10.], false, NONE);
    assert_eq!(faded(&plain), [false; 6]);
}

#[test]
fn what_cannot_be_drawn_is_left_out_and_the_rest_is_not() {
    let mut newer = circle(at(20., 20.), 3.).key("newer");
    newer = newer.prop("sparkle", true).colour("a colour of tomorrow");
    let mut hologram = circle(at(30., 30.), 3.);
    hologram.kind = "hologram".into();
    let bad = circle(at(f32::NAN, 0.), 3.);
    let b = board(|n| n, vec![hologram, bad, line([at(1., 1.)], 1.), newer]);
    let keys: Vec<_> = b.layers[0].items.iter().map(|i| i.key.as_ref()).collect();
    assert_eq!(keys, ["newer"]);
}

#[test]
fn a_layer_takes_so_many_shapes_and_no_more() {
    let mut b = board(|n| n, Vec::new());
    let shapes = vec![circle(at(1., 1.), 3.); shape::MOST + 7];
    assert_eq!(b.set_layer("l", "1", shapes), 7);
    assert_eq!(b.layers[0].items.len(), shape::MOST);
}
