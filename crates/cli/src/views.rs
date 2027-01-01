//! Saved views.

use std::process::ExitCode;

use serde_json::{Value as Json, json};

use crate::args::ViewCmd;
use crate::find::{Ask, cmd_query};
use crate::read::field_json;
use crate::{Ctx, Res};

pub fn view_query(cx: &Ctx, name: &str) -> Res<String> {
    lorewright_core::views::load(&cx.root)
        .into_iter()
        .find(|v| v.name.eq_ignore_ascii_case(name))
        .map(|v| v.query)
        .ok_or_else(|| format!("no saved view called {name:?} (see `lorewright views list`)"))
}

pub fn cmd_views(cx: &Ctx, action: ViewCmd) -> Res<ExitCode> {
    use lorewright_core::browse;
    use lorewright_core::views::{self, View};
    let mut all = views::load(&cx.root);
    match action {
        ViewCmd::List => {
            if cx.json {
                let v: Vec<Json> = all
                    .iter()
                    .map(|v| json!({"name": v.name, "query": v.query}))
                    .collect();
                println!("{}", Json::Array(v));
            } else if all.is_empty() {
                println!("no saved views");
            } else {
                for v in &all {
                    println!("{}\t{}", v.name, v.query);
                }
            }
        }
        ViewCmd::Run { name, select, limit } => {
            let v = all
                .iter()
                .find(|v| v.name.eq_ignore_ascii_case(&name))
                .ok_or_else(|| format!("no saved view called {name:?}"))?;
            let Some(state) = &v.state else {
                let ask = Ask {
                    select,
                    limit,
                    ..Ask::default()
                };
                return cmd_query(cx, &v.query, &ask);
            };
            // A view made in the browser: run it the way the browser does, so the order matches.
            let config = browse::Config::load(&cx.root);
            let bcx = browse::Ctx::new(&cx.vault.notes, cx.schema.as_ref(), &config);
            let out = browse::run(&bcx, state);
            if let Some(e) = out.errors.values().next() {
                return Err(e.clone());
            }
            let mut hits = out.results;
            if limit > 0 {
                hits.truncate(limit);
            }
            if cx.json {
                let v: Vec<Json> = hits
                    .iter()
                    .map(|&i| {
                        let n = &cx.vault.notes[i];
                        let mut o = json!({"name": n.stem, "path": n.rel});
                        for k in &select {
                            o[k] = field_json(n.field(k).unwrap_or(""));
                        }
                        o
                    })
                    .collect();
                println!("{}", Json::Array(v));
            } else {
                for &i in &hits {
                    let n = &cx.vault.notes[i];
                    let extra: Vec<String> = select.iter().map(|k| browse::cell(n, k)).collect();
                    if extra.is_empty() {
                        println!("{}", n.stem);
                    } else {
                        println!("{}\t{}", n.stem, extra.join("\t"));
                    }
                }
            }
        }
        ViewCmd::Save { name, query } => {
            lorewright_core::query::parse(&query)?;
            let view = View {
                name: name.clone(),
                query,
                state: None,
            };
            match all.iter_mut().find(|v| v.name.eq_ignore_ascii_case(&name)) {
                Some(v) => *v = view,
                None => all.push(view),
            }
            if !cx.dry_run {
                views::save(&cx.root, &all)?;
            }
            if !cx.quiet {
                println!("saved view {name:?}");
            }
        }
        ViewCmd::Rm { name } => {
            let before = all.len();
            all.retain(|v| !v.name.eq_ignore_ascii_case(&name));
            if all.len() == before {
                return Err(format!("no saved view called {name:?}"));
            }
            if !cx.dry_run {
                views::save(&cx.root, &all)?;
            }
            if !cx.quiet {
                println!("deleted view {name:?}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
