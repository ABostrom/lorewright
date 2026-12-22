//! Code wiki: for a wiki that documents a codebase. Each page lists the code it describes in `covers:`
//! (path globs from the repository's root) and the commit it was last checked against in
//! `verified_at:`. The checker, three commands and a panel then say where the wiki has fallen behind.
//!
//! [`wiki`] works it out; what is here and in [`panel`] only shows it. Lorewright reads the repository
//! and answers by contract (`lorewright.repo`): names of files and commits, never what is in a file.

mod glob;
mod panel;
mod wiki;

use lorewright_plugin_kit::core::check::{Cx, Finding, Level, Rule};
use lorewright_plugin_kit::panel::PanelSpec;
use lorewright_plugin_kit::plugin::config::{self, Setting, SettingKind};
use lorewright_plugin_kit::plugin::contract::{Seat, Use};
use lorewright_plugin_kit::plugin::{CheckRule, Command, CommandCx, Info, Job, Kind, Plugin};
use lorewright_sync_api::REPOSITORY;
use serde_json::json;

use wiki::{Behind, Code, Page};

pub struct CodeWiki;

pub static CODE_WIKI: CodeWiki = CodeWiki;

lorewright_plugin_kit::export!(CODE_WIKI);

const ID: &str = "code-wiki";

impl Plugin for CodeWiki {
    fn info(&self) -> Info {
        Info::new(
            ID,
            "Code wiki",
            "For a wiki that documents a codebase: pages say which code they cover, and the checker says when that code has moved on",
            Kind::World,
        )
    }

    fn types(&self) -> Vec<&'static str> {
        vec![
            include_str!("../types/_common.toml"),
            include_str!("../types/page.toml"),
        ]
    }

    fn uses(&self) -> Vec<Use> {
        vec![REPOSITORY.used("see which files the code has, and which changed since a page was checked")]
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

fn dead_covers(code: &Code, pages: &[Page]) -> Vec<Finding> {
    let mut found = Vec::new();
    for page in pages {
        for c in &page.covers {
            // A folder outside the repository has no files either.
            let files = code.files(glob::base(c)).unwrap_or_default();
            if !files.iter().any(|f| glob::matches(c, f)) {
                let why = format!("covers `{c}`, which matches no file");
                found.push(Finding::new(&page.note, why));
            }
        }
    }
    found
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
            dead: dead_covers(&code, &pages),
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
    let mut files = Vec::new();
    for folder in args {
        files.extend(code.uncovered(&pages, folder.trim_end_matches('/'))?);
    }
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
