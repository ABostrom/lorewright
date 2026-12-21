//! `timeline`, `when`, `between`, `alive`, `date set` and `dates migrate`: history from the
//! command line, through the same core the app's Timeline view uses.

use std::process::ExitCode;

use clap::Subcommand;
use lorewright_core::query;
use lorewright_timeline::{self as timeline, Calendar, How, Mark, Timeline};
use serde_json::{Value as Json, json};

use crate::{Ctx, Res, change};

#[derive(Subcommand)]
pub enum DateCmd {
    /// Set a note's date (or with --end, when it ended). Writes back to the field the date came
    /// from where it can, else `date` / `end`.
    Set {
        /// The note.
        note: String,
        /// The date in the world's form (`2A 450`, `c. 450`, `after [[Event]]`).
        date: String,
        /// Set when it ended instead.
        #[arg(long)]
        end: bool,
    },
}

#[derive(Subcommand)]
pub enum DatesCmd {
    /// Copy `aat-event-start-date` / `aat-event-end-date` into `date` / `end` in the world's own
    /// form. The old keys stay, for the Obsidian plugin.
    Migrate,
}

fn resolve_index(cx: &Ctx, name: &str) -> Res<usize> {
    let n = crate::find(cx, name)?;
    cx.vault
        .index_of(&n.rel)
        .ok_or_else(|| format!("no note called '{name}'"))
}

fn load(cx: &Ctx) -> Res<(Calendar, Timeline)> {
    let cal = Calendar::load(&cx.root)?;
    let tl = Timeline::build(&cx.vault.notes, &cal);
    Ok((cal, tl))
}

fn sure(how: &How) -> &'static str {
    match how {
        How::Exact => "exact",
        How::Around => "roughly",
        How::Age => "age only",
        How::Order => "order only",
        How::Relative { .. } => "relative",
    }
}

fn line(m: &Mark) -> String {
    let when = match &m.end {
        Some(e) => format!("{} – {}", m.start.text, e.text),
        None => m.start.text.clone(),
    };
    let mut s = format!("{when:<28} {}", m.name);
    if m.start.how != How::Exact {
        s.push_str(&format!("  ({})", sure(&m.start.how)));
    }
    s
}

fn short(tl: &Timeline, m: &Mark) -> Json {
    let mut o = json!({
        "name": m.name,
        "when": m.start.text,
        "how": sure(&m.start.how),
    });
    if let Some(e) = &m.end {
        o["until"] = json!(e.text);
    }
    if let Some((a, b)) = m.start.years {
        o["year"] = if a == b { json!(a) } else { json!([a, b]) };
    }
    if let Some(k) = m.start.age {
        o["age"] = json!(tl.ages[k].name);
    }
    if !m.tags.is_empty() {
        o["tags"] = json!(m.tags);
    }
    if !m.accounts.is_empty() {
        o["accounts"] = json!(
            m.accounts
                .iter()
                .map(|a| json!({"teller": a.teller, "when": a.start.text}))
                .collect::<Vec<_>>()
        );
    }
    o
}

fn filter<'a>(cx: &Ctx, marks: Vec<&'a Mark>, where_: Option<&str>) -> Res<Vec<&'a Mark>> {
    let Some(q) = where_ else { return Ok(marks) };
    let e = query::parse(q)?;
    Ok(marks
        .into_iter()
        .filter(|m| query::matches(&e, &cx.vault.notes[m.note], cx.schema.as_ref()))
        .collect())
}

fn print(cx: &Ctx, tl: &Timeline, marks: &[&Mark]) {
    if cx.json {
        println!("{}", Json::Array(marks.iter().map(|m| short(tl, m)).collect()));
        return;
    }
    let mut age = usize::MAX;
    for m in marks {
        let k = m.start.age.unwrap_or(usize::MAX - 1);
        if k != age && !cx.quiet {
            age = k;
            match tl.ages.get(k) {
                Some(a) => println!("— {}{}", a.name, if a.vague { " (order only)" } else { "" }),
                None => println!("— outside the ages"),
            }
        }
        println!("{}", line(m));
    }
}

/// `timeline [--where q] [--from date] [--to date]`
pub fn cmd_timeline(cx: &Ctx, where_: Option<&str>, from: Option<&str>, to: Option<&str>) -> Res<ExitCode> {
    let (cal, tl) = load(cx)?;
    let lo = match from {
        Some(f) => tl.span_of(&cx.vault.notes, &cal, f)?.0,
        None => f64::NEG_INFINITY,
    };
    let hi = match to {
        Some(t) => tl.span_of(&cx.vault.notes, &cal, t)?.1,
        None => f64::INFINITY,
    };
    let marks = filter(cx, tl.between(lo, hi), where_)?;
    print(cx, &tl, &marks);
    if from.is_none() && to.is_none() && !tl.loose.is_empty() && !cx.quiet {
        if cx.json {
            // The JSON list stays a list; undated notes are `lorewright timeline --json` ->
            // nothing extra, so scripts can rely on the shape. Report them on stderr instead.
            eprintln!(
                "{} undated: {}",
                tl.loose.len(),
                tl.loose
                    .iter()
                    .map(|l| l.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        } else {
            println!("— not placed yet");
            for l in &tl.loose {
                println!("{:<28} {}  ({})", "", l.name, l.reason);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// `when <note>`
pub fn cmd_when(cx: &Ctx, note: &str) -> Res<ExitCode> {
    let (_, tl) = load(cx)?;
    let i = resolve_index(cx, note)?;
    if let Some(a) = tl.ages.iter().find(|a| a.note == Some(i)) {
        let span = match (a.start, a.end, a.vague) {
            (Some(s), Some(e), false) => format!("{} – {}", tl.world(s), tl.world(e)),
            _ => "no years (order only)".into(),
        };
        if cx.json {
            println!(
                "{}",
                json!({"name": a.name, "age": true, "when": span, "start": a.start, "end": a.end, "vague": a.vague})
            );
        } else {
            println!("{}: an age, {span}", a.name);
        }
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(m) = tl.mark_of(i) {
        if cx.json {
            println!("{}", short(&tl, m));
        } else {
            println!("{}", line(m));
            if let Some((a, b)) = m.start.years {
                let y = if a == b {
                    format!("{a}")
                } else {
                    format!("{a}–{b}")
                };
                println!("  absolute year {y}, {}", sure(&m.start.how));
            }
            if let Some(k) = m.start.age {
                println!("  in {}", tl.ages[k].name);
            }
            for a in &m.accounts {
                println!("  told by {}: {}", a.teller, a.start.text);
            }
        }
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(l) = tl.loose.iter().find(|l| l.note == i) {
        println!("{}: not placed ({})", l.name, l.reason);
        return Ok(ExitCode::from(1));
    }
    println!("{}: not on the timeline", cx.vault.notes[i].stem);
    Ok(ExitCode::from(1))
}

/// `between <a> <b>`: dates or notes.
pub fn cmd_between(cx: &Ctx, a: &str, b: &str, where_: Option<&str>) -> Res<ExitCode> {
    let (cal, tl) = load(cx)?;
    let (a0, a1) = tl.span_of(&cx.vault.notes, &cal, a)?;
    let (b0, b1) = tl.span_of(&cx.vault.notes, &cal, b)?;
    // Strictly between: after the first ends, before the second starts (when they're notes).
    let (lo, hi) = if a1 <= b0 { (a1, b0) } else { (b1, a0) };
    let marks: Vec<&Mark> = tl
        .between(lo, hi)
        .into_iter()
        .filter(|m| {
            !m.name.eq_ignore_ascii_case(a.trim_matches(['[', ']']))
                && !m.name.eq_ignore_ascii_case(b.trim_matches(['[', ']']))
        })
        .collect();
    let marks = filter(cx, marks, where_)?;
    print(cx, &tl, &marks);
    Ok(ExitCode::SUCCESS)
}

/// `alive <date>`: people whose lives cover it.
pub fn cmd_alive(cx: &Ctx, date: &str, where_: Option<&str>) -> Res<ExitCode> {
    let (cal, tl) = load(cx)?;
    let (u0, u1) = tl.span_of(&cx.vault.notes, &cal, date)?;
    let marks = filter(cx, tl.alive(u0, u1), where_)?;
    if marks.is_empty() && !cx.json {
        println!("No one with a recorded life then.");
        return Ok(ExitCode::SUCCESS);
    }
    print(cx, &tl, &marks);
    Ok(ExitCode::SUCCESS)
}

/// `date set <note> <date> [--end]`
pub fn cmd_date(cx: &Ctx, action: DateCmd) -> Res<ExitCode> {
    let DateCmd::Set { note, date, end } = action;
    let (cal, tl) = load(cx)?;
    let i = resolve_index(cx, &note)?;
    let (field, value) = timeline::write_target(&tl, &cx.vault.notes, &cal, i, end, &date)?;
    let name = cx.vault.notes[i].stem.clone();
    change(cx, &format!("date {name}"), |ops| match value.parse::<f64>() {
        Ok(y) => ops.set_number(&name, &field, y),
        _ => ops.set(&name, &field, &[value]),
    })
}

/// `dates migrate`
pub fn cmd_dates(cx: &Ctx, action: DatesCmd) -> Res<ExitCode> {
    let DatesCmd::Migrate = action;
    let cal = Calendar::load(&cx.root)?;
    let plan = timeline::migrate(&cx.vault.notes, &cal);
    if plan.is_empty() {
        println!("Nothing to migrate.");
        return Ok(ExitCode::SUCCESS);
    }
    change(cx, "dates migrate", |ops| {
        for (rel, field, value) in &plan {
            match value.parse::<f64>() {
                Ok(y) => ops.set_number(rel, field, y)?,
                Err(_) => ops.set(rel, field, std::slice::from_ref(value))?,
            }
        }
        Ok(())
    })
}
