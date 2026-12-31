//! `lorewright gen`: draft notes from the vault's generators and pipelines, change the draft
//! between calls, and lock it in. The engine is `lorewright-gen`; the Generate panel does the same.

use std::collections::BTreeMap;
use std::path::PathBuf;

use lorewright_core::ops::Ops;
use lorewright_gen::{Choice, Choices, Generators, Limit, Rng, existing, moving, options, pipeline};
use lorewright_map_data::map;
use lorewright_plugin::clap::{self, CommandFactory, Parser};
use lorewright_plugin::{Args, Command, CommandCx, Effect};
use serde_json::json;

use crate::advanced::MOST;

type Res<T> = Result<T, String>;

pub fn commands() -> Vec<Command> {
    vec![Command::new("gen", "<run> [--from note] [--at x,y] [--seed n] [--choices key.field] [--lock]: make notes with the vault's generators; nothing is written until --lock", &run_gen).effect(Effect::WritesWith("--lock")).group("Generators").args(Args::new(&GenArgs::command))]
}

/// Make notes with the vault's generators and pipelines (the generators plugin). Shows the draft
/// and its conflicts; nothing is written until --lock. Keep a draft between calls with --save and
/// --request, changing it with --pin, --reroll, --off and --fix. --choices says what a field could be.
/// --count, --chance, --limit and --between change what a whole stage makes; --preset keeps such changes.
#[derive(Parser)]
#[command(
    name = "gen",
    after_help = "Examples:\n  lorewright gen list\n  lorewright gen village --from Greyvale --seed 7 --save draft.json\n  lorewright gen --request draft.json --choices village.0.size\n  lorewright gen village --from Greyvale --count folk=3 --limit \"folk.trade=smith; miller\" --save-preset \"Smiths and millers\"\n  lorewright gen --request draft.json --reroll village.0/folk.1 --save draft.json\n  lorewright gen --request draft.json --lock"
)]
struct GenArgs {
    /// A pipeline, generator or trait (`gen:<name>` for a generator that shares a pipeline's name).
    /// `list` lists them, and the vault's lists; `threads --from <note>` says what is unsettled round a note,
    /// and what could start from it; `check` checks the vault's generator files.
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
    /// Fill a place in the draft with a note the vault has: key=note
    /// (`village.0/folk.0=Edda`). `key=` drafts a new one there again. Repeatable.
    #[arg(long = "use", value_name = "key=note")]
    use_: Vec<String>,
    /// How many new notes a stage makes for each it starts from: stage=2 or stage=1-3. For this and the
    /// four after it, nothing after the `=` goes back to what the pipeline says, and all are repeatable.
    #[arg(long, value_name = "stage=n")]
    count: Vec<String>,
    /// How often a stage makes each of its notes, or gives a field a value: stage=0.5, stage.field=0.2,
    /// stage.field=never, stage=always.
    #[arg(long, value_name = "stage=odds")]
    chance: Vec<String>,
    /// What a field may be in a stage's notes: stage.field=20-40, or values split on ';'.
    #[arg(long, value_name = "stage.field=values")]
    limit: Vec<String>,
    /// Who a stage of ties is between, by note or key: stage=Edda, or
    /// stage=Edda;village.0/folk.0 for both ends.
    #[arg(long, value_name = "stage=note")]
    between: Vec<String>,
    /// Whether a stage may give somebody new the surname of people they aren't related to: stage=allow.
    #[arg(long, value_name = "stage=allow")]
    surnames: Vec<String>,
    /// Move an existing note that --use put here, with whoever lives with them: key.field=household,
    /// =alone, or =Nell;Una for just those. `key.field=stay` leaves them where they are. Repeatable.
    #[arg(long = "move", value_name = "key.field=who")]
    move_: Vec<String>,
    /// What becomes of a link that somebody who moves leaves behind: note.field=empty, =keep, or the note
    /// that takes it (repeatable).
    #[arg(long, value_name = "note.field=who")]
    left: Vec<String>,
    /// Show what the fields of a stage's notes could be, to limit them with --limit and --chance.
    #[arg(long, value_name = "stage", conflicts_with_all = ["lock", "each", "choices"])]
    fields: Option<String>,
    /// Use the stages, counts and limits kept as a preset. `gen list` lists them.
    #[arg(long, value_name = "name")]
    preset: Option<String>,
    /// Keep this run's stages, counts and limits as a preset (`.lorewright/presets/<name>.toml`).
    #[arg(long, value_name = "name", conflicts_with_all = ["lock", "each", "choices", "fields"])]
    save_preset: Option<String>,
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
        chance,
        limit,
        between,
        surnames,
        move_,
        left,
        fields,
        preset,
        save_preset,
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
            let presets = g.presets()?.into_iter();
            let presets = presets.map(|(name, p)| format!("{:<10} {name:<24} for {}", "preset", p.run));
            return Ok(lines(
                cat.iter()
                    .map(|e| format!("{:<10} {:<24} {}", e.kind, e.id, e.description))
                    .chain(presets)
                    .chain(lists),
            ));
        }
        Some("threads") => {
            let from = from.ok_or("`gen threads` wants --from: the note to look round")?;
            let found = g.loose(&Ops::new(cx.vault, cx.schema, "gen threads"), &from)?;
            if cx.json {
                return serde_json::to_string(&found).map_err(|e| e.to_string());
            }
            if found.is_empty() {
                return Ok(format!("no loose threads around {from}"));
            }
            let mut out = Vec::new();
            for l in &found {
                out.push(format!("{:<16} {}", l.name, l.says));
                if let Some(r) = &l.start {
                    let pins = r
                        .pins
                        .iter()
                        .flat_map(|(key, p)| p.iter().map(move |(f, v)| (key, f, v)));
                    let pins = pins.map(|(key, f, v)| format!(" --pin \"{key}.{f}={}\"", v.join("; ")));
                    let pins: String = pins.collect();
                    let from = r.from.as_deref().unwrap_or(&l.note);
                    out.push(format!("{:<16} gen {} --from \"{}\"{pins}", "", r.run, from));
                }
            }
            return Ok(lines(out));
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
    if let Some(name) = &preset {
        let all = g.presets()?;
        let p = all.get(name).ok_or_else(|| {
            let names: Vec<&str> = all.keys().map(String::as_str).collect();
            format!("no preset called '{name}' (there is {})", names.join(", "))
        })?;
        if req.run.is_empty() {
            req.run = p.run.clone();
        } else if req.run != p.run {
            return Err(format!("the preset '{name}' is for {}", p.run));
        }
        req = p.onto(&req);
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
        let o = stage_of(&g, &req, &o)?;
        if !req.off.contains(&o) {
            req.off.push(o);
        }
    }
    // The drafts named here, which the run must make: a mistyped key would change nothing, unsaid.
    let mut named: Vec<String> = Vec::new();
    for u in use_ {
        let (key, note) = (u.split_once('=')).ok_or(format!("--use wants key=note: {u}"))?;
        named.push(key.into());
        req = match note.trim() {
            "" => existing::make_new(&req, key),
            note => existing::use_note(&req, key, note),
        };
    }
    let told = Told {
        count,
        chance,
        limit,
        between,
        surnames,
    };
    req = told.onto(cx, &g, req)?;
    for p in pin {
        let (target, value) = p
            .split_once('=')
            .ok_or(format!("--pin wants key.field=value: {p}"))?;
        let (key, field) = target
            .rsplit_once('.')
            .ok_or(format!("--pin wants key.field=value: {p}"))?;
        named.push(key.into());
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
        named.push(field_of(&k).map_or(k.as_str(), |(key, _)| key).into());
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
    req = moves(req, &move_, &left)?;
    named.extend((move_.iter()).filter_map(|m| Some(field_of(m.split_once('=')?.0)?.0.to_string())));
    // A preset, or a run from many notes, has no drafts of its own to look in.
    if !named.is_empty() && save_preset.is_none() && each.is_none() {
        let out = g.run(&mut Ops::new(cx.vault, cx.schema, "gen keys"), &req)?;
        let keys: Vec<&str> = out.drafts.iter().map(|m| m.key.as_str()).collect();
        if let Some(no) = named.iter().find(|n| !keys.contains(&n.as_str())) {
            return Err(format!(
                "no draft '{no}' in this run (there is {})",
                keys.join(", ")
            ));
        }
    }
    if let Some(p) = &save {
        std::fs::write(p, serde_json::to_string_pretty(&req).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    }
    if let Some(name) = &save_preset {
        return cx.report_change("gen preset", |ops| g.save_preset(ops, name, &req));
    }
    if let Some(stage) = &fields {
        let stage = stage_of(&g, &req, stage)?;
        let mut ops = Ops::new(cx.vault, cx.schema, "gen fields");
        let found = g.fields(&mut ops, &req, &stage)?;
        return match cx.json {
            true => serde_json::to_string(&found).map_err(|e| e.to_string()),
            false if found.is_empty() => Ok(format!("{stage} makes nothing new here")),
            false => Ok(lines(found.iter().map(in_short))),
        };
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

/// Who moves with whom, and what becomes of what they leave.
fn moves(mut req: pipeline::Request, who: &[String], left: &[String]) -> Res<pipeline::Request> {
    for m in who {
        let wants = format!("--move wants key.field=household, alone, stay or names: {m}");
        let (id, who) = m.split_once('=').ok_or(&wants)?;
        field_of(id).ok_or(&wants)?;
        if who == "stay" {
            req = moving::stay(&req, id);
            continue;
        }
        req = moving::start(&req, id)?;
        req.moves.entry(id.to_string()).or_default().with = match who {
            "household" => None,
            "alone" => Some(Vec::new()),
            names => Some(parts(names)),
        };
    }
    for l in left {
        let (link, fate) = (l.split_once('=')).ok_or(format!("--left wants note.field=who: {l}"))?;
        if req.moves.is_empty() {
            return Err("--left goes with --move: nobody moves in this run".into());
        }
        let fate = match fate {
            "" | "empty" => moving::Fate::Empty,
            "keep" => moving::Fate::Keep,
            name => moving::Fate::Give(name.to_string()),
        };
        for m in req.moves.values_mut() {
            m.left.insert(link.to_string(), fate.clone());
        }
    }
    Ok(req)
}

/// A move in lines: who goes, who stays, and what is left.
fn moved(m: &moving::Moving) -> Vec<String> {
    let mut out = vec![format!(
        "> {} moves from {} to {}  ({})",
        m.who, m.from, m.to, m.id
    )];
    for (r, home) in (m.household.iter().map(|r| (r, true))).chain(m.family.iter().map(|r| (r, false))) {
        let age = r.age.map(|a| format!(", {a}")).unwrap_or_default();
        let does = match (r.moves, home, &r.lives) {
            (true, ..) => "moves too".to_string(),
            (_, true, _) | (_, _, None) => "stays".into(),
            (_, _, Some(at)) => format!("stays in {at}"),
        };
        out.push(format!("    {} ({}{age}) {does}", r.note, r.relation));
    }
    for l in &m.left {
        let fate = match &l.fate {
            moving::Fate::Empty => "left empty".to_string(),
            moving::Fate::Keep => "kept".into(),
            moving::Fate::Give(to) => format!("goes to {to}"),
        };
        out.push(format!("    {} ({}) {fate}", l.id, l.to.join(", ")));
    }
    out
}

/// What the command line says about stages.
struct Told {
    count: Vec<String>,
    chance: Vec<String>,
    limit: Vec<String>,
    between: Vec<String>,
    surnames: Vec<String>,
}

impl Told {
    fn onto(self, cx: &CommandCx, g: &Generators, mut req: pipeline::Request) -> Res<pipeline::Request> {
        for c in &self.count {
            let wants = format!("--count wants stage=2 or stage=1-3: {c}");
            let (stage, n) = c.split_once('=').ok_or(&wants)?;
            let n = match n.trim() {
                "" => None,
                n => Some(counted(n).ok_or(&wants)?),
            };
            req = options::set(&req, &stage_of(g, &req, stage)?, |o| o.count = n);
        }
        for c in &self.chance {
            let wants = format!("--chance wants stage=0.5, stage.field=never or stage=always: {c}");
            let (at, odds) = c.split_once('=').ok_or(&wants)?;
            let odds = match odds.trim() {
                "" => None,
                odds => Some(chance_of(odds).ok_or(&wants)?),
            };
            req = match at.split_once('.') {
                Some((stage, field)) => {
                    let could = could_be(cx, g, &req, stage, field)?;
                    options::limit(&req, stage.trim(), &could.field, |l| l.chance = odds)
                }
                None => options::set(&req, &stage_of(g, &req, at)?, |o| o.chance = odds),
            };
        }
        for l in &self.limit {
            let wants = format!("--limit wants stage.field=20-40 or stage.field=a;b: {l}");
            let (at, values) = l.split_once('=').ok_or(&wants)?;
            let (stage, field) = at.split_once('.').ok_or(&wants)?;
            let could = could_be(cx, g, &req, stage, field)?;
            let Limit { only, range, .. } =
                limited(&could, values).ok_or(format!("{field} is a number: --limit {at}=20-40"))?;
            req = options::limit(&req, stage.trim(), &could.field, |l| {
                (l.only, l.range) = (only, range);
            });
        }
        for b in &self.between {
            let (stage, who) = (b.split_once('=')).ok_or(format!("--between wants stage=note: {b}"))?;
            let stage = stage_of(g, &req, stage)?;
            if !g
                .stages(&req.run)?
                .iter()
                .any(|s| s.id == stage && s.ties.is_some())
            {
                return Err(format!("--between is for a stage of ties: '{stage}' makes notes"));
            }
            let who: Vec<String> = parts(who);
            if who.len() > 2 {
                return Err(format!("--between takes two notes at most: {b}"));
            }
            req = options::set(&req, &stage, |o| o.between = who);
        }
        for s in &self.surnames {
            let same = match s.split_once('=') {
                Some((stage, "allow")) => Some((stage, true)),
                Some((stage, "" | "avoid")) => Some((stage, false)),
                _ => None,
            };
            let (stage, same) = same.ok_or(format!("--surnames wants stage=allow or stage=avoid: {s}"))?;
            req = options::set(&req, &stage_of(g, &req, stage)?, |o| o.same_surnames = same);
        }
        Ok(req)
    }
}

/// A stage of the run, or what there is instead.
fn stage_of(g: &Generators, req: &pipeline::Request, name: &str) -> Res<String> {
    let stages = g.stages(&req.run)?;
    let ids: Vec<&str> = stages.iter().map(|s| s.id.as_str()).collect();
    match ids.contains(&name.trim()) {
        true => Ok(name.trim().to_string()),
        false => Err(format!(
            "no stage called '{}' (there is {})",
            name.trim(),
            ids.join(", ")
        )),
    }
}

/// What a field of a stage's drafts could be, or an error when nothing picks it.
fn could_be(
    cx: &CommandCx,
    g: &Generators,
    req: &pipeline::Request,
    stage: &str,
    field: &str,
) -> Res<Choices> {
    let (stage, field) = (stage_of(g, req, stage)?, field.trim());
    let found = g.fields(&mut Ops::new(cx.vault, cx.schema, "gen fields"), req, &stage)?;
    if found.is_empty() {
        return Err(format!(
            "{stage} makes nothing new here, so {field} can't be limited"
        ));
    }
    let names: Vec<&str> = found.iter().map(|c| c.field.as_str()).collect();
    let no = format!(
        "no picker fills '{field}' of {stage} (there is {})",
        names.join(", ")
    );
    found.iter().find(|c| c.field == field).cloned().ok_or(no)
}

fn parts(text: &str) -> Vec<String> {
    let all = text.split(';').map(|v| v.trim().to_string());
    all.filter(|v| !v.is_empty()).collect()
}

/// `20-40` for a field that is a number, else the values it may be. None for a number that isn't one.
fn limited(could: &Choices, text: &str) -> Option<Limit> {
    let range = could.numbers().and_then(|_| {
        let text = text.trim();
        // `-5-5`: the first may be below nothing.
        let at = text
            .char_indices()
            .skip(1)
            .find(|(_, c)| *c == '-')
            .map(|(i, _)| i);
        let (low, high) = at.map_or((text, text), |i| (&text[..i], &text[i + 1..]));
        let (low, high): (i64, i64) = (low.trim().parse().ok()?, high.trim().parse().ok()?);
        (low <= high).then_some([low, high])
    });
    let only = match range {
        Some(_) => Vec::new(),
        None => could.typed(text),
    };
    let number = |v: &String| v.parse::<i64>().is_ok();
    (could.numbers().is_none() || only.iter().all(number)).then_some(Limit {
        only,
        range,
        chance: None,
    })
}

/// `never`, `always`, or odds from 0 to 1.
fn chance_of(text: &str) -> Option<f64> {
    match text {
        "never" => Some(0.0),
        "always" => Some(1.0),
        n => n.parse().ok().filter(|c| (0.0..=1.0).contains(c)),
    }
}

/// `2` or `1-3`.
fn counted(n: &str) -> Option<[usize; 2]> {
    let (low, high) = n.split_once('-').unwrap_or((n, n));
    let (low, high) = (low.trim().parse().ok()?, high.trim().parse().ok()?);
    (low <= high && high <= MOST).then_some([low, high])
}

/// A field and what it could be, on a line.
fn in_short(c: &Choices) -> String {
    let mut said = match (c.numbers(), c.choices.as_slice()) {
        (Some([low, high]), _) => format!("{low} to {high}"),
        (None, []) => "anything".into(),
        (None, all) => {
            let mut some: Vec<&str> = all.iter().take(8).map(|c| c.value.as_str()).collect();
            let more = format!("{} more", all.len().saturating_sub(8));
            if all.len() > 8 {
                some.push(&more);
            }
            some.join("; ")
        }
    };
    if let Some(odds) = c.chance {
        said += &format!("  (chance {odds})");
    }
    format!("{:<16} {said}", c.field)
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
                       "found": out.found, "changes": out.changes, "moves": out.moves,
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
    said.extend(out.moves.iter().flat_map(moved));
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
        assert_eq!(counted("2"), Some([2, 2]));
        assert_eq!(counted(" 0 - 3"), Some([0, 3]));
        for wrong in ["", "folk", "3-1", "-1", "1000"] {
            assert_eq!(counted(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_limit_is_numbers_only_for_a_number() {
        let age = Choices {
            range: Some([0, 90]),
            ..Choices::none("age")
        };
        assert_eq!(limited(&age, "20-40").unwrap().range, Some([20, 40]));
        assert_eq!(limited(&age, "-5--2").unwrap().range, Some([-5, -2]));
        assert_eq!(limited(&age, "7").unwrap().range, Some([7, 7]));
        assert_eq!(limited(&age, "3; 5").unwrap().only, ["3", "5"]);
        assert_eq!(limited(&age, "9-7"), None);
        let trade = limited(&Choices::none("trade"), "smith; 20-40").unwrap();
        assert_eq!((trade.only.len(), trade.range), (2, None));
        assert_eq!(chance_of("never"), Some(0.0));
        assert_eq!(chance_of("2"), None);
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

    #[test]
    fn a_key_with_no_draft_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let w = |rel: &str, text: &str| {
            let p = dir.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        w("docs/Millford.md", "---\ncomponents: [settlement]\n---\n");
        w(
            ".types/settlement.toml",
            "name = \"settlement\"\n[fields]\nsize = { type = \"text\" }\n",
        );
        w(
            ".lorewright/generators/village.toml",
            "makes = [\"settlement\"]\n[fields]\nname = { value = \"Ashford\" }\n",
        );
        let vault = lorewright_core::Vault::open(dir.path()).unwrap();
        let schema = lorewright_core::Schema::load(&dir.path().join(".types")).unwrap();
        let run = |more: &[&str]| {
            let cx = CommandCx::new(dir.path(), &vault, Some(&schema), "gen");
            let args = ["village"].iter().chain(more);
            run_gen(&cx, &args.map(|w| w.to_string()).collect::<Vec<_>>())
        };
        let first = run(&[]).unwrap();
        let key = first.split_whitespace().next().unwrap();
        let sized = run(&["--pin", &format!("{key}.size=hamlet")]).unwrap();
        assert!(sized.contains("size: hamlet"), "{sized}");
        for wrong in [
            ["--pin", "folk.0.size=hamlet"],
            ["--reroll", "folk.0"],
            ["--use", "folk.0=Millford"],
            ["--move", "folk.0.location=alone"],
        ] {
            assert_eq!(
                run(&wrong).unwrap_err(),
                format!("no draft 'folk.0' in this run (there is {key})")
            );
        }
        let off = run(&["--off", "folk"]).unwrap_err();
        assert!(off.starts_with("no stage called 'folk'"), "{off}");
    }
}
