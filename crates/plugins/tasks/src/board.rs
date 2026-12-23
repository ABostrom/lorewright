//! The board as the notes have it: which columns there are, and which card is where.

use std::cmp::Ordering;

use lorewright_core::note::{plain_links, prose_lines};
use lorewright_core::{Note, Schema, Vault};
use lorewright_plugin::config;
use lorewright_tasks_api::Task;

/// The trait that makes a note a task.
pub const TASK: &str = "task";

pub const PRIORITIES: [&str; 4] = ["urgent", "high", "normal", "low"];
const NORMAL: usize = 2;

/// The columns of a vault that names none of its own.
pub const COLUMNS: &str = "To do, Doing, Done";

pub struct Card {
    pub task: Task,
    /// Which column, as an index into [`Board::columns`].
    pub column: usize,
    /// How far down the column: the lower the nearer the top.
    pub place: f64,
    /// Lines to tick in the note, done and in all.
    pub ticks: (usize, usize),
    /// The note, as an index into the vault it was read from.
    pub index: usize,
}

pub struct Board {
    /// New tasks go in the first, and those in the last are done. There are at least two.
    pub columns: Vec<String>,
    /// By column, the top card first.
    pub cards: Vec<Card>,
}

/// The columns are the statuses a task can have, so that a card, a table and the form beside a note
/// all offer the same ones. The trait takes them from this plugin's setting; a vault with no types asks
/// the setting itself.
fn columns(schema: Option<&Schema>) -> Vec<String> {
    let status = schema.and_then(|s| s.traits.get(TASK)?.fields.get("status"));
    if let Some(f) = status.filter(|f| f.values.len() > 1) {
        return f.values.clone();
    }
    let set = config::of(crate::ID).text("columns").unwrap_or_default();
    let named = names(&set);
    if named.len() < 2 { names(COLUMNS) } else { named }
}

fn names(list: &str) -> Vec<String> {
    let names = list.split(',').map(str::trim).filter(|n| !n.is_empty());
    names.map(String::from).collect()
}

/// Where a card goes that nobody has placed by hand: by its priority, with room between.
fn usual_place(priority: usize) -> f64 {
    (priority as f64 + 1.) * 1000.
}

impl Board {
    pub fn read(vault: &Vault, schema: Option<&Schema>) -> Board {
        let columns = columns(schema);
        let of = |note: &Note| column_of(&columns, note);
        let last = columns.len() - 1;
        let path = |i: &usize| vault.notes[*i].rel.clone();
        let mut cards: Vec<Card> = Vec::new();
        for (index, note) in vault.notes.iter().enumerate().filter(|(_, n)| n.is_a(TASK)) {
            let column = of(note);
            let mut blocked_by = vault.linked(index, "blocked_by");
            blocked_by.retain(|&i| i != index && vault.notes[i].is_a(TASK));
            let waiting_for: Vec<String> = (blocked_by.iter())
                .filter(|&&i| of(&vault.notes[i]) != last)
                .map(path)
                .collect();
            let text = |field: &str| plain_links(note.value(field).unwrap_or_default());
            let priority = (note.value("priority"))
                .and_then(|p| PRIORITIES.iter().position(|x| x.eq_ignore_ascii_case(p)))
                .unwrap_or(NORMAL);
            let by_hand = note.value("order").and_then(|o| o.parse::<f64>().ok());
            let boxes = ticks(&note.body);
            cards.push(Card {
                column,
                place: by_hand.filter(|o| o.is_finite()).unwrap_or(usual_place(priority)),
                ticks: (boxes.iter().filter(|t| t.done).count(), boxes.len()),
                index,
                task: Task {
                    note: note.rel.clone(),
                    name: note.stem.clone(),
                    status: columns[column].clone(),
                    done: column == last,
                    ready: column == 0 && waiting_for.is_empty(),
                    priority: PRIORITIES[priority].into(),
                    owner: text("owner"),
                    due: text("due"),
                    finished: text("finished"),
                    tags: note.tags(),
                    about: vault.linked(index, "about").iter().map(path).collect(),
                    blocked_by: blocked_by.iter().map(path).collect(),
                    waiting_for,
                },
            });
        }
        cards.sort_by(|a, b| a.column.cmp(&b.column).then_with(|| a.above(b)));
        Board { columns, cards }
    }

    pub fn last(&self) -> usize {
        self.columns.len() - 1
    }

    pub fn card(&self, note: &str) -> Option<&Card> {
        self.cards.iter().find(|c| c.task.note == note)
    }

    pub fn column(&self, column: usize) -> impl Iterator<Item = &Card> {
        self.cards.iter().filter(move |c| c.column == column)
    }

    /// The column of this name.
    pub fn named(&self, name: &str) -> Result<usize, String> {
        let found = (self.columns.iter()).position(|c| c.eq_ignore_ascii_case(name.trim()));
        found.ok_or_else(|| {
            let all = self.columns.join(", ");
            format!("the board has no column '{name}', only: {all}")
        })
    }

    /// The tasks about a note.
    pub fn about<'a>(&'a self, note: &'a str) -> impl Iterator<Item = &'a Card> {
        (self.cards.iter()).filter(move |c| c.task.about.iter().any(|a| a == note))
    }

    /// The open tasks that wait for this one.
    pub fn held_up_by<'a>(&'a self, note: &'a str) -> impl Iterator<Item = &'a Card> {
        (self.cards.iter()).filter(move |c| !c.task.done && c.task.blocked_by.iter().any(|b| b == note))
    }

    /// Everybody with a task, by name.
    pub fn owners(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for owner in self.cards.iter().map(|c| &c.task.owner) {
            if !owner.is_empty() && !all.iter().any(|o| o.eq_ignore_ascii_case(owner)) {
                all.push(owner.clone());
            }
        }
        all.sort_by_key(|o| o.to_lowercase());
        all
    }

    /// Whether it waits for itself, by way of others.
    pub fn in_a_circle(&self, card: &Card) -> bool {
        let mut seen: Vec<&str> = Vec::new();
        let mut todo: Vec<&str> = card.task.waiting_for.iter().map(String::as_str).collect();
        while let Some(note) = todo.pop() {
            if note == card.task.note {
                return true;
            }
            if !seen.contains(&note) {
                seen.push(note);
                let next = self.card(note).into_iter().flat_map(|c| &c.task.waiting_for);
                todo.extend(next.map(String::as_str));
            }
        }
        false
    }
}

impl Card {
    /// Which of two cards in a column is nearer the top. What is done is a record: newest first.
    fn above(&self, other: &Card) -> Ordering {
        let (a, b) = (&self.task, &other.task);
        let place = match a.done {
            true => b.finished.cmp(&a.finished),
            false => (self.place.total_cmp(&other.place)).then_with(|| due_first(&a.due, &b.due)),
        };
        place.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    }

    /// It should have been done before today.
    pub fn late(&self) -> bool {
        !self.task.done && date(&self.task.due).is_some() && self.task.due < lorewright_core::ops::today()
    }
}

/// The nearer day first, and none at all last.
pub fn due_first(a: &str, b: &str) -> Ordering {
    (a.is_empty(), a).cmp(&(b.is_empty(), b))
}

/// The status a note has, as it is written, where no column is called that.
pub fn stray_status(columns: &[String], note: &Note) -> Option<String> {
    let status = note.value("status")?;
    let known = columns.iter().any(|c| c.eq_ignore_ascii_case(status));
    (!known).then(|| status.to_string())
}

/// A task whose status is no column is still to do, unless it says when it was finished: nothing drops
/// off the board when a column is renamed.
fn column_of(columns: &[String], note: &Note) -> usize {
    let status = note.value("status").unwrap_or_default();
    let found = columns.iter().position(|c| c.eq_ignore_ascii_case(status));
    found.unwrap_or(match note.value("finished") {
        Some(_) => columns.len() - 1,
        None => 0,
    })
}

/// A line of a note to tick: `- [ ] Draw the pier`.
pub struct Tick {
    /// Its line in the body, from 0.
    pub line: usize,
    pub text: String,
    pub done: bool,
}

pub fn ticks(body: &str) -> Vec<Tick> {
    let read = |l: lorewright_core::note::ProseLine| {
        let t = l.text.trim_start();
        let rest = t.strip_prefix("- [").or_else(|| t.strip_prefix("* ["))?;
        let (mark, text) = rest.split_once("] ")?;
        let done = match mark {
            " " => false,
            "x" | "X" => true,
            _ => return None,
        };
        Some(Tick {
            line: l.number - 1,
            text: text.trim().into(),
            done,
        })
    };
    prose_lines(body).filter_map(read).collect()
}

/// What the note says, without its title.
pub fn whole_text(note: &Note) -> String {
    lines_but(note, &[])
}

/// What the note says besides what an open card shows by itself: its title, and the lines to tick.
pub fn prose(note: &Note) -> String {
    let boxes: Vec<usize> = ticks(&note.body).iter().map(|t| t.line).collect();
    lines_but(note, &boxes)
}

fn lines_but(note: &Note, not: &[usize]) -> String {
    let title = format!("# {}", note.stem);
    let kept = (note.body.lines().enumerate()).filter(|(i, l)| !not.contains(i) && l.trim_end() != title);
    let kept: Vec<&str> = kept.map(|(_, l)| l).collect();
    kept.join("\n").trim().to_string()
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
