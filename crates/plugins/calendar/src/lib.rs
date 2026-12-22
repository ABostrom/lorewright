//! The calendar plugin: the vault's own calendar, read from the calendar file the timeline also
//! reads (`.lorewright/calendar.toml`: months, weekdays, festivals, moons, ages). The day maths and
//! the month and year pages are `lorewright-calendar-model`'s; the CLI gets `lorewright calendar`
//! (a day, a month, a year, adding and counting days), and the app the Calendar panel ([`panel`]; the
//! gpui one it replaces is `view`, behind the `ui` feature).
//!
//! Nothing here names a world: every month, weekday, festival and moon comes from the vault.

mod cli;
pub mod panel;
#[cfg(feature = "ui")]
pub mod view;

pub use cli::{CALENDAR, CalendarPlugin};
