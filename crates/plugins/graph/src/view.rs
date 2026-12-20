//! The graph around the current note: what it links to and what links to it, gathered by trait so
//! the picture reads as "its people, its places, its events". Click a note to walk to it; the graph
//! re-centres. Traits can be hidden, and a second ring shows the notes one step further out.
//!
//! Links made through a frontmatter field are solid and say which field on hover; a note only
//! mentioned in the text is dashed. Hovering a note lights up its own links and dims the rest.
//! The drawing fits the panel it sits in, so it reads in a narrow side dock too.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_plugin_ui::{HostRef, MadeView};

use crate::{Links, first_trait};

/// The most notes drawn in the outer ring, so a hub note stays readable.
const OUTER_MAX: usize = 80;
/// Below this many pixels between neighbours, a ring's names show only on hover.
const LABEL_ROOM: f32 = 15.;
/// A panel narrower than this puts the legend above the graph instead of beside it.
const NARROW: f32 = 520.;
/// Show which field links the inner ring without hovering, when there are this few of them.
const FIELD_LABELS_UPTO: usize = 12;

/// Makes the panel for the app.
pub fn make(host: HostRef, _: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| GraphView::new(host, cx)))
}

pub struct GraphView {
    focus_handle: FocusHandle,
    host: HostRef,
    links: Links,
    /// The vault changed since `links` was worked out: redo it at the next draw (not while the
    /// panel is hidden).
    stale: bool,
    depth: u8,
    hidden: BTreeSet<String>,
    hovered: Option<usize>,
    /// The drawing area's size at the last paint, so the next render fits it.
    size: Rc<Cell<Size<Pixels>>>,
    /// The whole panel's width at the last paint: a narrow panel puts the legend on top.
    width: Rc<Cell<f32>>,
    _subs: Vec<Subscription>,
}

impl GraphView {
    pub fn new(host: HostRef, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |ev, cx| {
                let _ = me.update(cx, |this, cx| {
                    if ev.vault_changed() {
                        this.stale = true;
                    }
                    this.hovered = None;
                    cx.notify()
                });
            }),
        )];
        let links = host.vault(cx).map(Links::of).unwrap_or_default();
        GraphView {
            focus_handle: cx.focus_handle(),
            host,
            links,
            stale: false,
            depth: 1,
            hidden: BTreeSet::new(),
            hovered: None,
            size: Rc::new(Cell::new(size(px(800.), px(600.)))),
            width: Rc::new(Cell::new(1000.)),
            _subs: subs,
        }
    }
}

impl EventEmitter<PanelEvent> for GraphView {}

impl Focusable for GraphView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for GraphView {
    fn panel_name(&self) -> &'static str {
        "GraphView"
    }
}

impl Panel for GraphView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Graph"
    }
}

struct Node {
    i: usize,
    /// Pixels from the drawing area's top left.
    at: (f32, f32),
    ring: u8,
    parent: Option<usize>,
    /// Name shown without hovering.
    label: bool,
}

/// A line to draw.
struct Edge {
    a: (f32, f32),
    b: (f32, f32),
    /// Through a frontmatter field (solid) or a mention in the text (dashed).
    typed: bool,
    inner: bool,
    lit: bool,
    dim: bool,
}

impl Render for GraphView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let host = self.host.clone();
        let (Some(v), Some(c)) = (host.vault(cx), host.current(cx)) else {
            return div()
                .size_full()
                .p_3()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child("Open a note to see what it connects to.")
                .into_any_element();
        };
        if self.stale || self.links.adj.len() != v.notes.len() {
            self.stale = false;
            self.links = Links::of(v);
        }
        let adj = &self.links.adj;

        // Fit the circle to the space: room at the sides for names, a little above and below.
        let area = self.size.get();
        let (w, h) = (f32::from(area.width).max(120.), f32::from(area.height).max(120.));
        let centre = (w / 2., h / 2.);
        // Too small for names round the edge: dots only, names on hover.
        let cramped = w < 420.;
        let side = if cramped { 14. } else { (w * 0.22).clamp(40., 140.) };
        let radius = (w / 2. - side).min(h / 2. - 22.).max(30.);
        let at = |r: f32, a: f32| (centre.0 + r * a.cos(), centre.1 + r * a.sin());

        // Inner ring: direct links, grouped by trait. The legend counts every trait, hidden or not.
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut inner: Vec<usize> = Vec::new();
        for &j in &adj[c] {
            let t = first_trait(v, j);
            *counts.entry(t.clone()).or_default() += 1;
            if !self.hidden.contains(&t) {
                inner.push(j);
            }
        }
        inner.sort_by_key(|&j| (first_trait(v, j), v.notes[j].stem.to_lowercase()));

        // Sectors: each trait gets a slice of the circle in proportion to its count, with a gap.
        let mut nodes = vec![Node {
            i: c,
            at: centre,
            ring: 0,
            parent: None,
            label: true,
        }];
        let n = inner.len().max(1) as f32;
        let groups = inner
            .chunk_by(|a, b| first_trait(v, *a) == first_trait(v, *b))
            .count()
            .max(1) as f32;
        let gap = if groups > 1. { 0.35 } else { 0. };
        let step = (std::f32::consts::TAU - gap * groups) / n;
        let r1 = if self.depth > 1 { radius * 0.55 } else { radius };
        let inner_labels = !cramped && r1 * step >= LABEL_ROOM;
        let mut angle = -std::f32::consts::FRAC_PI_2;
        let mut last: Option<String> = None;
        let mut angles = BTreeMap::new();
        for &j in &inner {
            let t = first_trait(v, j);
            if last.as_ref().is_some_and(|l| *l != t) {
                angle += gap;
            }
            last = Some(t);
            angle += step / 2.;
            angles.insert(j, angle);
            nodes.push(Node {
                i: j,
                at: at(r1, angle),
                ring: 1,
                parent: Some(c),
                label: inner_labels,
            });
            angle += step / 2.;
        }

        // Outer ring: one step further, placed round the circle in the order of their inner parent.
        if self.depth > 1 {
            let seen: BTreeSet<usize> = inner.iter().copied().chain([c]).collect();
            let mut outer: Vec<(f32, usize, usize)> = Vec::new();
            let mut taken = BTreeSet::new();
            for &j in &inner {
                for &k in &adj[j] {
                    if !seen.contains(&k) && !self.hidden.contains(&first_trait(v, k)) && taken.insert(k) {
                        outer.push((angles[&j], j, k));
                    }
                }
            }
            outer.sort_by(|a, b| a.0.total_cmp(&b.0));
            outer.truncate(OUTER_MAX);
            let m = outer.len().max(1) as f32;
            let outer_labels = !cramped && radius * std::f32::consts::TAU / m >= LABEL_ROOM;
            for (k, (_, parent, i)) in outer.into_iter().enumerate() {
                // Even spacing, in parent order, so each sits near the note that leads to it.
                let a = -std::f32::consts::FRAC_PI_2 + (k as f32 + 0.5) * std::f32::consts::TAU / m;
                nodes.push(Node {
                    i,
                    at: at(radius, a),
                    ring: 2,
                    parent: Some(parent),
                    label: outer_labels,
                });
            }
        }

        // Hovering a note: its own links light up, everything not linked to it fades.
        let hovered = self.hovered.filter(|h| nodes.iter().any(|n| n.i == *h));
        let near = |i: usize| hovered.is_none_or(|h| h == i || adj[h].contains(&i));
        let pos: BTreeMap<usize, (f32, f32)> = nodes.iter().map(|n| (n.i, n.at)).collect();
        let mut edges: Vec<Edge> = Vec::new();
        let mut drawn = BTreeSet::new();
        for node in &nodes {
            let Some(p) = node.parent else { continue };
            let lit = hovered.is_some_and(|h| h == p || h == node.i);
            drawn.insert((p.min(node.i), p.max(node.i)));
            edges.push(Edge {
                a: pos[&p],
                b: node.at,
                typed: self.links.typed(p, node.i),
                inner: node.ring == 1,
                lit,
                dim: hovered.is_some() && !lit,
            });
        }
        // The hovered note's links to other notes on screen, which the rings don't draw.
        if let Some(h) = hovered {
            for &k in &adj[h] {
                if let Some(&b) = pos.get(&k)
                    && drawn.insert((h.min(k), h.max(k)))
                {
                    edges.push(Edge {
                        a: pos[&h],
                        b,
                        typed: self.links.typed(h, k),
                        inner: false,
                        lit: true,
                        dim: false,
                    });
                }
            }
        }

        // Field names on lines: the hovered note's, or the whole inner ring when it is small. Set
        // towards the far end, clear of the note in the middle.
        let mut field_labels: Vec<((f32, f32), String)> = Vec::new();
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        // A hub's every link would bury the picture in words: then only its line to the middle.
        let busy = hovered
            .is_some_and(|h| adj[h].iter().filter(|k| pos.contains_key(k)).count() > FIELD_LABELS_UPTO);
        for node in &nodes {
            let Some(p) = node.parent else { continue };
            let show = match hovered {
                Some(h) if busy => h == node.i && p == c,
                Some(h) => h == p || h == node.i,
                None => node.ring == 1 && inner.len() <= FIELD_LABELS_UPTO,
            };
            if show {
                pairs.push((p, node.i));
            }
        }
        if let Some(h) = hovered.filter(|_| !busy) {
            for &k in &adj[h] {
                if pos.contains_key(&k) && !pairs.iter().any(|&(a, b)| (a, b) == (h, k) || (a, b) == (k, h)) {
                    pairs.push((h, k));
                }
            }
        }
        for (a, b) in pairs {
            let fields: Vec<&str> = self.links.fields(a, b).collect();
            if !fields.is_empty() {
                let (pa, pb) = (pos[&a], pos[&b]);
                let t = if a == c { 0.62 } else { 0.5 };
                let at = (pa.0 + (pb.0 - pa.0) * t, pa.1 + (pb.1 - pa.1) * t);
                field_labels.push((at, fields.join(", ")));
            }
        }

        let line = theme.border;
        let strong = theme.muted_foreground.opacity(0.6);
        let bright = theme.foreground.opacity(0.85);
        let size_cell = self.size.clone();
        let wires = canvas(
            move |bounds, window, _| {
                // Remember the area's size; a new size draws again to fit.
                if size_cell.get() != bounds.size {
                    size_cell.set(bounds.size);
                    window.on_next_frame(|w, _| w.refresh());
                }
                edges
            },
            move |bounds, edges, window, _| {
                let to = |p: (f32, f32)| bounds.origin + point(px(p.0), px(p.1));
                for e in edges {
                    let mut pb = PathBuilder::stroke(px(if e.lit {
                        2.
                    } else if e.inner {
                        1.5
                    } else {
                        1.
                    }));
                    if !e.typed {
                        pb = pb.dash_array(&[px(4.), px(4.)]);
                    }
                    pb.move_to(to(e.a));
                    pb.line_to(to(e.b));
                    let colour = if e.lit {
                        bright
                    } else if e.inner {
                        strong
                    } else {
                        line
                    };
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, if e.dim { colour.opacity(0.2) } else { colour });
                    }
                }
            },
        )
        .absolute()
        .size_full();

        let mut field = div().relative().size_full().child(wires);
        for node in &nodes {
            let note = &v.notes[node.i];
            let colour = host.trait_colour(&first_trait(v, node.i));
            let size = match node.ring {
                0 => 16.,
                1 => 10.,
                _ => 7.,
            };
            let left_side = node.at.0 < centre.0 && node.ring > 0;
            let i = node.i;
            let is_hovered = hovered == Some(i);
            let show_label = node.label || is_hovered || hovered.is_some_and(|h| adj[h].contains(&i));
            let faded = !near(i);
            field = field.child(
                div().absolute().left(px(node.at.0)).top(px(node.at.1)).child(
                    h_flex()
                        .id(("node", i))
                        .absolute()
                        .top(px(-size / 2. - 4.))
                        .when(!left_side, |d| d.left(px(-size / 2.)))
                        .when(left_side, |d| d.right(px(-size / 2.)).flex_row_reverse())
                        .gap_1()
                        .items_center()
                        .cursor_pointer()
                        .when(faded, |d| d.opacity(0.3))
                        .child(
                            div()
                                .size(px(size))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(colour)
                                .when(node.ring == 0 || is_hovered, |d| {
                                    d.border_2().border_color(theme.foreground)
                                }),
                        )
                        .when(show_label, |d| {
                            d.child(
                                div()
                                    .whitespace_nowrap()
                                    .text_size(px(match node.ring {
                                        0 => 15.,
                                        1 => 12.,
                                        _ => 10.,
                                    }))
                                    .when(node.ring == 0 || is_hovered, |d| d.font_weight(FontWeight::BOLD))
                                    .text_color(if node.ring == 2 && !is_hovered {
                                        theme.muted_foreground
                                    } else {
                                        theme.foreground
                                    })
                                    .px_1()
                                    .rounded_sm()
                                    .bg(theme.background.opacity(0.8))
                                    .child(note.stem.clone()),
                            )
                        })
                        .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                            if *on {
                                this.hovered = Some(i);
                            } else if this.hovered == Some(i) {
                                this.hovered = None;
                            }
                            cx.notify();
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.hovered = None;
                                this.host.open_note(i, cx);
                            }),
                        ),
                ),
            );
        }

        for (mid, text) in field_labels {
            field = field.child(
                div().absolute().left(px(mid.0)).top(px(mid.1 - 7.)).child(
                    div()
                        .absolute()
                        .left(px(-60.))
                        .w(px(120.))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .text_size(px(9.))
                                .italic()
                                .text_color(theme.muted_foreground)
                                .px_0p5()
                                .rounded_sm()
                                .bg(theme.background.opacity(0.85))
                                .child(text),
                        ),
                ),
            );
        }
        // Legend: one chip per trait in the editor's colours, with its count; click to hide or show.
        let narrow = self.width.get() < NARROW;
        let mut legend = if narrow {
            h_flex().flex_wrap().gap_x_2().gap_y_0p5().px_2().py_1().w_full()
        } else {
            v_flex().gap_0p5().p_2().w(px(150.)).flex_shrink_0()
        };
        legend = legend.child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .pb_1()
                .child(format!("{} linked", adj[c].len())),
        );
        for (t, count) in counts {
            let off = self.hidden.contains(&t);
            let key = t.clone();
            legend = legend.child(
                h_flex()
                    .id(SharedString::from(format!("legend-{t}")))
                    .gap_2()
                    .px_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(theme.secondary_hover))
                    .when(off, |d| d.opacity(0.4))
                    .child(div().size(px(9.)).rounded_full().bg(host.trait_colour(&t)))
                    .child(div().flex_1().text_sm().child(t))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(count.to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.hidden.remove(&key) {
                            this.hidden.insert(key.clone());
                        }
                        cx.notify();
                    })),
            );
        }
        let key_line = |dashed: bool, text: &'static str| {
            h_flex()
                .gap_2()
                .px_1()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(div().w(px(18.)).child(if dashed { "╌╌" } else { "──" }))
                .child(text)
        };
        legend = legend
            .when(!narrow, |d| d.child(div().h(px(8.))))
            .child(key_line(false, "linked by a field"))
            .child(key_line(true, "mentioned in the text"))
            .when(!narrow, |d| d.child(div().h(px(8.))))
            .child(
                Button::new("depth")
                    .ghost()
                    .xsmall()
                    .label(if self.depth > 1 {
                        "One step out"
                    } else {
                        "Two steps out"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.depth = if this.depth > 1 { 1 } else { 2 };
                        cx.notify();
                    })),
            );

        let width_cell = self.width.clone();
        let measure = canvas(
            move |bounds, window, _| {
                let w = f32::from(bounds.size.width);
                if (width_cell.get() - w).abs() > 1. {
                    width_cell.set(w);
                    window.on_next_frame(|w, _| w.refresh());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let graph = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p_2()
            .overflow_hidden()
            .child(field);
        let body = if narrow {
            v_flex()
                .size_full()
                .child(legend.border_b_1().border_color(theme.border))
                .child(graph.w_full())
        } else {
            h_flex()
                .size_full()
                .items_start()
                .child(
                    legend
                        .h_full()
                        .border_r_1()
                        .border_color(theme.border)
                        .overflow_hidden(),
                )
                .child(graph.h_full())
        };
        div()
            .relative()
            .size_full()
            .child(measure)
            .child(body)
            .into_any_element()
    }
}
