use lorewright_extension_api::{
    self as lw, ActionResult, Audience, Completion, Edit, Extension, Finding, Hidden, HookResult,
    ImportedNote, InFile, UiNode, vault,
};

struct Test;

impl Extension for Test {
    fn new() -> Self {
        Test
    }

    fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
        match check {
            "forever" => {
                let mut n: u64 = 0;
                loop {
                    n = std::hint::black_box(n.wrapping_add(1));
                }
            }
            "panics" => panic!("on purpose"),
            // Slow by the clock but light on fuel: the work is the host's.
            "dawdles" => loop {
                std::hint::black_box(vault::query("status == canon")?);
            },
            "linked" => Ok(vault::note_names()
                .into_iter()
                .flat_map(|n| {
                    vault::links(&n)
                        .into_iter()
                        .filter(|l| vault::note_path(l).is_none())
                        .map(move |l| Finding::new(n.clone(), format!("links to {l}, which has no note")))
                })
                .collect()),
            _ => Err(format!("no check called '{check}'")),
        }
    }

    fn run_command(&self, command: &str, args: &[String], _json: bool) -> Result<String, String> {
        if command == "repo-root" {
            // Not asked for in extension.toml: the host must refuse.
            return lw::repo::root();
        }
        if command == "rows" {
            let (expr, fields) = args.split_first().ok_or("usage: rows <query> <field>...")?;
            let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
            return Ok(vault::rows(expr, &fields)?
                .into_iter()
                .map(|r| {
                    let vals: Vec<String> = r.fields.iter().map(|f| f.join(",")).collect();
                    format!("{}: {}\n", r.note, vals.join(" | "))
                })
                .collect());
        }
        if command != "echo" {
            return Err(format!("no command called '{command}'"));
        }
        let (note, field) = match args {
            [n, f] => (n, f),
            _ => return Err("usage: echo <note> <field>".into()),
        };
        lw::log(&format!("echo {note} {field}"));
        let q = vault::query("Place").unwrap_or_default();
        Ok(format!(
            "{} | {} | places: {}",
            vault::field_values(note, field).join(","),
            vault::links(note).join(","),
            q.join(",")
        ))
    }

    fn run_render(&self, lang: &str, code: &str) -> Result<String, String> {
        if code.is_empty() {
            return Err(format!("an empty {lang} block"));
        }
        Ok(format!("**{}**", code.to_uppercase()))
    }

    /// The open note's links, each a note line, under a heading.
    fn run_panel(&self, panel: &str, note: Option<&str>) -> Result<Vec<UiNode>, String> {
        if panel != "links" {
            return Err(format!("no panel called '{panel}'"));
        }
        let Some(note) = note else {
            return Ok(vec![UiNode::muted("Open a note to see its links.")]);
        };
        let links = vault::links(note);
        let mut out = vec![
            UiNode::heading(note),
            UiNode::field("links", links.len().to_string()),
            UiNode::divider(),
        ];
        out.extend(links.into_iter().map(|l| UiNode::note(l).at(1)));
        Ok(out)
    }

    /// After `@`, note names starting with what follows.
    fn run_complete(&self, _note: Option<&str>, line: &str, _frontmatter: bool) -> Vec<Completion> {
        let Some(at) = line.rfind('@') else {
            return Vec::new();
        };
        let typed = &line[at + 1..];
        vault::note_names()
            .into_iter()
            .filter(|n| n.starts_with(typed))
            .map(|n| Completion {
                label: n.clone(),
                insert: format!("[[{n}]]"),
                replace: (typed.len() + 1) as u32,
                detail: "note".into(),
            })
            .collect()
    }

    /// Every Place note gets `seen: yes`.
    fn run_build_step(&self, step: &str, _notes: &[String]) -> Result<ActionResult, String> {
        if step != "mark-places" {
            return Err(format!("no build step called '{step}'"));
        }
        let places = vault::query("Place")?;
        let edits = places
            .iter()
            .map(|n| Edit::set(n.as_str(), "seen", &["yes"]))
            .collect();
        Ok(ActionResult::new(format!("{} places", places.len()), edits))
    }

    /// Saving mends "teh"; publishing refuses a file called `Secret*` and
    /// breaks on `Unsure`, `Panic` and `Forever`; a save of `Ping` marks
    /// Ashford `rung`.
    fn run_hook(&self, point: &str, files: &[String], text: Option<&str>) -> Result<HookResult, String> {
        Ok(match point {
            "note.saving" => {
                let typo = lw::setting("typo").unwrap_or_default();
                let text = text.unwrap_or_default();
                HookResult::Text(if typo.is_empty() {
                    text.to_string()
                } else {
                    text.replace(&typo, "the")
                })
            }
            "publish.before" if files.iter().any(|f| f.starts_with("Secret")) => {
                HookResult::Refuse("Secret notes stay home".into())
            }
            // A gate that breaks, three ways.
            "publish.before" if files.iter().any(|f| f == "Unsure.md") => return Err("can't tell".into()),
            "publish.before" if files.iter().any(|f| f == "Panic.md") => panic!("on purpose"),
            "publish.before" if files.iter().any(|f| f == "Forever.md") => loop {
                std::hint::black_box(());
            },
            "note.saved" if files.iter().any(|f| f == "Ping.md") => {
                HookResult::Edits(vec![Edit::set("Ashford", "rung", &["yes"])])
            }
            _ => HookResult::Pass,
        })
    }

    /// Lines that start `GM:` are the GM's alone.
    fn run_visibility(&self, body: &str) -> Result<Vec<Hidden>, String> {
        if body.contains("FAIL") {
            return Err("cannot tell".into());
        }
        Ok(body
            .split('\n')
            .enumerate()
            .filter(|(_, l)| l.starts_with("GM:"))
            .map(|(i, _)| Hidden::new(i as u32..i as u32 + 1, Audience::Players))
            .collect())
    }

    /// `Name, House` per line.
    fn run_import(
        &self,
        importer: &str,
        files: &[InFile],
        options: &std::collections::BTreeMap<String, String>,
    ) -> Result<Vec<ImportedNote>, String> {
        if importer != "roster" {
            return Err(format!("no importer called '{importer}'"));
        }
        let status = options.get("status").map_or("stub", |v| v.as_str());
        let mut out = Vec::new();
        for f in files {
            let text = std::str::from_utf8(&f.contents).map_err(|_| format!("{} is not text", f.path))?;
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                let (name, house) = line.split_once(',').unwrap_or((line, ""));
                let mut n = ImportedNote::new(name.trim(), &["character"]).field("status", &[status]);
                if !house.trim().is_empty() {
                    let link = format!("[[{}]]", house.trim());
                    n = n.field("house", &[&link]);
                }
                out.push(n);
            }
        }
        Ok(out)
    }
}

lw::register_extension!(Test);
