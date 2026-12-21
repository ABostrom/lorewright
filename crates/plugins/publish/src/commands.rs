//! The plugin's CLI commands: `status`, `pull`, `publish` and `sync`. Switch the plugin off and
//! they are gone with it.

use lorewright_plugin::{Command, CommandCx};
use serde_json::json;

use crate::{git, sync};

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
            run: run_status,
        },
        Command {
            name: "pull",
            about: ": bring in what changed on the remote (fast-forward, or merge)",
            help: concat!(
                "A merge that can't go cleanly is aborted, leaving nothing changed.\n",
                "Examples:\n",
                "  lorewright pull"
            ),
            run: run_pull,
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
            run: run_publish,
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
            run: run_sync,
        },
    ]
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

fn run_pull(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    words(args, &[])?;
    git::pull(cx.root)
}

fn run_publish(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let w = words(args, &[])?;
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
