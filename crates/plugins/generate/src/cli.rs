//! `lorewright gen`: draft notes from the vault's generators and pipelines, change the draft
//! between calls, and lock it in. The engine is `lorewright-gen`; the Generate panel does the same.

use std::collections::BTreeMap;
use std::path::PathBuf;

use lorewright_core::ops::Ops;
use lorewright_gen::{Choice, Choices, Generators, Rng, existing, pipeline};
use lorewright_map_data::map;
use lorewright_plugin::clap::{self, CommandFactory, Parser};
use lorewright_plugin::{Args, Command, CommandCx, Effect};
use serde_json::json;

type Res<T> = Result<T, String>;

/// The most notes a stage may be asked for at once.
const MOST: usize = 100;

pub fn commands() -> Vec<Command> {
    vec![Command::new("gen", "<run> [--from note] [--at x,y] [--seed n] [--choices key.field] [--lock]: make notes with the vault's generators; nothing is written until --lock", &run_gen).effect(Effect::WritesWith("--lock")).group("Generators").args(Args::new(&GenArgs::command))]
}

/// Make notes with the vault's generators and pipelines (the generators plugin). Shows the draft
/// and its conflicts; nothing is written until --lock. Keep a draft between calls with --save and
/// --request, changing it with --pin, --reroll, --off and --fix. --choices says what a field could be.
#[derive(Parser)]
#[command(
    name = "gen",
    after_help = "Examples:\n  lorewright gen list\n  lorewright gen village --from Greyvale --seed 7 --save draft.json\n  lorewright gen --request draft.json --choices village.0.trade\n  lorewright gen --request draft.json --reroll inn --save draft.json\n  lorewright gen --request draft.json --lock"
)]
struct GenArgs {
    /// A pipeline, generator or trait (`gen:<name>` for a generator that shares a pipeline's name).
    /// `list` lists them, and the vault's lists; `check` checks the vault's generator files.
    run: Option<String>,
    /// After `list`: a list of the vault's (`.lorewright/lists/<name>.toml`), to show its entries.
    #[arg(value_name = "list")]
    list: Option<String>,
    /// With `list <list>`: roll this many of its entries instead of showing them all.
    #[arg(long, value_name = "n", requires = "list")]
    roll: Option<usize>,
    /// The note to start from (a city, a house...).
    #[arg(long, value_name = "note")]
    from: Option<String>,
    /// Random seed, for a draft you can make again.
    #[arg(long, value_name = "n")]
    seed: Option<u64>,
    /// Switch an optional stage off (repeatable).
    #[arg(long, value_name = "stage")]
    off: Vec<String>,
    /// Give a field by hand: key.field=value (values split on ';'). Repeatable.
    #[arg(long, value_name = "key.field=value")]
    pin: Vec<String>,
    /// Take back a field given by hand: key.field. Repeatable.
    #[arg(long, value_name = "key.field")]
    unpin: Vec<String>,
    /// Reroll one draft by key, or one field of it by key.field, leaving the rest (repeatable).
    #[arg(long, value_name = "key")]
    reroll: Vec<String>,
    /// Show what a field of the draft could be instead (key.field), to give one with --pin.
    #[arg(long, value_name = "key.field", conflicts_with_all = ["lock", "each"])]
    choices: Option<String>,
    /// Apply a conflict's fixer: conflict=fixer (repeatable).
    #[arg(long, value_name = "conflict=fixer")]
    fix: Vec<String>,
    /// Fill a place in the draft with a note the vault has: key=note (`folk.0=Edda`). `key=` drafts a new
    /// one there again. Repeatable.
    #[arg(long = "use", value_name = "key=note")]
    use_: Vec<String>,
    /// How many new notes a stage makes for each it starts from: stage=2 or stage=1-3 (repeatable).
    #[arg(long, value_name = "stage=n")]
    count: Vec<String>,
    /// Start from a saved request (JSON).
    #[arg(long, value_name = "file.json")]
    request: Option<PathBuf>,
    /// Save the request (after the changes above) to a file.
    #[arg(long, value_name = "file.json")]
    save: Option<PathBuf>,
    /// Write the drafts as notes, in one transaction.
    #[arg(long)]
    lock: bool,
    /// Make it at a point on the world map ("x,y" fractions): it reads its surroundings there,
    /// and locking in places it on the map.
    #[arg(long, value_name = "x,y")]
    at: Option<String>,
    /// Dry-run it from every note with this trait and list the gaps in the lore it ran into.
    #[arg(long, value_name = "trait")]
    each: Option<String>,
}

fn lines(all: impl IntoIterator<Item = String>) -> String {
    all.into_iter().collect::<Vec<_>>().join("\n")
}

fn run_gen(cx: &CommandCx, args: &[String]) -> Res<String> {
    let GenArgs {
        run,
        list,
        roll,
        from,
        seed,
        off,
        pin,
        unpin,
        reroll,
        choices,
        fix,
        use_,
        count,
        request,
        save,
        lock,
        at,
        each,
    } = cx.parse(args)?;
    let g = Generators::new(cx.root);
    match run.as_deref() {
        Some("list") if list.is_some() => {
            let rng = seed.map_or_else(Rng::from_time, Rng::new);
            return entries(cx, &g, &list.unwrap_or_default(), roll, rng);
        }
        _ if list.is_some() => {
            return Err("only `gen list` takes a second name: the list to show".into());
        }
        Some("list") => {
            let cat = g.catalog()?;
            if cx.json {
                return serde_json::to_string(&cat).map_err(|e| e.to_string());
            }
            let lists = g.lists()?.into_iter().map(|(name, n)| {
                let entries = if n == 1 { "entry" } else { "entries" };
                format!("{:<10} {name:<24} {n} {entries}", "list")
            });
            return Ok(lines(
                cat.iter()
                    .map(|e| format!("{:<10} {:<24} {}", e.kind, e.id, e.description))
                    .chain(lists),
            ));
        }
        Some("check") => {
            let problems = g.check(cx.schema)?;
            if !problems.is_empty() {
                cx.exit.set(1);
            }
            return Ok(lines(problems.iter().map(|p| p.to_string())));
        }
        _ => {}
    }
    let mut req: pipeline::Request = match &request {
        Some(p) => serde_json::from_str(&std::fs::read_to_string(p).map_err(|e| e.to_string())?)
            .map_err(|e| format!("{}: {e}", p.display()))?,
        None => pipeline::Request {
            seed: Rng::from_time().next_u64(),
            ..Default::default()
        },
    };
    if let Some(r) = run {
        req.run = r;
    }
    if req.run.is_empty() {
        return Err("name a pipeline or generator (or `list`)".into());
    }
    if from.is_some() {
        req.from = from;
    }
    if let Some(s) = seed {
        req.seed = s;
    }
    if let Some(a) = &at {
        req.at = Some(map::point(a)?);
    }
    for o in off {
        if !req.off.contains(&o) {
            req.off.push(o);
        }
    }
    for u in use_ {
        let (key, note) = (u.split_once('=')).ok_or(format!("--use wants key=note: {u}"))?;
        req = match note.trim() {
            "" => existing::make_new(&req, key),
            note => existing::use_note(&req, key, note),
        };
    }
    for c in count {
        let (stage, n) = counted(&c).ok_or(format!("--count wants stage=2 or stage=1-3: {c}"))?;
        let stages = g.stages(&req.run)?;
        if !stages.iter().any(|s| s == stage) {
            return Err(format!(
                "no stage called '{stage}' (there is {})",
                stages.join(", ")
            ));
        }
        req.counts.insert(stage.into(), n);
    }
    for p in pin {
        let (target, value) = p
            .split_once('=')
            .ok_or(format!("--pin wants key.field=value: {p}"))?;
        let (key, field) = target
            .rsplit_once('.')
            .ok_or(format!("--pin wants key.field=value: {p}"))?;
        let values = value
            .split(';')
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .collect();
        req = pipeline::pin(&req, key, field, values);
    }
    for p in unpin {
        let (key, field) = field_of(&p).ok_or(format!("--unpin wants key.field: {p}"))?;
        req = pipeline::unpin(&req, key, field);
    }
    for k in reroll {
        req = match field_of(&k) {
            Some((key, field)) => g.reroll_field(cx.vault, cx.schema, &req, key, field)?,
            None => g.reroll(&req, &k),
        };
    }
    for f in fix {
        let (c, fixer) = f
            .rsplit_once('=')
            .ok_or(format!("--fix wants conflict=fixer: {f}"))?;
        req = g.fix(&req, c, fixer)?;
    }
    if let Some(p) = &save {
        std::fs::write(p, serde_json::to_string_pretty(&req).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    }
    if let Some(c) = &choices {
        let (key, field) = field_of(c).ok_or(format!("--choices wants key.field: {c}"))?;
        let mut ops = Ops::new(cx.vault, cx.schema, "gen choices");
        let found = g.choices(&mut ops, &req, key, field)?;
        return match cx.json {
            true => serde_json::to_string(&found).map_err(|e| e.to_string()),
            false => Ok(offered(&found)),
        };
    }
    if let Some(t) = &each {
        return gaps(cx, &g, &req, t);
    }
    if lock {
        return lock_in(cx, &g, &req);
    }
    preview(cx, &g, &req)
}

/// `folk=2` or `folk=1-3` as the stage and how many.
fn counted(text: &str) -> Option<(&str, [usize; 2])> {
    let (stage, n) = text.split_once('=')?;
    let (low, high) = n.split_once('-').unwrap_or((n, n));
    let (low, high) = (low.trim().parse().ok()?, high.trim().parse().ok()?);
    (low <= high && high <= MOST).then_some((stage.trim(), [low, high]))
}

/// `village.0/folk.1.mood` as the draft's key and the field. A key alone ends in a number.
fn field_of(target: &str) -> Option<(&str, &str)> {
    let (key, field) = target.rsplit_once('.')?;
    let is_key = |k: &str| {
        let number = k.rsplit_once('.').map(|(_, n)| n);
        number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    (!field.is_empty() && is_key(key)).then_some((key, field))
}

/// What a field could be, a line each.
fn offered(c: &Choices) -> String {
    let mut out = numbered(&c.choices);
    if let Some([low, high]) = c.range {
        out.push(format!("a number from {low} to {high}"));
    } else if out.is_empty() {
        out.push(format!(
            "nothing says what {} may be: give any value with --pin",
            c.field
        ));
    } else if c.several {
        out.push("It may have several: --pin key.field=\"a; b\"".into());
    }
    lines(out)
}

/// Entries with their numbers, and their weights where those differ.
fn numbered(all: &[Choice]) -> Vec<String> {
    let even = all.windows(2).all(|two| two[0].weight == two[1].weight);
    let line = |(i, c): (usize, &Choice)| match even {
        true => format!("{:>3}  {}", i + 1, c.value),
        false => format!("{:>3}  {}  (weight {})", i + 1, c.value, c.weight),
    };
    all.iter().enumerate().map(line).collect()
}

/// A list on its own: its entries, or `roll` of them drawn by weight.
fn entries(cx: &CommandCx, g: &Generators, name: &str, roll: Option<usize>, mut rng: Rng) -> Res<String> {
    let list = g.list(name)?;
    if let Some(n) = roll {
        let rolled = list.roll(&mut rng, n);
        return match cx.json {
            true => serde_json::to_string(&rolled).map_err(|e| e.to_string()),
            false => Ok(lines(rolled)),
        };
    }
    match cx.json {
        true => serde_json::to_string(&list.choices()).map_err(|e| e.to_string()),
        false => Ok(lines(numbered(&list.choices()))),
    }
}

/// Dry-run `req` from every note with trait `t`: every gap, with the notes that ran into it.
fn gaps(cx: &CommandCx, g: &Generators, req: &pipeline::Request, t: &str) -> Res<String> {
    let mut gaps: BTreeMap<String, Vec<String>> = Default::default();
    let starts: Vec<String> = cx
        .vault
        .notes
        .iter()
        .filter(|n| n.traits.iter().any(|c| c == t))
        .map(|n| n.stem.clone())
        .collect();
    for s in &starts {
        let mut r = req.clone();
        r.from = Some(s.clone());
        let mut ops = Ops::new(cx.vault, cx.schema, "gen gaps");
        match g.run(&mut ops, &r) {
            Ok(out) => {
                for m in &out.drafts {
                    for gap in &m.draft.gaps {
                        let e = gaps.entry(gap.clone()).or_default();
                        if !e.contains(s) {
                            e.push(s.clone());
                        }
                    }
                }
            }
            Err(e) => gaps.entry(format!("can't run: {e}")).or_default().push(s.clone()),
        }
    }
    if cx.json {
        return serde_json::to_string(&gaps).map_err(|e| e.to_string());
    }
    let mut out: Vec<String> = gaps
        .iter()
        .map(|(gap, from)| format!("{gap}  ({})", from.join(", ")))
        .collect();
    out.push(format!("{} gap(s) from {} {t} note(s)", gaps.len(), starts.len()));
    Ok(lines(out))
}

/// Write the drafts as notes, and place them on the map, as one change.
fn lock_in(cx: &CommandCx, g: &Generators, req: &pipeline::Request) -> Res<String> {
    let label = format!("gen {}", req.run);
    cx.report_change(&label, |ops| {
        let out = g.run(ops, req)?;
        if let Some(why) = out.conflicts.iter().find_map(|c| c.refusal()) {
            return Err(why);
        }
        ops.log.push(format!(
            "made {}",
            out.drafts
                .iter()
                .filter(|m| !m.existing)
                .map(|m| m.draft.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        // On the maps in the same change, so --dry-run shows it and undo takes it back.
        let placed = g.place(ops, req, &out)?;
        if !placed.is_empty() {
            ops.log.push(format!("placed {} on the map", placed.join(", ")));
        }
        Ok(())
    })
}

/// Show the drafts, their conflicts and the gaps they ran into; write nothing.
fn preview(cx: &CommandCx, g: &Generators, req: &pipeline::Request) -> Res<String> {
    let mut ops = Ops::new(cx.vault, cx.schema, "gen preview");
    let out = g.run(&mut ops, req)?;
    let plan = cx.try_out(ops)?;
    if cx.json {
        let o = json!({"request": req, "drafts": out.drafts, "conflicts": out.conflicts,
                       "found": out.found, "changes": out.changes,
                       "errors_before": plan.errors_before, "errors_after": plan.errors_after});
        return Ok(o.to_string());
    }
    let mut said: Vec<String> = (out.found.iter())
        .map(|f| format!("= {} of {} already: {}", f.stage, f.of, f.notes.join(", ")))
        .collect();
    for m in &out.drafts {
        let d = &m.draft;
        let name = if d.name.is_empty() {
            "(no name)"
        } else {
            d.name.as_str()
        };
        said.push(format!(
            "{:<12} {name}  [{}] in {}{}",
            m.key,
            d.traits.join(", "),
            d.folder,
            if m.existing { "  (existing note)" } else { "" }
        ));
        for (k, v) in &d.fields {
            if k != "status" {
                said.push(format!("{:<12}   {k}: {}", "", v.join("; ")));
            }
        }
    }
    for c in &out.changes {
        let was = match c.was.is_empty() {
            true => String::new(),
            false => format!(" (was {})", c.was.join("; ")),
        };
        said.push(format!("~ {}.{}: {}{was}", c.note, c.field, c.now.join("; ")));
    }
    for c in &out.conflicts {
        said.push(format!(
            "! {}  {}  (fix: {})",
            c.id,
            c.message,
            c.fixers.join(", ")
        ));
    }
    let mut gaps: Vec<&String> = out.drafts.iter().flat_map(|m| &m.draft.gaps).collect();
    gaps.sort();
    gaps.dedup();
    for g in gaps {
        said.push(format!("? gap: {g}"));
    }
    if plan.errors_after > plan.errors_before {
        said.push(format!(
            "! vault check: {} new error(s) once written",
            plan.errors_after - plan.errors_before
        ));
    }
    said.push(format!(
        "seed {}. Nothing written: add --lock to write it.",
        req.seed
    ));
    Ok(lines(said))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_told_from_a_draft() {
        assert_eq!(field_of("village.0"), None);
        assert_eq!(field_of("village.0/folk.12"), None);
        assert_eq!(
            field_of("village.0/folk.1.mood"),
            Some(("village.0/folk.1", "mood"))
        );
        assert_eq!(field_of("mood"), None);
    }

    #[test]
    fn a_count_is_a_number_or_two() {
        assert_eq!(counted("folk=2"), Some(("folk", [2, 2])));
        assert_eq!(counted("folk = 0-3"), Some(("folk", [0, 3])));
        for wrong in ["folk", "folk=", "folk=3-1", "folk=-1", "folk=1000"] {
            assert_eq!(counted(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn words_it_cant_use_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("docs")).unwrap();
        let vault = lorewright_core::Vault::open(dir.path()).unwrap();
        let run = |words: &[&str]| {
            let cx = CommandCx::new(dir.path(), &vault, None, "gen");
            let args: Vec<String> = words.iter().map(|w| w.to_string()).collect();
            run_gen(&cx, &args)
        };
        assert_eq!(run(&[]).unwrap_err(), "name a pipeline or generator (or `list`)");
        assert_eq!(
            run(&["village", "--pin", "name"]).unwrap_err(),
            "--pin wants key.field=value: name"
        );
        assert_eq!(
            run(&["village", "--choices", "village.0"]).unwrap_err(),
            "--choices wants key.field: village.0"
        );
        assert!(
            run(&["village", "moods"])
                .unwrap_err()
                .contains("only `gen list`")
        );
        assert!(
            run(&["list", "moods"])
                .unwrap_err()
                .contains("this vault has none")
        );
        assert!(run(&["village", "--at", "here"]).is_err());
        assert!(run(&["village", "--seed", "1"]).is_err());
    }
}
