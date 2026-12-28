//! A widget that stays in view at an edge of the scroll it is in: the names down the side of a wide grid.

use gpui_kit::*;

/// Laid out in its place, and drawn at the edge once its scroll has taken that place past it.
pub(crate) struct Held {
    child: Option<AnyElement>,
    scroll: ScrollHandle,
    /// At the left edge, or else at the top.
    left: bool,
}

impl Held {
    pub fn left(child: AnyElement, scroll: ScrollHandle) -> Self {
        let (child, left) = (Some(child), true);
        Held { child, scroll, left }
    }

    /// Held twice, to be drawn a round later: over whatever is held at the left.
    pub fn top(child: AnyElement, scroll: ScrollHandle) -> Self {
        let held = |child, scroll| Held {
            child: Some(child),
            scroll,
            left: false,
        };
        held(held(child, scroll.clone()).into_any_element(), scroll)
    }
}

impl Element for Held {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let child = self.child.as_mut().expect("laid out once, before it is drawn");
        (child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        place: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        let past = self.scroll.bounds().origin - place.origin;
        let back = match self.left {
            true => point(past.x.max(px(0.)), px(0.)),
            false => point(px(0.), past.y.max(px(0.))),
        };
        if let Some(child) = self.child.take() {
            // Under menus and popovers, which have a priority, and cut off where the scroll is.
            let (at, mask) = (window.element_offset() + back, window.content_mask());
            window.defer_draw(child, at, 0, Some(mask));
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}
