//! What is drawn over everything else: dialogs, popovers, menus and suggestions.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::dialog::{Dialog, DialogId};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_panel::{Event, Node};

use crate::control::words;
use crate::draw::Place;
use crate::look::{GAP, icon, pixels};
use crate::view::{After, PanelView};

/// How long after a click the second one of a double click may come.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(crate) struct Over {
    /// The card being dragged, by key: its place is left empty meanwhile.
    pub lifted: Option<String>,
    /// The dialogs open now, by their widget's key.
    dialogs: HashMap<String, DialogId>,
    /// Dialogs and popovers the user has shut, each with the event that says so. They stay shut
    /// until the panel has answered it.
    dismissed: HashMap<String, u64>,
    /// The widgets that popovers sit beside.
    pub beside: HashSet<String>,
    /// The menu a right click opened.
    pub menu: Option<ContextMenu>,
}

pub(crate) struct ContextMenu {
    at: Point<Pixels>,
    menu: Entity<PopupMenu>,
    _shut: Subscription,
}

impl Over {
    pub fn close_all(&mut self, window: &mut Window, cx: &mut App) {
        for (_, id) in std::mem::take(&mut self.dialogs) {
            window.close_dialog_by_id(id, cx);
        }
        *self = Over::default();
    }

    /// The panel has answered up to event `seq`: if it still has the dialog, it means it.
    pub fn answered(&mut self, seq: u64) {
        self.dismissed.retain(|_, s| *s > seq);
    }
}

impl PanelView {
    /// Open and close dialogs to match the tree.
    pub(crate) fn sync_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tree = self.tree.clone();
        self.over.beside = (tree.walk().filter(|n| n.kind == "popover"))
            .filter_map(|n| n.props.text("beside").map(str::to_string))
            .collect();
        let wanted: Vec<&Node> = (tree.walk())
            .filter(|n| n.kind == "dialog" && !self.over.dismissed.contains_key(&n.key))
            .collect();
        let gone: Vec<String> = (self.over.dialogs.keys())
            .filter(|k| wanted.iter().all(|n| n.key != **k))
            .cloned()
            .collect();
        for key in gone {
            if let Some(id) = self.over.dialogs.remove(&key) {
                window.close_dialog_by_id(id, cx);
            }
        }
        for node in wanted {
            if !self.over.dialogs.contains_key(&node.key) {
                self.open_dialog(node, window, cx);
            }
        }
    }

    fn open_dialog(&mut self, node: &Node, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        // As it was last, for the moment it takes to fade out.
        let last = Rc::new(RefCell::new(node.clone()));
        let key = node.key.clone();
        // The rest of a double click comes a moment after the click that opened it, and isn't for it.
        let settled = Rc::new(Cell::new(false));
        let now_settled = settled.clone();
        cx.spawn_in(window, async move |_, cx| {
            cx.background_executor().timer(DOUBLE_CLICK).await;
            now_settled.set(true);
            let _ = cx.update(|window, _| window.refresh());
        })
        .detach();
        let id = window.open_dialog(cx, move |dialog, window, cx| {
            let Some(me) = me.upgrade() else {
                return dialog;
            };
            me.update(cx, |v, cx| {
                if let Some(now) = v.tree.find(&key) {
                    *last.borrow_mut() = now.clone();
                }
                let dialog = v.fill_dialog(dialog, &last.borrow(), settled.clone(), window, cx);
                dialog.overlay_closable(settled.get())
            })
        });
        self.over.dialogs.insert(node.key.clone(), id);
    }

    fn fill_dialog(
        &mut self,
        dialog: Dialog,
        node: &Node,
        settled: Rc<Cell<bool>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Dialog {
        let theme = cx.theme();
        let title = node.props.text("title").unwrap_or_default().to_string();
        let danger = node.props.flag("danger");
        let title = h_flex()
            .gap_2()
            .when(danger, |r| {
                r.child(icon("triangle-alert").size(px(16.)).text_color(theme.danger))
            })
            .child(title)
            // So that nothing a plugin asks can pass for Lorewright asking.
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(theme.muted_foreground)
                    .child(self.env.plugin_name),
            );
        let body = v_flex()
            .capture_any_mouse_down(move |ev, _, cx| {
                if ev.click_count > 1 && !settled.get() {
                    cx.stop_propagation();
                }
            })
            .gap(pixels(node, "gap").unwrap_or(px(GAP + 4.)))
            .children(self.draw_children(node, Place::inside_dialog(), window, cx));
        let (key, enter) = (node.key.clone(), node.key.clone());
        let (me, ok) = (cx.entity().downgrade(), cx.entity().downgrade());
        dialog
            .title(title)
            .w(pixels(node, "width").unwrap_or(px(440.)))
            .child(body)
            .on_ok(move |_, window, cx| {
                // Enter, outside a text box: that one says so itself.
                let _ = ok.update(cx, |v, cx| {
                    if !v.controls.typing(window, cx) {
                        v.press_enter_in(&enter, cx);
                    }
                });
                false
            })
            .on_close(move |_, _, cx| {
                let _ = me.update(cx, |v, cx| {
                    // Not one that the panel closed.
                    if v.over.dialogs.remove(&key).is_some() {
                        v.dismiss(&key, cx);
                    }
                });
            })
    }

    fn press_enter_in(&mut self, dialog: &str, cx: &mut Context<Self>) {
        let is = |n: &&Node| n.kind == "button" && n.props.flag("enter") && !n.props.flag("disabled");
        let button = self.tree.find(dialog).and_then(|d| d.walk().find(is));
        if let Some(key) = button.map(|b| b.key.clone()) {
            self.press(key, cx);
        }
    }

    /// The user shut a dialog or popover.
    fn dismiss(&mut self, key: &str, cx: &mut Context<Self>) {
        let seq = self.send(Event::dismissed(key), cx);
        self.over.dismissed.insert(key.into(), seq);
        cx.notify();
    }

    pub(crate) fn draw_popover(
        &mut self,
        node: &Node,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Out of the flow, so that it leaves no gap where it stands in the tree.
        let spot = div().absolute();
        let beside = node.props.text("beside").unwrap_or_default();
        let place_of = self.controls.places.get(beside).copied();
        let Some(b) = place_of.filter(|_| !self.over.dismissed.contains_key(&node.key)) else {
            return spot.into_any_element();
        };
        let (out, escape) = (node.key.clone(), node.key.clone());
        let body = floating(cx)
            .id(SharedString::from(node.key.clone()))
            .occlude()
            .p(pixels(node, "pad").unwrap_or(px(8.)))
            .gap(pixels(node, "gap").unwrap_or(px(GAP)))
            .min_w(px(120.))
            .max_w(px(520.))
            .when_some(pixels(node, "width"), |d, w| d.w(w))
            .when_some(pixels(node, "max-height"), |d, h| d.max_h(h).overflow_y_scroll())
            .children(self.draw_children(node, place, window, cx))
            .on_mouse_down_out(cx.listener(move |v, ev: &MouseDownEvent, _, cx| {
                // A click on what it sits beside is for the panel to answer: it may be the button
                // that opens and shuts it.
                if !b.contains(&ev.position) {
                    v.dismiss(&out, cx);
                }
            }))
            .on_key_down(cx.listener(move |v, ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    v.dismiss(&escape, cx);
                }
            }));
        let at = point(b.left(), b.bottom() + px(4.));
        spot.child(
            deferred(
                anchored()
                    .position(at)
                    .snap_to_window_with_margin(px(8.))
                    .child(body),
            )
            .with_priority(1),
        )
        .into_any_element()
    }

    /// An input's suggestions, under it.
    pub(crate) fn draw_offers(
        &mut self,
        node: &Node,
        lit: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme().clone();
        let mut list = floating(cx)
            .id("offers")
            .occlude()
            .p_1()
            .w_full()
            .min_w(px(180.))
            .max_h(px(260.))
            .overflow_y_scroll();
        let options = node.children.iter().filter(|o| o.kind == "option");
        for (i, o) in options.enumerate() {
            let key = node.key.clone();
            let value = words(o.props.get("value"));
            let text = o.props.text("text").map_or(value, str::to_string);
            list = list.child(
                h_flex()
                    .id(i)
                    .px_2()
                    .py(px(3.))
                    .gap_2()
                    .rounded(theme.radius)
                    .text_sm()
                    .cursor_pointer()
                    .when(i == lit, |r| {
                        r.bg(theme.accent).text_color(theme.accent_foreground)
                    })
                    .hover(|s| s.bg(theme.accent))
                    .children(o.props.text("icon").map(|i| icon(i).size(px(14.))))
                    .child(div().flex_1().min_w_0().truncate().child(text))
                    .children(about(o, cx))
                    // As the button goes down, before the box can lose the keyboard and with it
                    // this list.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |v, _, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            v.take_offer(&key, i, window, cx);
                        }),
                    ),
            );
        }
        div()
            .absolute()
            .top_full()
            .left_0()
            .w_full()
            .pt_1()
            .child(deferred(list).with_priority(2))
    }

    // ---- Menus ----

    pub(crate) fn draw_menu_button(
        &mut self,
        node: &Node,
        at: Place,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let me = cx.entity().downgrade();
        let menu = Rc::new(node.clone());
        let labelled = node.props.text("text").is_some_and(|t| !t.is_empty());
        self.styled_button(node, at, cx)
            .dropdown_caret(labelled)
            .dropdown_menu(move |m, window, cx| fill(m, &menu, &me, window, cx))
    }

    /// Open the menu of a row of `list`, or of a widget, at a point.
    pub(crate) fn open_context_menu(
        &mut self,
        list: Option<String>,
        on: &str,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        fn menu_of(n: &Node) -> Option<&Node> {
            if n.kind == "context-menu" {
                return Some(n);
            }
            n.children.iter().find(|c| c.kind == "context-menu")
        }
        let own = self.find(on).and_then(menu_of);
        let found = own.or_else(|| self.tree.find(&list?).and_then(menu_of));
        let Some(node) = found.filter(|m| !m.children.is_empty()).cloned() else {
            return;
        };
        let me = cx.entity().downgrade();
        let menu = PopupMenu::build(window, cx, move |m, window, cx| fill(m, &node, &me, window, cx));
        let shut = cx.subscribe(&menu, |v, _, _: &DismissEvent, cx| {
            v.over.menu = None;
            cx.notify();
        });
        menu.focus_handle(cx).focus(window, cx);
        self.over.menu = Some(ContextMenu {
            at,
            menu,
            _shut: shut,
        });
        cx.notify();
    }

    pub(crate) fn draw_menu(&self) -> Option<impl IntoElement + use<>> {
        let m = self.over.menu.as_ref()?;
        let menu = anchored()
            .position(m.at)
            .snap_to_window_with_margin(px(8.))
            .child(m.menu.clone());
        Some(deferred(menu).with_priority(3))
    }

    /// Press a button by its key.
    pub(crate) fn press(&mut self, key: String, cx: &mut Context<Self>) {
        let click = lorewright_panel::Click::on(key);
        self.send(Event::Clicked(click), cx);
    }
}

/// What waits for the panel's answer before a menu can open on a row.
pub(crate) fn menu_later(list: &str, row: &str, at: Point<Pixels>) -> After {
    After::Menu {
        list: Some(list.into()),
        on: row.into(),
        at,
    }
}

/// A box over the panel, looking as the app's own menus do.
fn floating(cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .bg(theme.popover)
        .text_color(theme.popover_foreground)
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.border)
        .shadow_md()
}

/// A menu's options, lines and menus within it. Each menu's options are sent with its own key.
fn fill(
    mut menu: PopupMenu,
    node: &Node,
    panel: &WeakEntity<PanelView>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    for o in &node.children {
        let text = o.props.text("text").unwrap_or_default().to_string();
        let pic = o.props.text("icon").filter(|i| !i.is_empty()).map(icon);
        match o.kind.as_str() {
            "divider" => menu = menu.separator(),
            "menu" => {
                let (inner, panel) = (Rc::new(o.clone()), panel.clone());
                menu = menu.submenu_with_icon(pic, text, window, cx, move |m, window, cx| {
                    fill(m, &inner, &panel, window, cx)
                });
            }
            "text" => menu = menu.item(PopupMenuItem::Label(text.into())),
            "option" => {
                let value = o.props.get("value").cloned().unwrap_or_else(|| "".into());
                let (key, panel) = (node.key.clone(), panel.clone());
                let mut item = match (o.props.text("keys"), o.props.text("about")) {
                    (None, None) if o.props.flag("danger") => PopupMenuItem::new(text).danger(),
                    (None, None) => PopupMenuItem::new(text),
                    _ => detailed(o, text),
                };
                if let Some(pic) = pic {
                    item = item.icon(pic);
                }
                menu = menu.item(
                    item.checked(o.props.flag("checked"))
                        .disabled(o.props.flag("disabled"))
                        .on_click(move |_, _, cx| {
                            let _ = panel.update(cx, |v, cx| v.changed(&key, value.clone(), true, cx));
                        }),
                );
            }
            _ => {}
        }
    }
    menu
}

/// A menu's option that says more than its name: what it does, or its key.
fn detailed(o: &Node, text: String) -> PopupMenuItem {
    let (node, danger, label) = (o.clone(), o.props.flag("danger"), text.clone());
    PopupMenuItem::element(move |_, cx| {
        let theme = cx.theme();
        let keys = node.props.text("keys").map(crate::keys::said);
        h_flex()
            .w_full()
            .gap_4()
            .justify_between()
            .child(
                h_flex()
                    .gap_2()
                    .when(danger, |r| r.text_color(theme.danger))
                    .child(text.clone())
                    .children(about(&node, cx)),
            )
            .children(keys.map(|k| div().text_xs().text_color(theme.muted_foreground).child(k)))
    })
    .accessibility_label(label)
}

/// An option's `about`, quietly after its name.
fn about(o: &Node, cx: &App) -> Option<Div> {
    let about = o.props.text("about").filter(|a| !a.is_empty())?.to_string();
    let quiet = cx.theme().muted_foreground;
    Some(div().text_xs().text_color(quiet).truncate().child(about))
}
