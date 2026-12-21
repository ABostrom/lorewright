//! The canvas widget: a panel's shapes in layers, drawn, panned, zoomed, hit-tested and dragged.
//!
//! The panel is asked for a layer's shapes only when the layer's `rev` changes; everything between
//! happens here, at the speed of the window. The parts:
//!
//! - `geom`: curves, dashes and cutting lines to the screen.
//! - `shape`: a layer's shapes, and where each is on screen.
//! - `camera`: which part of the canvas is on screen.
//! - `board`: all of it together, and what the pointer does to it. Knows nothing of the window.
//! - `draw`: the element that lays it out and paints it.

mod board;
mod camera;
mod draw;
mod geom;
mod shape;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::*;
use lorewright_panel::{Camera, Event, Mods, Node, Shape};

use crate::Carried;
use board::{Board, Spot};

/// How long the pointer rests on a shape before its tip shows.
const TIP_AFTER: Duration = Duration::from_millis(500);
/// How long the view is still before the panel hears where it came to rest.
const REST_AFTER: Duration = Duration::from_millis(150);
/// How long a dropped shape waits for the panel to say where it goes before it goes back.
const WAIT_FOR: Duration = Duration::from_secs(2);

/// What a canvas needs from the panel around it.
pub trait Host: 'static {
    /// Pass an event on to the panel. While the panel is busy only the last of a run of `Hovered`,
    /// `Camera` or unended `Dragged` events matters.
    fn send(&self, event: Event, window: &mut Window, cx: &mut App);
    /// The colour of a theme role, `trait:<name>` or `#rrggbb`.
    fn colour(&self, name: &str, cx: &App) -> Hsla;
    /// Draw a widget held on a pin.
    fn widget(&self, node: &Node, window: &mut Window, cx: &mut App) -> AnyElement;
    /// A picture by its path in the vault, or with `blob` the name of one the panel makes. None until
    /// it is there; notify the canvas when it is.
    fn picture(&self, name: &str, blob: bool, cx: &mut App) -> Option<ImageSource>;
}

/// One canvas of a panel. Keep it from tree to tree by the canvas's key: it holds the view, the
/// shapes and whatever is being dragged.
pub struct Canvas {
    board: Board,
    host: Rc<dyn Host>,
    focus: FocusHandle,
    watched: bool,
    /// The camera the panel last heard of.
    told: Option<Camera>,
    rest: Option<Task<()>>,
    /// The shape whose tip is due or showing, and whether it shows yet.
    tip: Option<(Spot, bool)>,
    tip_timer: Option<Task<()>>,
    wait: Option<Task<()>>,
}

impl Canvas {
    pub fn new(key: &str, host: Rc<dyn Host>, cx: &mut Context<Self>) -> Self {
        Canvas {
            board: Board::new(key),
            host,
            focus: cx.focus_handle(),
            watched: false,
            told: None,
            rest: None,
            tip: None,
            tip_timer: None,
            wait: None,
        }
    }

    /// Take the canvas as a new tree has it.
    pub fn set_node(&mut self, node: &Node, cx: &mut Context<Self>) {
        self.watched = node.props.flag("watch-camera");
        self.board.set_node(node);
        cx.notify();
    }

    /// The layers to ask the panel for, after each tree. A layer goes on showing its old shapes until
    /// the new ones come.
    pub fn wants(&self) -> Vec<String> {
        self.board.wants().map(str::to_string).collect()
    }

    /// The shapes of a layer, and the `rev` it had when they were asked for. Late ones, for a `rev`
    /// that has changed since, are shown while the layer is still wanted.
    pub fn set_layer(
        &mut self,
        layer: &str,
        rev: Option<String>,
        shapes: Vec<Shape>,
        cx: &mut Context<Self>,
    ) {
        self.board
            .set_layer(layer, rev.as_deref().unwrap_or_default(), shapes);
        cx.notify();
    }

    /// Answer [`lorewright_panel::Request::Show`].
    pub fn show(
        &mut self,
        points: &[lorewright_panel::Point],
        camera: Option<Camera>,
        cx: &mut Context<Self>,
    ) {
        self.board.view.show(points, camera);
        cx.notify();
    }

    /// The part on screen, to keep for next time; None until it has been laid out, or while it
    /// still follows the panel's own first view.
    pub fn camera(&self) -> Option<Camera> {
        self.board.view.moved().then(|| self.board.view.camera())
    }

    /// Go back to where the canvas was left ([`Canvas::camera`]).
    pub fn set_camera(&mut self, camera: Camera, cx: &mut Context<Self>) {
        self.show(&[], Some(camera), cx);
    }

    /// Do something to the board, send what came of it, and draw it again if it changed.
    fn act(this: &Entity<Self>, window: &mut Window, cx: &mut App, f: impl FnOnce(&mut Board) -> Vec<Event>) {
        let (events, host) = this.update(cx, |c, cx| {
            let events = f(&mut c.board);
            if std::mem::take(&mut c.board.dirty) {
                cx.notify();
            }
            c.keep_time(window, cx);
            (events, c.host.clone())
        });
        // Outside the update, so the host may come straight back to the canvas.
        for e in events {
            host.send(e, window, cx);
        }
    }

    /// Start and stop what happens after a while: a tip, the camera at rest, a shape going back.
    fn keep_time(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let under = self
            .board
            .under
            .filter(|s| !self.board.busy() && self.board.item(*s).is_some_and(|i| !i.tip.is_empty()));
        if under != self.tip.map(|(s, _)| s) {
            self.tip = under.map(|s| (s, false));
            self.tip_timer = under.map(|_| {
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(TIP_AFTER).await;
                    this.update(cx, |c, cx| {
                        if let Some((_, shows)) = &mut c.tip {
                            *shows = true;
                            cx.notify();
                        }
                    })
                    .ok();
                })
            });
        }

        let camera = self.board.view.camera();
        if self.watched && self.board.view.ready() && self.told != Some(camera) {
            self.told = Some(camera);
            // Replacing the task stops the one before, so only the last move is told.
            self.rest = Some(cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(REST_AFTER).await;
                let sent = this.update(cx, |c, _| {
                    (
                        c.host.clone(),
                        Event::Camera {
                            canvas: c.board.key.clone(),
                            camera: c.board.view.camera(),
                        },
                    )
                });
                if let Ok((host, event)) = sent {
                    cx.update(|window, cx| host.send(event, window, cx)).ok();
                }
            }));
        }

        if !self.board.waiting() {
            self.wait = None;
        } else if self.wait.is_none() {
            self.wait = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(WAIT_FOR).await;
                this.update(cx, |c, cx| {
                    c.board.give_up_waiting();
                    c.wait = None;
                    cx.notify();
                })
                .ok();
            }));
        }
    }
}

fn mods(m: &Modifiers) -> Mods {
    Mods {
        shift: m.shift,
        ctrl: m.control || m.platform,
        alt: m.alt,
    }
}

/// Files from the desktop, as a panel is given them.
fn files(paths: &ExternalPaths) -> Vec<String> {
    paths
        .paths()
        .iter()
        .map(|p| format!("file:{}", p.display()))
        .collect()
}

impl Focusable for Canvas {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Canvas {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        let press = me.clone();
        let (over, over_file) = (me.clone(), me.clone());
        let (drop, drop_file) = (me.clone(), me.clone());
        let carried = |this: &Entity<Self>,
                       at,
                       bounds: Bounds<Pixels>,
                       items: &[String],
                       w: &mut Window,
                       cx: &mut App| {
            let items = if bounds.contains(&at) { items } else { &[] };
            Canvas::act(this, w, cx, |b| {
                b.carried_over(draw::inside(at, bounds), items);
                Vec::new()
            });
        };
        let dropped = |this: &Entity<Self>, items: &[String], w: &mut Window, cx: &mut App| {
            let at = w.mouse_position();
            Canvas::act(this, w, cx, |b| {
                let p = draw::inside(at, b.bounds);
                b.dropped(p, items).into_iter().collect()
            });
        };
        div()
            .size_full()
            .overflow_hidden()
            .track_focus(&self.focus)
            .on_key_down(move |e: &KeyDownEvent, window, cx| {
                let m = &e.keystroke.modifiers;
                if m.control || m.platform || m.alt {
                    return;
                }
                let mut used = false;
                Canvas::act(&press, window, cx, |b| {
                    let events = b.press(&e.keystroke.key);
                    used = events.is_some();
                    events.unwrap_or_default()
                });
                if used {
                    cx.stop_propagation();
                }
            })
            .on_drag_move(move |e: &DragMoveEvent<Carried>, window, cx| {
                let items = e.drag(cx).items.clone();
                carried(&over, e.event.position, e.bounds, &items, window, cx);
            })
            .on_drag_move(move |e: &DragMoveEvent<ExternalPaths>, window, cx| {
                let items = files(e.drag(cx));
                carried(&over_file, e.event.position, e.bounds, &items, window, cx);
            })
            .on_drop(move |c: &Carried, window, cx| dropped(&drop, &c.items, window, cx))
            .on_drop(move |p: &ExternalPaths, window, cx| dropped(&drop_file, &files(p), window, cx))
            .child(draw::Scene::new(me))
    }
}

#[cfg(test)]
#[path = "canvas/tests.rs"]
mod tests;
