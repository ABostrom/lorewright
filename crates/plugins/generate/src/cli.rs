//! `lorewright gen`: draft notes from the vault's generators and pipelines, change the draft
//! between calls, and lock it in. The engine is `lorewright-gen`; the Generate panel does the same.

use std::collections::BTreeMap;
use std::path::PathBuf;

use lorewright_core::ops::Ops;
use lorewright_gen::{Generators, Rng, pipeline};
use lorewright_map_data::map;
use lorewright_plugin::clap::{self, CommandFactory, Parser};
use lorewright_plugin::{Args, Command, CommandCx, Effect};
use serde_json::json;

type Res<T> = Result<T, String>;

pub fn commands() -> Vec<Command> {
    vec![Command {
        name: "gen",
        about: "<run> [--from note] [--at x,y] [--seed n] [--lock]: make notes with the vault's generators; nothing is written until --lock",
        help: "",
        effect: Effect::WritesWith("--lock"),
        group: "Generators",
        args: Some(Args {
            clap: GenArgs::command,
            effects: &[],
        }),
        run: run_gen,
    }]
}

/// Make notes with the vault's generators and pipelines (the generators plugin). Shows the draft
/// and its conflicts; nothing is written until --lock. Keep a draft between calls with --save and
/// --request, changing it with --pin, --reroll, --off and --fix.
#[derive(Parser)]
#[command(
    name = "gen",
    after_help = "Examples:\n  lorewright gen list\n  lorewright gen village --from Greyvale --seed 7 --save draft.json\n  lorewright gen --request draft.json --reroll inn --save draft.json\n  lorewright gen --request draft.json --lock"
)]
struct GenArgs {
    /// A pipeline, generator or trait (`gen:<name>` for a generator that shares a pipeline's name).
    /// `list` lists them; `check` checks the vault's generator files.
    run: Option<String>,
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
    /// Reroll one draft by key (repeatable).
    #[arg(long, value_name = "key")]
    reroll: Vec<String>,
    /// Apply a conflict's fixer: conflict=fixer (repeatable).
    #[arg(long, value_name = "conflict=fixer")]
    fix: Vec<String>,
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
        from,
        seed,
        off,
        pin,
        reroll,
        fix,
        request,
        save,
        lock,
        at,
        each,
    } = cx.parse(args)?;
    let g = Generators::new(cx.root);
    match run.as_deref() {
        Some("list") => {
            let cat = g.catalog()?;
            if cx.json {
                return serde_json::to_string(&cat).map_err(|e| e.to_string());
            }
            return Ok(lines(
                cat.iter()
                    .map(|e| format!("{:<10} {:<24} {}", e.kind, e.id, e.description)),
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
    for k in reroll {
        req = g.reroll(&req, &k);
    }
    for f in fix {
        let (c, fixer) = f
            .split_once('=')
            .ok_or(format!("--fix wants conflict=fixer: {f}"))?;
        req = g.fix(&req, c, fixer)?;
    }
    if let Some(p) = &save {
        std::fs::write(p, serde_json::to_string_pretty(&req).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    }
    if let Some(t) = &each {
        return gaps(cx, &g, &req, t);
    }
    if lock {
        return lock_in(cx, &g, &req);
    }
    preview(cx, &g, &req)
}

/// Dry-run `req` from every note with trait `t`: every gap, with the notes that ran into it.
fn gaps(cx: &CommandCx, g: &Generators, req: &pipeline::Request, t: &str) -> Res<String> {
    let mut gaps: BTreeMap<String, Vec<String>> = Default::default();
    let starts: Vec<String> = cx
        .vault
        .notes
        .iter()
        .filter(|n| n.components.iter().any(|c| c == t))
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
        if let Some(c) = out.conflicts.iter().find(|c| c.rule == "unnamed") {
            return Err(format!("{}: name it or reroll it before locking in", c.message));
        }
        ops.log.push(format!(
            "made {}",
            out.drafts
                .iter()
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
    let plan = ops.plan();
    if cx.json {
        let o = json!({"request": req, "drafts": out.drafts, "conflicts": out.conflicts,
                       "errors_before": plan.errors_before, "errors_after": plan.errors_after});
        return Ok(o.to_string());
    }
    let mut said: Vec<String> = Vec::new();
    for m in &out.drafts {
        let d = &m.draft;
        let name = if d.name.is_empty() {
            "(no name)"
        } else {
            d.name.as_str()
        };
        said.push(format!(
            "{:<12} {name}  [{}] in {}",
            m.key,
            d.traits.join(", "),
            d.folder
        ));
        for (k, v) in &d.fields {
            if k != "status" {
                said.push(format!("{:<12}   {k}: {}", "", v.join("; ")));
            }
        }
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
    fn words_it_cant_use_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("docs")).unwrap();
        let vault = lorewright_core::Vault::open(dir.path()).unwrap();
        let run = |words: &[&str]| {
            let cx = CommandCx {
                root: dir.path(),
                vault: &vault,
                schema: None,
                json: false,
                dry_run: false,
                force: false,
                quiet: false,
                command: "gen",
                exit: Default::default(),
            };
            let args: Vec<String> = words.iter().map(|w| w.to_string()).collect();
            run_gen(&cx, &args)
        };
        assert_eq!(run(&[]).unwrap_err(), "name a pipeline or generator (or `list`)");
        assert_eq!(
            run(&["village", "--pin", "name"]).unwrap_err(),
            "--pin wants key.field=value: name"
        );
        assert!(run(&["village", "--at", "here"]).is_err());
        assert!(run(&["village", "--seed", "1"]).is_err());
    }
}
