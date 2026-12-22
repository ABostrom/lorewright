//! The plugin's CLI commands: `status`, `pull`, `publish` and `sync`, and a note's history from
//! git: `versions`, `compare`, `restore`, `deleted` and `since`. Switch the plugin off and they are
//! gone with it.

use lorewright_plugin::{Command, CommandCx, Effect};
use serde_json::json;

use crate::{git, history, sync};

pub fn all() -> Vec<Command> {
    vec![
        Command {
            name: "status",
            about: ": what has changed in the vault's git repository, and how far it is from the remote",
            help: concat!(
                "Prints the branch, the remote, commits ahead and behind (as of the last fetch), and each changed file.\n",
                "Examples:\n",
                "  lorewright status\n",
                "  lorewright status --json"
            ),
            effect: Effect::Reads,
            group: "",
            args: None,
            run: &run_status,
        },
        Command {
            name: "pull",
            about: ": bring in what changed on the remote (fast-forward, or merge)",
            help: concat!(
                "A merge that can't go cleanly is aborted, leaving nothing changed.\n",
                "Examples:\n",
                "  lorewright pull"
            ),
            effect: Effect::Git,
            group: "",
            args: None,
            run: &run_pull,
        },
        Command {
            name: "publish",
            about: "[-m <message>] [<files>...]: commit the given files and push them to the remote",
            help: concat!(
                "Arguments:\n",
                "  <files>...         files to commit, as paths from the vault's root\n",
                "Options:\n",
                "  -m, --message m    the commit message (default \"Edits in Lorewright\")\n",
                "Without files, pushes what is already committed. Other changes stay uncommitted. Pulls first if the remote moved on.\n",
                "Examples:\n",
                "  lorewright publish -m \"Add Millford\" docs/Places/Millford.md\n",
                "  lorewright publish"
            ),
            effect: Effect::Git,
            group: "",
            args: None,
            run: &run_publish,
        },
        Command {
            name: "sync",
            about: "[-m <message>] [--no-push] [--refs] [<files>...]: one safe round of pull, commit and push",
            help: concat!(
                "Arguments:\n",
                "  <files>...         files to commit (paths from the vault's root); nothing else is committed\n",
                "Options:\n",
                "  -m, --message m    the commit message (default: one naming the files)\n",
                "  --no-push          only bring changes in; don't push\n",
                "  --refs             list the safety refs left before changes came in, instead of syncing\n",
                "Moves stale git locks aside, fetches, pulls if behind (leaving a safety ref under refs/lorewright/before-sync/), commits the files named, and pushes if the checker finds no errors. Never forces.\n",
                "Examples:\n",
                "  lorewright sync -m \"Notes from session 4\" docs/Places/Millford.md\n",
                "  lorewright sync --no-push\n",
                "  lorewright sync --refs"
            ),
            effect: Effect::Git,
            group: "",
            args: None,
            run: &run_sync,
        },
    ]
}

/// The History plugin's commands.
pub fn history() -> Vec<Command> {
    vec![
        Command {
            name: "versions",
            about: "<note> [--limit n]: every saved version of a note, newest first, from git",
            help: concat!(
                "Arguments:\n",
                "  <note>             the note's name (or an alias)\n",
                "Options:\n",
                "  --limit n          list only the newest n\n",
                "Each version is a commit that touched the note: its number (1 is the newest), commit, date, author and message. Follows the note back through moves. Use the number with `compare` and `restore`.\n",
                "Examples:\n",
                "  lorewright versions Millford\n",
                "  lorewright versions Millford --limit 5 --json"
            ),
            effect: Effect::Reads,
            group: "",
            args: None,
            run: &run_versions,
        },
        Command {
            name: "compare",
            about: "<note> [<older>] [<newer>]: what changed in a note between two versions",
            help: concat!(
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
            ),
            effect: Effect::Reads,
            group: "",
            args: None,
            run: &run_compare,
        },
        Command {
            name: "restore",
            about: "<note> <version> | --deleted <name>: put a note back as it was, or bring back a deleted one",
            help: concat!(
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
            ),
            effect: Effect::Writes,
            group: "",
            args: None,
            run: &run_restore,
        },
        Command {
            name: "deleted",
            about: ": notes deleted in the vault's history and not back since",
            help: concat!(
                "Lists each with its path, the day it went and the commit that removed it. Bring one back with `restore --deleted <name>`.\n",
                "Examples:\n",
                "  lorewright deleted\n",
                "  lorewright deleted --json"
            ),
            effect: Effect::Reads,
            group: "",
            args: None,
            run: &run_deleted,
        },
        Command {
            name: "since",
            about: "<when>: the notes new, changed, moved or deleted since a day or a commit",
            help: concat!(
                "Arguments:\n",
                "  <when>             a day (2026-12-01, \"3 days ago\", \"last week\") or a commit, tag or branch\n",
                "Compares with the last commit before that day; unsaved edits count. Good for \"what did I change since last session\": tag a session's commit (git tag session-4) and ask `since session-4`.\n",
                "Examples:\n",
                "  lorewright since 2026-12-14\n",
                "  lorewright since \"1 week ago\" --json\n",
                "  lorewright since session-4"
            ),
            effect: Effect::Reads,
            group: "",
            args: None,
            run: &run_since,
        },
    ]
}

/// The note a name means, as an index.
fn note(cx: &CommandCx, name: &str) -> Result<usize, String> {
    match cx.vault.resolve(name) {
        Some(lorewright_core::vault::Target::Note(i)) => Ok(i),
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

fn run_versions(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let (limit, rest) = take_opt(args, "--limit")?;
    let [name] = rest.as_slice() else {
        return Err("versions wants one note".into());
    };
    let i = note(cx, name)?;
    let mut list = history::versions(cx.root, &history::note_path(cx.vault, i))?;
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
    let path = history::note_path(cx.vault, i);
    let list = history::versions(cx.root, &path)?;
    let text = |which: Option<&String>| -> Result<(String, String), String> {
        match which {
            None => Ok((
                "now".into(),
                std::fs::read_to_string(cx.root.join(&path))
                    .map_err(|e| e.to_string())?
                    .replace("\r\n", "\n"),
            )),
            Some(w) => {
                let v = history::pick(&list, cx.root, w)?;
                Ok((
                    format!("{} ({}, {})", v.n, v.short, v.date),
                    history::text_at(cx.root, &v.sha, &v.path)?,
                ))
            }
        }
    };
    let older = match older {
        Some(o) => Some(o.clone()),
        None => (!list.is_empty()).then(|| "1".to_string()),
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
        let list = history::deleted(cx.root, cx.vault)?;
        let want = name.trim_end_matches(".md");
        let d = list
            .iter()
            .find(|d| d.name.eq_ignore_ascii_case(want) || d.path == name)
            .ok_or_else(|| format!("no deleted note '{name}' (lorewright deleted)"))?;
        let text = history::text_at(cx.root, &format!("{}^", d.sha), &d.path)?;
        let when = format!("before {}", d.date);
        return cx.change(&format!("Bring back {}", d.name), |ops| {
            history::restore(ops, &d.path, &text, &when)
        });
    }
    let [name, which] = rest.as_slice() else {
        return Err("restore wants a note and a version (or --deleted <name>)".into());
    };
    let i = note(cx, name)?;
    let path = history::note_path(cx.vault, i);
    let list = history::versions(cx.root, &path)?;
    let v = history::pick(&list, cx.root, which)?;
    let text = history::text_at(cx.root, &v.sha, &v.path)?;
    let when = format!("in version {} ({})", v.n, v.date);
    let stem = cx.vault.notes[i].stem.clone();
    cx.change(&format!("Restore {stem}"), |ops| {
        history::restore(ops, &path, &text, &when)
    })
}

fn run_deleted(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    words(args, &[])?;
    let list = history::deleted(cx.root, cx.vault)?;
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
    let list = history::since(cx.root, cx.vault, &when)?;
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
    let s = git::status(cx.root)?;
    if cx.json {
        let changes: Vec<_> = s
            .changes
            .iter()
            .map(|c| json!({"path": c.path, "change": c.word()}))
            .collect();
        return Ok(json!({"branch": s.branch, "remote": s.remote.map(|r| r.0),
            "ahead": s.ahead, "behind": s.behind, "changes": changes})
        .to_string());
    }
    let remote = s.remote.map(|r| r.0).unwrap_or_else(|| "no remote".into());
    let mut out = format!(
        "{} -> {remote}: {} ahead, {} behind\n",
        s.branch, s.ahead, s.behind
    );
    for c in &s.changes {
        out.push_str(&format!("{:8} {}\n", c.word(), c.path));
    }
    Ok(out)
}

/// What reaches the repository or the remote can't be shown first, so a dry run refuses it.
fn not_dry(cx: &CommandCx, what: &str) -> Result<(), String> {
    if cx.dry_run {
        return Err(format!("This is a dry run, so nothing was {what}."));
    }
    Ok(())
}

fn run_pull(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    words(args, &[])?;
    not_dry(cx, "brought in")?;
    git::pull(cx.root)
}

fn run_publish(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let w = words(args, &[])?;
    not_dry(cx, "published")?;
    let message = w.message.unwrap_or_else(|| "Edits in Lorewright".into());
    git::publish(cx.root, &w.files, &message)
}

fn run_sync(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let w = words(args, &["--no-push", "--refs"])?;
    if w.flags.iter().any(|f| f == "--refs") {
        let r = sync::safety_refs(cx.root);
        if cx.json {
            return Ok(json!(r).to_string());
        }
        if r.is_empty() {
            return Ok("no safety refs yet".into());
        }
        return Ok(r
            .into_iter()
            .map(|(name, sha, subject)| format!("{name}  {sha}  {subject}\n"))
            .collect());
    }
    not_dry(cx, "synced")?;
    let round = sync::Round {
        commit: w.files,
        message: w.message.unwrap_or_default(),
        push: !w.flags.iter().any(|f| f == "--no-push"),
    };
    let rep = sync::sync_once(cx.root, &round, &sync::checker_errors)?;
    if cx.json {
        return serde_json::to_string(&rep).map_err(|e| e.to_string());
    }
    let mut out = rep.line();
    if let Some(r) = &rep.safety_ref {
        out.push_str(&format!("\nbefore: {r} (lorewright sync --refs)"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn a_dry_run_leaves_git_alone() {
        let vault = lorewright_core::Vault::empty();
        let cx = CommandCx {
            dry_run: true,
            ..CommandCx::new(std::path::Path::new("/nowhere"), &vault, None, "publish")
        };
        let runs: [(&dyn Fn(&CommandCx, &[String]) -> _, &str); 3] = [
            (&run_pull, "brought in"),
            (&run_publish, "published"),
            (&run_sync, "synced"),
        ];
        for (run, what) in runs {
            let said: Result<String, String> = run(&cx, &[]);
            assert_eq!(said, Err(format!("This is a dry run, so nothing was {what}.")));
        }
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
