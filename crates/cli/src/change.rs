//! Commands that change notes, one or many (`--where`), all through [`change`]: planned, checked, written
//! in one go and journalled. And `history` and `undo`, which read that journal.

use std::process::ExitCode;

use lorewright_core::Journal;
use lorewright_core::ops::Ops;
use serde_json::{Value as Json, json};

use crate::find::{self, say_doubts};
use crate::{Ctx, Res};

/// `[note] <first> <rest...>`: the note is left out when --where picks the notes.
pub fn split_args(
    args: &[String],
    has_where: bool,
    what: &str,
) -> Res<(Option<String>, String, Vec<String>)> {
    let mut it = args.iter().cloned();
    let note = if has_where { None } else { it.next() };
    let first = it.next().ok_or_else(|| format!("missing {what}"))?;
    Ok((note, first, it.collect()))
}

/// What `set` says when it is given no value. It reads like a question, so it mustn't blank the field.
pub fn no_value(note: Option<&str>, field: &str) -> String {
    let (read, clear) = match note {
        Some(n) => (
            format!("lorewright get \"{n}\" --fields {field}"),
            format!("lorewright remove \"{n}\" {field}"),
        ),
        None => (
            format!("lorewright query <query> --select {field}"),
            format!("lorewright remove {field} --where <query>"),
        ),
    };
    format!("no value for '{field}', so nothing changed. To read it: {read}. To clear it: {clear}")
}

/// The notes a command acts on: one by name, or every match of `--where`.
pub fn targets(ops: &Ops, note: Option<&str>, where_: Option<&str>) -> Res<Vec<String>> {
    match (note, where_) {
        (_, Some(q)) => {
            let plan = lorewright_core::query::parse(q)
                .map(|e| lorewright_core::query::plan(e, ops.vault(), ops.schema()))?;
            say_doubts(&plan.doubts);
            Ok(ops.query(q)?.into_iter().map(|n| n.rel).collect())
        }
        (Some(n), None) => Ok(vec![n.to_string()]),
        (None, None) => Err("name a note or give --where".into()),
    }
}

pub fn parse_sets(sets: &[String]) -> Res<Vec<(String, Vec<String>)>> {
    sets.iter()
        .map(|s| {
            let (k, v) = s
                .split_once('=')
                .ok_or_else(|| format!("--set wants field=value, got '{s}'"))?;
            let vals = if v.trim().is_empty() {
                vec![]
            } else {
                v.split(';').map(|x| x.trim().to_string()).collect()
            };
            Ok((k.trim().to_string(), vals))
        })
        .collect()
}

/// Plan a change, show it, and (unless --dry-run) commit it through the journal.
pub fn change(cx: &Ctx, label: &str, f: impl FnOnce(&mut Ops) -> Res<()>) -> Res<ExitCode> {
    let pcx = cx.plugin("");
    let said = pcx.report_change(label, f)?;
    for line in pcx.warnings.take() {
        eprintln!("{line}");
    }
    println!("{said}");
    Ok(ExitCode::from(pcx.exit.get()))
}

/// The changes made, newest first.
pub fn cmd_history(cx: &Ctx, limit: usize) -> Res<ExitCode> {
    let journal = Journal::for_vault(&cx.root).map_err(|e| e.to_string())?;
    let entries: Vec<_> = journal
        .entries()
        .into_iter()
        .rev()
        .take(find::limit(Some(limit), 0, false))
        .collect();
    if cx.json {
        let out: Vec<Json> = entries
            .iter()
            .map(|e| json!({"id": e.id, "at": e.at, "label": e.label, "files": e.edits.iter().map(|x| &x.rel).collect::<Vec<_>>()}))
            .collect();
        println!("{}", Json::Array(out));
    } else if entries.is_empty() {
        println!("no changes yet");
    } else {
        for e in entries {
            let files: Vec<&str> = e.edits.iter().map(|x| x.rel.as_str()).collect();
            println!("{}  {}  ({})", e.id, e.label, files.join(", "));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Take the newest change back, or only forget it.
pub fn cmd_undo(cx: &Ctx, forget: bool) -> Res<ExitCode> {
    let journal = Journal::for_vault(&cx.root).map_err(|e| e.to_string())?;
    if forget {
        return match journal.forget_newest().map_err(|e| e.to_string())? {
            Some(e) => {
                println!("forgot {}: {} (nothing written)", e.id, e.label);
                Ok(ExitCode::SUCCESS)
            }
            None => {
                eprintln!("nothing to forget");
                Ok(ExitCode::from(1))
            }
        };
    }
    match journal.undo(&cx.vault) {
        Ok(e) => {
            println!("undid {}: {} ({} file(s))", e.id, e.label, e.edits.len());
            Ok(ExitCode::SUCCESS)
        }
        Err(e) => {
            eprintln!("nothing undone: {e}");
            if matches!(e, lorewright_core::tx::TxError::Conflict(_)) {
                eprintln!(
                    "(it was edited since this change; `undo --forget` drops this step and keeps the file as it is)"
                );
            }
            Ok(ExitCode::from(1))
        }
    }
}
