//! The changes the board, the commands and the actions make. Each works on an open change, so it is
//! checked, written and undone as one.

use lorewright_core::ops::{Ops, today};
use lorewright_core::{Vault, note};
use lorewright_plugin::config;
use lorewright_tasks_api::Fields;

use crate::board::{Board, Card, PRIORITIES, TASK, date, ticks};

/// Where new tasks go in a vault that has none and doesn't say.
const FOLDER: &str = "Tasks";

/// A task to be made. What is empty is left out.
#[derive(Default)]
pub struct New<'a> {
    pub title: &'a str,
    pub column: usize,
    pub priority: &'a str,
    pub owner: &'a str,
    pub due: &'a str,
    /// The pages it is about and the tasks it waits for, by path.
    pub about: Vec<String>,
    pub blocked_by: Vec<String>,
    pub tags: Vec<String>,
    pub text: &'a str,
}

/// A title as a note can have it: `Who's there?` is asked in a file name without its question mark.
pub fn tidy(title: &str) -> String {
    let title = note::plain_links(title).replace(['’', '‘', 'ʼ'], "'");
    let kept = title.replace(": ", ", ").replace(['/', '\\'], " ");
    let kept: String = (kept.chars())
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| {
            !c.is_control() && !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '^' | '[' | ']')
        })
        .collect();
    let words: Vec<&str> = kept.split_whitespace().collect();
    words.join(" ").trim_matches(['.', ' ']).to_string()
}

/// A link to a note: by its name, or by its path when another note has that name too. Which of the two
/// a bare name finds depends on the order the disk lists them in.
fn link(vault: &Vault, path: &str) -> String {
    let path = path.trim_end_matches(".md");
    let name = path.rsplit('/').next().unwrap_or(path);
    let same = vault.notes.iter().filter(|n| n.stem.eq_ignore_ascii_case(name));
    let by = if same.count() > 1 { path } else { name };
    format!("[[{by}]]")
}

pub fn links(vault: &Vault, paths: &[String]) -> Vec<String> {
    paths.iter().map(|p| link(vault, p)).collect()
}

/// Make a task, and say its path.
pub fn add(ops: &mut Ops, board: &Board, new: &New) -> Result<String, String> {
    let title = tidy(new.title);
    if title.is_empty() {
        return Err("A task needs a name.".into());
    }
    let set = config::of(crate::ID).text("folder").unwrap_or_default();
    let usual = ops.usual_folder(TASK);
    let folder = [set.as_str(), &usual, FOLDER]
        .into_iter()
        .find(|f| !f.trim().is_empty())
        .unwrap_or(FOLDER);
    let typed = ops.schema().is_some_and(|s| s.traits.contains_key(TASK));
    let traits = if typed { vec![TASK.to_string()] } else { Vec::new() };
    let note = ops.create(&traits, &title, folder, &[])?;
    if !typed {
        // A vault with no types of its own still has its tasks, written out by hand.
        ops.add(&note, "components", &[TASK.into()])?;
    }
    ops.set(&note, "status", [&board.columns[new.column]])?;
    if new.column == board.last() {
        ops.set(&note, "finished", [today()])?;
    }
    for (field, value) in [("priority", new.priority), ("owner", new.owner), ("due", new.due)] {
        if !value.trim().is_empty() {
            ops.set(&note, field, [value])?;
        }
    }
    a_day(new.due)?;
    let vault = ops.vault();
    for (field, items) in [
        ("about", links(vault, &new.about)),
        ("blocked_by", links(vault, &new.blocked_by)),
        ("tags", new.tags.clone()),
    ] {
        if !items.is_empty() {
            ops.add(&note, field, &items)?;
        }
    }
    if config::of(crate::ID).flag("private") {
        ops.set(&note, "publish", ["false"])?;
    }
    if !new.text.trim().is_empty() {
        let body = format!("# {title}\n\n{}\n", new.text.trim());
        ops.set_body(&note, &body)?;
    }
    Ok(note)
}

/// Where in a column a card is put.
pub enum Spot<'a> {
    /// Where its priority puts it.
    Usual,
    /// Dropped on this card, which makes room for it.
    Above(&'a str),
    End,
}

/// Put a card in a column. What is done keeps the day it was, and is in order of that.
pub fn place(ops: &mut Ops, board: &Board, note: &str, column: usize, spot: Spot) -> Result<(), String> {
    let card = board.card(note).ok_or("That task isn't there any more.")?;
    let done = column == board.last();
    if card.column != column {
        ops.set(note, "status", [&board.columns[column]])?;
        if done {
            ops.set(note, "finished", [today()])?;
        } else {
            forget(ops, note, "finished")?;
        }
    }
    let others: Vec<&Card> = board.column(column).filter(|c| c.task.note != note).collect();
    let slot = match spot {
        _ if done => return forget(ops, note, "order"),
        Spot::Usual if card.column == column => return Ok(()),
        Spot::Usual => return forget(ops, note, "order"),
        Spot::End => others.len(),
        Spot::Above(other) => (others.iter().position(|c| c.task.note == other)).unwrap_or(others.len()),
    };
    let places: Vec<f64> = others.iter().map(|c| c.place).collect();
    let (mine, moved) = make_room(&places, slot);
    for (i, place) in moved {
        ops.set_number(&others[i].task.note, "order", place)?;
    }
    match mine {
        Some(place) => ops.set_number(note, "order", place),
        None => forget(ops, note, "order"),
    }
}

/// What [`place`] writes to finish a task, for whoever asks by contract.
pub fn finishing(board: &Board, note: &str) -> Result<Fields, String> {
    let card = board.card(note).ok_or("That task isn't there any more.")?;
    if card.task.done {
        return Ok(Fields::default());
    }
    Ok(Fields {
        set: vec![
            ("status".into(), board.columns[board.last()].clone()),
            ("finished".into(), today()),
        ],
        clear: vec!["order".into()],
    })
}

/// The least there is between two cards, so that the numbers in the notes stay short.
const LEAST: f64 = 0.001;

/// The place for a card put before the one at `slot`, and the new places of any that have to move up
/// for it: those just above, where they share a place with the one below. None: the column is empty.
fn make_room(places: &[f64], slot: usize) -> (Option<f64>, Vec<(usize, f64)>) {
    let (above, below) = places.split_at(slot);
    let b = match (above.last(), below.first()) {
        (None, None) => return (None, Vec::new()),
        (Some(a), None) => return (Some(a + 1.), Vec::new()),
        (_, Some(b)) => *b,
    };
    // Go up until there is room between a card and the one below for the new one and all it passed.
    let mut first = slot;
    while first > 0 && b - above[first - 1] < LEAST * (slot - first + 2) as f64 {
        first -= 1;
    }
    let parts = (slot - first + 2) as f64;
    let floor = if first == 0 { b - parts } else { above[first - 1] };
    let at = |k: usize| floor + (b - floor) / parts * (k + 1) as f64;
    (
        Some(at(slot - first)),
        (first..slot).map(|i| (i, at(i - first))).collect(),
    )
}

/// Empty a field, if there is anything in it.
fn forget(ops: &mut Ops, note: &str, field: &str) -> Result<(), String> {
    match ops.note(note)?.value(field) {
        Some(_) => ops.clear(note, field),
        None => Ok(()),
    }
}

fn a_day(due: &str) -> Result<(), String> {
    match due.trim().is_empty() || date(due.trim()).is_some() {
        true => Ok(()),
        false => Err("due is a date: YYYY-MM-DD".into()),
    }
}

/// Set a field to what was typed, or empty it.
pub fn set(ops: &mut Ops, note: &str, field: &str, value: &str) -> Result<(), String> {
    if field == "due" {
        a_day(value)?;
    }
    match value.trim() {
        "" => forget(ops, note, field),
        value => ops.set(note, field, [value]),
    }
}

/// A new priority puts the card where that priority goes, wherever it had been dragged.
pub fn prioritise(ops: &mut Ops, note: &str, priority: &str) -> Result<(), String> {
    if !PRIORITIES.contains(&priority) {
        return Err(format!("a priority is one of: {}", PRIORITIES.join(", ")));
    }
    ops.set(note, "priority", [priority])?;
    forget(ops, note, "order")
}

/// Tick a line of the note, or take the tick off.
pub fn tick(ops: &mut Ops, note: &str, line: usize, done: bool) -> Result<(), String> {
    let body = ops.note(note)?.body;
    if !ticks(&body).iter().any(|t| t.line == line) {
        return Err("That line has changed.".into());
    }
    let mark = if done { "[x]" } else { "[ ]" };
    let mut lines: Vec<String> = body.split('\n').map(String::from).collect();
    let at = lines[line].find('[').unwrap_or(0);
    lines[line].replace_range(at..at + 3, mark);
    ops.set_body(note, &lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The column after dropping a card at `slot`: its place among the others, once they have moved.
    fn dropped(places: &[f64], slot: usize) -> (usize, usize) {
        let (mine, moved) = make_room(places, slot);
        let mut now = places.to_vec();
        for (i, p) in &moved {
            now[*i] = *p;
        }
        assert!(now.is_sorted(), "{places:?} at {slot}: {now:?}");
        let mine = mine.unwrap();
        assert!(!now.contains(&mine), "{places:?} at {slot}: {mine} is taken");
        (now.iter().filter(|p| **p < mine).count(), moved.len())
    }

    #[test]
    fn a_card_lands_where_it_is_dropped_and_few_others_move() {
        let places = [1000., 3000., 3000., 3000., 3000., 4000.];
        for slot in 0..=places.len() {
            let (at, moved) = dropped(&places, slot);
            assert_eq!(at, slot);
            // Only those above it that share a place with the one below.
            assert_eq!(moved, if (2..=4).contains(&slot) { slot - 1 } else { 0 });
        }
        assert_eq!(dropped(&[3000., 3000.], 1), (1, 1));
        assert_eq!(make_room(&[], 0), (None, vec![]));
    }

    #[test]
    fn dropping_again_and_again_in_one_place_never_runs_out_of_room() {
        let mut places = vec![1000., 2000.];
        for _ in 0..200 {
            let (mine, moved) = make_room(&places, 1);
            for (i, p) in moved {
                places[i] = p;
            }
            places.insert(1, mine.unwrap());
            assert!(places.windows(2).all(|w| w[0] < w[1]), "{places:?}");
        }
    }

    #[test]
    fn a_title_is_made_fit_for_a_file_name() {
        assert_eq!(
            tidy("  Who’s behind [[The Gate|the gate]]? "),
            "Who's behind the gate"
        );
        assert_eq!(tidy("Fix: the and/or\tof it"), "Fix, the and or of it");
        assert_eq!(tidy("???"), "");
    }
}
