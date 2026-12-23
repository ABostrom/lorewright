//! A task as a line of a panel, and its days and names in words.

use lorewright_panel::{Node, column, note, row, text};
use lorewright_parts::{checkbox, name_of, sign, title_case};

use crate::Task;

/// A task as a line with a box to tick, which sends `tick:` and the task's path. What it waits for is
/// under it.
pub fn line(t: &Task) -> Node {
    let mut about = vec![match t.done {
        true => format!("Done {}", day(&t.finished)).trim_end().to_string(),
        false => t.status.clone(),
    }];
    if !t.done && !["", "normal"].contains(&t.priority.as_str()) {
        about.push(title_case(&t.priority));
    }
    if !t.owner.is_empty() {
        about.push(t.owner.clone());
    }
    if !t.done && !t.due.is_empty() {
        about.push(format!("due {}", day(&t.due)));
    }
    let tip = if t.done { "Not done after all" } else { "Done" };
    let hue = if t.late() { "danger" } else { "muted" };
    let words = [
        note(&t.note)
            .prop("text", t.name.as_str())
            .colour(if t.done { "muted" } else { "text" })
            .prop("strike", t.done),
        text(about.join(" · ")).small().colour(hue),
    ];
    row([
        checkbox(format!("tick:{}", t.note), "", t.done)
            .tip(tip)
            .prop("pad-y", 3),
        column(words.into_iter().chain(waits(t))).gap(2.).grow(),
    ])
    .align("start")
}

/// What it waits for, if anything.
pub fn waits(t: &Task) -> Option<Node> {
    (!t.done && !t.waiting_for.is_empty())
        .then(|| sign("lock", format!("Waits for {}", names(&t.waiting_for)), "muted"))
}

/// Notes by name, with commas between.
pub fn names(paths: &[String]) -> String {
    let names: Vec<&str> = paths.iter().map(|p| name_of(p)).collect();
    names.join(", ")
}

impl Task {
    /// It should have been done before today.
    pub fn late(&self) -> bool {
        !self.done && date(&self.due).is_some() && self.due < lorewright_core::ops::today()
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `2026-12-24` as year, month and day.
pub fn date(day: &str) -> Option<(&str, usize, usize)> {
    let mut parts = day.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    let shape = (y.len(), m.len(), d.len()) == (4, 2, 2) && parts.next().is_none();
    let (_, m, d): (u32, usize, usize) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    (shape && (1..=12).contains(&m) && (1..=31).contains(&d)).then_some((y, m, d))
}

/// A day in as few words as will do: `24 Dec`, with the year if it isn't this one. Anything else is
/// shown as it is.
pub fn day(when: &str) -> String {
    let Some((y, m, d)) = date(when) else {
        return when.to_string();
    };
    let month = MONTHS[m - 1];
    match lorewright_core::ops::today().starts_with(y) {
        true => format!("{d} {month}"),
        false => format!("{d} {month} {y}"),
    }
}
