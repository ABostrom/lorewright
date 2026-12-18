//! The graph around the current note: what it links to and what links to it, gathered by trait so
//! the picture reads as "its people, its places, its events". Click a note to walk to it; the graph
//! re-centres. Traits can be hidden, and a second ring shows the notes one step further out.

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::vault::{Target, Vault};

use crate::state::{Lore, LoreEvent};

/// The most notes drawn in the outer ring, so a hub note stays readable.
const OUTER_MAX: usize = 80;

pub struct GraphView {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    /// Links between notes, both ways.
    adj: Vec<BTreeSet<usize>>,
    depth: u8,
    hidden: BTreeSet<String>,
    _subs: Vec<Subscription>,
}

/// Every link in a note, frontmatter and body, as note indices, both ways.
fn adjacency(v: &Vault) -> Vec<BTreeSet<usize>> {
    let mut adj = vec![BTreeSet::new(); v.notes.len()];
    for (i, n) in v.notes.iter().enumerate() {
        let mut targets = lorewright_core::note::links(&n.body);
        for (_, val) in &n.meta {
            targets.extend(lorewright_core::note::links(val));
        }
        for t in targets {
            if let Some(Target::Note(j)) = v.resolve(&t)
                && j != i
            {
                adj[i].insert(j);
                adj[j].insert(i);
            }
        }
    }
    adj
}

fn first_trait(v: &Vault, i: usize) -> String {
    v.notes[i]
        .components
        .first()
        .cloned()
        .unwrap_or_else(|| "note".into())
}

impl GraphView {
    pub fn new(lore: Entity<Lore>, cx: &mut Context<Self>) -> Self {
        let subs = vec![cx.subscribe(&lore, |this: &mut Self, lore, ev: &LoreEvent, cx| {
            if matches!(
                ev,
                LoreEvent::VaultOpened | LoreEvent::Reloaded | LoreEvent::NoteSaved
            ) {
                this.adj = lore.read(cx).vault.as_ref().map(adjacency).unwrap_or_default();
            }
            cx.notify()
        })];
        let adj = lore.read(cx).vault.as_ref().map(adjacency).unwrap_or_default();
        GraphView {
            focus_handle: cx.focus_handle(),
            lore,
            adj,
            depth: 1,
            hidden: BTreeSet::new(),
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

/// From, to, and which ring the far end sits in.
type Edge = ((f32, f32), (f32, f32), u8);

struct Node {
    i: usize,
    at: (f32, f32),
    ring: u8,
    parent: Option<usize>,
}

impl Render for GraphView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let lore = self.lore.read(cx);
        let (Some(v), Some(c)) = (lore.vault.as_ref(), lore.current) else {
            return div()
                .size_full()
                .p_3()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child("Open a note to see what it connects to.");
        };
        if self.adj.len() != v.notes.len() {
            self.adj = adjacency(v);
        }

        // Inner ring: direct links, grouped by trait. The legend counts every trait, hidden or not.
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut inner: Vec<usize> = Vec::new();
        for &j in &self.adj[c] {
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
            at: (0.5, 0.5),
            ring: 0,
            parent: None,
        }];
        let n = inner.len().max(1) as f32;
        let groups = inner
            .chunk_by(|a, b| first_trait(v, *a) == first_trait(v, *b))
            .count()
            .max(1) as f32;
        let gap = if groups > 1. { 0.35 } else { 0. };
        let step = (std::f32::consts::TAU - gap * groups) / n;
        let mut angle = -std::f32::consts::FRAC_PI_2;
        let mut last: Option<String> = None;
        let r1 = if self.depth > 1 { 0.24 } else { 0.36 };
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
                at: (0.5 + r1 * angle.cos(), 0.5 + r1 * angle.sin()),
                ring: 1,
                parent: Some(c),
            });
            angle += step / 2.;
        }

        // Outer ring: one step further, placed round the circle in the order of their inner parent.
        if self.depth > 1 {
            let seen: BTreeSet<usize> = inner.iter().copied().chain([c]).collect();
            let mut outer: Vec<(f32, usize, usize)> = Vec::new();
            let mut taken = BTreeSet::new();
            for &j in &inner {
                for &k in &self.adj[j] {
                    if !seen.contains(&k) && !self.hidden.contains(&first_trait(v, k)) && taken.insert(k) {
                        outer.push((angles[&j], j, k));
                    }
                }
            }
            outer.sort_by(|a, b| a.0.total_cmp(&b.0));
            outer.truncate(OUTER_MAX);
            let m = outer.len().max(1) as f32;
            for (k, (_, parent, i)) in outer.into_iter().enumerate() {
                // Even spacing, in parent order, so each sits near the note that leads to it.
                let a = -std::f32::consts::FRAC_PI_2 + (k as f32 + 0.5) * std::f32::consts::TAU / m;
                nodes.push(Node {
                    i,
                    at: (0.5 + 0.44 * a.cos(), 0.5 + 0.44 * a.sin()),
                    ring: 2,
                    parent: Some(parent),
                });
            }
        }

        let pos: BTreeMap<usize, (f32, f32)> = nodes.iter().map(|n| (n.i, n.at)).collect();
        let edges: Vec<Edge> = nodes
            .iter()
            .filter_map(|n| Some((pos[&n.parent?], n.at, n.ring)))
            .collect();
        let line = theme.border;
        let strong = theme.muted_foreground.opacity(0.6);
        let wires = canvas(
            move |_, _, _| edges,
            move |bounds, edges, window, _| {
                let at =
                    |p: (f32, f32)| bounds.origin + point(bounds.size.width * p.0, bounds.size.height * p.1);
                for (a, b, ring) in edges {
                    let mut pb = PathBuilder::stroke(px(if ring == 1 { 1.5 } else { 1. }));
                    pb.move_to(at(a));
                    pb.line_to(at(b));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, if ring == 1 { strong } else { line });
                    }
                }
            },
        )
        .absolute()
        .size_full();

        let mut field = div().relative().flex_1().min_h_0().min_w_0().child(wires);
        for node in &nodes {
            let note = &v.notes[node.i];
            let colour = crate::editor::trait_colour(&first_trait(v, node.i));
            let size = match node.ring {
                0 => 16.,
                1 => 10.,
                _ => 7.,
            };
            let left_side = node.at.0 < 0.5 && node.ring > 0;
            let i = node.i;
            field = field.child(
                div()
                    .id(("node", i))
                    .absolute()
                    .left(relative(node.at.0))
                    .top(relative(node.at.1))
                    .child(
                        h_flex()
                            .absolute()
                            .top(px(-size / 2. - 4.))
                            .when(!left_side, |d| d.left(px(-size / 2.)))
                            .when(left_side, |d| d.right(px(-size / 2.)).flex_row_reverse())
                            .gap_1()
                            .items_center()
                            .cursor_pointer()
                            .child(
                                div()
                                    .size(px(size))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(colour)
                                    .when(node.ring == 0, |d| d.border_2().border_color(theme.foreground)),
                            )
                            .child(
                                div()
                                    .whitespace_nowrap()
                                    .text_size(px(match node.ring {
                                        0 => 15.,
                                        1 => 12.,
                                        _ => 10.,
                                    }))
                                    .when(node.ring == 0, |d| d.font_weight(FontWeight::BOLD))
                                    .text_color(if node.ring == 2 {
                                        theme.muted_foreground
                                    } else {
                                        theme.foreground
                                    })
                                    .px_1()
                                    .rounded_sm()
                                    .bg(theme.background.opacity(0.8))
                                    .child(note.stem.clone()),
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.lore.update(cx, |l, cx| l.open_note(i, cx));
                                }),
                            ),
                    ),
            );
        }

        // Legend: one chip per trait with its count; click to hide or show.
        let mut legend = v_flex().gap_0p5().p_2().w(px(170.)).flex_shrink_0();
        legend = legend.child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .pb_1()
                .child(format!("{} linked", self.adj[c].len())),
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
                    .child(
                        div()
                            .size(px(9.))
                            .rounded_full()
                            .bg(crate::editor::trait_colour(&t)),
                    )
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
        legend = legend.child(div().h(px(8.))).child(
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

        h_flex()
            .size_full()
            .items_start()
            .child(legend.h_full().border_r_1().border_color(theme.border))
            .child(div().size_full().p(px(60.)).child(field.size_full()))
    }
}
