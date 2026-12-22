//! The widget gallery on its own: every widget a panel can use, without the app round it.
//!
//! ```text
//! cargo run -p lorewright-panel-view --example gallery                    a window
//! cargo run -p lorewright-panel-view --example gallery -- shots <folder>  each tab as a PNG
//! ```

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::{Root, ThemeMode};
use gpui_kit::*;
use lorewright_panel::{Click, Event};
use lorewright_panel_view::PanelView;

#[path = "../tests/desk/mod.rs"]
mod desk;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [what, folder] if what == "shots" => shots(folder),
        _ => application().with_assets(assets::AllAssets).run(|cx| {
            desk::init(ThemeMode::Dark, cx);
            cx.open_window(WindowOptions::default(), |window, cx| {
                let spec = lorewright_widget_gallery::spec();
                let (bare, _) = desk::panel(spec, desk::Desk::new(), None, window, cx);
                cx.new(|cx| Root::new(bare, window, cx))
            })
            .detach_and_log_err(cx);
        }),
    }
}

/// The tabs, and what is pressed in each before its picture is taken.
const SHOTS: &[(&str, &str, &[&str])] = &[
    ("text", "text", &[]),
    ("controls", "controls", &[]),
    ("lists", "lists", &[]),
    ("canvas", "canvas", &[]),
    ("dialog", "over", &["open-dialog"]),
    ("popover", "over", &["open-popover"]),
    ("trouble", "trouble", &["crash"]),
];

fn shots(folder: &str) {
    std::fs::create_dir_all(folder).unwrap();
    for (mode, name) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        for (shot, tab, presses) in SHOTS {
            let mut cx = HeadlessAppContext::with_platform(
                platform::current_platform(true).text_system(),
                Arc::new(assets::AllAssets),
                platform::current_headless_renderer,
            );
            cx.allow_parking();
            cx.update(|cx| desk::init(mode, cx));
            let mut view = None;
            let window = cx
                .open_window(size(px(900.), px(760.)), |window, cx| {
                    let (bare, v) = desk::panel(
                        lorewright_widget_gallery::spec(),
                        desk::Desk::new(),
                        None,
                        window,
                        cx,
                    );
                    view = Some(v);
                    cx.new(|cx| Root::new(bare, window, cx))
                })
                .unwrap();
            let view = view.unwrap();
            settle(&mut cx, &view);
            let tab = Event::Changed {
                key: "tabs".into(),
                value: (*tab).into(),
                done: true,
            };
            let click = |key: &&str| {
                Event::Clicked(Click {
                    key: key.to_string(),
                    count: 1,
                    ..Default::default()
                })
            };
            for event in std::iter::once(tab).chain(presses.iter().map(click)) {
                cx.update_window(window.into(), |_, _, cx| {
                    view.update(cx, |v, cx| v.send(event, cx))
                })
                .unwrap();
                settle(&mut cx, &view);
            }
            cx.simulate_window_scale_factor_change(window.into(), 2.);
            settle(&mut cx, &view);
            let picture = cx.capture_screenshot(window.into()).unwrap();
            picture.save(format!("{folder}/{shot}-{name}.png")).unwrap();
        }
    }
}

/// Let the panel's thread answer and the window catch up.
fn settle(cx: &mut HeadlessAppContext, view: &Entity<PanelView>) {
    let mut quiet = 0;
    while quiet < 5 {
        cx.run_until_parked();
        cx.advance_clock(Duration::from_millis(100));
        std::thread::sleep(Duration::from_millis(5));
        let idle = cx.update(|cx| view.read(cx).idle() || view.read(cx).failed().is_some());
        quiet = if idle { quiet + 1 } else { 0 };
    }
}
