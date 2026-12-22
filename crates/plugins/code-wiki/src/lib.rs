//! Code wiki: for a wiki that documents a codebase. Each page lists the code it describes in `covers:`
//! (path globs from the repository's root) and the commit it was last checked against in
//! `verified_at:`. The checker, three commands and a panel then say where the wiki has fallen behind.
//!
//! [`wiki`] works it out; what is here and in [`panel`] only shows it. Lorewright reads the repository
//! and answers by contract (`lorewright.repo`): names of files and commits, never what is in a file.

mod panel;
mod wiki;

use lorewright_code_wiki_api::{self as api, PAGES};
use lorewright_core::check::{Cx, Finding, Level, Rule};
use lorewright_panel::PanelSpec;
use lorewright_plugin::config::{self, Setting, SettingKind};
use lorewright_plugin::contract::{Contract, Seat, Use};
use lorewright_plugin::{CheckRule, Command, CommandCx, Info, Job, Kind, Plugin};
use lorewright_sync_api::CHANGED;
use serde_json::json;

use wiki::{Behind, Code, Page};

pub struct CodeWiki;

pub static CODE_WIKI: CodeWiki = CodeWiki;

const ID: &str = "code-wiki";

impl Plugin for CodeWiki {
    fn info(&self) -> Info {
        Info::new(
            ID,
            "Code wiki",
            "For a wiki that documents a codebase: pages say which code they cover, and the checker says when that code has moved on",
            Kind::World,
        )
        .off()
    }

    fn types(&self) -> Vec<&'static str> {
        vec![
            include_str!("../types/_common.toml"),
            include_str!("../types/page.toml"),
        ]
    }

    fn uses(&self) -> Vec<Use> {
        vec![CHANGED.used("see which files the code has, and which changed since a page was checked")]
    }

    fn contracts(&self) -> Vec<Contract> {
        let about = "Which pages of the wiki describe a file of the code";
        vec![
            Contract::new(api::CODE_WIKI, "1.0", about).answer(&PAGES, |seat, ask| {
                Ok(wiki::describing(&wiki::pages(seat.vault), &ask.file))
            }),
        ]
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        vec![
            &Finds("covers matches no file", |f| &f.dead),
            &Finds("page behind its code", |f| &f.stale),
            &Finds("verified_at is not a commit", |f| &f.unknown),
        ]
    }

    fn commands(&self) -> Vec<Command> {
        vec![
            Command::new(
                "pages",
                "<file>...: the wiki pages whose covers match these files",
                &pages,
            )
            .help(concat!(
                "Arguments:\n",
                "  <file>...   source files, as paths from the repository root\n",
                "Examples:\n",
                "  lorewright pages src/main.rs\n",
                "  lorewright pages src/lib.rs src/cli.rs --json"
            )),
            Command::new(
                "uncovered",
                "<folder>...: source files under these folders no page covers",
                &uncovered,
            )
            .help(concat!(
                "Arguments:\n",
                "  <folder>...   folders, as paths from the repository root\n",
                "Example:\n",
                "  lorewright uncovered src --json"
            )),
            Command::new(
                "stale",
                "each page behind its code, with the files that changed since it was verified",
                &stale,
            )
            .help(concat!(
                "No arguments. A page is behind when a file its covers match changed after its verified_at commit.\n",
                "Example:\n",
                "  lorewright stale --json"
            )),
        ]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::new("folders", "Folders of code", SettingKind::Text, "").help(
                "where the panel looks for files no page covers, with commas between: Source, Tools. Empty is the whole repository",
            ),
        ]
    }

    fn panels(&self) -> Vec<PanelSpec> {
        vec![panel::spec()]
    }

    fn jobs(&self) -> Vec<Job> {
        vec![panel::job()]
    }
}

/// The folders the panel looks in.
fn folders() -> Vec<String> {
    let set = config::of(ID).text("folders").unwrap_or_default();
    let folders = set.split(',').map(|f| f.trim().trim_end_matches('/').to_string());
    folders.collect()
}

/// `1 file`, `2 files`.
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// A commit's name as people write it.
fn short(commit: &str) -> String {
    commit.chars().take(9).collect()
}

/// The first few, and how many more there are.
fn list(files: &[String]) -> String {
    const SHOWN: usize = 5;
    let few = files[..files.len().min(SHOWN)].join(", ");
    match files.len().saturating_sub(SHOWN) {
        0 => few,
        more => format!("{few} and {more} more"),
    }
}

fn dead_covers(code: &Code, pages: &[Page]) -> Result<Vec<Finding>, String> {
    code.list(pages)?;
    let mut found = Vec::new();
    for page in pages {
        for c in &page.covers {
            if !code.has_file(c) {
                let why = format!("covers `{c}`, which matches no file");
                found.push(Finding::new(&page.note, why));
            }
        }
    }
    Ok(found)
}

fn stale_pages(code: &Code, pages: &[Page]) -> Result<Vec<Finding>, String> {
    let found = |Behind { page, changed }: Behind| {
        let n = count(changed.len(), "covered file");
        let why = format!(
            "{n} changed since {}: {}",
            short(&page.verified_at),
            list(&changed)
        );
        Finding::new(&page.note, why)
    };
    Ok(code.behind(pages)?.into_iter().map(found).collect())
}

fn unknown_commits(code: &Code, pages: &[Page]) -> Result<Vec<Finding>, String> {
    let mut found = Vec::new();
    for page in pages {
        let at = &page.verified_at;
        if !at.is_empty() && !code.has(at)? {
            let why = format!("verified_at {at} is not a commit in the repository");
            found.push(Finding::new(&page.note, why));
        }
    }
    Ok(found)
}

/// What the three rules find. They share it, so that a check reads the repository once.
#[derive(Default)]
struct Found {
    dead: Vec<Finding>,
    stale: Vec<Finding>,
    unknown: Vec<Finding>,
}

impl Found {
    fn of(seat: Seat) -> Result<Found, String> {
        let pages = wiki::pages(seat.vault);
        // A vault with no repository has nothing to be told about it.
        let Ok(code) = Code::of(seat) else {
            return Ok(Found::default());
        };
        Ok(Found {
            dead: dead_covers(&code, &pages)?,
            stale: stale_pages(&code, &pages)?,
            unknown: unknown_commits(&code, &pages)?,
        })
    }
}

/// A rule: what its findings are called, and which of [`Found`] they are.
struct Finds(&'static str, fn(&Found) -> &[Finding]);

impl Rule for Finds {
    fn kind(&self) -> &'static str {
        self.0
    }

    fn default_level(&self) -> Level {
        Level::Warning
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let found = cx.shared(|vault| Found::of(Seat::new(vault, Some(cx.schema))));
        match &*found {
            Ok(found) => out.extend_from_slice((self.1)(found)),
            Err(why) => out.push(Finding::crash(why.clone())),
        }
    }
}

fn code<'a>(cx: &CommandCx<'a>) -> Result<Code<'a>, String> {
    Code::of(Seat::new(cx.vault, cx.schema))
}

fn pages(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let root = code(cx)?.repository.root;
    if args.is_empty() {
        return Err("usage: pages <file>... (paths from the repository's root)".into());
    }
    let all = wiki::pages(cx.vault);
    let files = args.iter().map(|f| {
        // One typed in full is one from the root too.
        let f = f.replace('\\', "/");
        f.strip_prefix(&format!("{root}/")).unwrap_or(&f).to_string()
    });
    let rows: Vec<_> = files.map(|f| (wiki::covering(&all, &f), f)).collect();
    if cx.json {
        let rows: Vec<_> = (rows.iter())
            .map(|(pages, file)| json!({"file": file, "pages": pages}))
            .collect();
        return Ok(json!({ "files": rows }).to_string());
    }
    let line = |(pages, file): &(Vec<&str>, String)| match pages.as_slice() {
        [] => format!("{file}  <- no page"),
        pages => format!("{file}  <- {}", pages.join(", ")),
    };
    Ok(rows.iter().map(line).collect::<Vec<_>>().join("\n"))
}

fn uncovered(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let code = code(cx)?;
    if args.is_empty() {
        return Err("usage: uncovered <folder>... (from the repository's root)".into());
    }
    let pages = wiki::pages(cx.vault);
    let files = code.uncovered(&pages, args.to_vec())?;
    Ok(match files.len() {
        _ if cx.json => json!({ "uncovered": files }).to_string(),
        0 => "Every source file there is covered by a page.".into(),
        n => format!("{n} source files no page covers:\n{}", files.join("\n")),
    })
}

fn stale(cx: &CommandCx, _: &[String]) -> Result<String, String> {
    let behind = code(cx)?.behind(&wiki::pages(cx.vault))?;
    if cx.json {
        let rows: Vec<_> = (behind.iter())
            .map(|b| json!({"page": b.page.name, "verified_at": b.page.verified_at, "changed": b.changed}))
            .collect();
        return Ok(json!({ "stale": rows }).to_string());
    }
    if behind.is_empty() {
        return Ok("Every page is up to date with its code.".into());
    }
    let mut lines = vec![format!("{} pages behind their code:", behind.len())];
    lines.extend((behind.iter()).map(|b| {
        format!(
            "{} ({} files): {}",
            b.page.name,
            b.changed.len(),
            list(&b.changed)
        )
    }));
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use lorewright_code_wiki_api::Covering;
    use lorewright_core::{Schema, Vault};
    use lorewright_plugin::{Plugins, Settings};

    use super::*;

    fn installed<T>(f: impl FnOnce() -> T) -> T {
        let plugins = Plugins::new(vec![&CODE_WIKI]);
        let mut on = Settings::default();
        on.set(&CODE_WIKI.info(), true);
        plugins.installed(&on, None).with(f)
    }

    #[test]
    fn tells_other_plugins_which_pages_cover_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let write = |f: &str, text: &str| std::fs::write(tmp.path().join(f), text).unwrap();
        write("Ball.md", "---\ncovers:\n  - src/Gone/*\n  - src/ball/**\n---\n");
        write("Turn.md", "---\ncovers: src/turn/*.cpp\n---\n");
        let vault = Vault::open(tmp.path()).unwrap();
        installed(|| {
            let pages = |file: &str| {
                let file = file.into();
                PAGES
                    .ask(&Seat::new(&vault, None), &Covering { file })
                    .unwrap()
                    .pages
            };
            let ball = api::Page {
                note: "Ball.md".into(),
                name: "Ball".into(),
                glob: "src/ball/**".into(),
            };
            assert_eq!(pages("src/ball/deep/Ball.h"), [ball]);
            assert_eq!(pages("src/turn/deep/Turn.cpp"), []);
        });
    }

    #[test]
    fn a_vault_with_a_page_type_of_its_own_keeps_it() {
        let tmp = tempfile::tempdir().unwrap();
        let types = tmp.path().join(".types");
        // With no types of its own, it has the plugin's.
        let schema = installed(|| Schema::load(&types)).unwrap();
        assert!(schema.traits["page"].fields.contains_key("covers"));
        std::fs::create_dir(&types).unwrap();
        std::fs::write(
            types.join("page.toml"),
            "name = \"page\"\nbody = [\"Ours\"]\n[fields]\nteam = { type = \"text\" }\n",
        )
        .unwrap();
        let schema = installed(|| Schema::load(&types)).unwrap();
        let page = &schema.traits["page"];
        assert_eq!(page.body, ["Ours"]);
        assert_eq!(page.fields.keys().collect::<Vec<_>>(), ["team"]);
    }
}
