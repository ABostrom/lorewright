//! The panel's long work: having the whole vault checked as it would be with the draft in it. A job may
//! ask Lorewright for that; the panel itself knows only this plugin's rules.

use lorewright_core::ops::Ops;
use lorewright_gen::Generators;
use lorewright_gen::pipeline::Request;
use lorewright_panel::Answer;
use lorewright_plugin::{Job, JobCx, write::Terms};
use serde::{Deserialize, Serialize};

/// Takes a [`Request`], answers with [`Found`], and writes nothing.
pub const CHECK: &str = "check";

#[derive(Default, Serialize, Deserialize)]
pub struct Found {
    /// Errors the vault doesn't have now.
    pub new_errors: usize,
}

pub fn jobs() -> Vec<Job> {
    vec![Job {
        name: CHECK,
        about: "Checking a draft",
        run: &check,
    }]
}

fn check(cx: &JobCx, json: &str) -> Result<Answer, String> {
    let req: Request = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut ops = Ops::new(cx.vault, cx.schema, "generate (preview)");
    Generators::new(&cx.vault.root).run(&mut ops, &req)?;
    let terms = Terms {
        dry_run: true,
        ..Default::default()
    };
    let would = cx.writer.apply(cx.vault, cx.schema, ops.into_change(), terms)?;
    let found = Found {
        new_errors: would.errors_after.saturating_sub(would.errors_before),
    };
    Ok(Answer {
        line: String::new(),
        json: serde_json::to_string(&found).ok(),
    })
}
