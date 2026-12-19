//! The Lineage panel. It follows the current note: a person shows their family tree (each card
//! says what that person is to them), a house or faction shows its members by generation.
//!
//! - **Family tree:** generations top to bottom, partners side by side, a coloured edge per house
//!   so marriages across houses stand out, the dead dimmed. Up and Down set how far it reaches.
//!   Click a card to centre the tree on them; double-click opens their note.
//! - **Kin:** everyone they're related to, closest first, worked-out kin marked as such.
//! - **Tensions:** love and kinship across rivalries, for the whole vault.

use std::collections::BTreeMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::note::scalar;
use lorewright_core::vault::Vault;
use lorewright_plugin_ui::{HostRef, MadeView};

use crate::{Group, Kin, Tree, members, sides, tensions};

const CARD_W: f32 = 150.;
const CARD_H: f32 = 46.;
const GAP_X: f32 = 22.;
const GAP_Y: f32 = 56.;
const PAD: f32 = 20.;

/// A line to draw: from, to, and whether it joins partners.
type Seg = ((f32, f32), (f32, f32), bool);

pub fn make(host: HostRef, _: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| LineageView::new(host, cx)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Tree,
    Kin,
    Tensions,
}

pub struct LineageView {
    focus_handle: FocusHandle,
    host: HostRef,
    kin: Kin,
    /// The person or house the tree is about. Follows the current note until a card is clicked.
    focus: Option<usize>,
    up: u32,
    down: u32,
    tab: Tab,
    _subs: Vec<Subscription>,
}

impl LineageView {
    pub fn new(host: HostRef, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let watch = host.clone();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |ev, cx| {
                let watch = watch.clone();
                let _ = me.update(cx, |this, cx| {
                    if ev.vault_changed() {
                        this.kin = watch.vault(cx).map(Kin::of).unwrap_or_default();
                    }
                    if matches!(
                        ev,
                        lorewright_plugin_ui::HostEvent::NoteOpened
                            | lorewright_plugin_ui::HostEvent::VaultOpened
                    ) {
                        this.focus = watch.current(cx);
                    }
                    cx.notify()
                });
            }),
        )];
        let kin = host.vault(cx).map(Kin::of).unwrap_or_default();
        LineageView {
            focus_handle: cx.focus_handle(),
            focus: host.current(cx),
            host,
            kin,
            up: 2,
            down: 2,
            tab: Tab::Tree,
            _subs: subs,
        }
    }

    fn depth_buttons(&self, cx: &Context<Self>) -> Div {
        let mut row = h_flex().gap_0p5().items_center();
        for (label, up) in [("Up", true), ("Down", false)] {
            row = row.child(
                div()
                    .pl_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            );
            for n in 0..=3u32 {
                let on = if up { self.up == n } else { self.down == n };
                let b = Button::new(SharedString::from(format!("{label}-{n}")))
                    .xsmall()
                    .label(n.to_string())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if up {
                            this.up = n;
                        } else {
                            this.down = n;
                        }
                        cx.notify();
                    }));
                row = row.child(if on { b.primary() } else { b.ghost() });
            }
        }
        row
    }
}

/// A person is a note with the character trait, or with any family written on it.
fn is_person(v: &Vault, k: &Kin, i: usize) -> bool {
    v.notes[i].components.iter().any(|c| c == "character") || k.has_any(i)
}

fn is_group(v: &Vault, i: usize) -> bool {
    v.notes[i]
        .components
        .iter()
        .any(|c| matches!(c.as_str(), "house" | "faction" | "organisation"))
}

fn dead(v: &Vault, i: usize) -> bool {
    let s = v.notes[i]
        .field("living_status")
        .map(scalar)
        .unwrap_or("")
        .to_lowercase();
    matches!(s.as_str(), "deceased" | "dead")
}

/// The card's second line when it isn't a relation: age, else living status.
fn detail(v: &Vault, i: usize) -> String {
    let n = &v.notes[i];
    let age = n.field("age").map(scalar).unwrap_or("").trim().to_string();
    if !age.is_empty() {
        return format!("aged {age}");
    }
    if dead(v, i) { "dead".into() } else { String::new() }
}

impl Render for LineageView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let host = self.host.clone();
        let muted = |t: String| div().p_3().text_sm().text_color(theme.muted_foreground).child(t);
        let Some(v) = host.vault(cx) else {
            return muted("Open a vault to see its families.".into()).into_any_element();
        };
        if self.kin.parents.len() != v.notes.len() {
            self.kin = Kin::of(v);
        }
        let k = &self.kin;
        let focus = self.focus.filter(|&i| i < v.notes.len());

        let tab = |id: &'static str, label: &'static str, t: Tab, cur: Tab| {
            let b = Button::new(id).small().label(label);
            if t == cur { b.primary() } else { b.ghost() }
        };
        let cur = self.tab;
        let mut bar = h_flex()
            .gap_1()
            .p_1()
            .border_b_1()
            .border_color(theme.border)
            .child(
                tab("t-tree", "Family tree", Tab::Tree, cur).on_click(cx.listener(|t, _, _, cx| {
                    t.tab = Tab::Tree;
                    cx.notify()
                })),
            )
            .child(
                tab("t-kin", "Kin", Tab::Kin, cur).on_click(cx.listener(|t, _, _, cx| {
                    t.tab = Tab::Kin;
                    cx.notify()
                })),
            )
            .child(
                tab("t-ten", "Tensions", Tab::Tensions, cur).on_click(cx.listener(|t, _, _, cx| {
                    t.tab = Tab::Tensions;
                    cx.notify()
                })),
            );
        if cur == Tab::Tree && focus.is_some_and(|f| !is_group(v, f) && is_person(v, k, f)) {
            bar = bar.child(self.depth_buttons(cx));
        }
        if let Some(f) = focus {
            bar = bar.child(
                div()
                    .ml_auto()
                    .pr_2()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(v.notes[f].stem.clone()),
            );
        }

        let body: AnyElement = match cur {
            Tab::Tensions => {
                let list = tensions(v, k);
                if list.is_empty() {
                    muted("No tensions: no one is married to, or kin of, someone on a rival side. Tensions come from family fields and factions' rival_factions.".into())
                        .into_any_element()
                } else {
                    let mut col = v_flex().gap_2().p_3();
                    for (n, t) in list.into_iter().enumerate() {
                        let mut names = h_flex().gap_2().text_xs();
                        for (m, &p) in t.people.iter().chain(&t.factions).enumerate() {
                            names = names.child(
                                div()
                                    .id(("tn", n * 16 + m))
                                    .text_color(theme.primary)
                                    .cursor_pointer()
                                    .child(v.notes[p].stem.clone())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.focus = Some(p);
                                        this.tab = Tab::Tree;
                                        cx.notify()
                                    })),
                            );
                        }
                        col = col.child(
                            v_flex()
                                .gap_0p5()
                                .child(div().text_sm().child(t.why))
                                .child(names),
                        );
                    }
                    div()
                        .id("tensions")
                        .size_full()
                        .overflow_y_scroll()
                        .child(col)
                        .into_any_element()
                }
            }
            Tab::Kin => match focus.filter(|&f| is_person(v, k, f)) {
                None => muted("Open a person to see their kin.".into()).into_any_element(),
                Some(f) => {
                    let list = k.kin_of(v, f);
                    if list.is_empty() {
                        muted(format!(
                            "No kin recorded for {} yet. Kin comes from the parents, children, spouse, friends and rivals fields.",
                            v.notes[f].stem
                        ))
                        .into_any_element()
                    } else {
                        let mut col = v_flex().gap_0p5().p_3();
                        let mut last: Option<Group> = None;
                        for (n, e) in list.into_iter().enumerate() {
                            if last != Some(e.group) {
                                col = col.child(
                                    div()
                                        .pt_2()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(e.group.name().to_uppercase()),
                                );
                                last = Some(e.group);
                            }
                            let who = e.who;
                            col = col.child(
                                h_flex()
                                    .id(("kin", n))
                                    .gap_2()
                                    .text_sm()
                                    .cursor_pointer()
                                    .hover(|d| d.bg(theme.secondary_hover))
                                    .child(div().w(px(180.)).truncate().child(v.notes[who].stem.clone()))
                                    .child(div().text_color(theme.muted_foreground).child(e.words))
                                    .when(e.worked_out, |d| {
                                        d.child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground.opacity(0.7))
                                                .child("worked out"),
                                        )
                                    })
                                    .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                                        if ev.click_count() >= 2 {
                                            this.host.open_note(who, cx);
                                        } else {
                                            this.focus = Some(who);
                                        }
                                        cx.notify()
                                    })),
                            );
                        }
                        div()
                            .id("kin-list")
                            .size_full()
                            .overflow_y_scroll()
                            .child(col)
                            .into_any_element()
                    }
                }
            },
            Tab::Tree => match focus {
                None => muted("Open a person or a house to see the family.".into()).into_any_element(),
                Some(f) if is_group(v, f) => {
                    let m = members(v, f);
                    let (tree, loose) = k.house_tree(&m);
                    if m.is_empty() {
                        muted(format!(
                            "No one names {} as their house or allegiance yet.",
                            v.notes[f].stem
                        ))
                        .into_any_element()
                    } else {
                        self.draw(v, &tree, &loose, None, cx)
                    }
                }
                Some(f) if is_person(v, k, f) => {
                    let tree = k.tree(f, self.up, self.down);
                    if tree.rows.iter().map(Vec::len).sum::<usize>() <= 1 {
                        muted(format!(
                            "No family recorded for {} yet. Family comes from the parents, children and spouse fields.",
                            v.notes[f].stem
                        ))
                        .into_any_element()
                    } else {
                        self.draw(v, &tree, &[], Some(f), cx)
                    }
                }
                Some(f) => {
                    muted(format!("{} isn't a person or a house.", v.notes[f].stem)).into_any_element()
                }
            },
        };

        v_flex()
            .size_full()
            .track_focus(&self.focus_handle)
            .child(bar)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}

impl LineageView {
    /// Cards in rows, lines from parents to children and between partners.
    fn draw(
        &self,
        v: &Vault,
        tree: &Tree,
        loose: &[usize],
        focus: Option<usize>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let k = &self.kin;
        let widest = tree.rows.iter().map(Vec::len).max().unwrap_or(1) as f32;
        let width = PAD * 2. + widest * CARD_W + (widest - 1.).max(0.) * GAP_X;
        let mut at: BTreeMap<usize, (f32, f32)> = BTreeMap::new();
        for (r, row) in tree.rows.iter().enumerate() {
            let w = row.len() as f32 * CARD_W + (row.len() as f32 - 1.).max(0.) * GAP_X;
            let x0 = (width - w) / 2.;
            for (c, &i) in row.iter().enumerate() {
                at.insert(
                    i,
                    (
                        x0 + c as f32 * (CARD_W + GAP_X),
                        PAD + r as f32 * (CARD_H + GAP_Y),
                    ),
                );
            }
        }
        let height = if tree.rows.is_empty() {
            0.
        } else {
            PAD * 2. + tree.rows.len() as f32 * (CARD_H + GAP_Y) - GAP_Y
        };

        // Lines, in panel pixels: partners joined at mid-height, each family's line dropping from
        // between its parents to a bar above the children.
        let mut segs: Vec<Seg> = Vec::new();
        for &(a, b) in &tree.couples {
            let (pa, pb) = (at[&a], at[&b]);
            let (l, r) = if pa.0 < pb.0 { (pa, pb) } else { (pb, pa) };
            let y = l.1 + CARD_H / 2.;
            segs.push(((l.0 + CARD_W, y), (r.0, y), true));
        }
        for fam in &tree.families {
            let ps: Vec<(f32, f32)> = fam.parents.iter().filter_map(|p| at.get(p).copied()).collect();
            let cs: Vec<(f32, f32)> = fam.children.iter().filter_map(|c| at.get(c).copied()).collect();
            if ps.is_empty() || cs.is_empty() {
                continue;
            }
            let px_mid = ps.iter().map(|p| p.0 + CARD_W / 2.).sum::<f32>() / ps.len() as f32;
            let couple = ps.len() > 1 && ps.iter().all(|p| p.1 == ps[0].1);
            let from_y = if couple {
                ps[0].1 + CARD_H / 2.
            } else {
                ps[0].1 + CARD_H
            };
            let bar_y = cs[0].1 - GAP_Y / 2.;
            segs.push(((px_mid, from_y), (px_mid, bar_y), false));
            let xs: Vec<f32> = cs.iter().map(|c| c.0 + CARD_W / 2.).chain([px_mid]).collect();
            let (lo, hi) = xs
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
            segs.push(((lo, bar_y), (hi, bar_y), false));
            for c in &cs {
                segs.push(((c.0 + CARD_W / 2., bar_y), (c.0 + CARD_W / 2., c.1), false));
            }
        }
        let line = theme.muted_foreground.opacity(0.55);
        let wed = theme.primary.opacity(0.7);
        let wires = canvas(
            move |_, _, _| segs,
            move |bounds, segs, window, _| {
                let to = |p: (f32, f32)| bounds.origin + point(px(p.0), px(p.1));
                for (a, b, couple) in segs {
                    let mut pb = PathBuilder::stroke(px(if couple { 2. } else { 1.25 }));
                    pb.move_to(to(a));
                    pb.line_to(to(b));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, if couple { wed } else { line });
                    }
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .w(px(width))
        .h(px(height));

        let mut field = div().relative().w(px(width)).h(px(height)).child(wires);
        for (&i, &(x, y)) in &at {
            let n = &v.notes[i];
            let house = sides(v, i).into_iter().next();
            let edge = house
                .map(|h| self.host.trait_colour(&v.notes[h].stem))
                .unwrap_or(theme.border);
            let sub = match focus {
                Some(f) if f != i => k.relation(v, f, i).map(|r| r.words).unwrap_or_default(),
                _ => detail(v, i),
            };
            let is_focus = focus == Some(i);
            field = field.child(
                v_flex()
                    .id(("card", i))
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(CARD_W))
                    .h(px(CARD_H))
                    .px_2()
                    .justify_center()
                    .rounded_md()
                    .bg(theme.secondary)
                    .border_1()
                    .border_l_4()
                    .border_color(if is_focus { theme.primary } else { theme.border })
                    .when(house.is_some(), |d| d.border_l_4())
                    .when(dead(v, i), |d| d.opacity(0.55))
                    .cursor_pointer()
                    .hover(|d| d.bg(theme.secondary_hover))
                    .child(div().text_sm().truncate().child(n.stem.clone()))
                    .child(
                        div()
                            .text_xs()
                            .truncate()
                            .text_color(theme.muted_foreground)
                            .child(sub),
                    )
                    .child(
                        // The house colour down the left edge.
                        div()
                            .absolute()
                            .left(px(-4.))
                            .top_0()
                            .bottom_0()
                            .w(px(4.))
                            .rounded_l_md()
                            .bg(edge),
                    )
                    .tooltip({
                        let tip = house
                            .map(|h| format!("{} · {}", n.stem, v.notes[h].stem))
                            .unwrap_or_else(|| n.stem.clone());
                        move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                        }
                    })
                    .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                        if ev.click_count() >= 2 {
                            this.host.open_note(i, cx);
                        } else {
                            this.focus = Some(i);
                        }
                        cx.notify()
                    })),
            );
        }
        // Centred in the panel when it fits; scrolls when it doesn't.
        let mut col = v_flex()
            .min_w_full()
            .child(h_flex().min_w_full().justify_center().child(field));
        if !loose.is_empty() {
            let mut list = h_flex().flex_wrap().gap_2().px_5().pb_4();
            for &i in loose {
                list = list.child(
                    div()
                        .id(("loose", i))
                        .text_sm()
                        .text_color(theme.primary)
                        .cursor_pointer()
                        .child(v.notes[i].stem.clone())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.focus = Some(i);
                            cx.notify()
                        })),
                );
            }
            col = col
                .child(
                    div()
                        .px_5()
                        .pt_2()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(if tree.rows.is_empty() {
                            "MEMBERS (NO FAMILY RECORDED BETWEEN THEM YET)"
                        } else {
                            "NO FAMILY RECORDED IN THE HOUSE"
                        }),
                )
                .child(list);
        }
        div()
            .id("tree")
            .size_full()
            .overflow_scroll()
            .child(col)
            .into_any_element()
    }
}

impl EventEmitter<PanelEvent> for LineageView {}

impl Focusable for LineageView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for LineageView {
    fn panel_name(&self) -> &'static str {
        "LineageView"
    }
}

impl Panel for LineageView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Lineage"
    }
}
