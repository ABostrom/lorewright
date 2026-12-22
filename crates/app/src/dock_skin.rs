//! How the dock's tab bars look. The component library draws everything else about the dock; the
//! tab bar is ours, because the library's has two things it can't be told to leave out or move: a
//! "…" menu (Zoom In, and Close, which each tab's × already does), and the buttons that hide the
//! side docks, which it puts on the middle's tab bar instead of on the dock they hide.
//!
//! Each dock has one button, on its own tab bar at the window's edge: the left dock's at the left
//! end, the right dock's at the right end. While a side dock is hidden, the middle's tab bar holds
//! the button in the same corner, so it brings the dock back from where it was. The bottom dock
//! keeps its tab bar when hidden, and its button with it.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::ResizeHandleContext;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::dock::{
    BasePanelView, DockArea, DockAreaRenderer, DockContext, DockPlacement, DockSkin, DragPanel,
    DropIndicator, NodeId, PaneNode, PaneRef, PanelHandle, PanelState, PanelStyle, TabGroupContext,
    TabGroupRenderer,
};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, IconName, Selectable as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// A dock area with Lorewright's tab bars.
pub fn dock_area(
    id: impl Into<SharedString>,
    version: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<DockArea> {
    let mut library = None;
    let area = cx.new(|cx| {
        let skin = DockSkin::new(cx);
        library = Some(skin.clone());
        let area = cx.weak_entity();
        DockArea::new(id, version, window, cx).with_renderer(Rc::new(Skin { library: skin, area }))
    });
    // A tab bar over every panel, also one on its own. The library pads the panel to match.
    if let Some(skin) = library {
        skin.set_panel_style(PanelStyle::TabBar, cx);
    }
    area
}

struct Skin {
    library: Rc<DockSkin>,
    area: WeakEntity<DockArea>,
}

impl DockAreaRenderer for Skin {
    fn frame(&self, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        self.library.frame(window, cx)
    }

    fn split_frame(&self, node: NodeId, axis: Axis, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        self.library.split_frame(node, axis, window, cx)
    }

    fn center_frame(&self, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        self.library.center_frame(window, cx).child(EmptyBar {
            area: self.area.clone(),
        })
    }

    fn render_split_handle(
        &self,
        handle: &ResizeHandleContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        self.library.render_split_handle(handle, window, cx)
    }

    fn closed_dock_extent(&self, place: DockPlacement) -> Pixels {
        self.library.closed_dock_extent(place)
    }

    fn render_dock(
        &self,
        dock: &DockContext,
        content: AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        self.library.render_dock(dock, content, window, cx)
    }

    fn build_placeholder(
        &self,
        state: &PanelState,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Arc<dyn BasePanelView>> {
        self.library.build_placeholder(state, window, cx)
    }

    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(Tabs {
            library: self.library.tab_group_renderer(),
            area: self.area.clone(),
            scroll: ScrollHandle::default(),
            shown: Cell::new(None),
        })
    }
}

/// The left-most group along the top of a region.
fn top_left(node: &PaneNode) -> Option<NodeId> {
    match node.kind() {
        PaneRef::Tabs { .. } => Some(node.id()),
        PaneRef::Split { children, .. } => children.first().and_then(top_left),
    }
}

/// The right-most group along the top of a region.
fn top_right(node: &PaneNode) -> Option<NodeId> {
    match node.kind() {
        PaneRef::Tabs { .. } => Some(node.id()),
        PaneRef::Split { axis, children, .. } => match axis {
            Axis::Vertical => children.first(),
            Axis::Horizontal => children.last(),
        }
        .and_then(top_right),
    }
}

/// The group whose tab bar holds a dock's hide and show button: the dock's own, or the middle's
/// while a side dock is hidden (it takes no room then).
fn button_home(area: &DockArea, place: DockPlacement, cx: &App) -> Option<NodeId> {
    if !area.is_dock_collapsible(place) || area.is_empty(place, cx) {
        return None;
    }
    let region = match place {
        DockPlacement::Center => return None,
        DockPlacement::Bottom => place,
        _ if area.is_dock_open(place) => place,
        _ => DockPlacement::Center,
    };
    let root = area.layout(region)?.root();
    match place {
        DockPlacement::Right => top_right(root),
        _ => top_left(root),
    }
}

/// The button that hides or shows a dock.
fn dock_button(area: &WeakEntity<DockArea>, place: DockPlacement, open: bool) -> Option<Button> {
    let (id, icon, tip) = match (place, open) {
        (DockPlacement::Left, true) => ("dock-left", IconName::PanelLeft, "Hide the left side"),
        (DockPlacement::Left, false) => ("dock-left", IconName::PanelLeftOpen, "Show the left side"),
        (DockPlacement::Right, true) => ("dock-right", IconName::PanelRight, "Hide the right side"),
        (DockPlacement::Right, false) => ("dock-right", IconName::PanelRightOpen, "Show the right side"),
        (DockPlacement::Bottom, true) => ("dock-bottom", IconName::PanelBottom, "Hide the bottom"),
        (DockPlacement::Bottom, false) => ("dock-bottom", IconName::PanelBottomOpen, "Show the bottom"),
        (DockPlacement::Center, _) => return None,
    };
    let area = area.clone();
    Some(
        Button::new(id)
            .icon(icon)
            .xsmall()
            .ghost()
            .tab_stop(false)
            .tooltip(tip)
            .debug_selector(move || id.to_string())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                let _ = area.update(cx, |area, cx| area.toggle_dock(place, window, cx));
            }),
    )
}

/// With every tab in the middle closed there is no tab bar there, so this one stands in to hold the
/// buttons of the hidden side docks. Its own element, as the dock can't be read while it's drawing.
#[derive(IntoElement)]
struct EmptyBar {
    area: WeakEntity<DockArea>,
}

impl RenderOnce for EmptyBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let hidden = |place| {
            let area = self.area.upgrade()?;
            let area = area.read(cx);
            let shown =
                area.is_dock_open(place) || area.is_empty(place, cx) || !area.is_dock_collapsible(place);
            let bare = area
                .layout(DockPlacement::Center)
                .is_none_or(|t| top_left(t.root()).is_none());
            (bare && !shown)
                .then(|| dock_button(&self.area, place, false))
                .flatten()
        };
        let (left, right) = (hidden(DockPlacement::Left), hidden(DockPlacement::Right));
        if left.is_none() && right.is_none() {
            return Empty.into_any_element();
        }
        h_flex()
            .flex_none()
            .h(px(28.))
            .px_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().tokens.tab_bar)
            .children(left)
            .child(div().flex_1())
            .children(right)
            .into_any_element()
    }
}

/// One group's tab bar. Made once per group, so each keeps its own scroll position.
struct Tabs {
    library: Rc<dyn TabGroupRenderer>,
    area: WeakEntity<DockArea>,
    scroll: ScrollHandle,
    /// The tab last drawn as the one on show: a change scrolls the new one into view.
    shown: Cell<Option<usize>>,
}

impl Tabs {
    /// A dock's button, if this group's tab bar is where it goes.
    fn dock_button(&self, place: DockPlacement, group: &TabGroupContext, cx: &App) -> Option<Button> {
        let area = self.area.upgrade()?;
        let area = area.read(cx);
        (button_home(area, place, cx) == Some(group.node()))
            .then(|| dock_button(&self.area, place, area.is_dock_open(place)))
            .flatten()
    }

    /// The group is the bottom dock's, hidden: only its tabs show, and clicking one opens it again.
    fn in_hidden_bottom(&self, group: &TabGroupContext, cx: &App) -> bool {
        self.area.upgrade().is_some_and(|area| {
            let area = area.read(cx);
            !area.is_dock_open(DockPlacement::Bottom)
                && area
                    .layout(DockPlacement::Bottom)
                    .is_some_and(|t| t.find_node(group.node()).is_some())
        })
    }

    fn tab(
        &self,
        ix: usize,
        group: &TabGroupContext,
        opens_bottom: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Tab {
        let panel = &group.panels()[ix];
        let id = panel.panel_id(cx);
        let folded = group.is_collapsed();
        let on_show = group.active_panel().map(|p| p.panel_id(cx));
        let closes = !folded && group.is_panel_closable(id, cx);
        let drag = (!folded && group.is_draggable())
            .then(|| group.drag_panel(ix, cx))
            .flatten();

        Tab::new()
            .debug_selector(move || format!("dock-tab-{ix}"))
            .child(title(panel, window, cx))
            .when(closes, |tab| {
                let (middle, x) = (group.clone(), group.clone());
                tab.on_aux_click(move |ev: &ClickEvent, window, cx| {
                    if ev.is_middle_click() {
                        cx.stop_propagation();
                        middle.close(id, window, cx);
                    }
                })
                .suffix(
                    Button::new(("close-tab", ix))
                        .icon(IconName::Close)
                        .accessibility_label("Close")
                        .xsmall()
                        // A ghost button's hover is the tab bar's own colour, so it wouldn't show.
                        .custom(
                            ButtonCustomVariant::new(cx)
                                .foreground(cx.theme().secondary_foreground)
                                .hover(*cx.theme().tokens.secondary_hover)
                                .active(*cx.theme().tokens.secondary_active),
                        )
                        // As far from the title as the title is from the tab's edge.
                        .ml(-px(8.))
                        .mr_2()
                        .tab_stop(false)
                        .debug_selector(move || format!("dock-tab-close-{ix}"))
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            x.close(id, window, cx);
                        }),
                )
            })
            // A hidden bottom dock shows nothing, so none of its tabs is the one on show.
            .selected(!folded && Some(id) == on_show)
            .on_click({
                let (group, area) = (group.clone(), self.area.clone());
                move |_, window, cx| {
                    group.select_tab(ix, window, cx);
                    if opens_bottom {
                        let _ =
                            area.update(cx, |area, cx| area.toggle_dock(DockPlacement::Bottom, window, cx));
                    }
                }
            })
            .when_some(drag, |tab, drag| {
                let panel = panel.clone();
                tab.on_drag(drag, move |drag, offset, _, cx| {
                    cx.stop_propagation();
                    drag.set_drag_offset(offset);
                    drag.set_preview_size(size(px(96.), px(30.)));
                    let panel = panel.clone();
                    cx.new(|_| Dragged { panel })
                })
            })
            .when(!folded && group.is_droppable(), |tab| {
                let group = group.clone();
                tab.drag_over::<DragPanel>(|s, _, _, cx| {
                    s.border_l_2().border_r_0().border_color(cx.theme().drag_border)
                })
                .on_drop(move |drag: &DragPanel, window, cx| {
                    group.drop_panel(drag.clone(), Some(ix), true, window, cx);
                })
            })
    }
}

fn title(panel: &Arc<dyn BasePanelView>, window: &mut Window, cx: &mut App) -> AnyElement {
    match PanelHandle::of(panel) {
        Some(handle) => match handle.tab_name(cx) {
            Some(name) => name.into_any_element(),
            None => handle.title(window, cx),
        },
        None => SharedString::from(panel.panel_name(cx)).into_any_element(),
    }
}

impl TabGroupRenderer for Tabs {
    fn frame(&self, group: &TabGroupContext, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        self.library.frame(group, window, cx)
    }

    fn content_frame(&self, group: &TabGroupContext, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        self.library.content_frame(group, window, cx)
    }

    fn render_active_panel(
        &self,
        panel: AnyView,
        group: &TabGroupContext,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        self.library.render_active_panel(panel, group, window, cx)
    }

    fn render_drop_indicator(
        &self,
        indicator: DropIndicator,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        self.library.render_drop_indicator(indicator, window, cx)
    }

    fn render_empty(&self, group: &TabGroupContext, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        self.library.render_empty(group, window, cx)
    }

    fn render_tab_bar(&self, group: &TabGroupContext, window: &mut Window, cx: &mut App) -> AnyElement {
        let left = self.dock_button(DockPlacement::Left, group, cx);
        let bottom = self.dock_button(DockPlacement::Bottom, group, cx);
        let right = self.dock_button(DockPlacement::Right, group, cx);
        let has_left = left.is_some() || bottom.is_some();
        let seen: Vec<usize> = (0..group.panels().len())
            .filter(|ix| group.panels()[*ix].visible(cx))
            .collect();
        if seen.is_empty() && !has_left && right.is_none() {
            return Empty.into_any_element();
        }

        let folded = group.is_collapsed();
        let opens_bottom = folded && self.in_hidden_bottom(group, cx);
        if self.shown.replace(Some(group.active_ix())) != Some(group.active_ix())
            && let Some(at) = seen.iter().position(|ix| *ix == group.active_ix())
        {
            self.scroll.scroll_to_item(at);
        }
        let tabs: Vec<Tab> = seen
            .iter()
            .map(|ix| self.tab(*ix, group, opens_bottom, window, cx))
            .collect();
        let suffix = group
            .active_panel()
            .filter(|_| !folded)
            .and_then(PanelHandle::of)
            .and_then(|handle| handle.title_suffix(window, cx));
        let ends = h_flex()
            .h_full()
            .gap_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().tokens.tab_bar);

        TabBar::new("tab-bar")
            .track_scroll(&self.scroll)
            .when(has_left, |bar| {
                bar.prefix(
                    h_flex()
                        .h_full()
                        .gap_1()
                        .px_2()
                        // Over the first tab's own border, so there aren't two.
                        .mr(-px(1.))
                        .border_r_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().tokens.tab_bar)
                        .children(left)
                        .children(bottom),
                )
            })
            .children(tabs)
            // The room past the last tab takes a dropped tab too. Stretched, not `h_full`: the bar's
            // height comes from its tabs, and a share of that is nothing.
            .last_empty_space(
                div()
                    .id("tab-bar-room")
                    .self_stretch()
                    .flex_grow_1()
                    .min_w_16()
                    .when(!folded && group.is_droppable(), |room| {
                        let group = group.clone();
                        room.drag_over::<DragPanel>(|s, _, _, cx| s.bg(cx.theme().tokens.drop_target))
                            .on_drop(move |drag: &DragPanel, window, cx| {
                                // One of this group's own tabs goes last; one from elsewhere is added.
                                let own = drag.source() == group.node();
                                let ix = own.then(|| group.panels().len().saturating_sub(1));
                                group.drop_panel(drag.clone(), ix, true, window, cx);
                            })
                    }),
            )
            // The bar draws the room past its tabs only when it has an end, so there always is one.
            .when(!folded, |bar| {
                let holds = suffix.is_some() || right.is_some();
                bar.suffix(
                    ends.when(holds, |e| e.border_l_1().px_2())
                        .children(suffix)
                        .children(right),
                )
            })
            .into_any_element()
    }
}

/// What follows the pointer while a tab is dragged.
struct Dragged {
    panel: Arc<dyn BasePanelView>,
}

impl Render for Dragged {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = title(&self.panel, window, cx);
        div()
            .id("dragged-tab")
            .cursor_grab()
            .py_1()
            .px_3()
            .w_24()
            .overflow_hidden()
            .whitespace_nowrap()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius)
            .text_color(cx.theme().tab_foreground)
            .bg(cx.theme().tokens.tab_active)
            .opacity(0.75)
            .child(title)
    }
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in, which would expand itself forever.
    use core::prelude::v1::test;

    use gpui_kit::component::dock::{BasePanel, DockLayout, Panel, PanelEvent, panel_handle};

    use super::*;

    struct Plain(FocusHandle);
    impl BasePanel for Plain {
        fn panel_name(&self) -> &'static str {
            "Plain"
        }
    }
    impl Panel for Plain {}
    impl EventEmitter<PanelEvent> for Plain {}
    impl Focusable for Plain {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.0.clone()
        }
    }
    impl Render for Plain {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Empty
        }
    }

    fn one(cx: &mut App) -> DockLayout {
        let panel = cx.new(|cx| Plain(cx.focus_handle()));
        DockLayout::tabs().panel_view(panel_handle(panel), cx)
    }

    struct Root(Entity<DockArea>);
    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(self.0.clone())
        }
    }

    use DockPlacement::{Bottom, Left, Right};

    /// A window 1000 by 600 with a panel in every region, all docks open.
    fn window(cx: &mut TestAppContext) -> (Entity<DockArea>, &mut VisualTestContext) {
        cx.update(gpui_kit::component::init);
        let (root, cx) = cx.add_window_view(|window, cx| Root(dock_area("test", None, window, cx)));
        cx.simulate_resize(size(px(1000.), px(600.)));
        let area = cx.update(|window, cx| {
            let area = root.read(cx).0.clone();
            let [middle, left, right, bottom] = [(); 4].map(|_| one(cx));
            area.update(cx, |area, cx| {
                area.set_center_emptiable(true, window, cx);
                area.set_center(middle, window, cx);
                for (place, layout) in [(Left, left), (Right, right), (Bottom, bottom)] {
                    area.set_dock(place, layout, window, cx);
                    area.set_dock_size(place, px(200.), window, cx);
                    if !area.is_dock_open(place) {
                        area.toggle_dock(place, window, cx);
                    }
                }
            });
            area
        });
        cx.run_until_parked();
        (area, cx)
    }

    fn press(cx: &mut VisualTestContext, button: &'static str) -> Point<Pixels> {
        let at = cx
            .debug_bounds(button)
            .unwrap_or_else(|| panic!("no {button}"))
            .center();
        cx.simulate_click(at, Modifiers::default());
        cx.run_until_parked();
        at
    }

    /// Each button sits on its own dock, hides it, and is in the same corner to bring it back.
    #[gpui_kit::test]
    fn a_dock_is_hidden_and_shown_from_the_same_place(cx: &mut TestAppContext) {
        let (area, cx) = window(cx);
        for (place, button) in [(Left, "dock-left"), (Right, "dock-right")] {
            let hide = press(cx, button);
            assert!(
                !cx.read(|cx| area.read(cx).is_dock_open(place)),
                "{button} hides its dock"
            );
            let show = press(cx, button);
            assert!(
                cx.read(|cx| area.read(cx).is_dock_open(place)),
                "{button} shows it again"
            );
            assert!(
                (hide.x - show.x).abs() < px(8.) && (hide.y - show.y).abs() < px(8.),
                "{hide:?} {show:?}"
            );
        }
        press(cx, "dock-bottom");
        assert!(!cx.read(|cx| area.read(cx).is_dock_open(Bottom)));
        press(cx, "dock-bottom");
        assert!(cx.read(|cx| area.read(cx).is_dock_open(Bottom)));
    }

    /// Hidden side docks can be brought back also with every tab in the middle closed.
    #[gpui_kit::test]
    fn an_empty_middle_still_has_the_buttons(cx: &mut TestAppContext) {
        let (area, cx) = window(cx);
        press(cx, "dock-left");
        press(cx, "dock-right");
        cx.update(|window, cx| {
            area.update(cx, |area, cx| area.set_center(DockLayout::tabs(), window, cx));
        });
        cx.run_until_parked();
        press(cx, "dock-left");
        press(cx, "dock-right");
        assert!(cx.read(|cx| area.read(cx).is_dock_open(Left) && area.read(cx).is_dock_open(Right)));
    }

    /// The library's "…" menu is gone.
    #[gpui_kit::test]
    fn no_menu_button(cx: &mut TestAppContext) {
        let (_, cx) = window(cx);
        assert!(cx.debug_bounds("dock-left").is_some());
        assert!(cx.debug_bounds("dock-tab-bar-menu-button").is_none());
    }
}
