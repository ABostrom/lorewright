//! Task board: tasks as notes. Each has a status, a priority, an owner and links to the pages it is
//! about and the tasks it waits for, all in fields of its own that any query can use.
//!
//! [`board`] reads them and says how each one stands, [`write`] makes the changes, and the rest shows
//! it: [`panel`] is the board of cards and the list, [`card`] one card opened, [`here`] the tasks of the
//! open page, [`block`] a board inside a note, and [`cli`] the commands. Other plugins ask by contract (`lorewright.tasks`).

mod block;
mod board;
mod card;
mod cli;
mod here;
mod panel;
mod write;

use lorewright_core::action::{Action, ActionCx, with_selection};
use lorewright_core::check::{Cx, Finding, Level, Rule};
use lorewright_core::note;
use lorewright_core::ops::Ops;
use lorewright_panel::PanelSpec;
use lorewright_plugin::config::{Setting, SettingKind};
use lorewright_plugin::contract::{Contract, Seat};
use lorewright_plugin::{CheckRule, Command, Info, Kind, Plugin, note_view};
use lorewright_tasks_api::{FINISH, LIST, TASKS, Tasks, Which};

use board::{Board, TASK};
use write::{New, Spot};

pub struct TaskBoard;

pub static TASK_BOARD: TaskBoard = TaskBoard;

const ID: &str = "tasks";

impl Plugin for TaskBoard {
    fn info(&self) -> Info {
        Info::new(
            ID,
            "Task board",
            "Tasks as notes, on a board of cards you drag from To do to Done; each page shows what is still to be done on it",
            Kind::View,
        )
        .experimental()
    }

    fn types(&self) -> Vec<&'static str> {
        vec![include_str!("../types/task.toml")]
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![panel::spec(), here::spec()]
    }

    fn commands(&self) -> Vec<Command> {
        cli::commands()
    }

    fn recipes(&self) -> &'static str {
        cli::RECIPES
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        vec![&Strays, &Circles]
    }

    fn actions(&self) -> Vec<Action> {
        vec![
            Action::new(
                "task-from-selection",
                "Make a task of the selected text",
                "a new task named after the selected text, about this note",
                &from_selection,
            )
            .when(&with_selection),
            Action::new(
                "finish-task",
                "Mark this task as done",
                "moves the task to the board's last column",
                &finish,
            )
            .when(&is_open_task),
        ]
    }

    fn contracts(&self) -> Vec<Contract> {
        let about = "Every task, whose it is, what it is about and whether it can be started";
        let draws = "Writes a board in a note out as Markdown, for the website and exports";
        vec![
            Contract::new(TASKS, "1.1", about)
                .answer(&LIST, |seat, which| Ok(list(seat, &which)))
                .answer(&FINISH, |seat, one| {
                    write::finishing(&Board::read(seat.vault, seat.schema), &one.note)
                }),
            Contract::new(note_view::NAME, note_view::VERSION, draws).answer(&note_view::DRAW, |seat, b| {
                block::draw(&b.text, seat.vault, seat.schema, b.note)
            }),
        ]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::new("columns", "Columns", SettingKind::Text, board::COLUMNS).help(
                "from left to right, with commas between. New tasks start in the first, and those in the last are done",
            ),
            Setting::new("folder", "Folder for new tasks", SettingKind::Text, "")
                .help("empty: where most tasks are already, or else Tasks"),
            Setting::new("private", "Keep new tasks off the public website", SettingKind::Flag, "true")
                .help("a new task gets publish: false"),
        ]
    }
}

fn list(seat: &Seat, which: &Which) -> Tasks {
    let wanted = |t: &lorewright_tasks_api::Task| {
        !(which.open && t.done) && which.about.as_ref().is_none_or(|n| t.about.contains(n))
    };
    let all = Board::read(seat.vault, seat.schema)
        .cards
        .into_iter()
        .map(|c| c.task);
    Tasks {
        tasks: all.filter(wanted).collect(),
    }
}

fn from_selection(cx: &ActionCx, ops: &mut Ops) -> Result<String, String> {
    let (Some(i), Some(range)) = (cx.note, cx.selection.clone()) else {
        return Err("Select some text first.".into());
    };
    let here = &cx.vault.notes[i];
    let said = here.body.get(range).unwrap_or_default().trim();
    let first = said.lines().next().unwrap_or_default();
    let bare = first.trim_start_matches(['-', '*', '>', '#', ' ']);
    let title = note::shorten(&write::tidy(bare.trim_start_matches("[ ]")), 80);
    let new = New {
        title: title.trim_end_matches('…'),
        about: vec![here.rel.clone()],
        // The rest of a longer piece goes in the task, so nothing selected is lost.
        text: if said == title { "" } else { said },
        ..Default::default()
    };
    let made = write::add(ops, &Board::read(cx.vault, cx.schema), &new)?;
    Ok(format!("New task: {}", ops.note(&made)?.stem))
}

fn is_open_task(cx: &ActionCx) -> bool {
    cx.note.is_some_and(|i| {
        let note = &cx.vault.notes[i];
        note.is_a(TASK) && (Board::read(cx.vault, cx.schema).card(&note.rel)).is_some_and(|c| !c.task.done)
    })
}

fn finish(cx: &ActionCx, ops: &mut Ops) -> Result<String, String> {
    let note = &cx.vault.notes[cx.note.ok_or("Open a task first.")?];
    let board = Board::read(cx.vault, cx.schema);
    write::place(ops, &board, &note.rel, board.last(), Spot::Usual)?;
    Ok(format!("{} is done", note.stem))
}

/// A status that names no column.
struct Strays;

impl Rule for Strays {
    fn kind(&self) -> &'static str {
        "task in no column"
    }

    fn default_level(&self) -> Level {
        Level::Warning
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let board = cx.shared(|v| Board::read(v, Some(cx.schema)));
        for card in &board.cards {
            if let Some(status) = board::stray_status(&board.columns, &cx.vault.notes[card.index]) {
                let (all, shown) = (board.columns.join(", "), &card.task.status);
                let why = format!(
                    "status '{status}' is no column of the board ({all}), so the card is under {shown}"
                );
                out.push(Finding::new(&card.task.note, why));
            }
        }
    }
}

/// Tasks that wait for each other, so none can ever start.
struct Circles;

impl Rule for Circles {
    fn kind(&self) -> &'static str {
        "tasks wait in a circle"
    }

    fn default_level(&self) -> Level {
        Level::Warning
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let board = cx.shared(|v| Board::read(v, Some(cx.schema)));
        for card in board.cards.iter().filter(|c| board.in_a_circle(c)) {
            let why = "blocked_by leads back to this task, so it can never start";
            out.push(Finding::new(&card.task.note, why));
        }
    }
}

/// `1 task`, `2 tasks`.
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// A note's name, from its path.
fn named(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.trim_end_matches(".md")
}

/// Notes by name, with commas between.
fn names(paths: &[String]) -> String {
    let names: Vec<&str> = paths.iter().map(|p| named(p)).collect();
    names.join(", ")
}

/// `urgent` as a label says it.
fn title_case(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}
