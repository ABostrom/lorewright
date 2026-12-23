//! `tasks` lists what there is to do, and `task` works on one: what a script or an agent uses to ask for
//! the next task, do it and close it.

use lorewright_core::ops::Ops;
use lorewright_core::query;
use lorewright_plugin::clap::{self, CommandFactory, Parser, Subcommand};
use lorewright_plugin::write::Outcome;
use lorewright_plugin::{Args, Command, CommandCx, Effect};
use serde_json::{Value as Json, json};

use crate::board::{Board, Card, PRIORITIES};
use crate::write::{self, New, Spot};
use crate::{count, names};
use lorewright_tasks_api::day;

type Res = Result<String, String>;

const GROUP: &str = "Tasks";

pub const RECIPES: &str = "\
lorewright task next --start --owner Claude    # take the first task that is ready, with its text
lorewright task done \"Draw the pier\"           # close it, and hear what can start now
lorewright tasks --about \"Old Harbour\"         # what is still to be done on a page";

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("tasks", "[--about note] [--owner who] [--ready] [--where q] [--all]: the open tasks, in the board's order", &run_tasks)
            .group(GROUP)
            .args(Args::new(&TasksArgs::command)),
        Command::new("task", "<next|add|start|done|move>: take the next task, make one, or move one along", &run_task)
            .effect(Effect::Writes)
            .group(GROUP)
            .args(Args::new(&TaskArgs::command).effects(&[("next", Effect::WritesWith("--start"))])),
    ]
}

/// The open tasks, in the board's order: by column, the top card first.
#[derive(Parser)]
#[command(
    name = "tasks",
    after_help = "Examples:\n  lorewright tasks --ready --json\n  lorewright tasks --about \"Old Harbour\" --all\n  lorewright tasks --where 'tags == art && priority == high'"
)]
struct TasksArgs {
    /// Only tasks about this note.
    #[arg(long, value_name = "note")]
    about: Option<String>,
    /// Only this person's.
    #[arg(long, value_name = "who")]
    owner: Option<String>,
    /// Only those that could be started now: in the first column, waiting for nothing.
    #[arg(long)]
    ready: bool,
    /// Only tasks this query matches.
    #[arg(long = "where", value_name = "query")]
    where_: Option<String>,
    /// Those that are done as well.
    #[arg(long)]
    all: bool,
}

/// Take the next task, make one, or move one along.
#[derive(Parser)]
#[command(
    name = "task",
    after_help = "Examples:\n  lorewright task next --start --owner Claude --json\n  lorewright task add \"Draw the pier\" --about \"Old Harbour\" --priority high\n  lorewright task done \"Draw the pier\""
)]
struct TaskArgs {
    #[command(subcommand)]
    action: TaskCmd,
}

#[derive(Subcommand)]
enum TaskCmd {
    /// The first task that is ready to start, with its text. Exits 1 when there is none.
    Next {
        /// Whose: theirs, or nobody's yet. Without it, anybody's.
        #[arg(long, value_name = "who")]
        owner: Option<String>,
        /// Only tasks about this note.
        #[arg(long, value_name = "note")]
        about: Option<String>,
        /// Take it: move it to the second column, as `task start` does.
        #[arg(long)]
        start: bool,
    },
    /// Make a task.
    Add {
        /// What there is to do, in a few words: the note's name.
        title: String,
        /// A page it is about; give it again for another.
        #[arg(long, value_name = "note")]
        about: Vec<String>,
        /// A task that has to be done first; give it again for another.
        #[arg(long, value_name = "task")]
        blocked_by: Vec<String>,
        /// How much it matters.
        #[arg(long, value_name = "level", value_parser = PRIORITIES)]
        priority: Option<String>,
        /// Whose it is.
        #[arg(long, value_name = "who")]
        owner: Option<String>,
        /// The day it should be done by, as YYYY-MM-DD.
        #[arg(long, value_name = "day")]
        due: Option<String>,
        /// A tag; give it again for another.
        #[arg(long, value_name = "tag")]
        tag: Vec<String>,
        /// More about it, as Markdown. Lines such as `- [ ] Sketch it` are ticked off on the card.
        #[arg(long, value_name = "text", allow_hyphen_values = true)]
        text: Option<String>,
        /// The column to put it in, instead of the first.
        #[arg(long, value_name = "column")]
        to: Option<String>,
    },
    /// Start a task: move it to the second column.
    Start {
        /// The task.
        task: String,
        /// Whose it is from now on.
        #[arg(long, value_name = "who")]
        owner: Option<String>,
    },
    /// Finish a task: move it to the last column, and say what was waiting only for it.
    Done {
        /// The task.
        task: String,
    },
    /// Move a task to any column.
    Move {
        /// The task.
        task: String,
        /// The column, by name.
        column: String,
    },
}

fn line(card: &Card, with_status: bool) -> String {
    let t = &card.task;
    let mut about = Vec::new();
    if with_status {
        about.push(t.status.clone());
    }
    if t.priority != "normal" {
        about.push(t.priority.clone());
    }
    if !t.owner.is_empty() {
        about.push(t.owner.clone());
    }
    if !t.due.is_empty() && !t.done {
        about.push(format!("due {}", day(&t.due)));
    }
    if !t.about.is_empty() {
        about.push(format!("about {}", names(&t.about)));
    }
    if !t.waiting_for.is_empty() && !t.done {
        about.push(format!("waits for {}", names(&t.waiting_for)));
    }
    match about.is_empty() {
        true => t.name.clone(),
        false => format!("{}  ({})", t.name, about.join("; ")),
    }
}

fn is(owner: &str, card: &Card) -> bool {
    card.task.owner.eq_ignore_ascii_case(owner.trim())
}

/// The path of the note called this.
fn path(cx: &CommandCx, name: &str) -> Res {
    Ok(cx.vault.notes[cx.find(name)?].rel.clone())
}

fn paths(cx: &CommandCx, names: &[String]) -> Result<Vec<String>, String> {
    names.iter().map(|n| path(cx, n)).collect()
}

/// The task called this.
fn task<'a>(cx: &CommandCx, board: &'a Board, name: &str) -> Result<&'a Card, String> {
    let note = path(cx, name)?;
    board
        .card(&note)
        .ok_or_else(|| format!("'{name}' is a note, but not a task"))
}

fn run_tasks(cx: &CommandCx, args: &[String]) -> Res {
    let args: TasksArgs = cx.parse(args)?;
    let about = args.about.map(|n| path(cx, &n)).transpose()?;
    let query = args.where_.map(|q| query::parse(&q)).transpose()?;
    let board = Board::read(cx.vault, cx.schema);
    let wanted = |c: &&Card| {
        (args.all || !c.task.done)
            && (!args.ready || c.task.ready)
            && args.owner.as_ref().is_none_or(|o| is(o, c))
            && about.as_ref().is_none_or(|n| c.task.about.contains(n))
            && (query.as_ref()).is_none_or(|q| query::matches(q, &cx.vault.notes[c.index], cx.schema))
    };
    let found: Vec<&Card> = board.cards.iter().filter(wanted).collect();
    if cx.json {
        let tasks: Vec<_> = found.iter().map(|c| &c.task).collect();
        return Ok(json!({ "tasks": tasks }).to_string());
    }
    if found.is_empty() {
        return Ok("No tasks.".into());
    }
    let mut out = Vec::new();
    let mut last = None;
    for card in found {
        if last != Some(card.column) && !cx.quiet {
            last = Some(card.column);
            out.push(format!("— {}", card.task.status));
        }
        out.push(line(card, cx.quiet));
    }
    Ok(out.join("\n"))
}

fn run_task(cx: &CommandCx, args: &[String]) -> Res {
    let TaskArgs { action } = cx.parse(args)?;
    let board = Board::read(cx.vault, cx.schema);
    match action {
        TaskCmd::Next { owner, about, start } => next(cx, &board, owner.as_deref(), about, start),
        TaskCmd::Add {
            title,
            about,
            blocked_by,
            priority,
            owner,
            due,
            tag,
            text,
            to,
        } => {
            let new = New {
                title: &title,
                column: to.map_or(Ok(0), |c| board.named(&c))?,
                priority: priority.as_deref().unwrap_or_default(),
                owner: owner.as_deref().unwrap_or_default(),
                due: due.as_deref().unwrap_or_default(),
                about: paths(cx, &about)?,
                blocked_by: (blocked_by.iter())
                    .map(|n| task(cx, &board, n).map(|c| c.task.note.clone()))
                    .collect::<Result<_, _>>()?,
                tags: tag,
                text: text.as_deref().unwrap_or_default(),
                given: Vec::new(),
            };
            cx.report_change(&format!("new task: {title}"), |ops| {
                write::add(ops, &board, &new).map(|_| ())
            })
        }
        TaskCmd::Start { task: name, owner } => {
            let card = task(cx, &board, &name)?;
            cx.report_change(&format!("start: {}", card.task.name), |ops| {
                start(ops, &board, card, owner.as_deref())
            })
        }
        TaskCmd::Done { task: name } => done(cx, &board, task(cx, &board, &name)?),
        TaskCmd::Move { task: name, column } => {
            let (card, to) = (task(cx, &board, &name)?, board.named(&column)?);
            let label = format!("{} to {}", card.task.name, board.columns[to]);
            cx.report_change(&label, |ops| {
                write::place(ops, &board, &card.task.note, to, Spot::Usual)
            })
        }
    }
}

/// A board of two columns has nowhere for what is under way: then only the owner changes.
fn start(ops: &mut Ops, board: &Board, card: &Card, owner: Option<&str>) -> Result<(), String> {
    if board.last() > 1 {
        write::place(ops, board, &card.task.note, 1, Spot::Usual)?;
    } else if card.task.done {
        write::place(ops, board, &card.task.note, 0, Spot::Usual)?;
    }
    match owner {
        Some(owner) => write::set(ops, &card.task.note, "owner", owner),
        None => Ok(()),
    }
}

fn next(cx: &CommandCx, board: &Board, owner: Option<&str>, about: Option<String>, take: bool) -> Res {
    let about = about.map(|n| path(cx, &n)).transpose()?;
    let mine = |c: &&Card| {
        owner.is_none_or(|o| c.task.owner.is_empty() || is(o, c))
            && about.as_ref().is_none_or(|n| c.task.about.contains(n))
    };
    let waiting = |c: &&Card| c.column == 0 && !c.task.ready;
    let Some(card) = board.cards.iter().filter(mine).find(|c| c.task.ready) else {
        cx.exit.set(1);
        let held = board.cards.iter().filter(mine).filter(waiting).count();
        return Ok(match held {
            _ if cx.json => json!({ "task": null, "waiting": held }).to_string(),
            0 => "Nothing left to start.".into(),
            n => format!(
                "Nothing is ready to start: {} waiting for others.",
                count(n, "task")
            ),
        });
    };
    let text = crate::board::whole_text(&cx.vault.notes[card.index]);
    let mut now = card.task.clone();
    let mut started = false;
    if take {
        let mut ops = Ops::new(cx.vault, cx.schema, format!("start: {}", card.task.name));
        start(&mut ops, board, card, owner)?;
        let done = cx.apply(ops)?;
        match done.outcome {
            Outcome::Refused => return Err(done.why),
            Outcome::Shown => cx.warn("dry run: not started"),
            _ => started = true,
        }
        if started && board.last() > 1 {
            (now.status, now.ready) = (board.columns[1].clone(), false);
        }
        if let Some(owner) = owner.filter(|_| started) {
            now.owner = owner.trim().into();
        }
    }
    if cx.json {
        let mut o = json!({ "task": now, "text": text });
        if take {
            o["started"] = started.into();
        }
        return Ok(o.to_string());
    }
    let mut out = line(card, false);
    if started && !cx.quiet {
        out.push_str(&format!("\nStarted: it is in {} now.", now.status));
    }
    if !text.is_empty() {
        out.push_str(&format!("\n\n{text}"));
    }
    Ok(out)
}

fn done(cx: &CommandCx, board: &Board, card: &Card) -> Res {
    let note = card.task.note.as_str();
    let said = cx.report_change(&format!("done: {}", card.task.name), |ops| {
        write::place(ops, board, note, board.last(), Spot::Usual)
    })?;
    let freed: Vec<&str> = (board.held_up_by(note))
        .filter(|c| c.column == 0 && c.task.waiting_for == [note])
        .map(|c| c.task.name.as_str())
        .collect();
    if cx.exit.get() != 0 || cx.dry_run {
        return Ok(said);
    }
    if cx.json {
        let mut o: Json = serde_json::from_str(&said).map_err(|e| e.to_string())?;
        o["now_ready"] = freed.into();
        return Ok(o.to_string());
    }
    Ok(match freed.is_empty() || cx.quiet {
        true => said,
        false => format!("{said}\nReady to start now: {}", freed.join(", ")),
    })
}
