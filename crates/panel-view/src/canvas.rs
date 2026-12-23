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
pub use shape::MOST as MOST_SHAPES;

/// How long the pointer rests on a shape before its tip shows.
const TIP_AFTER: Duration = Duration::from_millis(500);
/// How long the view is still before the panel hears where it came to rest.
const REST_AFTER: Duration = Duration::from_millis(150);
/// How long a dropped shape waits for the panel to say where it goes before it goes back.
const WAIT_FOR: Duration = Duration::from_secs(2);
/// How often the panel hears where the pointer has got to: about once a frame.
const FRAME: Duration = Duration::from_millis(16);

actions!(panel_canvas, [NextShape, PreviousShape]);
const CONTEXT: &str = "PanelCanvas";

/// The window's root has Tab bound to go from control to control, so taking it needs a binding too.
struct KeysBound;
impl Global for KeysBound {}

fn bind_keys(cx: &mut App) {
    if !cx.has_global::<KeysBound>() {
        cx.set_global(KeysBound);
        cx.bind_keys([
            KeyBinding::new("tab", NextShape, Some(CONTEXT)),
            KeyBinding::new("shift-tab", PreviousShape, Some(CONTEXT)),
        ]);
    }
}

/// What a canvas needs from the panel around it.
pub trait Host: 'static {
    /// Pass an event on to the panel. `Hovered` and unended `Dragged` come at most once a frame; while
    /// the panel is busy only the last of a run of them, or of `Camera`, matters.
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
    told: Option<(Camera, geom::P)>,
    rest: Option<Task<()>>,
    /// The shape whose tip is due or showing, and whether it shows yet.
    tip: Option<(Spot, bool)>,
    tip_timer: Option<Task<()>>,
    wait: Option<Task<()>>,
    /// Where the pointer has got to since the panel last heard, and the time until it hears again.
    late: Option<Event>,
    pace: Option<Task<()>>,
}

/// Whether a later event of its kind makes this one worthless.
fn passing(e: &Event) -> bool {
    matches!(e, Event::Hovered { .. }) || matches!(e, Event::Dragged(d) if !d.ended)
}

impl Canvas {
    pub fn new(key: &str, host: Rc<dyn Host>, cx: &mut Context<Self>) -> Self {
        bind_keys(cx);
        Canvas {
            board: Board::new(key),
            host,
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            watched: false,
            told: None,
            rest: None,
            tip: None,
            tip_timer: None,
            wait: None,
            late: None,
            pace: None,
        }
    }

    /// The shape that keys are about: the one last clicked or reached with Tab. For the keys the panel
    /// asked for, which the canvas passes on.
    pub fn focused(&self) -> Option<&str> {
        self.board.focused()
    }

    /// Whether the pointer is on a shape with a key.
    pub(crate) fn on_a_key(&self) -> bool {
        let under = self.board.under.and_then(|s| self.board.item(s));
        under.is_some_and(|i| !i.key.is_empty())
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
    /// that has changed since, are shown while the layer is still wanted. Gives back how many were
    /// left out because a layer takes no more than [`MOST_SHAPES`]; say so where problems are shown.
    pub fn set_layer(
        &mut self,
        layer: &str,
        rev: Option<String>,
        shapes: Vec<Shape>,
        cx: &mut Context<Self>,
    ) -> usize {
        cx.notify();
        self.board
            .set_layer(layer, rev.as_deref().unwrap_or_default(), shapes)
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
            (c.paced(events, window, cx), c.host.clone())
        });
        // Outside the update, so the host may come straight back to the canvas.
        for e in events {
            host.send(e, window, cx);
        }
    }

    /// Hold back what comes faster than once a frame, and give back what to send now. Any other event
    /// lets out what is held first, unless that is an older place in the same drag.
    fn paced(&mut self, events: Vec<Event>, window: &mut Window, cx: &mut Context<Self>) -> Vec<Event> {
        let mut now = Vec::new();
        for e in events {
            let same = |late: &Event| std::mem::discriminant(late) == std::mem::discriminant(&e);
            if self.late.as_ref().is_some_and(same) {
                self.late = None;
            }
            now.extend(self.late.take());
            if passing(&e) && self.pace.is_some() {
                self.late = Some(e);
                continue;
            }
            if passing(&e) {
                self.pace = Some(self.after_a_frame(window, cx));
            }
            now.push(e);
        }
        now
    }

    fn after_a_frame(&self, window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(FRAME).await;
                let late = this.update(cx, |c, _| {
                    let late = c.late.take();
                    if late.is_none() {
                        c.pace = None;
                    }
                    late.map(|e| (c.host.clone(), e))
                });
                let Ok(Some((host, event))) = late else {
                    return;
                };
                if cx.update(|window, cx| host.send(event, window, cx)).is_err() {
                    return;
                }
            }
        })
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

        let sight = (self.board.view.camera(), self.board.view.size);
        if self.watched && self.board.view.ready() && self.told != Some(sight) {
            self.told = Some(sight);
            // Replacing the task stops the one before, so only the last move is told.
            self.rest = Some(cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(REST_AFTER).await;
                let sent = this.update(cx, |c, _| {
                    (
                        c.host.clone(),
                        Event::camera(
                            c.board.key.clone(),
                            c.board.view.camera(),
                            c.board.view.size[0] as f32,
                            c.board.view.size[1] as f32,
                        ),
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
        let step = |back: bool| {
            let this = me.clone();
            move |window: &mut Window, cx: &mut App| {
                let mut used = false;
                Canvas::act(&this, window, cx, |b| {
                    used = b.step(back);
                    Vec::new()
                });
                if !used {
                    cx.propagate();
                }
            }
        };
        let (next, previous) = (step(false), step(true));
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
            .key_context(CONTEXT)
            .on_action(move |_: &NextShape, window, cx| next(window, cx))
            .on_action(move |_: &PreviousShape, window, cx| previous(window, cx))
            .on_key_down(move |e: &KeyDownEvent, window, cx| {
                let m = &e.keystroke.modifiers;
                if m.control || m.platform || m.alt {
                    return;
                }
                let mut used = false;
                Canvas::act(&press, window, cx, |b| {
                    let events = b.press(&e.keystroke.key, mods(m));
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
