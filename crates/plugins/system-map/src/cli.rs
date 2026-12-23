//! `lorewright systems`: the map in words, for a script or an agent, or as a Mermaid chart for a note.

use std::collections::BTreeSet;

use lorewright_core::query;
use lorewright_plugin::clap::{self, CommandFactory, Parser};
use lorewright_plugin::{Args, Command, CommandCx};
use serde_json::{Value as Json, json};

use crate::facts::{self, Code, Fact};
use crate::model::{Fields, Systems, title};
use crate::plan::on_an_arrow;
use lorewright_parts::count;

type Res = Result<String, String>;

pub const RECIPES: &str = "\
lorewright systems --needs-work --json         # the systems whose page is behind its code, or with open tasks
lorewright systems \"Tide engine\"               # what one uses, what uses it, its pages, tasks and changed files
lorewright systems --mermaid                 # the map as a chart, to paste into a note";

pub fn commands() -> Vec<Command> {
    vec![
        Command::new(
            "systems",
            "[<note>] [--needs-work] [--where q] [--mermaid]: a project's systems, what each uses, and which are behind",
            &run,
        )
        .group("System map")
        .args(Args::new(&SystemsArgs::command)),
    ]
}

/// The project's systems: what each belongs to and uses, how its page stands against its code, and how
/// many tasks are open. With a note, all there is to know about that one.
#[derive(Parser)]
#[command(
    name = "systems",
    after_help = "Examples:\n  lorewright systems --needs-work --json\n  lorewright systems \"Tide engine\"\n  lorewright systems --where 'tags == gameplay' --mermaid"
)]
struct SystemsArgs {
    /// Only this system, with its pages, tasks and changed files.
    note: Option<String>,
    /// Only systems whose page is behind its code, or that have open tasks.
    #[arg(long)]
    needs_work: bool,
    /// Only systems this query matches.
    #[arg(long = "where", value_name = "query")]
    where_: Option<String>,
    /// As a Mermaid chart, in a block to paste into a note.
    #[arg(long, conflicts_with = "note")]
    mermaid: bool,
}

struct Map<'a> {
    cx: &'a CommandCx<'a>,
    systems: Systems,
    facts: Vec<Fact>,
    code: Code,
    tasks: Vec<lorewright_tasks_api::Task>,
}

fn run(cx: &CommandCx, args: &[String]) -> Res {
    let args: SystemsArgs = cx.parse(args)?;
    let systems = Systems::read(cx.vault, cx.schema, &Fields::set())?;
    let seat = cx.seat();
    // A chart says nothing of the code, unless it is asked which systems need work.
    let code = match args.mermaid && !args.needs_work {
        true => Code::Off,
        false => Code::ask(&seat),
    };
    if let Code::Failed(why) = &code {
        cx.warn(format!("the code can't be read: {why}"));
    }
    let tasks = facts::tasks(&seat).unwrap_or_default();
    let facts = facts::facts(cx.vault, &systems, &code, &tasks);
    let map = Map {
        cx,
        systems,
        facts,
        code,
        tasks,
    };
    if let Some(name) = args.note {
        let note = &cx.vault.notes[cx.find(&name)?];
        let s = (map.systems.named(&note.rel))
            .ok_or_else(|| format!("'{name}' is a note, but not a system on the map"))?;
        return Ok(match cx.json {
            true => map.json(s, true).to_string(),
            false => map.whole(s),
        });
    }
    let query = args.where_.map(|q| query::parse(&q)).transpose()?;
    let wanted = |s: &usize| {
        let note = &cx.vault.notes[map.systems.all[*s].index];
        (!args.needs_work || map.facts[*s].needs_work())
            && (query.as_ref()).is_none_or(|q| query::matches(q, note, cx.schema))
    };
    let shown: BTreeSet<usize> = (0..map.systems.all.len()).filter(wanted).collect();
    if args.mermaid {
        let chart = map.mermaid(&shown);
        return Ok(match cx.json {
            true => json!({ "mermaid": chart }).to_string(),
            false => format!("```mermaid\n{chart}```"),
        });
    }
    if cx.json {
        let all: Vec<Json> = shown.iter().map(|&s| map.json(s, false)).collect();
        return Ok(json!({ "systems": all }).to_string());
    }
    if shown.is_empty() {
        return Ok(match map.systems.all.is_empty() {
            true => "No systems. A page is one with the trait system, or with covers: in a vault that has no system notes.".into(),
            false => "None.".into(),
        });
    }
    let lines: Vec<String> = shown.iter().map(|&s| map.line(s)).collect();
    Ok(lines.join("\n"))
}

impl Map<'_> {
    fn names(&self, of: &[usize]) -> Vec<&str> {
        of.iter().map(|&s| self.systems.all[s].name.as_str()).collect()
    }

    /// What it belongs to, the nearest first.
    fn inside(&self, s: usize) -> Vec<&str> {
        let groups = self.systems.around(self.systems.all[s].inside);
        groups.map(|g| self.systems.groups[g].name.as_str()).collect()
    }

    fn line(&self, s: usize) -> String {
        let (of, fact) = (&self.systems.all[s], &self.facts[s]);
        let mut said = Vec::new();
        said.extend(self.inside(s).first().map(|g| format!("in {g}")));
        said.extend(
            fact.word
                .as_ref()
                .filter(|w| w.loud)
                .map(|w| w.text.to_lowercase()),
        );
        if !fact.tasks.is_empty() {
            said.push(count(fact.tasks.len(), "open task"));
        }
        let mut out = of.name.clone();
        if !said.is_empty() {
            out.push_str(&format!("  ({})", said.join("; ")));
        }
        if !of.uses.is_empty() {
            out.push_str(&format!("  -> {}", self.names(&of.uses).join(", ")));
        }
        out
    }

    fn whole(&self, s: usize) -> String {
        let of = &self.systems.all[s];
        let mut out = vec![self.line(s)];
        let mut say = |what: &str, all: Vec<String>| {
            if !all.is_empty() {
                out.push(format!("{what}: {}", all.join(", ")));
            }
        };
        let owned = |all: Vec<&str>| all.into_iter().map(String::from).collect::<Vec<_>>();
        // What it uses is on the first line. Where the page says why, once more with that.
        let why = |(&t, words): (&usize, &String)| format!("\n  {}: {words}", self.systems.all[t].name);
        let reasons: Vec<String> = of.why.iter().map(why).collect();
        let used_by = of.used_by.iter().map(|&u| {
            let user = &self.systems.all[u];
            let words = user.why.get(&s).map(|w| format!(" ({w})"));
            format!("{}{}", user.name, words.unwrap_or_default())
        });
        say("Used by", used_by.collect());
        say("Mentions", owned(self.names(&of.mentions)));
        let page = |&p: &usize| {
            let word = self
                .code
                .page(&self.cx.vault.notes[p].rel)
                .map(facts::word)
                .filter(|w| w.loud);
            let name = title(self.cx.vault, p);
            word.map_or(name.clone(), |w| format!("{name} ({})", w.text.to_lowercase()))
        };
        say("Pages", of.pages.iter().map(page).collect());
        let tasks = self.facts[s].tasks.iter().map(|&t| self.tasks[t].name.clone());
        say("Open tasks", tasks.collect());
        if let Some(p) = self.code.page(&of.note).filter(|p| !p.changed.is_empty()) {
            say(
                &format!("Changed since {}", facts::short(&p.verified_at)),
                p.changed.clone(),
            );
        }
        if !reasons.is_empty() {
            out.insert(1, format!("Why:{}", reasons.concat()));
        }
        out.join("\n")
    }

    fn json(&self, s: usize, whole: bool) -> Json {
        let (of, fact) = (&self.systems.all[s], &self.facts[s]);
        let mut o = json!({
            "name": of.name,
            "note": of.note,
            "part_of": self.inside(s),
            "uses": self.names(&of.uses),
            "used_by": self.names(&of.used_by),
            "behind": fact.is_behind(),
            "open_tasks": fact.tasks.len(),
        });
        if !of.why.is_empty() {
            let name = |t: &usize| self.systems.all[*t].name.clone();
            let why = of.why.iter().map(|(t, words)| (name(t), words.clone().into()));
            o["why"] = Json::Object(why.collect());
        }
        if let Some(w) = &fact.word {
            o["code"] = w.text.to_lowercase().into();
        }
        if whole {
            let tasks: Vec<_> = fact.tasks.iter().map(|&t| &self.tasks[t]).collect();
            let pages = of.pages.iter().map(|&p| {
                let note = &self.cx.vault.notes[p].rel;
                let code = self.code.page(note).map(|p| facts::word(p).text.to_lowercase());
                json!({ "note": note, "name": title(self.cx.vault, p), "code": code })
            });
            o["mentions"] = self.names(&of.mentions).into();
            o["pages"] = pages.collect();
            o["tasks"] = json!(tasks);
            if let Some(p) = self.code.page(&of.note) {
                o["verified_at"] = p.verified_at.clone().into();
                o["changed"] = p.changed.clone().into();
            }
        }
        o
    }

    /// The systems as a flowchart, with a box round each group.
    fn mermaid(&self, shown: &BTreeSet<usize>) -> String {
        let said = |name: &str| name.replace('"', "#quot;");
        let mut out = String::from("flowchart TD\n");
        let used: BTreeSet<usize> = (shown.iter())
            .flat_map(|&s| self.systems.around(self.systems.all[s].inside))
            .collect();
        let framed = |s: usize| self.systems.all[s].holds.filter(|g| used.contains(g));
        let id = |s: usize| framed(s).map_or(format!("s{s}"), |g| format!("g{g}"));
        // Groups open inside their parents, so by hand rather than one after another.
        let mut todo: Vec<(Option<usize>, usize, bool)> = vec![(None, 0, false)];
        while let Some((group, deep, shut)) = todo.pop() {
            let pad = "    ".repeat(deep.max(1));
            if shut {
                out.push_str(&format!("{pad}end\n"));
                continue;
            }
            if let Some(g) = group {
                let name = said(&self.systems.groups[g].name);
                out.push_str(&format!("{pad}subgraph g{g}[\"{name}\"]\n"));
                todo.push((group, deep, true));
            }
            let pad = "    ".repeat(deep + 1);
            for &s in shown {
                if self.systems.all[s].inside == group && framed(s).is_none() {
                    out.push_str(&format!("{pad}s{s}[\"{}\"]\n", said(&self.systems.all[s].name)));
                }
            }
            for &g in used
                .iter()
                .rev()
                .filter(|&&g| self.systems.groups[g].parent == group)
            {
                todo.push((Some(g), deep + 1, false));
            }
        }
        let within = |s: usize, g: Option<usize>| {
            g.is_some_and(|g| self.systems.around(self.systems.all[s].inside).any(|a| a == g))
        };
        for &s in shown {
            for &t in &self.systems.all[s].uses {
                if shown.contains(&t) && !within(s, framed(t)) && !within(t, framed(s)) {
                    let words = self.systems.all[s].why.get(&t);
                    let words = words.map(|w| format!("|\"{}\"|", said(&on_an_arrow(w).join(" "))));
                    let words = words.unwrap_or_default();
                    out.push_str(&format!("    {} -->{words} {}\n", id(s), id(t)));
                }
            }
        }
        out
    }
}
