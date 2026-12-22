//! The canvas on its own, showing everything it can draw: to look at while working on it.
//!
//! ```text
//! cargo run -p lorewright-panel-view --example canvas                    a window
//! cargo run -p lorewright-panel-view --example canvas -- shots <folder>  each scene as a PNG
//! cargo run --release -p lorewright-panel-view --example canvas -- time  30,000 shapes, timed
//! ```

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use lorewright_panel::{
    Event, Node, Shape, area, at, canvas, circle, handle, image, label, layer, line, pin, rect, text,
};
use lorewright_panel_view::canvas::{Canvas, Host};

type Scene = (&'static str, Node, Vec<(&'static str, Vec<Shape>)>);

/// Land, a river, towns and the tools for editing them.
fn map() -> Scene {
    let coast = [
        (0.1, 0.2),
        (0.35, 0.1),
        (0.6, 0.18),
        (0.85, 0.12),
        (0.9, 0.5),
        (0.7, 0.85),
        (0.3, 0.8),
        (0.08, 0.6),
    ];
    let coast = coast.map(|(x, y)| at(x * 160., y * 100.));
    let river = [
        at(60., 12.),
        at(66., 30.),
        at(58., 46.),
        at(74., 60.),
        at(80., 84.),
    ];
    let towns = [
        ("Lion's Rest", 40., 40., "accent"),
        ("Magnus's Rest", 66., 32., "danger"),
        ("Aurora", 100., 50., "success"),
        ("Aurora Deep", 101., 52., "success"),
        ("Edge", 120., 30., "warning"),
    ];
    let mut places = Vec::new();
    for (name, x, y, colour) in towns {
        places.push(circle(at(x, y), 5.).key(name).fill(colour).colour("background"));
        places.push(
            label(at(x, y), name)
                .key(name)
                .prop("anchor", "left")
                .prop("dx", 9)
                .prop("halo", true)
                .prop("cull", true),
        );
    }
    let mut editing = vec![
        line(river, 2.)
            .colour("accent")
            .prop("dash", true)
            .prop("curve", "smooth"),
        circle(at(40., 40.), 10.).colour("accent").prop("outline", 2),
    ];
    editing.extend(
        river
            .iter()
            .enumerate()
            .map(|(i, p)| handle(*p).key(format!("h{i}")).prop("drag", "free")),
    );
    let node = canvas(
        "map",
        at(0., 0.),
        at(160., 100.),
        [
            layer("land", 1),
            layer("places", 1),
            layer("editing", 1),
            pin(
                at(120., 30.),
                [text("Edge"), text("A town at the end of the road.")],
            ),
        ],
    );
    let land = vec![
        rect(at(0., 0.), at(160., 100.)).fill("#1d2a33"),
        area(coast)
            .fill("#4a4a35")
            .colour("#8a8a60")
            .size(2.)
            .prop("curve", "smooth"),
        image(at(20., 60.), at(44., 72.), "hills.svg").prop("opacity", 0.8),
        area([at(90., 20.), at(135., 15.), at(140., 50.), at(100., 60.)])
            .fill("success")
            .prop("opacity", 0.25),
        line(river, 4.).colour("#5588aa").prop("curve", "smooth"),
        label(at(115., 42.), "Aurora Forest")
            .size(5.)
            .prop("scales", true)
            .prop("italic", true),
    ];
    (
        "map",
        node,
        vec![("land", land), ("places", places), ("editing", editing)],
    )
}

/// Bars that fade, names that stay in sight, and a ruler that stays at the top.
fn timeline() -> Scene {
    let node = canvas(
        "timeline",
        at(0., 0.),
        at(1000., 300.),
        [layer("lanes", 1), layer("ruler", 1)],
    )
    .prop("zoom", "x")
    .prop("keep-inside", true);
    let mut lanes = Vec::new();
    for (row, (from, to, name, fade)) in [
        (-400., 700., "The Long Reign", ""),
        (100., 500., "Life of Edda Vey", "end"),
        (300., 800., "The soft war", "both"),
        (450., 1400., "An age still going", "start"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 60. + row as f32 * 50.;
        let bar = rect(at(from, y), at(to, y + 8.))
            .key(name)
            .fill("accent")
            .prop("rounded", 4);
        lanes.push(if fade.is_empty() {
            bar
        } else {
            bar.prop("fade", fade)
        });
        let mut span = label(at(from, y - 9.), name).key(name);
        span.points.push(at(to, y - 9.));
        lanes.push(span);
    }
    lanes.push(
        rect(at(550., 150.), at(650., 162.))
            .colour("warning")
            .prop("dash", true)
            .prop("rounded", 6),
    );
    let mut ruler = vec![rect(at(-1e5, 0.), at(1e5, 24.)).fill("surface")];
    for year in (0..=1000).step_by(100) {
        let x = year as f32;
        ruler.push(line([at(x, 24.), at(x, 2000.)], 1.).colour("border"));
        ruler.push(
            label(at(x, 12.), year.to_string())
                .colour("muted")
                .prop("cull", true),
        );
    }
    let mut node = node;
    node.children[1] = node.children[1].clone().prop("space", "x");
    ("timeline", node, vec![("lanes", lanes), ("ruler", ruler)])
}

/// Cards that scale, joined by elbow lines, and lines with arrows.
fn cards() -> Scene {
    let node = canvas("cards", at(0., 0.), at(620., 330.), [layer("all", 1)]).prop("max-scale", 1.2);
    let mut all = vec![
        line([at(310., 90.), at(130., 180.)], 1.5)
            .colour("muted")
            .prop("curve", "elbow"),
        line([at(310., 90.), at(310., 180.)], 1.5)
            .colour("muted")
            .prop("curve", "elbow"),
        line([at(310., 90.), at(490., 180.)], 1.5)
            .colour("muted")
            .prop("curve", "elbow"),
        line([at(60., 300.), at(250., 270.)], 1.5).prop("arrow", "end"),
        line([at(290., 300.), at(400., 270.), at(560., 300.)], 3.)
            .colour("accent")
            .prop("arrow", "both")
            .prop("curve", "smooth"),
    ];
    for (x, y, name, about) in [
        (230., 30., "Aurelia Orien the Unbowed", "Empress, 412 to 460"),
        (50., 180., "Cassia", "Priest"),
        (230., 180., "Dorian", "Captain of the river guard"),
        (410., 180., "Edda", ""),
    ] {
        let card = |s: Shape| s.key(name).prop("scales", true);
        all.push(card(
            rect(at(x, y), at(x + 160., y + 60.))
                .fill("surface")
                .prop("rounded", 6),
        ));
        all.push(card(
            rect(at(x, y), at(x + 160., y + 60.))
                .colour("border")
                .prop("rounded", 6),
        ));
        all.push(card(rect(at(x, y + 6.), at(x + 4., y + 54.)).fill("accent")));
        let words = |y, t: &str| card(label(at(x + 12., y), t).prop("anchor", "left").prop("width", 140));
        all.push(words(y + 20., name).size(14.).prop("strong", true));
        all.push(words(y + 42., about).colour("muted"));
    }
    all.push(
        label(
            at(530., 60.),
            "A longer note that runs on\nand has a second line of its own",
        )
        .prop("width", 130)
        .prop("wrap", true),
    );
    ("cards", node, vec![("all", all)])
}

/// `n` shapes: a third lines, a third dots, a third names.
fn many(n: usize) -> Scene {
    let mut seed = 7u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 40) as f64 / (1u64 << 24) as f64
    };
    let dots: Vec<_> = (0..n / 3).map(|_| at(next() * 1600., next() * 1000.)).collect();
    let lines = dots
        .iter()
        .map(|p| at(p.x + next() * 200. - 100., p.y + next() * 200. - 100.))
        .zip(&dots)
        .map(|(to, from)| line([*from, to], 1.).colour("border"))
        .collect();
    let points = dots
        .iter()
        .enumerate()
        .map(|(i, p)| circle(*p, 4.).key(format!("n{i}")).fill("accent"))
        .collect();
    let names = dots
        .iter()
        .enumerate()
        .map(|(i, p)| {
            label(*p, format!("Note number {i}"))
                .prop("anchor", "left")
                .prop("dx", 6)
                .prop("cull", true)
        })
        .collect();
    let layers = [layer("lines", 1), layer("dots", 1), layer("names", 1)];
    let node = canvas("many", at(0., 0.), at(1600., 1000.), layers).prop("hover", "shapes");
    (
        "many",
        node,
        vec![("lines", lines), ("dots", points), ("names", names)],
    )
}

struct Plain;

impl Host for Plain {
    fn send(&self, event: Event, _: &mut Window, _: &mut App) {
        if std::env::args().count() == 1 {
            println!("{event:?}");
        }
    }

    fn colour(&self, name: &str, cx: &App) -> Hsla {
        let t = cx.theme();
        match name {
            "muted" => t.muted_foreground,
            "accent" => rgb(0xe2713a).into(),
            "success" => t.success,
            "warning" => t.warning,
            "danger" => t.danger,
            "border" => t.border,
            "surface" => t.secondary,
            "background" => t.background,
            hex => match hex
                .strip_prefix('#')
                .and_then(|h| u32::from_str_radix(h, 16).ok())
            {
                Some(c) => rgb(c).into(),
                None => t.foreground,
            },
        }
    }

    fn widget(&self, node: &Node, _: &mut Window, cx: &mut App) -> AnyElement {
        div()
            .p_1()
            .bg(cx.theme().secondary)
            .child(node.props.text("text").unwrap_or_default().to_string())
            .into_any_element()
    }

    fn picture(&self, _: &str, _: bool, _: &mut App) -> Option<ImageSource> {
        const HILLS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">
            <rect width="200" height="100" fill="#c9b48a"/>
            <path d="M0 100 L60 30 L110 100 Z M80 100 L140 45 L200 100 Z" fill="#7a5c3a"/></svg>"##;
        let hills = Image::from_bytes(ImageFormat::Svg, HILLS.as_bytes().to_vec());
        Some(ImageSource::Image(Arc::new(hills)))
    }
}

struct Show(Vec<Entity<Canvas>>);

impl Render for Show {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .font_family("Carlito")
            .children(self.0.iter().map(|c| div().flex_1().h_full().child(c.clone())))
    }
}

fn open((_, node, layers): Scene, cx: &mut App) -> Entity<Canvas> {
    cx.new(|cx| {
        let mut c = Canvas::new(&node.key, Rc::new(Plain), cx);
        c.set_node(&node, cx);
        for (key, shapes) in layers {
            c.set_layer(key, Some("1".into()), shapes, cx);
        }
        assert!(c.wants().is_empty());
        c
    })
}

fn dark(cx: &mut App) {
    gpui_kit::init(cx);
    component::Theme::change(component::ThemeMode::Dark, None, cx);
}

/// A window that isn't on any screen.
fn hidden(scene: Scene, w: f32, h: f32) -> (HeadlessAppContext, AnyWindowHandle, Entity<Canvas>) {
    let mut cx = HeadlessAppContext::with_platform(
        platform::current_platform(true).text_system(),
        Arc::new(assets::Assets),
        platform::current_headless_renderer,
    );
    cx.update(dark);
    let c = cx.update(|cx| open(scene, cx));
    let shown = c.clone();
    let window = cx
        .open_window(size(px(w), px(h)), |_, cx| cx.new(|_| Show(vec![shown])))
        .unwrap();
    cx.run_until_parked();
    (cx, window.into(), c)
}

/// A few notes and their ties, as they are while one is pointed at.
fn web() -> Scene {
    let dots = [
        ("Edda", 100., 80.),
        ("Cassia", 220., 40.),
        ("Dorian", 230., 130.),
        ("Aurora", 360., 90.),
        ("Edge", 380., 180.),
    ];
    let ties = [(0, 1), (0, 2), (2, 3), (3, 4)];
    let place = |i: usize| at(dots[i].1, dots[i].2);
    let mut all: Vec<Shape> = ties
        .iter()
        .map(|(a, b)| {
            let ends = vec![dots[*a].0.to_string(), dots[*b].0.to_string()];
            line([place(*a), place(*b)], 1.5)
                .colour("muted")
                .prop("near", ends)
        })
        .collect();
    for (i, (name, x, y)) in dots.into_iter().enumerate() {
        let near: Vec<String> = ties
            .iter()
            .filter(|(a, b)| *a == i || *b == i)
            .map(|(a, b)| dots[if *a == i { *b } else { *a }].0.to_string())
            .collect();
        all.push(circle(at(x, y), 9.).key(name).fill("accent").prop("near", near));
        all.push(
            label(at(x, y), name)
                .key(name)
                .prop("anchor", "top")
                .prop("dy", 14),
        );
    }
    let node = canvas("web", at(0., 0.), at(460., 230.), [layer("all", 1)]).prop("focus-hover", true);
    ("web", node, vec![("all", all)])
}

fn shots(folder: &str) {
    for scene in [map(), timeline(), cards(), web(), many(3000)] {
        let name = scene.0;
        let (mut cx, window, _) = hidden(scene, 900., 560.);
        cx.simulate_window_scale_factor_change(window, 2.);
        if name == "web" {
            cx.update_window(window, |_, window, cx| {
                window.draw(cx).clear(cx);
                let position = point(px(20.), px(20.));
                let press = MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    click_count: 1,
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::MouseDown(press), cx);
                let release = MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    click_count: 1,
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::MouseUp(release), cx);
                window.dispatch_keystroke(Keystroke::parse("tab").unwrap(), cx);
            })
            .unwrap();
        }
        cx.run_until_parked();
        let picture = cx.capture_screenshot(window).unwrap();
        picture.save(format!("{folder}/{name}.png")).unwrap();
    }
}

/// How long one frame takes to work out and hand to the graphics card, as the view moves.
fn time() {
    for (n, only) in [
        (3_000, ""),
        (30_000, ""),
        (30_000, "lines"),
        (30_000, "dots"),
        (30_000, "names"),
    ] {
        let mut scene = many(n);
        for (key, shapes) in &mut scene.2 {
            if !only.is_empty() && *key != only {
                shapes.clear();
            }
        }
        let shapes = scene.2.clone();
        let (mut cx, window, c) = hidden(scene, 1400., 900.);
        let start = Instant::now();
        cx.update(|cx| {
            c.update(cx, |c, cx| {
                for (key, shapes) in shapes {
                    c.set_layer(key, Some("1".into()), shapes, cx);
                }
            })
        });
        println!("{n} shapes {only}: taken in {:.1?}", start.elapsed());
        let mut frame = |what: &str, delta: ScrollDelta, by: usize| {
            let mut took: Vec<Duration> = Vec::new();
            for _ in 0..by {
                let start = Instant::now();
                cx.update_window(window, |_, window, cx| {
                    let scroll = ScrollEvent {
                        position: point(px(700.), px(450.)),
                        delta,
                        ..Default::default()
                    };
                    window.dispatch_event(PlatformInput::Scroll(scroll), cx);
                    window.draw(cx).clear(cx);
                })
                .unwrap();
                took.push(start.elapsed());
            }
            took.sort();
            println!(
                "  {what}: {:.1?} typical, {:.1?} worst",
                took[by / 2],
                took[by - 1]
            );
        };
        frame(
            "everything in view, sliding",
            ScrollDelta::Pixels(point(px(3.), px(1.))),
            30,
        );
        frame("zooming in", ScrollDelta::Lines(point(0., 1.)), 10);
        frame(
            "zoomed in, sliding",
            ScrollDelta::Pixels(point(px(3.), px(1.))),
            30,
        );
        frame("zooming out", ScrollDelta::Lines(point(0., -1.)), 12);
        let start = Instant::now();
        for i in 0..100 {
            cx.update_window(window, |_, window, cx| {
                let moved = MouseMoveEvent {
                    position: point(px(300. + i as f32 * 5.), px(400.)),
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::MouseMove(moved), cx);
            })
            .unwrap();
        }
        println!("  pointer moving: {:.2?} a move", start.elapsed() / 100);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["shots", folder] => shots(folder),
        ["time"] => time(),
        _ => gpui_kit::application().with_assets(assets::Assets).run(|cx| {
            dark(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                let all = [map(), timeline(), cards(), web()].map(|s| open(s, cx));
                cx.new(|_| Show(all.into()))
            })
            .detach_and_log_err(cx);
        }),
    }
}
