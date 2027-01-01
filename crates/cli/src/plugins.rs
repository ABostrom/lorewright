//! The plugins of a vault: their switches, settings, callouts, hooks, and running their commands.

use std::process::ExitCode;

use serde_json::{Value as Json, json};

use crate::args::Cli;
use crate::{Ctx, Res, find, plugins};

pub fn cmd_settings(cx: &Ctx, only: Option<&str>, set: &[String], reset: bool) -> Res<ExitCode> {
    use lorewright_plugin::config;
    let all = plugins();
    let switches = lorewright_plugin::Settings::load(&cx.root)?;
    if !set.is_empty() || reset {
        let id = only.ok_or("name the plugin: lorewright settings <plugin> --set key=value")?;
        let p = all.get(id).ok_or_else(|| format!("no plugin called '{id}'"))?;
        let schema = p.settings();
        if reset {
            if !cx.dry_run {
                config::reset(&cx.root, id)?;
            }
            println!("{id}: back to its defaults");
        }
        for kv in set {
            let (k, v) = kv
                .split_once('=')
                .ok_or_else(|| format!("'{kv}': write key=value"))?;
            if cx.dry_run {
                let s = schema
                    .iter()
                    .find(|s| s.key == k.trim())
                    .ok_or_else(|| format!("{id} has no setting '{}'", k.trim()))?;
                println!("{id}.{} would be {}", k.trim(), s.kind.check(v)?);
            } else {
                let stored = config::set(&cx.root, id, &schema, k.trim(), v)?;
                println!("{id}.{} = {stored}", k.trim());
            }
        }
        return Ok(ExitCode::SUCCESS);
    }
    let mut out = Vec::new();
    for p in all.all() {
        let info = p.info();
        if only.is_some_and(|o| o != info.id) || p.settings().is_empty() {
            continue;
        }
        let values = config::load(&cx.root, info.id)?;
        let rows: Vec<_> = p
            .settings()
            .into_iter()
            .map(|s| {
                let v = values.get(s.key).cloned();
                (s, v)
            })
            .collect();
        out.push((info, switches.is_on(&info), rows));
    }
    if cx.json {
        let o: Vec<Json> = out
            .iter()
            .map(|(i, on, rows)| {
                let r: Vec<Json> = rows
                    .iter()
                    .map(|(s, v)| {
                        let choices = match s.kind {
                            lorewright_plugin::SettingKind::Choice(c) => c.to_vec(),
                            _ => Vec::new(),
                        };
                        json!({"key": s.key, "label": s.label, "help": s.help, "kind": s.kind.word(),
                               "choices": choices, "default": s.default,
                               "value": v.clone().unwrap_or_else(|| s.default.to_string()), "set": v.is_some()})
                    })
                    .collect();
                json!({"plugin": i.id, "on": on, "settings": r})
            })
            .collect();
        println!("{}", json!({"plugins": o}));
        return Ok(ExitCode::SUCCESS);
    }
    if out.is_empty() {
        println!(
            "{}",
            match only {
                Some(id) => format!("{id} has no settings"),
                None => "no plugin has settings".into(),
            }
        );
    }
    for (i, on, rows) in &out {
        println!("{}{}", i.id, if *on { "" } else { " (off)" });
        for (s, v) in rows {
            let shown = match v {
                Some(v) => v.clone(),
                None => format!("{} (default)", s.default),
            };
            println!("  {:<14} {:<18} {}", s.key, shown, s.help);
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub fn cmd_callouts(cx: &Ctx, css: bool) -> Res<ExitCode> {
    let list = lorewright_plugin::callouts();
    if css {
        print!("{}", lorewright_plugin::callout_css(&list));
    } else if cx.json {
        let o: Vec<Json> = list
            .iter()
            .map(|c| json!({"name": c.name, "label": c.label, "colour": c.colour, "icon": c.icon, "about": c.about}))
            .collect();
        println!("{}", json!({"callouts": o}));
    } else {
        for c in &list {
            println!("[!{:<9}] {:<14} {}", c.name, c.label, c.about);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// `plugins --check`: start every package that came with Lorewright, and name the ones it lacks.
pub fn check_packages(json: bool) -> Res<ExitCode> {
    use lorewright_registry::packages;
    let packages: Vec<_> = lorewright_registry::bundled()
        .iter()
        .filter_map(|p| packages::running(p.info().id))
        .collect();
    let missing = packages::missing();
    let tried: Vec<_> = packages.iter().map(|p| (p, p.try_out())).collect();
    let whole = missing.is_empty() && tried.iter().all(|(_, r)| r.is_ok());
    if json {
        let rows: Vec<Json> = tried
            .iter()
            .map(|(p, r)| json!({"id": p.manifest.id, "version": p.manifest.version, "error": r.as_ref().err()}))
            .collect();
        println!("{}", json!({"packages": rows, "missing": missing}));
    } else {
        for (p, r) in &tried {
            let how = r.as_ref().err().map_or("starts", |why| why);
            println!("{:<14} {:<14} {how}", p.manifest.id, p.manifest.version);
        }
        if !missing.is_empty() {
            println!(
                "No package here, so the built-in copy runs: {}",
                missing.join(", ")
            );
        }
    }
    Ok(match whole {
        true => ExitCode::SUCCESS,
        false => ExitCode::FAILURE,
    })
}

pub fn cmd_plugins(cx: &Ctx, on: &[String], off: &[String]) -> Res<ExitCode> {
    let all = plugins();
    let mut settings = lorewright_plugin::Settings::load(&cx.root)?;
    let mut said = Vec::new();
    for id in on {
        all.get(id).ok_or_else(|| format!("no plugin called '{id}'"))?;
        let also = all.switch_on(&mut settings, id);
        if !also.is_empty() {
            said.push(format!("{id} needs {}: switched on too", also.join(", ")));
        }
    }
    for id in off {
        let p = all.get(id).ok_or_else(|| format!("no plugin called '{id}'"))?;
        settings.set(&p.info(), false);
        let held: Vec<&str> = all
            .needed_by(id)
            .into_iter()
            .filter(|d| all.get(d).is_some_and(|q| settings.is_on(&q.info())))
            .collect();
        if !held.is_empty() {
            let verb = if held.len() == 1 { "needs" } else { "need" };
            said.push(format!("{} {verb} {id}, so off while it is", held.join(", ")));
        }
    }
    if !(on.is_empty() && off.is_empty()) && !cx.dry_run {
        settings.save(&cx.root)?;
    }
    let rows: Vec<_> = all
        .all()
        .iter()
        .map(|p| (p.info(), all.runs(&settings, p.info().id)))
        .collect();
    let mut installed = all.installed(&settings, None);
    // The CLI's own commands come before any plugin's.
    let own = <Cli as clap::CommandFactory>::command();
    let clashes = &mut installed.clashes;
    installed.offers.commands.retain(|(plugin, c)| {
        let free = own.find_subcommand(c.name).is_none();
        if !free {
            clashes.push(lorewright_plugin::Clash {
                what: "command",
                name: c.name.to_string(),
                kept: "lorewright",
                dropped: plugin,
            });
        }
        free
    });
    if cx.json {
        let o: Vec<Json> = rows
            .iter()
            .map(|(i, on)| json!({"id": i.id, "name": i.name, "kind": i.kind.name(), "on": on, "experimental": i.experimental,
                "package": lorewright_registry::packages::running(i.id).map(|p| &p.manifest.version),
                "requires": all.get(i.id).map(|p| p.requires().to_vec()).unwrap_or_default(),
                "waiting_for": all.needs_missing(&settings, i.id), "about": i.about}))
            .collect();
        let clashes: Vec<Json> = installed
            .clashes
            .iter()
            .map(|c| json!({"what": c.what, "name": c.name, "kept": c.kept, "dropped": c.dropped}))
            .collect();
        println!("{}", json!({"plugins": o, "clashes": clashes}));
    } else {
        for (i, on) in &rows {
            println!(
                "{:<4} {:<14} {:<6} {}",
                if *on { "on" } else { "off" },
                i.id,
                i.kind.name(),
                {
                    let mut about = i.about.to_string();
                    if i.experimental {
                        about = format!("(experimental) {about}");
                    }
                    let missing = all.needs_missing(&settings, i.id);
                    if settings.is_on(i) && !missing.is_empty() {
                        about = format!("(waiting for {}) {about}", missing.join(", "));
                    }
                    about
                }
            );
        }
        for l in &said {
            println!("note: {l}");
        }
        let packed = |i: &&str| lorewright_registry::packages::running(i).is_some();
        let packed = rows.iter().map(|(i, _)| i.id).filter(packed).count();
        if packed > 0 {
            println!("note: {packed} run as packages, not as built in (`--check` starts each)");
        }
        for l in all.order_problems() {
            println!("note: {l}");
        }
        for c in &installed.clashes {
            println!("note: {c}");
        }
        for (id, _) in &rows {
            let id = id.id;
            for (_, c) in installed.offers.commands.iter().filter(|(p, _)| *p == id) {
                println!("     lorewright {:<10} {}", c.name, c.about);
            }
            for (_, s) in installed.offers.build_steps.iter().filter(|(p, _)| *p == id) {
                let parts = if s.parts.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", s.parts.join(", "))
                };
                println!("     build step {:<10} {}{parts}", s.name, s.about);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub fn cmd_hooks(cx: &Ctx) -> Res<ExitCode> {
    use lorewright_core::hook::{self, Kind};
    let all = plugins();
    let settings = lorewright_plugin::Settings::load(&cx.root)?;
    let order: Vec<&str> = all.enabled(&settings).map(|p| p.info().id).collect();
    let rows: Vec<(&str, hook::Point, Vec<String>)> = hook::points()
        .into_iter()
        .map(|(owner, p)| {
            let who = if p.kind == Kind::Collect {
                Vec::new()
            } else {
                hook::at(p.name).iter().map(|h| h.plugin.to_string()).collect()
            };
            (owner, p, who)
        })
        .collect();
    let trouble = hook::troubles();
    if cx.json {
        let points: Vec<Json> = rows
            .iter()
            .map(|(owner, p, who)| json!({"point": p.name, "kind": p.kind.word(), "about": p.about, "owner": if owner.is_empty() { "core" } else { owner }, "plugins": who}))
            .collect();
        let t: Vec<Json> = trouble
            .iter()
            .map(|t| json!({"point": t.point, "plugin": t.plugin, "what": t.what}))
            .collect();
        println!(
            "{}",
            json!({"order": order, "points": points, "problems": all.order_problems(), "trouble": t})
        );
        return Ok(ExitCode::SUCCESS);
    }
    println!("Plugins run in this order: {}", order.join(", "));
    for l in all.order_problems() {
        println!("note: {l}");
    }
    for (owner, p, who) in &rows {
        let about = if owner.is_empty() {
            p.about.to_string()
        } else {
            format!("{} ({owner}'s)", p.about)
        };
        let by = match p.kind {
            Kind::Collect => "every plugin, in the order above".to_string(),
            _ if who.is_empty() => "nobody yet".to_string(),
            _ => who.join(" -> "),
        };
        println!("{:<18} {:<8} {}\n{:<27}{}", p.name, p.kind.word(), about, "", by);
    }
    for t in &trouble {
        println!("trouble at {}: {} {}", t.point, t.plugin, t.what);
    }
    Ok(ExitCode::SUCCESS)
}

/// Run a command of a plugin: its name, then its words.
pub fn cmd_plugin(cx: &Ctx, words: &[String]) -> Res<ExitCode> {
    let (name, args) = words.split_first().ok_or("no command given")?;
    let command = lorewright_plugin::command(name).ok_or_else(|| {
        let commands = plugins().all_commands();
        match commands
            .iter()
            .find(|(_, c)| c.name == name)
            .map(|(p, _)| p.info().id)
        {
            Some(id) => {
                format!("the {id} plugin is off for this vault (lorewright plugins --on {id})")
            }
            None => {
                use clap::CommandFactory;
                let cli = Cli::command();
                let mut all: Vec<&str> = cli.get_subcommands().map(|c| c.get_name()).collect();
                all.extend(commands.iter().map(|(_, c)| c.name));
                let meant = match find::meant(name, &all) {
                    Some(m) => format!("did you mean `lorewright {m}`? "),
                    None => String::new(),
                };
                format!("no command '{name}'. {meant}(`lorewright commands` lists them all)")
            }
        }
    })?;
    let pcx = cx.plugin(name);
    let out = command.call(&pcx, args);
    for line in pcx.warnings.take() {
        eprintln!("{line}");
    }
    if std::env::var_os("LOREWRIGHT_LOG").is_some() {
        for (plugin, line) in lorewright_registry::take_log() {
            eprintln!("[{plugin}] {line}");
        }
    }
    let out = out?;
    if !out.is_empty() {
        println!("{}", out.trim_end());
    }
    Ok(ExitCode::from(pcx.exit.get()))
}
