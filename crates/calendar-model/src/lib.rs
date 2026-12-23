//! Time in a vault, as a model with no plugin and no UI in it: the calendar file, ages and every
//! dated note on one axis ([`timeline`]), what is certain about when each was ([`limits`]), day maths ([`days`]), and month and year pages
//! ([`calendar`]).
//!
//! The Timeline and Calendar plugins are built on it, and so are the website and its browser app
//! (as WebAssembly), which is why it is a crate of its own: none of them needs another's plugin.

pub mod calendar;
pub mod days;
pub mod timeline;

pub use calendar::World;
pub use days::{Day, Days, Phase, Unit};
pub use timeline::limits;
pub use timeline::*;
