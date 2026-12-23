//! Drawings in a text view: the code blocks a renderer answered with ([`lorewright_drawing`]), each on
//! a canvas of its own that stands still, in the theme's colours.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast::Node};
use gpui_kit::*;
use lorewright_drawing::{Drawing, LANGUAGE, LEAST, Leads, leads};
use lorewright_panel as panel;
use lorewright_panel::{Event, at};

use crate::callouts::Open;
use crate::canvas::{Canvas, Host};
use crate::wikilinks::link_to;

/// Draws them, and opens what a box in one leads to.
pub struct Drawings(pub Open);

struct Found {
    drawing: Drawing,
    /// Where it is in the text, so that two alike are told apart.
    at: usize,
    /// Which drawing it is: a number made of its text.
    rev: u64,
}

impl MarkdownPlugin for Drawings {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        LANGUAGE
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::Code(code) = node else { return None };
        if code.lang.as_deref() != Some(LANGUAGE) {
            return None;
        }
        let drawing = Drawing::read(&code.value)?;
        let about = drawing.about.clone();
        let found = Found {
            drawing,
            at: cx.offset() + code.position.as_ref().map_or(0, |p| p.start.offset),
            rev: hash(&code.value),
        };
        Some(MarkdownNode::new(LANGUAGE, Arc::new(found)).text(about))
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let row = div().w_full();
        let Some(found) = node.data::<Arc<Found>>().cloned() else {
            return row.into_any_element();
        };
        let id = ElementId::from((LANGUAGE, found.at));
        let state = window.use_keyed_state(id.clone(), cx, |_, cx| {
            let canvas = cx.new(|cx| Canvas::new(LANGUAGE, Rc::new(Still(self.0.clone())), cx));
            Kept { canvas, rev: None }
        });
        let canvas = state.update(cx, |kept, cx| {
            if kept.rev.replace(found.rev) != Some(found.rev) {
                kept.canvas.update(cx, |c, cx| fill(c, &found, cx));
            }
            kept.canvas.clone()
        });
        let (w, h) = (found.drawing.width, found.drawing.height);
        let pressed = canvas.clone();
        let sheet = sheet(w, h, w)
            // A press on a box that leads somewhere is for the box: in Live mode one anywhere else
            // starts typing.
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                if pressed.read(cx).on_a_key() {
                    cx.stop_propagation();
                }
            })
            .child(canvas);
        row.id(id)
            .flex()
            .py_1()
            .overflow_x_scroll()
            .child(sheet)
            .into_any_element()
    }
}

/// The room for a picture of this size that is drawn no wider than `most`: as wide as there is room for, and
/// no smaller than can be read.
pub(crate) fn sheet(width: f64, height: f64, most: f64) -> Div {
    div()
        .w_full()
        .max_w(px(most as f32))
        .min_w(px((width * LEAST).min(most) as f32))
        .aspect_ratio((width / height) as f32)
        .mx_auto()
}

fn hash(text: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash as _, Hasher as _};
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

struct Kept {
    canvas: Entity<Canvas>,
    rev: Option<u64>,
}

/// Put a drawing on its canvas: all of it in sight, at its own size at most, and nothing to move.
fn fill(canvas: &mut Canvas, found: &Found, cx: &mut Context<Canvas>) {
    let d = &found.drawing;
    let layer = panel::layer(LANGUAGE, found.rev);
    let node = panel::canvas(LANGUAGE, at(0, 0), at(d.width, d.height), [layer])
        .prop("zoom", "none")
        .prop("pan", "none")
        .prop("max-scale", 1);
    canvas.set_node(&node, cx);
    let shapes = d.shapes.iter().cloned().map(|mut s| {
        // A drawing can lead only to notes and web pages.
        if leads(&s.key).is_none() {
            s.key.clear();
        }
        if s.key.is_empty() {
            s
        } else {
            s.prop("cursor", "pointer")
        }
    });
    canvas.set_layer(LANGUAGE, Some(found.rev.to_string()), shapes.collect(), cx);
}

/// What is round a drawing: nothing but the theme and the way out.
struct Still(Open);

impl Host for Still {
    fn send(&self, event: Event, window: &mut Window, cx: &mut App) {
        let Event::Clicked(click) = event else { return };
        // As with a link in the text, the second click of two has nothing left to do.
        if click.right || click.count > 1 {
            return;
        }
        let url = match leads(&click.shape) {
            Some(Leads::Note(note)) => link_to(note),
            Some(Leads::Web(url)) => url.to_string(),
            None => return,
        };
        (self.0)(&url, click.middle || click.mods.ctrl, window, cx);
    }

    fn colour(&self, name: &str, cx: &App) -> Hsla {
        crate::look::plain_colour(name, cx).unwrap_or(cx.theme().foreground)
    }

    fn widget(&self, _: &panel::Node, _: &mut Window, _: &mut App) -> AnyElement {
        Empty.into_any_element()
    }

    fn picture(&self, _: &str, _: bool, _: &mut App) -> Option<ImageSource> {
        None
    }
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in, which would expand itself forever.
    use core::prelude::rust_2024::test;
    use std::sync::Mutex;

    use gpui_kit::component::text::{MarkdownExtensions, TextView};
    use lorewright_panel::{circle, label};

    use super::*;

    struct Page {
        text: String,
        open: Open,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let how = MarkdownExtensions::default().plugin(Drawings(self.open.clone()));
            let view = TextView::markdown("page", self.text.clone()).markdown_extensions(how);
            div().size_full().child(view)
        }
    }

    /// A box in a drawing opens its note with a click, and nothing else on it opens anything.
    #[gpui_kit::test]
    fn a_click_goes_where_a_shape_leads(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let went: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
        let heard = went.clone();
        let open: Open = Arc::new(move |url, tab, _, _| heard.lock().unwrap().push((url.into(), tab)));
        let d = Drawing::new(
            400.,
            200.,
            [
                circle(at(100, 100), 20.).key("note:Old Mill").fill("surface"),
                circle(at(200, 100), 20.).key("file:///etc").fill("surface"),
                circle(at(300, 100), 20.)
                    .key("https://example.org/")
                    .fill("surface"),
                label(at(200, 20), "Not a link"),
            ],
        );
        let text = d.markdown();
        let (_, cx) = cx.add_window_view(|window, cx| {
            gpui_kit::component::Root::new(cx.new(|_| Page { text, open }), window, cx)
        });
        cx.simulate_resize(size(px(400.), px(300.)));
        cx.run_until_parked();
        let ctrl = Modifiers::control();
        for (x, keys) in [
            (100., Modifiers::default()),
            (200., Modifiers::default()),
            (300., ctrl),
        ] {
            // Below its top there is a little room above it.
            cx.simulate_click(point(px(x), px(104.)), keys);
        }
        cx.run_until_parked();
        let went = went.lock().unwrap().clone();
        let to = |url: &str, tab| (url.to_string(), tab);
        assert_eq!(
            went,
            [
                to("lorewright:Old%20Mill", false),
                to("https://example.org/", true)
            ]
        );
    }
}
