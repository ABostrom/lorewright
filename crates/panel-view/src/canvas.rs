//! Draws the canvas widget. A placeholder: the names are settled, the drawing is to come.

use std::rc::Rc;

use gpui_kit::*;
use lorewright_panel::{Camera, Event, Node, Point, Shape};

/// What a canvas needs from the panel it is in.
pub trait Host: 'static {
    fn send(&self, event: Event, window: &mut Window, cx: &mut App);
    /// A theme role, `trait:<name>` or `#rrggbb` as a colour.
    fn colour(&self, name: &str, cx: &App) -> Hsla;
    /// Draws a widget held on a pin.
    fn widget(&self, node: &Node, window: &mut Window, cx: &mut App) -> AnyElement;
    /// A picture by its path in the vault or the name of one the panel makes; None until it is there.
    fn picture(&self, name: &str, blob: bool, cx: &mut App) -> Option<ImageSource>;
}

/// One canvas, kept from tree to tree by its key.
pub struct Canvas {}

impl Canvas {
    pub fn new(_key: &str, _host: Rc<dyn Host>, _cx: &mut Context<Self>) -> Self {
        Canvas {}
    }

    /// Take the canvas's node from a new tree.
    pub fn set_node(&mut self, _node: &Node, _cx: &mut Context<Self>) {}

    /// The layers whose shapes must be asked for.
    pub fn wants(&self) -> Vec<String> {
        Vec::new()
    }

    pub fn set_layer(
        &mut self,
        _layer: &str,
        _rev: Option<String>,
        _shapes: Vec<Shape>,
        _cx: &mut Context<Self>,
    ) {
    }

    /// Bring the points into view, or go to the camera.
    pub fn show(&mut self, _points: &[Point], _camera: Option<Camera>, _cx: &mut Context<Self>) {}

    pub fn camera(&self) -> Option<Camera> {
        None
    }

    pub fn set_camera(&mut self, _camera: Camera, _cx: &mut Context<Self>) {}
}

impl Render for Canvas {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}
