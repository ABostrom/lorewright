//! The floating panels over the map: the editing toolbox and the key.

use std::collections::BTreeMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_build::map::Feature;

use super::{KINDS, MapView, Shape, kind_of};

impl MapView {
    /// The card by a clicked place: the note's name, what it is and its opening lines, with a way
    /// to the note itself (the note panel is often behind the map) and into the place's own map.
    pub(super) fn peek_card(
        &self,
        note: usize,
        inner: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme().clone();
        let (name, about, opening) = match self.host.vault(cx).and_then(|v| v.notes.get(note)) {
            Some(n) => {
                let text = lorewright_core::note::plain_links(&lorewright_core::note::opening(&n.body, None));
                (
                    n.stem.clone(),
                    n.components.join(", "),
                    lorewright_core::note::shorten(text.trim(), 260),
                )
            }
            None => return div().id("peek"),
        };
        v_flex()
            .id("peek")
            .absolute()
            .w(px(super::PEEK_W))
            .p_3()
            .gap_1()
            .rounded(theme.radius)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .border_1()
            .border_color(theme.primary)
            .shadow_lg()
            .cursor_default()
            // The card is not the map: pressing on it neither drags the map nor puts it away.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .gap_2()
                    .items_start()
                    .child(div().flex_1().font_semibold().child(name))
                    .child(
                        Button::new("peek-close")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .tooltip("Close (Esc)")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.peek = None;
                                cx.notify();
                            })),
                    ),
            )
            .when(!about.is_empty(), |d| {
                d.child(div().text_xs().text_color(theme.muted_foreground).child(about))
            })
            .child(div().text_sm().py_1().map(|d| {
                if opening.is_empty() {
                    d.italic()
                        .text_color(theme.muted_foreground)
                        .child("Nothing written yet.")
                } else {
                    d.child(opening)
                }
            }))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("peek-read")
                            .primary()
                            .small()
                            .label("Read note")
                            .tooltip("Bring the note to the front")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.peek = None;
                                this.host.show_note(note, cx);
                                cx.notify();
                            })),
                    )
                    .when_some(inner, |d, k| {
                        d.child(
                            Button::new("peek-map")
                                .outline()
                                .small()
                                .label("Open its map")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.peek = None;
                                    this.open_map(k, cx);
                                })),
                        )
                    }),
            )
    }

    /// The map-editing toolbox: undo and save, then what can be done to the open note's place.
    pub(super) fn toolbox(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = cx.theme().clone();
        let here = self.current_note(cx);
        let mut bar = v_flex()
            .id("toolbox")
            .absolute()
            .left(px(10.))
            .top(px(10.))
            .w(px(220.))
            .p_2()
            .gap_1()
            .rounded(theme.radius)
            .bg(theme.popover.opacity(0.94))
            .border_1()
            .border_color(theme.border)
            .text_xs()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .font_family(self.host.heading_font(cx))
                    .text_color(theme.muted_foreground)
                    .child("TOOLS"),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("map-undo")
                            .ghost()
                            .xsmall()
                            .label("Undo")
                            .disabled(self.undo.is_empty())
                            .on_click(cx.listener(|this, _, _, cx| this.undo_edit(cx))),
                    )
                    .child(
                        Button::new("map-redo")
                            .ghost()
                            .xsmall()
                            .label("Redo")
                            .disabled(self.redo.is_empty())
                            .on_click(cx.listener(|this, _, _, cx| this.redo_edit(cx))),
                    )
                    .child(
                        Button::new("map-save")
                            .xsmall()
                            .primary()
                            .label(if self.changed.is_empty() {
                                "Saved".to_string()
                            } else {
                                format!("Save ({})", self.changed.len())
                            })
                            .disabled(self.changed.is_empty())
                            .on_click(cx.listener(|this, _, _, cx| this.save_map(cx))),
                    ),
            );
        if let Some(name) = &self.filling {
            bar = bar
                        .child(div().text_xs().text_color(theme.primary).child(format!(
                            "Click inside the painted region that is {name}: the fill stops at the sea, borders and other colours"
                        )))
                        .child(
                            h_flex()
                                .gap_1()
                                .items_center()
                                .child(div().text_xs().child(format!("Spread {:.0}", self.spread)))
                                .child(
                                    Button::new("spread-less")
                                        .ghost()
                                        .xsmall()
                                        .label("−")
                                        .tooltip("Stop at smaller changes of colour")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.spread = (this.spread - 5.).max(5.);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("spread-more")
                                        .ghost()
                                        .xsmall()
                                        .label("+")
                                        .tooltip("Spread across bigger changes of colour (texture, stamps)")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.spread = (this.spread + 5.).min(120.);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("fill-stop")
                                        .ghost()
                                        .xsmall()
                                        .label("Cancel")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.filling = None;
                                            cx.notify();
                                        })),
                                ),
                        );
        } else if let Some(d) = &self.drawing {
            let hint = match d.shape {
                Shape::Point => format!("Click where {} goes", d.name),
                _ if d.branch => format!(
                    "Adding a branch to {}: start on the line to join it (clicks near it snap on), Enter or double-click to finish, Backspace to undo a corner, Esc to stop ({} so far)",
                    d.name,
                    d.pts.len()
                ),
                _ => format!(
                    "Drawing {} as {}: {}, Enter or double-click to finish, Backspace to undo a click, Esc to stop ({} so far)",
                    d.name,
                    d.shape.label(),
                    if self.follow {
                        "click along it on the map and the line follows the painting between clicks"
                    } else {
                        "click each corner"
                    },
                    d.pts.len()
                ),
            };
            if d.shape != Shape::Point {
                bar = bar.child(
                    Button::new("follow")
                        .xsmall()
                        .map(|b| if self.follow { b.primary() } else { b.outline() })
                        .label(if self.tracing {
                            "Following the map…"
                        } else {
                            "Follow the map"
                        })
                        .tooltip(
                            "Between clicks, the line follows the painted map (a river's channel, a road)",
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.follow = !this.follow;
                            cx.notify();
                        })),
                );
            }
            bar = bar.child(div().text_xs().text_color(theme.primary).child(hint));
        } else if let Some((name, traits, place)) = here {
            let shape = Shape::for_traits(&traits);
            match place {
                None => {
                    for (k, sh) in [Shape::Point, Shape::Line, Shape::Area].into_iter().enumerate() {
                        let n = name.clone();
                        bar = bar.child(
                            Button::new(("place-as", k))
                                .xsmall()
                                .map(|b| if sh == shape { b.primary() } else { b.ghost() })
                                .label(if k == 0 {
                                    format!("Place {name} as {}", sh.label())
                                } else {
                                    format!("as {}", sh.label())
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.start_drawing(n.clone(), sh, false, cx)
                                })),
                        );
                    }
                }
                Some(i) => {
                    let kind = self
                        .map
                        .as_ref()
                        .map(|m| match m.places[i].feature {
                            Feature::Point { .. } => Shape::Point,
                            Feature::Line { .. } => Shape::Line,
                            Feature::Area { .. } => Shape::Area,
                        })
                        .unwrap_or(shape);
                    let moved = self.map.as_ref().is_some_and(|m| {
                        matches!(
                            m.places[i].feature,
                            Feature::Line { label: Some(_), .. } | Feature::Area { label: Some(_), .. }
                        )
                    });
                    // What the picked corner allows: (is it an end of a line, how many branches).
                    let corner = self.picked.filter(|c| c.0 == i).and_then(|(_, part, k)| {
                        match &self.map.as_ref()?.places[i].feature {
                            Feature::Line { parts, .. } => {
                                let n = parts.get(part)?.len();
                                Some((part, k == 0 || k + 1 == n, parts.len()))
                            }
                            Feature::Area { parts, .. } => Some((part, false, parts.len())),
                            Feature::Point { .. } => None,
                        }
                    });
                    let n = name.clone();
                    bar = bar
                        .when_some(corner, |b, (part, end, branches)| {
                            let n = name.clone();
                            b.child(
                                Button::new("del-corner")
                                    .ghost()
                                    .xsmall()
                                    .label("Delete corner")
                                    .on_click(cx.listener(|this, _, _, cx| this.remove_corner(cx))),
                            )
                            .when(end, |b| {
                                b.child(
                                    Button::new("continue")
                                        .ghost()
                                        .xsmall()
                                        .label("Draw on from here")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.start_drawing(n.clone(), Shape::Line, true, cx)
                                        })),
                                )
                            })
                            .when(branches > 1, |b| {
                                b.child(
                                    Button::new("del-branch")
                                        .ghost()
                                        .xsmall()
                                        .label(if kind == Shape::Line {
                                            "Remove this branch"
                                        } else {
                                            "Remove this piece"
                                        })
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| this.remove_part(i, part, cx)),
                                        ),
                                )
                            })
                        })
                        .when(moved, |b| {
                            b.child(
                                Button::new("centre-label")
                                    .ghost()
                                    .xsmall()
                                    .label("Centre the name")
                                    .on_click(cx.listener(move |this, _, _, cx| this.centre_label(i, cx))),
                            )
                        })
                        .when(kind != Shape::Point, |b| {
                            let n = name.clone();
                            b.child(
                                Button::new("branch")
                                    .ghost()
                                    .xsmall()
                                    .label(if kind == Shape::Line {
                                        "Add a branch"
                                    } else {
                                        "Add another piece"
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.start_drawing(n.clone(), kind, true, cx)
                                    })),
                            )
                        })
                        .child(
                            Button::new("redraw")
                                .ghost()
                                .xsmall()
                                .label(format!("Redraw {name}"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.start_drawing(n.clone(), kind, false, cx)
                                })),
                        )
                        .child(
                            Button::new("unplace")
                                .ghost()
                                .xsmall()
                                .label("Take off the map")
                                .on_click(cx.listener(move |this, _, _, cx| this.remove_place(i, cx))),
                        );
                }
            }
        }
        // For the open note, whether or not it is placed yet: smart fill, and a map of its own.
        if self.drawing.is_none()
            && self.filling.is_none()
            && let Some((name, traits, _)) = self.current_note(cx)
        {
            let is_place = traits
                .iter()
                .any(|t| lorewright_build::PLACES.contains(&t.as_str()));
            if Shape::for_traits(&traits) == Shape::Area || is_place {
                let n = name.clone();
                bar = bar.child(
                            Button::new("fill")
                                .ghost()
                                .xsmall()
                                .label(format!("Fill {name} from a click"))
                                .tooltip("Smart region fill: click inside its painted region and the outline follows the painting")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.filling = Some(n.clone());
                                    this.picked = None;
                                    cx.notify();
                                })),
                        );
            }
            if is_place && self.atlas.of_place(&name).is_none() {
                let n = name.clone();
                bar = bar.child(
                            Button::new("add-map")
                                .ghost()
                                .xsmall()
                                .label(format!("Give {name} a map…"))
                                .tooltip("Pick a picture (a city plan, a district): it becomes this place's own map, under this one")
                                .on_click(cx.listener(move |this, _, _, cx| this.add_map(n.clone(), cx))),
                        );
            }
        }
        bar
    }

    /// The key: each kind's pin, how many there are, and a click to show or hide them.
    pub(super) fn legend(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = cx.theme().clone();
        let Some(m) = &self.map else {
            return div().id("legend");
        };
        // The key: each kind's pin, how many there are, and a click to show or hide them.
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for p in &m.places {
            *counts.entry(kind_of(p)).or_default() += 1;
        }
        v_flex()
            .id("legend")
            .absolute()
            .min_w(px(190.))
            .left(px(10.))
            .bottom(px(10.))
            .p_2()
            .gap_0p5()
            .rounded(theme.radius)
            .bg(theme.popover.opacity(0.92))
            .border_1()
            .border_color(theme.border)
            .text_xs()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .font_family(self.host.heading_font(cx))
                    .text_color(theme.muted_foreground)
                    .pb_1()
                    .child("KEY"),
            )
            .children(
                KINDS
                    .iter()
                    .filter(|(k, _)| counts.contains_key(k))
                    .enumerate()
                    .map(|(n, (k, label))| {
                        let k: &'static str = k;
                        let off = self.hidden.contains(k);
                        let traits = vec![k.to_string()];
                        let [r, g, b] = lorewright_build::render::colour(&traits);
                        let colour: Hsla = rgb((r as u32) << 16 | (g as u32) << 8 | b as u32).into();
                        let round = matches!(k, "settlement" | "landmark" | "other" | "unwritten");
                        h_flex()
                            .id(("key", n))
                            .gap_2()
                            .items_center()
                            .px_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .hover(|d| d.bg(theme.list_hover))
                            .when(off, |d| d.opacity(0.45))
                            .child(
                                div()
                                    .size(px(9.))
                                    .flex_shrink_0()
                                    .rounded(if round { px(9.) } else { px(1.) })
                                    .bg(colour)
                                    .border_1()
                                    .border_color(gpui_kit::black().opacity(0.7)),
                            )
                            .child(div().flex_1().child(*label))
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(counts.get(k).copied().unwrap_or(0).to_string()),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.hidden.remove(k) {
                                    this.hidden.insert(k);
                                }
                                cx.notify();
                            }))
                    }),
            )
    }
}
