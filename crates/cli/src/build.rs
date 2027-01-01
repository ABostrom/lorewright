//! `lorewright build`: the plugins' steps, and the vault's own scripts.

use std::process::ExitCode;

use lorewright_core::ops::Ops;
use lorewright_core::{Gate, Journal};

use crate::{Ctx, Res};

pub fn cmd_build(cx: &Ctx, steps: &[String], notes: &[String]) -> Res<ExitCode> {
    let want: Vec<&str> = steps.iter().map(String::as_str).collect();
    let mut ops = Ops::new(&cx.vault, cx.schema.as_ref(), "build");
    // Every step is a plugin's (the map plugin draws the maps), in one transaction. One that fails
    // is left out, and said at the end.
    let bcx = lorewright_plugin::BuildCx::new("", &want, notes, cx.dry_run);
    let steps = lorewright_plugin::build_steps();
    let (lines, failed) = lorewright_plugin::run_build_steps(&steps, &bcx, &mut ops);
    for l in lines {
        println!("{l}");
    }
    let mut trouble: Vec<String> = failed
        .into_iter()
        .map(|(step, why)| format!("step '{step}' failed and was left out: {why}"))
        .collect();
    let plan = ops.plan();
    let files: Vec<String> = plan.edits.iter().map(|e| e.rel.clone()).collect();
    if plan.is_empty() {
        println!("notes: up to date");
    } else if cx.dry_run {
        println!("notes: {} would change", files.len());
    } else {
        let journal = Journal::for_vault(&cx.root).map_err(|e| e.to_string())?;
        let gate = if cx.force { Gate::Warn } else { Gate::Block };
        let worse = plan.worse();
        match plan.commit(gate, Some(&journal)) {
            Ok(_) => println!("notes: {} updated", files.len()),
            Err(e) => {
                // The scripts read the notes, so they don't run on ones that weren't brought up to date.
                trouble.push(match (&e, worse) {
                    (lorewright_core::tx::TxError::Worse { .. }, Some(why)) => why,
                    _ => e.to_string(),
                });
                return Err(trouble.join("\n"));
            }
        }
    }
    // The scripts may run lorewright themselves, and those take their own turns.
    cx.held.take();
    if !cx.dry_run
        && (want.is_empty() || want.contains(&"scripts"))
        && let Err(e) = build_scripts(&cx.root)
    {
        trouble.push(e);
    }
    if trouble.is_empty() {
        Ok(ExitCode::SUCCESS)
    } else {
        Err(trouble.join("\n"))
    }
}

/// The vault's own steps, `[[step]]` in `.lorewright/build.toml`:
///
/// ```toml
/// [[step]]
/// name = "Export"
/// run = "python scripts/export.py"
/// ```
///
/// Run in its root, in order, after the plugins' steps (even if one of those failed). Stops at the
/// first script that fails, as a later one may need what it makes.
fn build_scripts(root: &std::path::Path) -> Res<()> {
    #[derive(serde::Deserialize, Default)]
    struct Config {
        #[serde(default, rename = "step")]
        steps: Vec<Step>,
    }
    #[derive(serde::Deserialize)]
    struct Step {
        name: String,
        run: String,
    }
    let p = root.join(".lorewright/build.toml");
    let cfg: Config = match std::fs::read_to_string(&p) {
        Ok(t) => toml::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))?,
        Err(_) => Config::default(),
    };
    for s in cfg.steps {
        let st = shell(&s.run)
            .current_dir(root)
            .status()
            .map_err(|e| format!("{}: {e}", s.name))?;
        if !st.success() {
            return Err(format!("step '{}' failed ({st})", s.name));
        }
        println!("{}: ok", s.name);
    }
    Ok(())
}

/// `line`, to run as it stands in the system's own shell.
#[cfg(windows)]
fn shell(line: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new("cmd");
    // As an argument its quotes would arrive with backslashes, which cmd takes for text. With /S cmd
    // drops the outer pair and nothing else.
    c.raw_arg(format!("/S /C \"{line}\""));
    c
}

/// `line`, to run as it stands in the system's own shell.
#[cfg(not(windows))]
fn shell(line: &str) -> std::process::Command {
    let mut c = std::process::Command::new("sh");
    c.arg("-c").arg(line);
    c
}
