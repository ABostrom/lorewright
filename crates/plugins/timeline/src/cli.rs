//! `timeline`, `when`, `between`, `alive`, `date set` and `dates migrate`: history from the
//! command line, through the same model the Timeline panel uses.

use lorewright_core::query;
use lorewright_plugin::clap::{self, CommandFactory, Parser, Subcommand};
use lorewright_plugin::{Args, Command, CommandCx, Effect};
use serde_json::{Value as Json, json};

use lorewright_calendar_model::timeline::{self as model, Calendar, How, Mark, Timeline};

type Res<T> = Result<T, String>;

const GROUP: &str = "Timeline";

pub fn commands() -> Vec<Command> {
    vec![
        Command {
            name: "timeline",
            about: "[--where q] [--from date] [--to date]: dated notes in order (ages, events, lives), in the world's own dates",
            help: "",
            effect: Effect::Reads,
            group: GROUP,
            args: Some(Args {
                clap: TimelineArgs::command,
                effects: &[],
            }),
            run: run_timeline,
        },
        Command {
            name: "when",
            about: "<note>: when a note happened, in world form and as the absolute year, and how sure it is",
            help: "",
            effect: Effect::Reads,
            group: GROUP,
            args: Some(Args {
                clap: WhenArgs::command,
                effects: &[],
            }),
            run: run_when,
        },
        Command {
            name: "between",
            about: "<a> <b> [--where q]: what happened between two dates or notes",
            help: "",
            effect: Effect::Reads,
            group: GROUP,
            args: Some(Args {
                clap: BetweenArgs::command,
                effects: &[],
            }),
            run: run_between,
        },
        Command {
            name: "alive",
            about: "<date> [--where q]: who was alive at a date (or during a note's span)",
            help: "",
            effect: Effect::Reads,
            group: GROUP,
            args: Some(Args {
                clap: AliveArgs::command,
                effects: &[],
            }),
            run: run_alive,
        },
        Command {
            name: "date",
            about: "<set>: change a note's date",
            help: "",
            effect: Effect::Writes,
            group: GROUP,
            args: Some(Args {
                clap: DateArgs::command,
                effects: &[],
            }),
            run: run_date,
        },
        Command {
            name: "dates",
            about: "<migrate>: work on dates across the vault",
            help: "",
            effect: Effect::Writes,
            group: GROUP,
            args: Some(Args {
                clap: DatesArgs::command,
                effects: &[],
            }),
            run: run_dates,
        },
    ]
}

/// Dated notes in order (ages, events, lives), in the world's own dates.
#[derive(Parser)]
#[command(
    name = "timeline",
    after_help = "Examples:\n  lorewright timeline --where character --from '2A 400' --to '2A 500' --json"
)]
struct TimelineArgs {
    /// Only notes this query matches.
    #[arg(long = "where", value_name = "query")]
    where_: Option<String>,
    /// From this date or note.
    #[arg(long, value_name = "date or note")]
    from: Option<String>,
    /// Up to this date or note.
    #[arg(long, value_name = "date or note")]
    to: Option<String>,
}

/// When a note happened: its date in world form, the absolute year, and how sure it is.
#[derive(Parser)]
#[command(
    name = "when",
    after_help = "Examples:\n  lorewright when \"Fall of Ashford\" --json"
)]
struct WhenArgs {
    /// A dated note.
    note: String,
}

/// What happened between two dates or notes.
#[derive(Parser)]
#[command(
    name = "between",
    after_help = "Examples:\n  lorewright between \"Fall of Ashford\" \"2A 500\" --where event"
)]
struct BetweenArgs {
    /// A date (`2A 450`, `11500`) or a dated note.
    a: String,
    /// Another date or dated note.
    b: String,
    /// Only notes this query matches.
    #[arg(long = "where", value_name = "query")]
    where_: Option<String>,
}

/// Who was alive at a date (or during a note's span).
#[derive(Parser)]
#[command(
    name = "alive",
    after_help = "Examples:\n  lorewright alive '2A 450' --where 'house == [[House Vey]]'"
)]
struct AliveArgs {
    /// A date (`2A 450`) or a note, for its span.
    date: String,
    /// Only people this query matches.
    #[arg(long = "where", value_name = "query")]
    where_: Option<String>,
}

/// Change a note's date.
#[derive(Parser)]
#[command(
    name = "date",
    after_help = "Examples:\n  lorewright date set \"Fall of Ashford\" '2A 452' --dry-run"
)]
struct DateArgs {
    #[command(subcommand)]
    action: DateCmd,
}

#[derive(Subcommand)]
enum DateCmd {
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

/// Work on dates across the vault.
#[derive(Parser)]
#[command(
    name = "dates",
    after_help = "Examples:\n  lorewright dates migrate --dry-run"
)]
struct DatesArgs {
    #[command(subcommand)]
    action: DatesCmd,
}

#[derive(Subcommand)]
enum DatesCmd {
    /// Copy `aat-event-start-date` / `aat-event-end-date` into `date` / `end` in the world's own
    /// form. The old keys stay, for the Obsidian plugin.
    Migrate,
}

fn load(cx: &CommandCx) -> Res<(Calendar, Timeline)> {
    let cal = Calendar::load(cx.root)?;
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

fn filter<'a>(cx: &CommandCx, marks: Vec<&'a Mark>, where_: Option<&str>) -> Res<Vec<&'a Mark>> {
    let Some(q) = where_ else { return Ok(marks) };
    let e = query::parse(q)?;
    Ok(marks
        .into_iter()
        .filter(|m| query::matches(&e, &cx.vault.notes[m.note], cx.schema))
        .collect())
}

fn list(cx: &CommandCx, tl: &Timeline, marks: &[&Mark]) -> Vec<String> {
    if cx.json {
        return vec![Json::Array(marks.iter().map(|m| short(tl, m)).collect()).to_string()];
    }
    let mut out = Vec::new();
    let mut age = usize::MAX;
    for m in marks {
        let k = m.start.age.unwrap_or(usize::MAX - 1);
        if k != age && !cx.quiet {
            age = k;
            match tl.ages.get(k) {
                Some(a) => out.push(format!(
                    "— {}{}",
                    a.name,
                    if a.vague { " (order only)" } else { "" }
                )),
                None => out.push("— outside the ages".into()),
            }
        }
        out.push(line(m));
    }
    out
}

/// `timeline [--where q] [--from date] [--to date]`
fn run_timeline(cx: &CommandCx, args: &[String]) -> Res<String> {
    let TimelineArgs { where_, from, to } = cx.parse(args)?;
    let (from, to) = (from.as_deref(), to.as_deref());
    let (cal, tl) = load(cx)?;
    let lo = match from {
        Some(f) => tl.span_of(&cx.vault.notes, &cal, f)?.0,
        None => f64::NEG_INFINITY,
    };
    let hi = match to {
        Some(t) => tl.span_of(&cx.vault.notes, &cal, t)?.1,
        None => f64::INFINITY,
    };
    let marks = filter(cx, tl.between(lo, hi), where_.as_deref())?;
    let mut out = list(cx, &tl, &marks);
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
            out.push("— not placed yet".into());
            for l in &tl.loose {
                out.push(format!("{:<28} {}  ({})", "", l.name, l.reason));
            }
        }
    }
    Ok(out.join("\n"))
}

/// `when <note>`
fn run_when(cx: &CommandCx, args: &[String]) -> Res<String> {
    let WhenArgs { note } = cx.parse(args)?;
    let (_, tl) = load(cx)?;
    let i = cx.find(&note)?;
    if let Some(a) = tl.ages.iter().find(|a| a.note == Some(i)) {
        let span = match (a.start, a.end, a.vague) {
            (Some(s), Some(e), false) => format!("{} – {}", tl.world(s), tl.world(e)),
            _ => "no years (order only)".into(),
        };
        if cx.json {
            return Ok(json!({"name": a.name, "age": true, "when": span, "start": a.start, "end": a.end, "vague": a.vague}).to_string());
        }
        return Ok(format!("{}: an age, {span}", a.name));
    }
    if let Some(m) = tl.mark_of(i) {
        if cx.json {
            return Ok(short(&tl, m).to_string());
        }
        let mut out = vec![line(m)];
        if let Some((a, b)) = m.start.years {
            let y = if a == b {
                format!("{a}")
            } else {
                format!("{a}–{b}")
            };
            out.push(format!("  absolute year {y}, {}", sure(&m.start.how)));
        }
        if let Some(k) = m.start.age {
            out.push(format!("  in {}", tl.ages[k].name));
        }
        for a in &m.accounts {
            out.push(format!("  told by {}: {}", a.teller, a.start.text));
        }
        return Ok(out.join("\n"));
    }
    if let Some(l) = tl.loose.iter().find(|l| l.note == i) {
        cx.exit.set(1);
        return Ok(format!("{}: not placed ({})", l.name, l.reason));
    }
    cx.exit.set(1);
    Ok(format!("{}: not on the timeline", cx.vault.notes[i].stem))
}

/// `between <a> <b>`: dates or notes.
fn run_between(cx: &CommandCx, args: &[String]) -> Res<String> {
    let BetweenArgs { a, b, where_ } = cx.parse(args)?;
    let (cal, tl) = load(cx)?;
    let (a0, a1) = tl.span_of(&cx.vault.notes, &cal, &a)?;
    let (b0, b1) = tl.span_of(&cx.vault.notes, &cal, &b)?;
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
    let marks = filter(cx, marks, where_.as_deref())?;
    Ok(list(cx, &tl, &marks).join("\n"))
}

/// `alive <date>`: people whose lives cover it.
fn run_alive(cx: &CommandCx, args: &[String]) -> Res<String> {
    let AliveArgs { date, where_ } = cx.parse(args)?;
    let (cal, tl) = load(cx)?;
    let (u0, u1) = tl.span_of(&cx.vault.notes, &cal, &date)?;
    let marks = filter(cx, tl.alive(u0, u1), where_.as_deref())?;
    if marks.is_empty() && !cx.json {
        return Ok("No one with a recorded life then.".into());
    }
    Ok(list(cx, &tl, &marks).join("\n"))
}

/// `date set <note> <date> [--end]`
fn run_date(cx: &CommandCx, args: &[String]) -> Res<String> {
    let DateArgs {
        action: DateCmd::Set { note, date, end },
    } = cx.parse(args)?;
    let (cal, tl) = load(cx)?;
    let i = cx.find(&note)?;
    let (field, value) = model::write_target(&tl, &cx.vault.notes, &cal, i, end, &date)?;
    let name = cx.vault.notes[i].stem.clone();
    cx.report_change(&format!("date {name}"), |ops| match value.parse::<f64>() {
        Ok(y) => ops.set_number(&name, &field, y),
        _ => ops.set(&name, &field, &[value]),
    })
}

/// `dates migrate`
fn run_dates(cx: &CommandCx, args: &[String]) -> Res<String> {
    let DatesArgs {
        action: DatesCmd::Migrate,
    } = cx.parse(args)?;
    let cal = Calendar::load(cx.root)?;
    let plan = model::migrate(&cx.vault.notes, &cal);
    if plan.is_empty() {
        return Ok("Nothing to migrate.".into());
    }
    cx.report_change("dates migrate", |ops| {
        for (rel, field, value) in &plan {
            match value.parse::<f64>() {
                Ok(y) => ops.set_number(rel, field, y)?,
                Err(_) => ops.set(rel, field, std::slice::from_ref(value))?,
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_core::Vault;

    fn vault() -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        for (rel, text) in [
            (
                "The First Age.md",
                "---\ncomponents: [era]\ncode: 1A\ndate: 0\nend: 300\n---\n",
            ),
            ("The Long Frost.md", "---\ncomponents: [event]\ndate: 120\n---\n"),
            ("Millford.md", "---\ncomponents: [settlement]\n---\n"),
        ] {
            std::fs::create_dir_all(dir.path().join("docs")).unwrap();
            std::fs::write(dir.path().join("docs").join(rel), text).unwrap();
        }
        let v = Vault::open(dir.path()).unwrap();
        (dir, v)
    }

    /// Run a command as the CLI does: what it prints, and its exit code.
    fn run(command: &str, words: &[&str]) -> (Res<String>, u8) {
        let (dir, v) = vault();
        let cx = CommandCx {
            root: dir.path(),
            vault: &v,
            schema: None,
            json: false,
            dry_run: true,
            force: false,
            quiet: false,
            command,
            exit: Default::default(),
        };
        let c = commands().into_iter().find(|c| c.name == command).unwrap();
        let args: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        let out = c.call(&cx, &args);
        (out, cx.exit.get())
    }

    #[test]
    fn a_dated_note_prints_and_an_undated_one_exits_1() {
        let (out, code) = run("when", &["The Long Frost"]);
        assert!(out.unwrap().contains("The Long Frost"));
        assert_eq!(code, 0);
        let (out, code) = run("when", &["Millford"]);
        assert_eq!(out.unwrap(), "Millford: not on the timeline");
        assert_eq!(code, 1);
    }

    #[test]
    fn a_bad_word_is_an_error() {
        let (out, _) = run("timeline", &["--bogus"]);
        assert!(out.unwrap_err().contains("--bogus"));
        let (out, _) = run("when", &["Milford"]);
        assert_eq!(
            out.unwrap_err(),
            "no note called 'Milford' (did you mean 'Millford'?)"
        );
    }

    #[test]
    fn setting_a_date_reports_like_the_built_in_commands() {
        let (out, code) = run("date", &["set", "The Long Frost", "130"]);
        let out = out.unwrap();
        assert!(out.contains("+date: 130"), "{out}");
        assert!(out.ends_with("dry-run: 1 file(s)"), "{out}");
        assert_eq!(code, 0);
    }
}
