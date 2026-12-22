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
pub mod roles;
mod value;

pub use canvas::{
    Point, SHAPE_COMMON, SHAPES, Shape, area, at, canvas, circle, handle, image, label, layer, line, pin,
    rect,
};
pub use driver::Driver;
pub use event::{Answer, Camera, Click, Drag, Drop, Event, Mods, Request, may_open, may_visit};
pub use node::*;
pub use panel::{Around, Cx, Dock, Make, Panel, PanelSpec, Problem, Saved, Slot, Status, Taker, Takes};
pub use value::{Props, Value};

/// The most widgets in one tree, and the most one may be nested. What goes past these limits is a
/// mistake, and drawing it would stall the window: a tree is refused, the rest is cut short.
pub const MOST_WIDGETS: usize = 50_000;
pub const MOST_NESTED: usize = 128;
/// The most shapes in one layer.
pub const MOST_SHAPES: usize = 50_000;
/// The most bytes in one picture.
pub const MOST_BYTES: usize = 32 << 20;
