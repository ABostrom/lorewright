//! Widgets to elements. The rules of layout, for panel authors, are in docs/Panels.md.

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::color_picker::ColorPicker;
use gpui_kit::component::input::{Escape, Input, MoveDown, MoveUp, Textarea};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::Select;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::text::TextView;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::vault::Target;
use lorewright_panel::{Drop, Event, Node, Value};
use lorewright_plugin_ui::{self as ui, dialog};

use crate::Carried;
use crate::control::{TextState, words};
use crate::hold::Held;
use crate::look::{GAP, colour, dress, icon, pixels};
use crate::rtl;
use crate::runner::{Ask, is_list};
use crate::view::{PanelView, canvas_of};
use crate::wikilinks;

/// Where a widget is being put.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    /// Among things side by side, rather than one under another.
    across: bool,
    /// The room below is as high as it is, so a list can fill it and scroll. Without it, inside
    /// something that itself scrolls, things are as tall as what is in them.
    room: bool,
    /// Which place in the tree this is: the same from tree to tree, for widgets without a key.
    at: u64,
}

impl Place {
    pub fn root() -> Self {
        Place {
            across: false,
            room: true,
            at: 1,
        }
    }

    /// The whole panel, in a note.
    pub fn inside_note() -> Self {
        Place {
            across: false,
            room: false,
            at: 1,
        }
    }

    pub fn inside_dialog() -> Self {
        Place {
            across: false,
            room: false,
            at: 2,
        }
    }

    /// Held at a point of a canvas.
    pub fn pinned(node: &Node) -> Self {
        // By what it says, since a pin may hold several.
        let words = node
            .walk()
            .filter_map(|n| n.props.text("text"))
            .chain([node.key.as_str()]);
        let at = words
            .flat_map(str::bytes)
            .fold(3, |at: u64, b| (at ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        Place {
            across: false,
            room: false,
            at,
        }
    }

    /// Row `ix` of a list, whose parts are side by side.
    pub fn row(ix: usize) -> Self {
        Place {
            across: true,
            room: false,
            at: (ix as u64).wrapping_add(3),
        }
    }

    /// Where child `i` goes.
    pub fn child(self, i: usize) -> Self {
        let at = (self.at ^ (i as u64 + 1))
            .wrapping_mul(0x0100_0000_01b3)
            .rotate_left(5);
        Place { at, ..self }
    }

    pub fn across(self, across: bool) -> Self {
        Place { across, ..self }
    }

    fn room(self, room: bool) -> Self {
        Place { room, ..self }
    }
}

/// Whether a widget takes all the height it can get, because it scrolls or because it holds
/// something that does.
fn fills(node: &Node) -> bool {
    if ["height", "max-height"]
        .iter()
        .any(|p| node.props.get(p).is_some())
    {
        return false;
    }
    match node.kind.as_str() {
        "canvas" => !fits(node),
        "scroll" | "list" | "table" | "split" => true,
        "row" | "column" | "stack" | "card" => node.children.iter().any(fills),
        "tabs" => true,
        _ => false,
    }
}

/// Whether something that could take all the height is only to be as tall as what is in it.
fn fits(node: &Node) -> bool {
    node.props.flag("fit")
}

/// A widget that isn't drawn where it stands in the tree.
fn elsewhere(node: &Node) -> bool {
    matches!(node.kind.as_str(), "dialog" | "context-menu" | "pin" | "layer")
}

impl PanelView {
    pub(crate) fn draw(
        &mut self,
        node: &Node,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if elsewhere(node) {
            return Empty.into_any_element();
        }
        if node.kind == "popover" {
            return self.draw_popover(node, place.across(false).room(false), window, cx);
        }
        let inside = match node.props.number("height").is_some() || (place.room && fills(node)) {
            true => place.room(true),
            // Only as tall as it is.
            false => place.room(false),
        };
        let el = self.widget(node, inside, window, cx);
        let el = self.frame(el, node, place, cx);
        match (node.props.text("hold"), self.controls.within.last()) {
            (Some("left"), Some(s)) => Held::left(el, s.clone()).into_any_element(),
            (Some("top"), Some(s)) => Held::top(el, s.clone()).into_any_element(),
            _ => el,
        }
    }

    /// The children of a node, in their places.
    pub(crate) fn draw_children(
        &mut self,
        node: &Node,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = Vec::with_capacity(node.children.len());
        for (i, c) in node.children.iter().enumerate().filter(|(_, c)| !elsewhere(c)) {
            out.push(self.draw(c, place.child(i), window, cx));
        }
        out
    }

    /// The box around a widget: its size and place among its neighbours, its colours, and what it
    /// answers whatever kind it is.
    fn frame(&mut self, el: Drawn, node: &Node, place: Place, cx: &mut Context<Self>) -> AnyElement {
        let host = self.env.host.clone();
        let id = match node.key.is_empty() {
            true => ElementId::NamedInteger("at".into(), place.at),
            false => ElementId::Name(node.key.clone().into()),
        };
        let mut d = match el {
            Drawn::Around(d) => d,
            Drawn::In(el) => div().flex().flex_col().min_w_0().child(el),
        };
        // Its share of the room.
        let sized = |p: &str| node.props.number(p).is_some();
        if fills(node) && place.room && fits(node) {
            d = d.min_h_0().flex_shrink(1.);
        } else if fills(node) && place.room {
            d = d.min_h_0();
            d = match place.across {
                true if sized("width") => d.h_full(),
                true => d.h_full().flex_1().min_w_0(),
                false => d.flex_1().w_full(),
            };
        } else if !place.across || rigid(node) {
            d = d.flex_shrink_0();
        }
        if let Some(g) = node.props.number("grow").filter(|g| *g > 0.) {
            d = d.flex_grow(g as f32).flex_basis(relative(0.));
            // Where the height is whatever is in it, there is no spare room to share out.
            d = match place.across {
                true => d.min_w_0().flex_shrink(1.),
                false if place.room => d.min_h_0().flex_shrink(1.),
                false => d.flex_basis(gpui_kit::auto()),
            };
        }
        d = dress(d, node, &host, cx);
        self.answers(d.id(id), node, cx).into_any_element()
    }

    /// Tips, clicks, menus, dragging and dropping, which any widget may have.
    pub(crate) fn answers(
        &mut self,
        mut d: Stateful<Div>,
        node: &Node,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = &node.props;
        if !node.key.is_empty() {
            // Where a test finds it.
            d = d.debug_selector(|| node.key.clone());
        }
        if let Some(tip) = p.text("tip").filter(|t| !t.is_empty()) {
            let tip = SharedString::from(tip.to_string());
            let (me, key) = (cx.entity().downgrade(), node.key.clone());
            // Read as it is shown: the panel may say something else by then, and while it shows.
            let now = move |cx: &App| {
                let view = me.upgrade().filter(|_| !key.is_empty())?;
                let node = view.read(cx).tree().walk().find(|n| n.key == key)?;
                node.props.text("tip").map(|t| SharedString::from(t.to_string()))
            };
            let now = std::rc::Rc::new(now);
            d = d.tooltip(move |window, cx| {
                let (tip, now) = (tip.clone(), now.clone());
                Tooltip::element(move |_, cx| {
                    let words = now(cx).unwrap_or_else(|| tip.clone());
                    div().debug_selector(|| format!("tip:{words}")).child(words)
                })
                .build(window, cx)
            });
        }
        if p.flag("clicks") && node.kind != "item" && node.kind != "button" {
            let key = node.key.clone();
            let middle = key.clone();
            d = d
                .cursor_pointer()
                .on_click(cx.listener(move |v, ev: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    v.clicked(&key, ev, cx);
                }))
                .on_aux_click(cx.listener(move |v, ev: &ClickEvent, _, cx| {
                    if ev.is_middle_click() {
                        v.clicked(&middle, ev, cx);
                    }
                }));
            // One with a ground of its own keeps it.
            if matches!(node.kind.as_str(), "row" | "column" | "card") && p.get("background").is_none() {
                let hover = cx.theme().list_hover;
                d = d.hover(move |s| s.bg(hover));
            }
        }
        let menu = node.children.iter().any(|c| c.kind == "context-menu");
        if menu && !is_list(node) && node.kind != "item" {
            let at = menu_owner(node);
            d = d.on_mouse_down(
                MouseButton::Right,
                cx.listener(move |v, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    v.open_context_menu(None, &at, ev.position, window, cx);
                }),
            );
        }
        if node.kind != "item"
            && let Some(what) = p.get("drag")
        {
            let items = match what {
                Value::Texts(t) => t.clone(),
                other => vec![words(Some(other))],
            };
            d = match node.kind.as_str() {
                "card" if !node.key.is_empty() => self.carry_card(d, node, Carried { items }, cx),
                _ => carry(d, Carried { items }),
            };
        }
        if p.get("accept").is_some() {
            d = self.accept(d, node, cx);
        }
        if self.over.beside.contains(&node.key) {
            let (key, me) = (node.key.clone(), cx.entity().downgrade());
            d = d.relative().child(canvas_of(move |b, cx| {
                let _ = me.update(cx, |v, cx| {
                    if v.controls.places.insert(key, b) != Some(b) {
                        cx.notify();
                    }
                });
            }));
        }
        d
    }

    /// Let a card be dragged: it follows the pointer as it looks, and leaves an empty place behind.
    fn carry_card(
        &mut self,
        d: Stateful<Div>,
        node: &Node,
        what: Carried,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (me, key) = (cx.entity().downgrade(), node.key.clone());
        let gone = cx.has_active_drag() && self.over.lifted.as_ref() == Some(&key);
        let theme = cx.theme();
        let place = div()
            .absolute()
            .inset_0()
            .rounded(theme.radius)
            .bg(theme.background)
            .child(div().size_full().rounded(theme.radius).bg(theme.drop_target));
        d.when(gone, |d| {
            d.relative()
                .border_dashed()
                .border_color(theme.primary)
                .child(place)
        })
        .on_drag(what, move |_, _, _, cx| {
            let lifted = me.update(cx, |v, cx| {
                v.over.lifted = Some(key.clone());
                cx.notify();
                v.tree().walk().find(|n| n.key == key).cloned()
            });
            let (node, me) = (lifted.ok().flatten(), me.clone());
            cx.new(|_| Lifted { node, me })
        })
    }

    /// Take what is dropped, of the kinds the widget lists.
    fn accept(&mut self, d: Stateful<Div>, node: &Node, cx: &mut Context<Self>) -> Stateful<Div> {
        let kinds: Arc<[String]> = match node.props.get("accept") {
            Some(Value::Text(t)) => [t.clone()].into(),
            _ => node.props.texts("accept").into(),
        };
        let files = kinds.iter().any(|k| k == "file");
        let key = node.key.clone();
        let (k, over) = (kinds.clone(), cx.theme().drop_target);
        // A box that fits its cards lights up for the empty room under it, which doesn't by itself.
        const ROUND: &str = "round-a-fitting-box";
        let round = |n: &Node| fits(n) && n.props.get("accept").is_some();
        let lit = !node.children.iter().any(round);
        let d = d.when(!lit, |d| d.group(ROUND)).when(round(node), |d| {
            d.group_drag_over::<Carried>(ROUND, move |s| s.bg(over))
        });
        let mut d = d
            .can_drop({
                let kinds = kinds.clone();
                move |what, _, _| match what.downcast_ref::<Carried>() {
                    Some(c) => !c.of_kinds(&kinds).is_empty(),
                    None => files && what.is::<ExternalPaths>(),
                }
            })
            .drag_over::<Carried>(move |s, c, _, _| match lit && !c.of_kinds(&k).is_empty() {
                false => s,
                true => s.bg(over),
            })
            .on_drop(cx.listener({
                let key = key.clone();
                move |v, c: &Carried, _, cx| {
                    cx.stop_propagation();
                    v.dropped(&key, c.of_kinds(&kinds), cx);
                }
            }));
        if files {
            d = d
                .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(over))
                .on_drop(cx.listener(move |v, paths: &ExternalPaths, _, cx| {
                    cx.stop_propagation();
                    let items = paths.paths().iter();
                    v.dropped(&key, items.map(|p| format!("file:{}", p.display())).collect(), cx);
                }));
        }
        d
    }

    fn dropped(&mut self, key: &str, items: Vec<String>, cx: &mut Context<Self>) {
        if !items.is_empty() {
            let key = key.to_string();
            self.send(Event::Dropped(Drop::on(key, items)), cx);
        }
    }

    // ---- One widget ----

    fn widget(&mut self, node: &Node, at: Place, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        let p = &node.props;
        let theme = cx.theme().clone();
        let text = |name: &str| SharedString::from(p.text(name).unwrap_or_default().to_string());
        let down = at.across(false);
        match node.kind.as_str() {
            "row" => {
                let stacked = pixels(node, "stack-under").is_some_and(|w| {
                    // Not drawn yet: the panel's own width is the best guess.
                    let now = self.controls.widths.get(&at.at).copied();
                    now.unwrap_or(self.bounds.size.width) < w
                });
                let me = cx.entity().downgrade();
                let mut d = div().flex().gap(px(GAP)).min_w_0();
                if stacked {
                    d = d.flex_col();
                    for (i, c) in node.children.iter().enumerate().filter(|(_, c)| !elsewhere(c)) {
                        d = d.child(self.draw_stacked(c, down.child(i), window, cx));
                    }
                } else {
                    d = d.items_center();
                    d = if p.flag("wrap") {
                        d.flex_wrap().content_start()
                    } else {
                        d
                    };
                    d = d.children(self.draw_children(node, at.across(true), window, cx));
                }
                if let Some(under) = pixels(node, "stack-under") {
                    let here = at.at;
                    d = d.relative().child(canvas_of(move |b, cx| {
                        let _ = me.update(cx, |v, cx| {
                            let was = v.controls.widths.insert(here, b.size.width);
                            let was = was.unwrap_or(v.bounds.size.width);
                            if (was < under) != (b.size.width < under) {
                                cx.notify();
                            }
                        });
                    }));
                }
                Drawn::Around(d)
            }
            "column" => Drawn::Around(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .min_w_0()
                    .children(self.draw_children(node, down, window, cx)),
            ),
            "card" => Drawn::Around(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .p(px(10.))
                    .min_w_0()
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.group_box)
                    .children(self.draw_children(node, down, window, cx)),
            ),
            "scroll" => self.draw_scroll(node, at, window, cx),
            "stack" => {
                let mut d = div().relative().flex().flex_col().min_w_0();
                for (i, c) in node.children.iter().enumerate().filter(|(_, c)| !elsewhere(c)) {
                    let pinned = c.props.text("at");
                    let el = self.draw(c, down.child(i), window, cx);
                    d = match pinned {
                        // It covers what it lies on: a drag or the wheel over it stays with it.
                        Some(corner) => {
                            let cover = div()
                                .occlude()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .max_w_full()
                                .max_h_full();
                            d.child(pin(corner).child(cover.child(el)))
                        }
                        // The first one gives the stack its size, and the others lie over it.
                        None if i == 0 => d.child(el),
                        None => d.child(div().absolute().inset_0().flex().flex_col().child(el)),
                    };
                }
                Drawn::Around(d)
            }
            "split" => self.draw_split(node, at, window, cx),
            "group" => {
                let start = p.flag("folded");
                let folded = *self.controls.folded.get(&node.key).unwrap_or(&start);
                let key = node.key.clone();
                let arrow = if folded { "chevron-right" } else { "chevron-down" };
                let head = h_flex()
                    .id("head")
                    .gap_1()
                    .py(px(2.))
                    .cursor_pointer()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(icon(arrow).size(px(14.)).text_color(theme.muted_foreground))
                    .child(div().min_w_0().truncate().child(text("title")))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.controls.folded.insert(key.clone(), !folded);
                        cx.notify();
                    }));
                let mut d = div().flex().flex_col().gap(px(GAP)).min_w_0().child(head);
                if !folded {
                    d = d.children(self.draw_children(node, down, window, cx));
                }
                Drawn::Around(d)
            }
            "divider" => Drawn::of(match p.text("axis") {
                Some("y") => div().w(px(1.)).h_full().min_h(px(16.)).bg(theme.border),
                _ => div().h(px(1.)).w_full().my(px(2.)).bg(theme.border),
            }),
            "space" => Drawn::Around(div()),
            "text" => self.draw_text(node, text("text"), window, cx),
            "markdown" => self.draw_markdown(node, at, window, cx),
            "note" => self.draw_note_link(node, at, cx),
            "url" => {
                let url = text("url");
                let shown = if p.text("text").is_some() {
                    text("text")
                } else {
                    url.clone()
                };
                Drawn::of(
                    div()
                        .id("url")
                        .text_sm()
                        .text_color(theme.link)
                        .cursor_pointer()
                        .hover(|s| s.underline())
                        .child(shown)
                        .on_click(move |_, window, cx| crate::ask::open_url(&url, window, cx)),
                )
            }
            "icon" => Drawn::of(
                icon(p.text("name").unwrap_or_default())
                    .size(pixels(node, "size").unwrap_or(px(16.)))
                    .flex_shrink_0(),
            ),
            "badge" => {
                let hue = p.text("colour").and_then(|c| colour(c, &self.env.host, cx));
                let tag = match hue {
                    Some(c) => Tag::custom(c.opacity(0.15), c, c.opacity(0.4)),
                    None => Tag::secondary(),
                };
                Drawn::of(tag.small().rounded_full().child(text("text")))
            }
            "callout" => {
                let (c, i) = match p.text("level") {
                    Some("success") => (theme.success, "circle-check"),
                    Some("warning") => (theme.warning, "triangle-alert"),
                    Some("danger") => (theme.danger, "circle-alert"),
                    _ => (theme.info, "info"),
                };
                let d = div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .px(px(10.))
                    .py(px(8.))
                    .min_w_0()
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(c.opacity(0.4))
                    .bg(c.opacity(0.08))
                    .text_sm()
                    .when(p.text("title").is_some(), |d| {
                        d.child(
                            h_flex()
                                .gap_2()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(icon(i).size(px(14.)).text_color(c).flex_shrink_0())
                                .child(div().min_w_0().child(text("title"))),
                        )
                    })
                    .children(self.draw_children(node, down, window, cx));
                Drawn::Around(d)
            }
            "image" => {
                let blob = p.text("blob");
                let name = blob.or(p.text("path")).unwrap_or_default().to_string();
                let fit = match p.text("fit") {
                    Some("cover") => ObjectFit::Cover,
                    Some("none") => ObjectFit::None,
                    _ => ObjectFit::Contain,
                };
                let sized = p.number("height").is_some();
                let shown = self.picture(&name, blob.is_some(), cx);
                // One on its way says nothing yet.
                let coming = blob.is_some() || self.pictures.values().any(Option::is_none);
                Drawn::In(match shown {
                    Some(source) => img(source)
                        .object_fit(fit)
                        // Not both: a greatest width is a greatest height too, by the picture's shape.
                        .map(|i| if sized { i.size_full() } else { i.max_w_full() })
                        .into_any_element(),
                    None => div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(if coming { "" } else { "No such picture" })
                        .into_any_element(),
                })
            }
            "progress" => {
                let bar = Progress::new("progress");
                Drawn::of(match p.number("part") {
                    Some(part) => bar.value((part.clamp(0., 1.) * 100.) as f32),
                    None => bar.loading(true),
                })
            }
            "button" => Drawn::of(self.draw_button(node, at, cx)),
            "pick-note" => {
                let key = node.key.clone();
                let traits = p.texts("traits").to_vec();
                let title = p.text("title").unwrap_or("Choose a note").to_string();
                let me = cx.entity().downgrade();
                let host = self.env.host.clone();
                Drawn::of(self.styled_button(node, at, cx).on_click(move |_, window, cx| {
                    let (me, key) = (me.clone(), key.clone());
                    let picked = move |path: String, _: &mut Window, cx: &mut App| {
                        let _ = me.update(cx, |v, cx| v.changed(&key, path.into(), true, cx));
                    };
                    let picked = std::rc::Rc::new(picked);
                    dialog::pick_note_path(host.clone(), &title, traits.clone(), picked, window, cx);
                }))
            }
            "switch" | "checkbox" => {
                let on = matches!(self.controls.value(node, "on"), Some(Value::Flag(true)));
                let (key, label, off) = (node.key.clone(), text("text"), p.flag("disabled"));
                let stops = !p.flag("no-tab");
                let set = cx.listener(move |v, on: &bool, _, cx| {
                    v.changed(&key, (*on).into(), true, cx);
                });
                Drawn::In(if node.kind == "switch" {
                    let s = Switch::new("on").small().checked(on).disabled(off).on_click(set);
                    let s = s.tab_stop(stops);
                    let s = if label.is_empty() { s } else { s.label(label) };
                    s.into_any_element()
                } else {
                    let c = Checkbox::new("on")
                        .small()
                        .checked(on)
                        .disabled(off)
                        .tab_stop(stops)
                        .on_click(set);
                    let c = if label.is_empty() { c } else { c.label(label) };
                    c.into_any_element()
                })
            }
            "choice" => self.draw_choice(node, cx),
            "select" => {
                let Some(s) = self.controls.selects.get(&node.key) else {
                    return Drawn::of(Empty);
                };
                // The menu is as wide as the box, or as its longest line if that is wider.
                let menu: Length = match s.widest > s.width {
                    true => s.widest.min(px(MENU)).max(s.width).into(),
                    false => Length::Auto,
                };
                let select = Select::new(&s.state).menu_width(menu);
                let small = p.flag("small");
                let select = if small { select.xsmall() } else { select.small() }
                    .placeholder(text("placeholder"))
                    .disabled(p.flag("disabled"));
                // In a row it is as wide as its words, up to the width of a box.
                let d = match at.across && !says_width(node) {
                    true => div().min_w(px(40.)).max_w(px(FIELD)),
                    false => self.field(node, at),
                };
                let (key, me) = (node.key.clone(), cx.entity().downgrade());
                let measure = canvas_of(move |b, cx| {
                    let _ = me.update(cx, |v, cx| {
                        if let Some(s) = v.controls.selects.get_mut(&key)
                            && std::mem::replace(&mut s.width, b.size.width) != b.size.width
                        {
                            cx.notify();
                        }
                    });
                });
                Drawn::Around(d.relative().child(measure).child(select))
            }
            "input" => self.draw_input(node, at, window, cx),
            "slider" => {
                let Some((s, _)) = self.controls.sliders.get(&node.key) else {
                    return Drawn::of(Empty);
                };
                let slider = Slider::new(s).disabled(p.flag("disabled"));
                Drawn::Around(self.field(node, at).py_1().child(slider))
            }
            "colour" => {
                let Some((s, _)) = self.controls.colours.get(&node.key) else {
                    return Drawn::of(Empty);
                };
                if !p.flag("disabled") {
                    return Drawn::of(ColorPicker::new(s).small());
                }
                let c = s.read(cx).value().unwrap_or(theme.muted);
                Drawn::of(div().size(px(20.)).rounded(theme.radius).bg(c).opacity(0.5))
            }
            "menu" => Drawn::of(self.draw_menu_button(node, at, cx)),
            "tabs" => self.draw_tabs(node, at, window, cx),
            "list" | "table" => self.draw_list(node, at.room, window, cx),
            "canvas" => {
                let tall = at.room;
                if fits(node) {
                    return Drawn::Around(self.draw_fitted(node));
                }
                let Some(c) = self.canvases.get(&node.key) else {
                    return Drawn::of(Empty);
                };
                let d = div().relative().w_full().overflow_hidden().child(c.clone());
                Drawn::Around(if tall { d } else { d.h(px(240.)) })
            }
            other => {
                // A widget from a later version. What is in it may still be known.
                log::debug!("there is no widget '{other}'");
                Drawn::Around(
                    div()
                        .flex()
                        .flex_col()
                        .children(self.draw_children(node, down, window, cx)),
                )
            }
        }
    }

    /// A canvas as tall as what it shows.
    fn draw_fitted(&self, node: &Node) -> Div {
        let n = |p: &str| node.props.number(p).unwrap_or_default();
        let (w, h) = ((n("x1") - n("x0")).max(1.), (n("y1") - n("y0")).max(1.));
        let most = w * node.props.number("max-scale").unwrap_or(1.);
        let sheet = crate::drawings::sheet(w, h, most).children(self.canvases.get(&node.key).cloned());
        let row = div()
            .id("sideways")
            .w_full()
            .flex()
            .overflow_x_scroll()
            .child(sheet);
        div().w_full().child(row)
    }

    /// A child of a row that has been stacked: at full width, whatever its own.
    fn draw_stacked(
        &mut self,
        node: &Node,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if node.props.get("width").is_none() && node.props.get("grow").is_none() {
            return self.draw(node, place, window, cx);
        }
        let mut wide = node.clone();
        wide.props = (node.props.clone().into_iter())
            .filter(|(p, _)| !matches!(p.as_str(), "width" | "max-width" | "grow"))
            .collect();
        self.draw(&wide, place, window, cx)
    }

    fn draw_scroll(&mut self, node: &Node, at: Place, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        let axis = node.props.text("axis").unwrap_or("y");
        let handle = self.controls.scrolls.entry(node.key.clone()).or_default().clone();
        self.controls.within.push(handle.clone());
        // One that only scrolls sideways has a height for what is in it to fill.
        let room = at.across(false).room(axis == "x" && at.room);
        let children = self.draw_children(node, room, window, cx);
        self.controls.within.pop();
        let mut inner = div()
            .id("scroll")
            .track_scroll(&handle)
            .w_full()
            .map(|d| if fits(node) { d.min_h_0() } else { d.h_full() })
            .flex()
            .flex_col()
            .gap(pixels(node, "gap").unwrap_or(px(GAP)))
            .children(children);
        inner = match axis {
            "x" => inner.overflow_x_scroll().restrict_scroll_to_axis(),
            "both" => inner.overflow_scroll(),
            _ => inner.overflow_y_scroll().restrict_scroll_to_axis(),
        };
        let d = div().relative().flex().flex_col().overflow_hidden().child(inner);
        Drawn::Around(match axis {
            "x" => d.horizontal_scrollbar(&handle),
            "both" => d.scrollbar(&handle, gpui_kit::component::scroll::ScrollbarAxis::Both),
            _ => d.vertical_scrollbar(&handle),
        })
    }

    fn draw_split(&mut self, node: &Node, at: Place, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        let state = self.controls.splits.entry(node.key.clone());
        let state = state
            .or_insert_with(|| cx.new(|_| ResizableState::default()))
            .clone();
        let across = node.props.text("axis") != Some("y");
        let group = match across {
            true => h_resizable("split"),
            false => v_resizable("split"),
        };
        let mut group = group.with_state(&state);
        let size = pixels(node, "size");
        for (i, c) in node.children.iter().enumerate().take(2) {
            let el = self.draw(c, at.across(false).room(true).child(i), window, cx);
            let side = resizable_panel().size_range(px(60.)..Pixels::MAX);
            let side = match size.filter(|_| i == 0) {
                Some(s) => side.size(s),
                None => side,
            };
            let inner = div().size_full().min_w_0().min_h_0().flex().flex_col().child(el);
            group = group.child(side.child(inner));
        }
        let d = div().flex().flex_col().min_w_0().child(group);
        Drawn::Around(if at.room { d } else { d.h(px(240.)) })
    }

    /// The width a panel's words have, for text whose rows are made here. A panel that changes size is
    /// drawn again.
    fn room(&self) -> f32 {
        (f32::from(self.bounds.size.width) - 40.).max(100.)
    }

    fn draw_text(
        &mut self,
        node: &Node,
        mut text: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Drawn {
        let p = &node.props;
        // A single row that is too long ends in dots instead.
        if rtl::any(&text) && p.number("lines").is_none_or(|n| n > 1.) {
            text = rtl::plain_rows(&text, self.room(), &rtl::measure(window, cx)).into();
        }
        let mut d = style_text(div().min_w_0(), p.text("style"), &self.env.host, cx);
        d = clamp(d, node);
        d = if p.flag("italic") { d.italic() } else { d };
        d = if p.flag("strike") { d.line_through() } else { d };
        Drawn::Around(if p.flag("select") {
            d.child(gpui_kit::base::SelectableText::new("text", text))
        } else {
            d.child(text)
        })
    }

    fn draw_markdown(
        &mut self,
        node: &Node,
        at: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Drawn {
        let source = node.props.text("text").unwrap_or_default();
        let Some(vault) = self.world.as_ref().map(|w| w.vault.clone()) else {
            return Drawn::of(Empty);
        };
        let file = |target: &str| vault.attachment(target).map(|p| p.to_string_lossy().into_owned());
        let note = |name: &str| match vault.resolve(name) {
            Some(Target::Note(i)) => Some((vault.notes[i].stem.clone(), vault.notes[i].body.clone())),
            _ => None,
        };
        let folds = self.folds.get(&at.at).cloned().unwrap_or_default();
        let exists = |name: &str| vault.resolve(name).is_some();
        let shown = wikilinks::shown(source, &folds, &file, &note, &exists);
        let me = cx.entity().downgrade();
        let turn: crate::callouts::Turn = {
            let me = me.clone();
            Arc::new(move |key, _, cx| {
                let _ = me.update(cx, |v, cx| {
                    v.folds.entry(at.at).or_default().turn(key);
                    cx.notify();
                });
            })
        };
        let root = vault.root.clone();
        let fold = turn.clone();
        let open: crate::callouts::Open = {
            let me = me.clone();
            Arc::new(move |url, tab, window, cx| match wikilinks::target_of(url) {
                Some(target) => {
                    let _ = me.update(cx, |v, cx| v.follow(&target, "", tab, window, cx));
                }
                None => crate::ask::open_url(url, window, cx),
            })
        };
        let follow = open.clone();
        // The text's links and pictures, which a callout's title has too.
        let links = move |view: TextView| {
            let (root, fold, follow) = (root.clone(), fold.clone(), follow.clone());
            view.image_source(move |uri| {
                // Only the vault's own. A picture from the web would say who is reading.
                let path = wikilinks::image_path(uri.as_ref());
                let ours = path.and_then(|p| crate::ask::inside(&root, &p.to_string_lossy()));
                ImageSource::from(ours.unwrap_or_default())
            })
            .on_link_click(move |url, ev, window, cx| {
                cx.stop_propagation();
                if let Some(key) = wikilinks::fold_of(url) {
                    return fold(&key, window, cx);
                }
                follow(url, ev.modifiers().secondary(cx), window, cx);
            })
        };
        let text = crate::safe::no_html(&shown.text);
        let text = rtl::rows(&text, self.room(), &rtl::measure(window, cx));
        let view = links(TextView::markdown(("markdown", at.at), text).selectable(true));
        let mut callouts = shown.callouts;
        for c in &mut callouts {
            c.title = crate::safe::no_html(&c.title).into_owned();
        }
        let how = crate::callouts::Dress {
            title: Arc::new(links),
            turn,
            open,
            other: cx.theme().link,
            live: Arc::default(),
        };
        let view = crate::callouts::dress(view, &callouts, how);
        Drawn::of(div().text_sm().min_w_0().child(view))
    }

    fn draw_note_link(&mut self, node: &Node, at: Place, cx: &mut Context<Self>) -> Drawn {
        let p = &node.props;
        let target = p.text("note").unwrap_or_default().to_string();
        let name = crate::ask::named(&target).to_string();
        let shown = p.text("text").unwrap_or(&name).to_string();
        let written = self.note_at(&target, cx).is_some();
        let make = p.text("make").unwrap_or_default().to_string();
        let (aux, aux_make) = (target.clone(), make.clone());
        let mut d = style_text(div().min_w_0(), p.text("style"), &self.env.host, cx);
        d = clamp(d, node);
        d = d.when(p.flag("strong"), |d| d.font_weight(FontWeight::SEMIBOLD));
        d = d.when(p.flag("strike"), |d| d.line_through());
        d = d.when(!written, |d| d.italic());
        let own = p.text("colour").is_some();
        let link = d
            .id(("note", at.at))
            .when(!own, |d| d.text_color(cx.theme().link))
            .cursor_pointer()
            .hover(|s| s.underline())
            .child(shown)
            .on_click(cx.listener(move |v, ev: &ClickEvent, window, cx| {
                cx.stop_propagation();
                v.follow(&target, &make, ev.modifiers().secondary(cx), window, cx);
            }))
            .on_aux_click(cx.listener(move |v, ev: &ClickEvent, window, cx| {
                if ev.is_middle_click() {
                    cx.stop_propagation();
                    v.follow(&aux, &aux_make, true, window, cx);
                }
            }));
        Drawn::In(link.into_any_element())
    }

    /// Open a note, or offer to make one that isn't written yet.
    fn follow(&mut self, target: &str, make: &str, tab: bool, window: &mut Window, cx: &mut Context<Self>) {
        let host = self.env.host.clone();
        match self.note_at(target, cx) {
            Some(i) if tab => host.open_in_tab(i, cx),
            Some(i) => host.show_note(i, cx),
            None => {
                let name = crate::ask::named(target.split('#').next().unwrap_or(target).trim());
                let typed = match make {
                    "" => name.to_string(),
                    t => format!("{t}: {name}"),
                };
                host.ask(ui::Ask::NewNamed(typed), window, cx);
            }
        }
    }

    /// A picture of the vault's or the panel's own; asked for, when it is the panel's and new.
    pub(crate) fn picture(&mut self, name: &str, blob: bool, cx: &mut Context<Self>) -> Option<ImageSource> {
        if blob {
            if let Some(known) = self.blobs.get(name) {
                return known.clone().map(ImageSource::from);
            }
            self.blobs.insert(name.into(), None);
            self.ask(Ask::Blob(name.into()), cx);
            return None;
        }
        let vault = &self.world.as_ref()?.vault;
        let there = crate::ask::inside(&vault.root, name).filter(|p| p.is_file());
        let path = match there {
            Some(path) => path,
            None => vault.attachment(name)?.to_path_buf(),
        };
        self.on_disk(path, cx)
    }

    /// A picture file, or the smaller copy that is drawn for one too large.
    fn on_disk(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Option<ImageSource> {
        if let Some(known) = self.pictures.get(&path) {
            return known.clone().map(ImageSource::from);
        }
        if !lorewright_pictures::too_large(&path) {
            self.pictures
                .insert(path.clone(), Some(Arc::from(path.as_path())));
            return Some(ImageSource::from(path));
        }
        self.pictures.insert(path.clone(), None);
        let from = path.clone();
        let small = cx
            .background_executor()
            .spawn(async move { lorewright_pictures::for_screen(&from) });
        cx.spawn(async move |this, cx| {
            let drawn = small.await.map(|(small, _)| small).unwrap_or_else(|why| {
                log::warn!("no smaller copy of a picture: {why}");
                path.clone()
            });
            let _ = this.update(cx, |v, cx| {
                v.pictures.insert(path, Some(drawn.into()));
                v.redraw_canvases(cx);
                cx.notify();
            });
        })
        .detach();
        None
    }

    // ---- Controls ----

    /// A button by its props, without what it does.
    pub(crate) fn styled_button(&mut self, node: &Node, at: Place, cx: &mut Context<Self>) -> Button {
        let p = &node.props;
        let text = p.text("text").unwrap_or_default().to_string();
        let handle = self.controls.handle(&node.key, cx);
        let wide = p.get("width").is_some() || p.get("grow").is_some() || p.get("min-width").is_some();
        let mut b = Button::new(("button", at.at)).track_focus(&handle);
        b = if p.flag("small") { b.xsmall() } else { b.small() };
        b = match p.text("style") {
            Some("primary") => b.primary(),
            Some("ghost") => b.ghost(),
            Some("danger") => b.danger(),
            // Its colour says what it is, as a `note` link's does.
            Some("link") => b.link().text_decoration_0(),
            _ => b,
        };
        if let Some(i) = p.text("icon").filter(|i| !i.is_empty()) {
            b = b.icon(icon(i));
        }
        if !text.is_empty() {
            b = b.label(text);
        } else if let Some(tip) = p.text("tip") {
            b = b.accessibility_label(tip.to_string());
        }
        let hue = p.text("colour").and_then(|c| colour(c, &self.env.host, cx));
        b.when_some(hue, |b, c| b.text_color(c))
            .selected(p.flag("selected"))
            .disabled(p.flag("disabled"))
            .tab_stop(!p.flag("no-tab"))
            .when(wide, |b| b.w_full())
    }

    fn draw_button(&mut self, node: &Node, at: Place, cx: &mut Context<Self>) -> Button {
        let key = node.key.clone();
        let b = self.styled_button(node, at, cx);
        let b = match node.props.text("keys") {
            // The key itself is the panel's to answer; the button only says it.
            Some(keys) => b.child(div().ml_1().text_xs().opacity(0.6).child(crate::keys::said(keys))),
            None => b,
        };
        b.on_click(cx.listener(move |v, ev: &ClickEvent, _, cx| {
            cx.stop_propagation();
            v.clicked(&key, ev, cx);
        }))
    }

    fn draw_choice(&mut self, node: &Node, cx: &mut Context<Self>) -> Drawn {
        let p = &node.props;
        let now = words(self.controls.value(node, "value").as_ref());
        let options: Vec<&Node> = node.children.iter().filter(|c| c.kind == "option").collect();
        let values: Vec<String> = options.iter().map(|o| words(o.props.get("value"))).collect();
        let key = node.key.clone();
        let mut bar = TabBar::new("choice").segmented();
        bar = if p.flag("small") {
            bar.xsmall()
        } else {
            bar.small()
        };
        if let Some(i) = values.iter().position(|v| *v == now) {
            bar = bar.selected_index(i);
        }
        for o in options {
            let label = o.props.text("text").unwrap_or_default().to_string();
            let mut tab = Tab::new().disabled(p.flag("disabled") || o.props.flag("disabled"));
            if let Some(i) = o.props.text("icon") {
                tab = tab.icon(icon(i));
            }
            if !label.is_empty() {
                tab = tab.label(label);
            } else if let Some(about) = o.props.text("about") {
                tab = tab.aria_label(about.to_string());
            }
            bar = bar.child(tab);
        }
        let bar = bar.on_click(cx.listener(move |v, i: &usize, _, cx| {
            if let Some(value) = values.get(*i).filter(|v| **v != now) {
                v.changed(&key, value.clone().into(), true, cx);
            }
        }));
        Drawn::of(h_flex().child(bar))
    }

    fn draw_tabs(&mut self, node: &Node, at: Place, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        let now = words(self.controls.value(node, "value").as_ref());
        let tabs: Vec<&Node> = node.children.iter().filter(|c| c.kind == "tab").collect();
        let values: Vec<String> = tabs.iter().map(|t| words(t.props.get("value"))).collect();
        let on = values.iter().position(|v| *v == now);
        let key = node.key.clone();
        let mut bar = TabBar::new("tabs").underline().small().px_3();
        if let Some(i) = on {
            bar = bar.selected_index(i);
        }
        for (t, value) in tabs.iter().zip(&values) {
            let mut tab = Tab::new()
                .label(t.props.text("text").unwrap_or_default().to_string())
                .debug_selector(|| format!("{}:{value}", node.key));
            if let Some(i) = t.props.text("icon") {
                tab = tab.prefix(icon(i).size(px(14.)));
            }
            bar = bar.child(tab);
        }
        let bar = bar.on_click(cx.listener(move |v, i: &usize, _, cx| {
            if let Some(value) = values.get(*i).filter(|v| **v != now) {
                v.changed(&key, value.clone().into(), true, cx);
            }
        }));
        let mut d = div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .min_w_0()
            .child(div().flex_shrink_0().child(bar));
        // A panel may fill only the tab that is open. Until it answers with the new one filled, the
        // old one stays, so that a click never blanks the panel.
        let shown = on.and_then(|i| tabs.get(i));
        let filled = shown.filter(|t| !t.children.is_empty()).or_else(|| {
            let was = words(node.props.get("value"));
            tabs.iter().find(|t| words(t.props.get("value")) == was)
        });
        if let Some(tab) = filled {
            d = d.children(self.draw_children(tab, at.across(false), window, cx));
        }
        Drawn::Around(d)
    }

    /// The room a box or drop-down takes when it doesn't say: a row's share, or a column's width.
    fn field(&self, node: &Node, at: Place) -> Div {
        let d = div().flex().flex_col().justify_center().min_w(px(40.));
        match at.across && !says_width(node) {
            true => d.w(px(FIELD)).flex_shrink(1.),
            false => d,
        }
    }

    fn draw_input(&mut self, node: &Node, at: Place, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        let p = &node.props;
        let theme = cx.theme().clone();
        let Some(input) = self.controls.inputs.get(&node.key) else {
            return Drawn::of(Empty);
        };
        let (small, off) = (p.flag("small"), p.flag("disabled"));
        let wrong = p.text("error").filter(|e| !e.is_empty()).map(str::to_string);
        let offering = input.offering(window, cx).then_some(input.lit);
        let el = match &input.state {
            TextState::Line(s) => {
                let mut i = Input::new(s).disabled(off).cleanable(p.flag("clear"));
                i = if small { i.xsmall() } else { i.small() };
                if p.text("style") == Some("plain") {
                    i = i.appearance(false).text_sm();
                }
                if p.text("mode") == Some("search") {
                    i = i.prefix(icon("search").size(px(14.)).text_color(theme.muted_foreground));
                }
                i.when(wrong.is_some(), |i| i.border_color(theme.danger))
                    .into_any_element()
            }
            TextState::Lines(s) => Textarea::new(s)
                .small()
                .disabled(off)
                .when(wrong.is_some(), |i| i.border_color(theme.danger))
                .into_any_element(),
        };
        let mut d = self
            .field(node, at)
            .relative()
            .when(p.flag("mono"), |d| d.font_family(theme.mono_font_family.clone()))
            .child(el);
        if let Some(why) = wrong {
            d = d.child(div().text_xs().text_color(theme.danger).child(why));
        }
        // The suggestions have the arrows and Escape while they are on show.
        let of = |by: isize| {
            let key = node.key.clone();
            move |v: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                if v.move_offer(&key, by, window, cx) {
                    cx.stop_propagation();
                }
            }
        };
        let (up, dn, key) = (of(-1), of(1), node.key.clone());
        if offering.is_some() {
            d = d
                .capture_action(cx.listener(move |v, _: &MoveUp, window, cx| up(v, window, cx)))
                .capture_action(cx.listener(move |v, _: &MoveDown, window, cx| dn(v, window, cx)))
                .capture_action(cx.listener(move |v, _: &Escape, window, cx| {
                    if v.shut_offers(&key, window, cx) {
                        cx.stop_propagation();
                    }
                }));
        }
        if let Some(lit) = offering {
            d = d.child(self.draw_offers(node, lit, cx));
        }
        Drawn::Around(d)
    }
}

/// How wide a box in a row is when it doesn't say.
const FIELD: f32 = 180.;
/// The widest a drop-down's menu gets, unless its box is wider.
const MENU: f32 = 360.;

fn says_width(node: &Node) -> bool {
    let props = ["width", "grow", "max-width"];
    props.iter().any(|p| node.props.get(p).is_some())
}

/// A widget as an element: either a box of its own, which takes the widget's size and colours, or
/// something ready-made that goes in one.
pub(crate) enum Drawn {
    Around(Div),
    In(AnyElement),
}

impl Drawn {
    pub fn of(el: impl IntoElement) -> Self {
        Drawn::In(el.into_any_element())
    }
}

/// Never squeezed by its neighbours in a row: text gives way first.
fn rigid(node: &Node) -> bool {
    matches!(
        node.kind.as_str(),
        "button"
            | "pick-note"
            | "menu"
            | "switch"
            | "checkbox"
            | "choice"
            | "icon"
            | "badge"
            | "colour"
            | "divider"
    )
}

/// What a right click on a widget with a menu names it by: its own key, or the menu's.
fn menu_owner(node: &Node) -> String {
    let menu = node.children.iter().find(|c| c.kind == "context-menu");
    match (node.key.is_empty(), menu) {
        (true, Some(m)) => m.key.clone(),
        _ => node.key.clone(),
    }
}

/// A card on its way somewhere, under the pointer.
struct Lifted {
    node: Option<Node>,
    me: WeakEntity<PanelView>,
}

/// How wide a card is while it is carried, whatever it was where it lay.
const LIFTED: f32 = 260.;

impl Render for Lifted {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (primary, words, radius) = (theme.primary, theme.foreground, theme.radius);
        let card = self.node.as_ref().and_then(|n| {
            let draw = |v: &mut PanelView, cx: &mut Context<PanelView>| {
                v.widget(n, Place::row(0).across(false), window, cx)
            };
            match self.me.update(cx, draw).ok()? {
                Drawn::Around(d) => Some(d),
                Drawn::In(_) => None,
            }
        });
        div()
            .w(px(LIFTED))
            .text_sm()
            .text_color(words)
            .children(card.map(|d| d.border_color(primary).rounded(radius).shadow_lg()))
    }
}

/// Let it be dragged, with `what` following the pointer.
pub(crate) fn carry(d: Stateful<Div>, what: Carried) -> Stateful<Div> {
    d.on_drag(what, |what, _, _, cx| cx.new(|_| what.clone()))
}

fn style_text(d: Div, style: Option<&str>, host: &ui::HostRef, cx: &App) -> Div {
    let heading = |d: Div| {
        d.font_family(host.heading_font(cx))
            .font_weight(FontWeight::SEMIBOLD)
    };
    match style.unwrap_or("body") {
        "small" => d.text_xs(),
        "strong" => d.text_sm().font_weight(FontWeight::SEMIBOLD),
        "mono" => d.text_xs().font_family(cx.theme().mono_font_family.clone()),
        "heading1" => heading(d).text_xl(),
        "heading2" => heading(d).text_lg(),
        "heading3" => heading(d).text_base(),
        _ => d.text_sm(),
    }
}

fn clamp(d: Div, node: &Node) -> Div {
    match node.props.number("lines") {
        Some(n) if n <= 1. => d.truncate(),
        Some(n) => d.line_clamp(n as usize).text_ellipsis(),
        None => d,
    }
}

/// A box at a corner, side or the middle of the stack it is in.
fn pin(at: &str) -> Div {
    let d = div().absolute().flex();
    let across = |d: Div| d.left_0().right_0().justify_center();
    let down = |d: Div| d.top_0().bottom_0().items_center();
    match at {
        "top" => across(d.top_0()),
        "top-right" => d.top_0().right_0(),
        "left" => down(d.left_0()),
        "center" => down(across(d)),
        "right" => down(d.right_0()),
        "bottom-left" => d.bottom_0().left_0(),
        "bottom" => across(d.bottom_0()),
        "bottom-right" => d.bottom_0().right_0(),
        _ => d.top_0().left_0(),
    }
}
