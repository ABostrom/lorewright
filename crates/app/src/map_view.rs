//! The world map as a view: every placed note as a pin on the map image. Click a pin to open the
//! note; opening a note that is on the map brings it into view and outlines it.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_build::map::Feature;
use lorewright_core::vault::Target;

use crate::state::{Lore, LoreEvent};

/// Largest side of the picture the view draws. The full map can be bigger than a GPU texture allows.
const PREVIEW: u32 = 4096;

struct Place {
    name: String,
    feature: Feature,
    note: Option<usize>,
    traits: Vec<String>,
}

struct Loaded {
    picture: PathBuf,
    size: (f32, f32),
    places: Vec<Place>,
}

pub struct MapView {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    map: Option<Loaded>,
    status: String,
    zoom: f32,
    labels: bool,
    /// Where the map's top-left corner sits in the view.
    pan: Point<Pixels>,
    /// The view's bounds, from the last paint.
    view: Rc<Cell<Bounds<Pixels>>>,
    /// The last mouse position while dragging the map.
    drag: Option<Point<Pixels>>,
    /// How far the current drag has moved, so a drag doesn't also click a pin.
    dragged: f32,
    /// The view size the map was last laid out for, to keep the middle in place when it changes.
    laid_out: Size<Pixels>,
    _subs: Vec<Subscription>,
}

impl MapView {
    pub fn new(lore: Entity<Lore>, cx: &mut Context<Self>) -> Self {
        let subs = vec![
            cx.subscribe(&lore, |this: &mut Self, _, ev: &LoreEvent, cx| match ev {
                LoreEvent::VaultOpened | LoreEvent::Reloaded => this.load(cx),
                LoreEvent::NoteOpened => {
                    this.show_current(cx);
                    cx.notify()
                }
                _ => {}
            }),
        ];
        let mut v = MapView {
            focus_handle: cx.focus_handle(),
            lore,
            map: None,
            status: String::new(),
            zoom: 0.25,
            labels: true,
            pan: point(px(0.), px(0.)),
            view: Rc::new(Cell::new(Bounds::default())),
            drag: None,
            dragged: 0.,
            laid_out: Size::default(),
            _subs: subs,
        };
        v.load(cx);
        v
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let lore = self.lore.read(cx);
        let Some(vault) = lore.vault.as_ref() else {
            self.map = None;
            return;
        };
        let root = vault.root.clone();
        let config = lorewright_build::Config::load(&root).unwrap_or_default();
        let Some(files) = config.map_files(&root) else {
            self.map = None;
            self.status = "This vault has no map (maps/*.json with \"features\").".into();
            cx.notify();
            return;
        };
        let features = match lorewright_build::map::load(&files.data) {
            Ok(f) => f,
            Err(e) => {
                self.status = e;
                cx.notify();
                return;
            }
        };
        let places: Vec<Place> = features
            .into_iter()
            .map(|(name, feature)| {
                let note = match vault.resolve(&name) {
                    Some(Target::Note(i)) => Some(i),
                    _ => None,
                };
                let traits = note
                    .map(|i| vault.notes[i].components.clone())
                    .unwrap_or_default();
                Place {
                    name,
                    feature,
                    note,
                    traits,
                }
            })
            .collect();
        self.status = format!("{} places", places.len());
        let image = files.image.clone();
        cx.spawn(async move |this, cx| {
            let made = cx.background_spawn(async move { preview(&image) }).await;
            let _ = this.update(cx, |v: &mut MapView, cx| {
                match made {
                    Ok((picture, size)) => {
                        v.map = Some(Loaded {
                            picture,
                            size,
                            places,
                        });
                        v.show_current(cx);
                    }
                    Err(e) => v.status = e,
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn current_place(&self, cx: &App) -> Option<&Place> {
        let cur = self.lore.read(cx).current?;
        self.map.as_ref()?.places.iter().find(|p| p.note == Some(cur))
    }

    /// The view's width and height.
    fn view_size(&self) -> (f32, f32) {
        let s = self.view.get().size;
        (f32::from(s.width), f32::from(s.height))
    }

    /// The map's drawn width and height at the current zoom.
    fn content(&self) -> Option<(f32, f32)> {
        self.map
            .as_ref()
            .map(|m| (m.size.0 * self.zoom, m.size.1 * self.zoom))
    }

    /// Keep the map in view: centred when it is smaller than the view, edge to edge otherwise.
    fn clamp_pan(&mut self) {
        let Some((w, h)) = self.content() else { return };
        let (vw, vh) = self.view_size();
        let fix = |p: f32, c: f32, v: f32| if c <= v { (v - c) / 2. } else { p.clamp(v - c, 0.) };
        self.pan = point(
            px(fix(f32::from(self.pan.x), w, vw)),
            px(fix(f32::from(self.pan.y), h, vh)),
        );
    }

    /// Pan so the point at map fraction `at` sits in the middle of the view.
    fn centre_on(&mut self, at: [f64; 2]) {
        let Some((w, h)) = self.content() else { return };
        let (vw, vh) = self.view_size();
        self.pan = point(px(vw / 2. - at[0] as f32 * w), px(vh / 2. - at[1] as f32 * h));
        self.clamp_pan();
    }

    fn show_current(&mut self, cx: &App) {
        if let Some(at) = self.current_place(cx).map(|p| p.feature.label_at()) {
            self.centre_on(at);
        }
    }

    /// Zoom to `z`, keeping the map point under `anchor` (a position in the view) where it is.
    fn zoom_at(&mut self, z: f32, anchor: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((w, h)) = self.content() else { return };
        let fx = f32::from(anchor.x - self.pan.x) / w;
        let fy = f32::from(anchor.y - self.pan.y) / h;
        self.zoom = z.clamp(0.05, 4.0);
        let Some((w, h)) = self.content() else { return };
        self.pan = point(anchor.x - px(fx * w), anchor.y - px(fy * h));
        self.clamp_pan();
        cx.notify();
    }

    /// Zoom about the middle of the view.
    fn set_zoom(&mut self, z: f32, cx: &mut Context<Self>) {
        let (vw, vh) = self.view_size();
        self.zoom_at(z, point(px(vw / 2.), px(vh / 2.)), cx);
    }

    fn pan_by(&mut self, d: Point<Pixels>, cx: &mut Context<Self>) {
        self.pan += d;
        self.clamp_pan();
        cx.notify();
    }

    fn fit(&mut self, cx: &mut Context<Self>) {
        let Some(m) = &self.map else { return };
        let (vw, vh) = self.view_size();
        let z = (vw / m.size.0).min(vh / m.size.1);
        if z > 0. {
            self.zoom = z;
            self.clamp_pan();
        }
        cx.notify();
    }

    /// The mouse position relative to the view.
    fn local(&self, at: Point<Pixels>) -> Point<Pixels> {
        at - self.view.get().origin
    }
}

/// A smaller copy of the map image, kept in the user's cache folder, and its size.
fn preview(image: &Path) -> Result<(PathBuf, (f32, f32)), String> {
    let meta = std::fs::metadata(image).map_err(|e| format!("{}: {e}", image.display()))?;
    let stamp = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let key = image
        .to_string_lossy()
        .bytes()
        .fold(1469598103934665603u64, |h, b| {
            (h ^ b as u64).wrapping_mul(1099511628211)
        });
    let dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Lorewright")
        .join("maps");
    let out = dir.join(format!("{key:x}-{stamp}.jpg"));
    if let Ok((w, h)) = image::image_dimensions(&out) {
        return Ok((out, (w as f32, h as f32)));
    }
    let (w, h) = lorewright_build::preview(image, &out, PREVIEW)?;
    Ok((out, (w as f32, h as f32)))
}

impl EventEmitter<PanelEvent> for MapView {}

impl Focusable for MapView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for MapView {
    fn panel_name(&self) -> &'static str {
        "MapView"
    }
}

impl Panel for MapView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Map"
    }
}

impl Render for MapView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // When the view changes size, keep the same part of the map in the middle.
        let size = self.view.get().size;
        if size != self.laid_out {
            if self.laid_out.width > px(0.) && self.laid_out.height > px(0.) {
                self.pan += point(
                    (size.width - self.laid_out.width) / 2.,
                    (size.height - self.laid_out.height) / 2.,
                );
            }
            self.laid_out = size;
        }
        self.clamp_pan();
        let theme = cx.theme().clone();
        let current = self.lore.read(cx).current;
        let zoom = self.zoom;
        let toolbar = h_flex()
            .gap_1()
            .p_1()
            .border_b_1()
            .border_color(theme.border)
            .child(
                Button::new("zoom-out")
                    .ghost()
                    .xsmall()
                    .label("−")
                    .on_click(cx.listener(|this, _, _, cx| this.set_zoom(this.zoom / 1.4, cx))),
            )
            .child(
                Button::new("zoom-in")
                    .ghost()
                    .xsmall()
                    .label("+")
                    .on_click(cx.listener(|this, _, _, cx| this.set_zoom(this.zoom * 1.4, cx))),
            )
            .child(
                Button::new("zoom-fit")
                    .ghost()
                    .xsmall()
                    .label("Fit")
                    .on_click(cx.listener(|this, _, _, cx| this.fit(cx))),
            )
            .child(
                Button::new("labels")
                    .ghost()
                    .xsmall()
                    .label(if self.labels { "Hide names" } else { "Show names" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.labels = !this.labels;
                        cx.notify();
                    })),
            )
            .child(div().text_xs().text_color(theme.muted_foreground).child(format!(
                "{}  ·  {:.0}%",
                self.status,
                zoom * 100.
            )));

        let Some(m) = &self.map else {
            return v_flex().size_full().child(toolbar).child(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("Loading the map…"),
            );
        };
        let (w, h) = (m.size.0 * zoom, m.size.1 * zoom);

        // The current note's line or area, outlined.
        let outline: Vec<Vec<Point<Pixels>>> = m
            .places
            .iter()
            .filter(|p| p.note.is_some() && p.note == current)
            .flat_map(|p| match &p.feature {
                Feature::Line { parts } | Feature::Area { parts } => parts
                    .iter()
                    .map(|part| {
                        let mut pts: Vec<Point<Pixels>> = part
                            .iter()
                            .map(|q| point(px(q[0] as f32 * w), px(q[1] as f32 * h)))
                            .collect();
                        if matches!(p.feature, Feature::Area { .. })
                            && let Some(first) = pts.first().copied()
                        {
                            pts.push(first);
                        }
                        pts
                    })
                    .collect::<Vec<_>>(),
                Feature::Point { .. } => Vec::new(),
            })
            .collect();
        let accent = theme.primary;
        let lines = canvas(
            move |_, _, _| outline,
            move |bounds, outline, window, _| {
                for part in outline {
                    let mut b = PathBuilder::stroke(px(3.));
                    for (k, p) in part.iter().enumerate() {
                        let p = bounds.origin + *p;
                        if k == 0 { b.move_to(p) } else { b.line_to(p) }
                    }
                    if let Ok(path) = b.build() {
                        window.paint_path(path, accent);
                    }
                }
            },
        )
        .absolute()
        .size_full();

        let mut layer = div()
            .absolute()
            .left(self.pan.x)
            .top(self.pan.y)
            .w(px(w))
            .h(px(h))
            .child(
                img(m.picture.clone())
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(w))
                    .h(px(h)),
            )
            .child(lines);
        // Areas first, then lines, then points, so towns sit on top.
        let mut order: Vec<&Place> = m.places.iter().collect();
        order.sort_by_key(|p| p.feature.rank());
        for (k, p) in order.into_iter().enumerate() {
            let at = p.feature.label_at();
            let is_point = matches!(p.feature, Feature::Point { .. });
            let on = p.note.is_some() && p.note == current;
            let [r, g, b] = lorewright_build::render::colour(&p.traits);
            let colour: Hsla = rgb((r as u32) << 16 | (g as u32) << 8 | b as u32).into();
            let size = if on {
                12.
            } else if is_point {
                9.
            } else {
                7.
            };
            let note = p.note;
            let show_name = on || (self.labels && (is_point && zoom >= 0.35 || zoom >= 0.6));
            layer = layer.child(
                h_flex()
                    .id(("pin", k))
                    .absolute()
                    .left(px(at[0] as f32 * w - size / 2.))
                    .top(px(at[1] as f32 * h - size / 2.))
                    .gap_1()
                    .items_center()
                    .cursor_pointer()
                    .child(
                        div()
                            .size(px(size))
                            .flex_shrink_0()
                            .rounded(if is_point { px(size) } else { px(1.) })
                            .bg(colour)
                            .border_1()
                            .border_color(if on {
                                accent
                            } else {
                                gpui_kit::black().opacity(0.7)
                            }),
                    )
                    .when(show_name, |d| {
                        d.child(
                            div()
                                .px_1()
                                .rounded_sm()
                                .text_xs()
                                .bg(gpui_kit::black().opacity(0.55))
                                .text_color(if note.is_some() {
                                    gpui_kit::white()
                                } else {
                                    theme.muted_foreground
                                })
                                .when(!is_point, |d| d.italic())
                                .child(p.name.clone()),
                        )
                    })
                    .when_some(note, |d, i| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            if this.dragged > 4. {
                                return;
                            }
                            this.lore.update(cx, |l, cx| l.open_note(i, cx));
                        }))
                    }),
            );
        }

        let view = self.view.clone();
        let dragging = self.drag.is_some();
        v_flex()
            .size_full()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let step = px(120.);
                match e.keystroke.key.as_str() {
                    "+" | "=" => this.set_zoom(this.zoom * 1.25, cx),
                    "-" => this.set_zoom(this.zoom / 1.25, cx),
                    "0" => this.fit(cx),
                    "left" => this.pan_by(point(step, px(0.)), cx),
                    "right" => this.pan_by(point(-step, px(0.)), cx),
                    "up" => this.pan_by(point(px(0.), step), cx),
                    "down" => this.pan_by(point(px(0.), -step), cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(toolbar)
            .child(
                div()
                    .id("map-view")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .map(|d| {
                        if dragging {
                            d.cursor_grabbing()
                        } else {
                            d.cursor_grab()
                        }
                    })
                    .child(
                        canvas(
                            move |bounds, window, _| {
                                // The view was resized (a panel opened or was dragged): draw again
                                // so the map refits to the new size.
                                if view.get() != bounds {
                                    view.set(bounds);
                                    window.refresh();
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(layer)
                    // Mouse wheel zooms about the cursor; a touchpad's two-finger scroll pans, and
                    // pinch (or Ctrl + scroll) zooms. Shift + wheel pans sideways.
                    .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                        let at = this.local(e.position);
                        match e.delta {
                            ScrollDelta::Lines(d) if e.modifiers.shift => {
                                this.pan_by(point(px(d.y * 60.), px(d.x * 60.)), cx)
                            }
                            ScrollDelta::Lines(d) => this.zoom_at(this.zoom * 1.2f32.powf(d.y), at, cx),
                            ScrollDelta::Pixels(d) if e.modifiers.control => {
                                this.zoom_at(this.zoom * 1.01f32.powf(f32::from(d.y)), at, cx)
                            }
                            ScrollDelta::Pixels(d) => this.pan_by(d, cx),
                        }
                        cx.stop_propagation();
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseDownEvent, window, cx| {
                            window.focus(&this.focus_handle, cx);
                            if e.click_count == 2 {
                                let at = this.local(e.position);
                                this.zoom_at(this.zoom * 2., at, cx);
                                return;
                            }
                            this.drag = Some(e.position);
                            this.dragged = 0.;
                            cx.notify();
                        }),
                    )
                    // Right or middle drag pans too, from anywhere (even over a pin).
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, e: &MouseDownEvent, window, cx| {
                            window.focus(&this.focus_handle, cx);
                            this.drag = Some(e.position);
                            this.dragged = 0.;
                            cx.notify();
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(|this, e: &MouseDownEvent, window, cx| {
                            window.focus(&this.focus_handle, cx);
                            this.drag = Some(e.position);
                            this.dragged = 0.;
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                        let Some(last) = this.drag else { return };
                        if !matches!(
                            e.pressed_button,
                            Some(MouseButton::Left | MouseButton::Right | MouseButton::Middle)
                        ) {
                            this.drag = None;
                            cx.notify();
                            return;
                        }
                        let d = e.position - last;
                        this.dragged += f32::from(d.x).abs() + f32::from(d.y).abs();
                        this.drag = Some(e.position);
                        this.pan_by(d, cx);
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Right,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Right,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Middle,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Middle,
                        cx.listener(|this, _, _, cx| {
                            this.drag = None;
                            cx.notify();
                        }),
                    ),
            )
    }
}
