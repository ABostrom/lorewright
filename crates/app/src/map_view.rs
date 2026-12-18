//! The world map as a view: every placed note as a pin on the map image. Click a pin to open the
//! note; opening a note that is on the map brings it into view and outlines it.

use std::path::{Path, PathBuf};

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
    scroll: ScrollHandle,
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
            scroll: ScrollHandle::new(),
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

    /// Scroll so the point at map fraction `at` sits in the middle of the view.
    fn centre_on(&self, at: [f64; 2]) {
        let Some(m) = &self.map else { return };
        let view = self.scroll.bounds().size;
        let x = at[0] as f32 * m.size.0 * self.zoom - f32::from(view.width) / 2.;
        let y = at[1] as f32 * m.size.1 * self.zoom - f32::from(view.height) / 2.;
        self.scroll.set_offset(point(px(-x.max(0.)), px(-y.max(0.))));
    }

    fn show_current(&mut self, cx: &App) {
        if let Some(p) = self.current_place(cx) {
            let at = p.feature.label_at();
            self.centre_on(at);
        }
    }

    /// The map fraction now in the middle of the view.
    fn middle(&self) -> Option<[f64; 2]> {
        let m = self.map.as_ref()?;
        let view = self.scroll.bounds().size;
        let off = self.scroll.offset();
        let w = m.size.0 * self.zoom;
        let h = m.size.1 * self.zoom;
        Some([
            ((f32::from(-off.x) + f32::from(view.width) / 2.) / w) as f64,
            ((f32::from(-off.y) + f32::from(view.height) / 2.) / h) as f64,
        ])
    }

    fn set_zoom(&mut self, z: f32, cx: &mut Context<Self>) {
        let mid = self.middle();
        self.zoom = z.clamp(0.05, 2.0);
        if let Some(m) = mid {
            self.centre_on(m);
        }
        cx.notify();
    }

    fn fit(&mut self, cx: &mut Context<Self>) {
        let Some(m) = &self.map else { return };
        let view = self.scroll.bounds().size;
        let z = (f32::from(view.width) / m.size.0).min(f32::from(view.height) / m.size.1);
        if z > 0. {
            self.zoom = z;
            self.scroll.set_offset(point(px(0.), px(0.)));
        }
        cx.notify();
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
    let (w, h) = image::image_dimensions(image).map_err(|e| format!("{}: {e}", image.display()))?;
    if w.max(h) <= PREVIEW {
        return Ok((image.to_path_buf(), (w as f32, h as f32)));
    }
    let img = image::open(image).map_err(|e| format!("{}: {e}", image.display()))?;
    let small = img.resize(PREVIEW, PREVIEW, image::imageops::FilterType::Triangle);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    small
        .to_rgb8()
        .save(&out)
        .map_err(|e| format!("{}: {e}", out.display()))?;
    Ok((out, (small.width() as f32, small.height() as f32)))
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
            .relative()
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
                            this.lore.update(cx, |l, cx| l.open_note(i, cx));
                        }))
                    }),
            );
        }

        v_flex().size_full().child(toolbar).child(
            div()
                .id("map-scroll")
                .flex_1()
                .min_h_0()
                .overflow_scroll()
                .track_scroll(&self.scroll)
                .child(layer),
        )
    }
}
