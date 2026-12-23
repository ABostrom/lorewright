//! The plugin's CLI commands: `status`, `pull`, `publish` and `sync`, and a note's history from
//! git: `versions`, `compare`, `restore`, `deleted` and `since`. Switch the plugin off and they are
//! gone with it.

use lorewright_core::merge::{Pick, spots};
use lorewright_core::vault::Target;
use lorewright_plugin::contract::Function;
use lorewright_plugin::{Command, CommandCx, Effect};
use lorewright_sync_api::{
    self as api, All, At, Choice, Clash, Look, Of, Publish, Report, Round, Settle, Since, Version, Which,
    file_of,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::{history, settle};

pub fn all() -> Vec<Command> {
    vec![
        Command::new("status", ": the vault's uncommitted changes, and commits ahead of and behind the remote", &run_status).help(concat!(
                "Prints the branch, the remote, commits ahead and behind (as of the last fetch), and each changed file.\n",
                "Examples:\n",
                "  lorewright status\n",
                "  lorewright status --json"
            )),
        Command::new("pull", ": fetch and merge changes from the remote", &run_pull).help(concat!(
                "Changes to the same note are merged. Where both sides changed the same words, nothing is merged until the conflict is resolved with `lorewright settle`.\n",
                "Examples:\n",
                "  lorewright pull"
            )).effect(Effect::Git),
        Command::new("publish", "[-m <message>] [<files>...]: commit the given files and push them to the remote", &run_publish).help(concat!(
                "Arguments:\n",
                "  <files>...         files to commit, as paths from the vault's root\n",
                "Options:\n",
                "  -m, --message m    the commit message (default \"Edits in Lorewright\")\n",
                "Without files, pushes what is already committed. Other changes stay uncommitted. Pulls first if the remote moved on.\n",
                "Examples:\n",
                "  lorewright publish -m \"Add Millford\" docs/Places/Millford.md\n",
                "  lorewright publish"
            )).effect(Effect::Git),
        Command::new("sync", "[-m <message>] [--no-push] [--refs] [<files>...]: pull, commit and push", &run_sync).help(concat!(
                "Arguments:\n",
                "  <files>...         files to commit (paths from the vault's root); nothing else is committed\n",
                "Options:\n",
                "  -m, --message m    the commit message (default: one naming the files)\n",
                "  --no-push          only bring changes in; don't push\n",
                "  --refs             list the safety refs left before changes came in, instead of syncing\n",
                "Moves stale git locks aside, fetches, pulls if behind (leaving a safety ref under refs/lorewright/before-sync/), commits the files named, and pushes if the checker finds no errors. Never forces. Exits 1 if something couldn't be pulled, committed or pushed; being offline isn't that.\n",
                "Examples:\n",
                "  lorewright sync -m \"Notes from session 4\" docs/Places/Millford.md\n",
                "  lorewright sync --no-push\n",
                "  lorewright sync --refs"
            )).effect(Effect::Git),
        Command::new("settle", "[<file>=<picks>...] [--mine | --theirs]: resolve files that changed both here and on the remote", &run_settle).help(concat!(
                "Arguments:\n",
                "  <file>=<picks>     a note's name or a file's path, and `mine`, `theirs` or `both` for each spot in order, with commas between; one pick is for every spot. A field that holds one value can't be `both`\n",
                "Options:\n",
                "  --mine             keep this side's version of everything not named\n",
                "  --theirs           take the other side's version of everything not named\n",
                "Without arguments, asks the remote what is new and lists the conflicts, with both versions of each spot. List them first: picks are for the conflicts as last listed or synced. Nothing changes until every spot has a pick; then all is merged in one commit and pushed. Other changes are merged either way. A safety ref is left first, and both versions stay in git's history. Exits 1 if it couldn't be pushed.\n",
                "Examples:\n",
                "  lorewright settle\n",
                "  lorewright settle Millford=mine,both \"Lark's Rest=theirs\"\n",
                "  lorewright settle Millford=both --mine"
            )).effect(Effect::Git),
    ]
}

/// The History plugin's commands.
pub fn history() -> Vec<Command> {
    vec![
        Command::new("versions", "<note> [--limit n]: every saved version of a note, newest first, from git", &run_versions).help(concat!(
                "Arguments:\n",
                "  <note>             the note's name (or an alias)\n",
                "Options:\n",
                "  --limit n          list only the newest n\n",
                "Each version is a commit that touched the note: its number (1 is the newest), commit, date, author and message. Follows the note back through moves. Use the number with `compare` and `restore`.\n",
                "Examples:\n",
                "  lorewright versions Millford\n",
                "  lorewright versions Millford --limit 5 --json"
            )),
        Command::new("compare", "<note> [<older>] [<newer>]: what changed in a note between two versions", &run_compare).help(concat!(
                "Arguments:\n",
                "  <note>             the note's name (or an alias)\n",
                "  <older>            a version: its number from `versions`, or a commit, tag or branch (default: the newest saved one)\n",
                "  <newer>            another version (default: the note as it is now, unsaved edits included)\n",
                "Prints each field that changed, before and after, then the text as a diff.\n",
                "Examples:\n",
                "  lorewright compare Millford            # unsaved edits since the last commit\n",
                "  lorewright compare Millford 3          # since version 3\n",
                "  lorewright compare Millford 3 2\n",
                "  lorewright compare Millford session-4 --json"
            )),
        Command::new("restore", "<note> <version> | --deleted <name>: restore a version of a note, or a deleted note", &run_restore).help(concat!(
                "Arguments:\n",
                "  <note>             the note's name (or an alias)\n",
                "  <version>          its number from `versions`, or a commit, tag or branch\n",
                "Options:\n",
                "  --deleted <name>   bring back a deleted note (see `deleted`), as it was before it went\n",
                "An ordinary change: --dry-run shows it, the checker gates it, and `lorewright undo` takes it back. Nothing is committed.\n",
                "Examples:\n",
                "  lorewright restore Millford 3 --dry-run\n",
                "  lorewright restore Millford 3\n",
                "  lorewright restore --deleted \"Old Mill\""
            )).effect(Effect::Writes),
        Command::new("deleted", ": notes deleted in the vault's history and not restored", &run_deleted).help(concat!(
                "Lists each with its path, the day it went and the commit that removed it. Bring one back with `restore --deleted <name>`.\n",
                "Examples:\n",
                "  lorewright deleted\n",
                "  lorewright deleted --json"
            )),
        Command::new("since", "<when>: the notes new, changed, moved or deleted since a day or a commit", &run_since).help(concat!(
                "Arguments:\n",
                "  <when>             a day (2026-12-01, \"3 days ago\", \"last week\") or a commit, tag or branch\n",
                "Compares with the last commit before that day; unsaved edits count. Good for \"what did I change since last session\": tag a session's commit (git tag session-4) and ask `since session-4`.\n",
                "Examples:\n",
                "  lorewright since 2026-12-14\n",
                "  lorewright since \"1 week ago\" --json\n",
                "  lorewright since session-4"
            )),
    ]
}

/// Ask Lorewright's git engine, in words that make sense when it is off.
fn ask<A: Serialize, R: DeserializeOwned>(
    cx: &CommandCx,
    what: &Function<A, R>,
    with: A,
) -> Result<R, String> {
    what.ask(&cx.seat(), &with).map_err(crate::why)
}

/// The note a name means, as an index.
fn note(cx: &CommandCx, name: &str) -> Result<usize, String> {
    match cx.vault.resolve(name) {
        Some(Target::Note(i)) => Ok(i),
        _ => Err(match cx.vault.suggest(name) {
            Some(s) => format!("no note '{name}' (did you mean {s}?)"),
            None => format!("no note '{name}'"),
        }),
    }
}

/// `--name value` (also `--name=value`) out of the words, and the rest.
fn take_opt(args: &[String], name: &str) -> Result<(Option<String>, Vec<String>), String> {
    let (mut val, mut rest) = (None, Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == name {
            val = Some(it.next().ok_or(format!("{name} needs a value"))?.clone());
        } else if let Some(v) = a.strip_prefix(&format!("{name}=")) {
            val = Some(v.to_string());
        } else if a.starts_with("--") {
            return Err(format!("unknown option {a}"));
        } else {
            rest.push(a.clone());
        }
    }
    Ok((val, rest))
}

fn of(cx: &CommandCx, i: usize) -> Of {
    Of {
        note: cx.vault.notes[i].rel.clone(),
    }
}

fn version(cx: &CommandCx, i: usize, which: &str) -> Result<Version, String> {
    let which = Which {
        note: of(cx, i).note,
        version: which.into(),
    };
    ask(cx, &api::FIND, which)
}

fn text_of(cx: &CommandCx, v: &Version) -> Result<String, String> {
    let at = At {
        commit: v.sha.clone(),
        file: v.path.clone(),
    };
    ask(cx, &api::TEXT, at).map(|t| t.text)
}

fn run_versions(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let (limit, rest) = take_opt(args, "--limit")?;
    let [name] = rest.as_slice() else {
        return Err("versions wants one note".into());
    };
    let i = note(cx, name)?;
    let mut list = ask(cx, &api::VERSIONS, of(cx, i))?;
    if let Some(n) = limit {
        list.truncate(n.parse().map_err(|_| "--limit wants a number")?);
    }
    if cx.json {
        return serde_json::to_string(&list).map_err(|e| e.to_string());
    }
    if list.is_empty() {
        return Ok(format!("{} has no saved versions yet", cx.vault.notes[i].stem));
    }
    Ok(list
        .iter()
        .map(|v| {
            format!(
                "{:>3}  {}  {}  {}  {}\n",
                v.n, v.short, v.date, v.author, v.subject
            )
        })
        .collect())
}

fn run_compare(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let rest = words(args, &[])?.files;
    let (name, older, newer) = match rest.as_slice() {
        [n] => (n, None, None),
        [n, a] => (n, Some(a), None),
        [n, a, b] => (n, Some(a), Some(b)),
        _ => return Err("compare wants a note and up to two versions".into()),
    };
    let i = note(cx, name)?;
    let path = file_of(cx.vault, &cx.vault.notes[i].rel);
    let text = |which: Option<&String>| -> Result<(String, String), String> {
        match which {
            None => Ok((
                "now".into(),
                (cx.vault.read_file(&cx.vault.notes[i].rel))
                    .ok_or_else(|| format!("{path} can't be read"))?
                    .replace("\r\n", "\n"),
            )),
            Some(w) => {
                let v = version(cx, i, w)?;
                Ok((format!("{} ({}, {})", v.n, v.short, v.date), text_of(cx, &v)?))
            }
        }
    };
    let older = match older {
        Some(o) => Some(o.clone()),
        None => {
            let saved = ask(cx, &api::VERSIONS, of(cx, i))?;
            (!saved.is_empty()).then(|| "1".to_string())
        }
    };
    let (a_name, a) = match &older {
        Some(o) => text(Some(o))?,
        None => ("nothing".into(), String::new()),
    };
    let (b_name, b) = text(newer)?;
    let c = history::compare(&a, &b);
    if cx.json {
        return Ok(
            json!({"note": cx.vault.notes[i].stem, "from": a_name, "to": b_name,
            "fields": c.fields, "body": c.body})
            .to_string(),
        );
    }
    let mut out = format!("{}: {a_name} -> {b_name}\n", cx.vault.notes[i].stem);
    if c.is_empty() {
        out.push_str("no changes\n");
        return Ok(out);
    }
    let show = |v: &Option<String>| v.clone().unwrap_or_else(|| "(none)".into());
    for f in &c.fields {
        out.push_str(&format!(
            "  {}: {} -> {}\n",
            f.field,
            show(&f.before),
            show(&f.after)
        ));
    }
    if !c.body.is_empty() {
        out.push_str(&c.body);
    }
    Ok(out)
}

fn run_restore(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let (gone, rest) = take_opt(args, "--deleted")?;
    if let Some(name) = gone {
        if !rest.is_empty() {
            return Err("restore --deleted takes only the note's name".into());
        }
        let list = ask(cx, &api::DELETED, All {})?;
        let want = name.trim_end_matches(".md");
        let d = list
            .iter()
            .find(|d| d.name.eq_ignore_ascii_case(want) || d.path == name)
            .ok_or_else(|| format!("no deleted note '{name}' (lorewright deleted)"))?;
        let text = ask(cx, &api::TEXT, history::before_it_went(d))?.text;
        let when = format!("before {}", d.date);
        return cx.change(&format!("Restore {}", d.name), |ops| {
            history::restore(ops, &d.path, &text, &when)
        });
    }
    let [name, which] = rest.as_slice() else {
        return Err("restore wants a note and a version (or --deleted <name>)".into());
    };
    let i = note(cx, name)?;
    let path = file_of(cx.vault, &cx.vault.notes[i].rel);
    let v = version(cx, i, which)?;
    let text = text_of(cx, &v)?;
    let when = format!("in version {} ({})", v.n, v.date);
    let stem = cx.vault.notes[i].stem.clone();
    cx.change(&format!("Restore {stem}"), |ops| {
        history::restore(ops, &path, &text, &when)
    })
}

fn run_deleted(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    words(args, &[])?;
    let list = ask(cx, &api::DELETED, All {})?;
    if cx.json {
        return serde_json::to_string(&list).map_err(|e| e.to_string());
    }
    if list.is_empty() {
        return Ok("no deleted notes".into());
    }
    Ok(list
        .iter()
        .map(|d| format!("{}  {}  {}  ({})\n", d.date, d.name, d.path, d.subject))
        .collect())
}

fn run_since(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    if args.is_empty() {
        return Err("since wants a day or a commit".into());
    }
    let when = args.join(" ");
    let list = ask(cx, &api::SINCE, Since { when: when.clone() })?;
    if cx.json {
        return serde_json::to_string(&list).map_err(|e| e.to_string());
    }
    if list.is_empty() {
        return Ok(format!("nothing changed since {when}"));
    }
    Ok(list
        .iter()
        .map(|c| match &c.from {
            Some(f) => format!("{:8} {}  (from {f})\n", c.change, c.path),
            None => format!("{:8} {}\n", c.change, c.path),
        })
        .collect())
}

/// The words after a command: `-m`/`--message` (also `--message=...`), flags, and the rest as files.
#[derive(Default, Debug, PartialEq)]
struct Words {
    message: Option<String>,
    flags: Vec<String>,
    files: Vec<String>,
}

fn words(args: &[String], known_flags: &[&str]) -> Result<Words, String> {
    let mut w = Words::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "-m" || a == "--message" {
            w.message = Some(it.next().ok_or("-m needs a message")?.clone());
        } else if let Some(m) = a.strip_prefix("--message=") {
            w.message = Some(m.to_string());
        } else if a.starts_with('-') && a.len() > 1 {
            if !known_flags.contains(&a.as_str()) {
                return Err(format!("unknown option {a}"));
            }
            w.flags.push(a.clone());
        } else {
            w.files.push(a.clone());
        }
    }
    Ok(w)
}

fn run_status(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    words(args, &[])?;
    let s = ask(cx, &api::LOOK, Look::default())?;
    if cx.json {
        let changes: Vec<_> = s
            .changes
            .iter()
            .map(|c| json!({"path": c.file, "change": c.change}))
            .collect();
        return Ok(json!({"branch": s.branch, "remote": s.remote.map(|r| r.name),
            "ahead": s.ahead, "behind": s.behind, "changes": changes})
        .to_string());
    }
    let remote = s.remote.map(|r| r.name).unwrap_or_else(|| "no remote".into());
    let mut out = format!(
        "{} -> {remote}: {} ahead, {} behind\n",
        s.branch, s.ahead, s.behind
    );
    for c in &s.changes {
        out.push_str(&format!("{:8} {}\n", c.change, c.file));
    }
    Ok(out)
}

fn run_pull(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    words(args, &[])?;
    ask(cx, &api::PULL, All {}).map(|done| done.line)
}

fn run_publish(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let w = words(args, &[])?;
    let message = w.message.unwrap_or_else(|| "Edits in Lorewright".into());
    let publish = Publish {
        files: w.files,
        message,
    };
    ask(cx, &api::PUBLISH, publish).map(|done| done.line)
}

fn run_sync(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let w = words(args, &["--no-push", "--refs"])?;
    if w.flags.iter().any(|f| f == "--refs") {
        let r = ask(cx, &api::REFS, All {})?;
        if cx.json {
            let r: Vec<_> = r.into_iter().map(|r| (r.name, r.commit, r.subject)).collect();
            return Ok(json!(r).to_string());
        }
        if r.is_empty() {
            return Ok("no safety refs yet".into());
        }
        return Ok(r
            .into_iter()
            .map(|r| format!("{}  {}  {}\n", r.name, r.commit, r.subject))
            .collect());
    }
    let round = Round {
        files: w.files,
        auto: false,
        message: w.message.unwrap_or_default(),
        push: !w.flags.iter().any(|f| f == "--no-push"),
    };
    let rep = ask(cx, &api::ROUND, round)?;
    tell_scripts(cx, &rep);
    if cx.json {
        return serde_json::to_string(&rep).map_err(|e| e.to_string());
    }
    let mut out = said(&rep);
    // Only the files named go out, so say when others wait.
    if let Ok(left) = ask(cx, &api::LOOK, Look::default())
        && !left.changes.is_empty()
    {
        let n = left.changes.len();
        let files = if n == 1 { "file isn't" } else { "files aren't" };
        out.push_str(&format!(
            "\n{n} changed {files} committed: name the ones to send (`lorewright status` lists them)"
        ));
    }
    Ok(out)
}

fn run_settle(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let w = words(args, &["--mine", "--theirs"])?;
    let look = || ask(cx, &api::LOOK, Look { fetch: true });
    if args.is_empty() {
        look()?;
        return list_clashes(cx, &ask(cx, &api::CLASHES, All {})?.files);
    }
    // Picks are for what was listed. So the remote is only asked again when nothing was there to list.
    let mut open = ask(cx, &api::CLASHES, All {})?.files;
    if open.is_empty() {
        look()?;
        open = ask(cx, &api::CLASHES, All {})?.files;
    }
    if open.is_empty() {
        return Err("no conflicts (`lorewright sync` pulls changes)".into());
    }
    let rest = match w.flags.as_slice() {
        [] => None,
        [f] => settle::pick(f.trim_start_matches('-')),
        _ => return Err("settle takes --mine or --theirs, not both".into()),
    };
    let mut named = Vec::new();
    for arg in &w.files {
        let (name, picks) = (arg.rsplit_once('=')).ok_or(format!("'{arg}' should be <file>=<picks>"))?;
        let is = |c: &&Clash| c.file == name || settle::note(cx.vault, c).is_some_and(|n| stem(&n) == name);
        let found: Vec<&Clash> = open.iter().filter(is).collect();
        let [c] = found[..] else {
            return Err(match found.len() {
                0 => format!("'{name}' has no conflict (`lorewright settle` lists them)"),
                _ => format!("more than one '{name}' has a conflict: give its path"),
            });
        };
        let wrong = |p: &str| format!("'{p}' isn't mine, theirs or both");
        let picks = picks
            .split(',')
            .map(|p| settle::pick(p.trim()).ok_or_else(|| wrong(p)));
        let mut picks = picks.collect::<Result<Vec<Pick>, String>>()?;
        if let [one] = picks[..] {
            picks = vec![one; c.choices()];
        }
        if !c.takes(&picks) {
            return Err(why_not(c, name, &picks));
        }
        named.push((&c.file, picks));
    }
    let choice = |c: &Clash| {
        let given = named.iter().find(|(f, _)| **f == c.file).map(|(_, p)| p.clone());
        let picks = given.or_else(|| Some(vec![rest?; c.choices()]));
        Ok(Choice {
            file: c.file.clone(),
            id: c.id.clone(),
            picks: picks.ok_or(format!(
                "{} needs a pick too: name it, or add --mine or --theirs",
                c.file
            ))?,
        })
    };
    let choices = open.iter().map(choice).collect::<Result<_, String>>()?;
    let rep = ask(cx, &api::SETTLE, Settle { choices })?;
    tell_scripts(cx, &rep);
    if cx.json {
        return serde_json::to_string(&rep).map_err(|e| e.to_string());
    }
    Ok(said(&rep))
}

/// Why a conflict can't take these picks, and what it could.
fn why_not(c: &Clash, name: &str, picks: &[Pick]) -> String {
    let n = c.choices();
    if picks.len() != n {
        return format!(
            "{} has {n} spot(s) and got {} picks: give one for each, in order, or one for them all",
            c.file,
            picks.len()
        );
    }
    if c.pieces.is_empty() {
        return format!("{} can only be mine or theirs: it is kept whole", c.file);
    }
    let spots: Vec<&api::Spot> = spots(&c.pieces).collect();
    let single = |(s, p): &(&&api::Spot, &Pick)| **p == Pick::Both && s.both.is_none();
    let stuck: Vec<String> = (spots.iter().zip(picks))
        .enumerate()
        .filter(|(_, at)| single(at))
        .map(|(i, (s, _))| match s.field {
            true => format!("spot {} (field {}) holds one value", i + 1, s.place),
            false => format!("spot {} was taken out on one side", i + 1),
        })
        .collect();
    let fits = |at: (&&api::Spot, &Pick)| match single(&at) {
        true => "mine",
        false => settle::word(*at.1),
    };
    let could: Vec<&str> = spots.iter().zip(picks).map(fits).collect();
    format!(
        "{} can't take both everywhere: {}, so that is mine or theirs. For example \"{name}={}\"",
        c.file,
        stuck.join(", "),
        could.join(",")
    )
}

fn stem(path: &str) -> &str {
    lorewright_parts::name_of(path)
}

fn list_clashes(cx: &CommandCx, open: &[Clash]) -> Result<String, String> {
    if cx.json {
        let spot = |s: &api::Spot| json!({"place": s.place, "field": s.field, "mine": s.mine, "theirs": s.theirs, "both": s.both.is_some()});
        let all: Vec<_> = (open.iter())
            .map(|c| {
                json!({"file": c.file, "mine": c.mine.change, "theirs": c.theirs.change,
                    "spots": spots(&c.pieces).map(spot).collect::<Vec<_>>()})
            })
            .collect();
        return Ok(json!(all).to_string());
    }
    if open.is_empty() {
        return Ok("no conflicts".into());
    }
    let mut out = String::new();
    for c in open {
        out.push_str(&format!(
            "{}: {} here, {} there\n",
            c.file, c.mine.change, c.theirs.change
        ));
        for (i, s) in spots(&c.pieces).enumerate() {
            let place = match (s.field, s.place.as_str()) {
                (true, p) => format!("field {p}"),
                (_, "") => "at the start".into(),
                (_, p) => format!("under {p}"),
            };
            let both = if s.both.is_some() { "" } else { " (mine or theirs)" };
            out.push_str(&format!("  {}. {place}{both}\n", i + 1));
            for (side, text) in [("mine  ", &s.mine), ("theirs", &s.theirs)] {
                for l in text.lines().filter(|l| !l.trim().is_empty()) {
                    out.push_str(&format!("     {side} | {l}\n"));
                }
            }
        }
    }
    Ok(out)
}

/// A script reads the exit code: 1 when something couldn't come in or go out.
fn tell_scripts(cx: &CommandCx, rep: &Report) {
    if !rep.waiting.is_empty() {
        cx.exit.set(1);
    }
}

/// A round in a line, and where to go back to.
fn said(rep: &Report) -> String {
    let mut out = rep.line();
    if let Some(r) = &rep.safety_ref {
        out.push_str(&format!("\nbefore: {r} (lorewright sync --refs)"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn reads_message_flags_and_files() {
        let w = words(&s(&["-m", "Add it", "--no-push", "a.md", "b.md"]), &["--no-push"]).unwrap();
        assert_eq!(w.message.as_deref(), Some("Add it"));
        assert_eq!(w.flags, s(&["--no-push"]));
        assert_eq!(w.files, s(&["a.md", "b.md"]));
        let w = words(&s(&["--message=Hi"]), &[]).unwrap();
        assert_eq!(w.message.as_deref(), Some("Hi"));
        assert!(words(&s(&["--force"]), &[]).is_err());
        assert!(words(&s(&["-m"]), &[]).is_err());
    }
}
