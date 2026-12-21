//! What a plugin's panel is made of, as plain data.
//!
//! A [`Panel`] says what to show as a tree of widgets ([`Node`]) and answers [`Event`]s; Lorewright
//! draws it. The panel never touches the window: it can't slow typing, can't take the app down with
//! it, and looks like every other panel. Maps, graphs and timelines draw on a [`canvas()`], which
//! Lorewright pans, zooms, hit-tests and drags for them.
//!
//! The same panel runs in the sandbox, in the app, and in a test ([`Driver`]) with no window.

mod canvas;
mod driver;
mod event;
mod node;
mod panel;
mod value;

pub use canvas::{
    Point, SHAPE_COMMON, SHAPES, Shape, area, at, canvas, circle, handle, image, label, layer, line, pin,
    rect,
};
pub use driver::Driver;
pub use event::{Answer, Camera, Click, Drag, Drop, Event, Mods, Request};
pub use node::*;
pub use panel::{Around, Cx, Dock, Make, Panel, PanelSpec, SAVED_VIEWS, Saved, Slot, Status, Taker, Takes};
pub use value::{Props, Value};
