//! How a note's fields are edited, for every panel that edits them, so that a date is a date and a
//! faction is picked from the factions wherever one types it.
//!
//! [`Control`] says how a field is edited, from its type. [`Row`] is one field of one note, as the
//! Details form has it. Where there is room for one line only, a cell of a table or a card, there
//! is one box for every type: [`editor`] draws it with what can be picked, [`typed`] is the text it
//! starts from, [`read`] turns that text back into values, and [`shown`] is how it looks meanwhile.

mod form;
mod line;

pub use form::*;
pub use line::*;
