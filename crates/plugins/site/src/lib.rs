//! The website: `lorewright site`, the vault written out as a website (the browser app,
//! every note as HTML, the maps and pictures). The writing itself is `lorewright-site`'s, which
//! the web build shares; this crate is the command, the maps it hands over and what
//! other plugins add to a note's page ([`extras`]). Maps, families, claims and handouts come
//! through contracts, each asked once for the whole vault, so none of them is linked in here.
//!
//! It is listed as a plugin so that a vault can switch it off, but it is always built in, never a
//! package: it hides for every plugin at once, and that mustn't rest on which are installed. Another
//! website is an exporter (`lorewright export`), which gets notes already cut to its readers.

mod extras;

use std::path::{Path, PathBuf};

use lorewright_core::visibility;
use lorewright_map_api::places::{All, MAPS};
use lorewright_plugin::clap::{self, CommandFactory, Parser};
use lorewright_plugin::contract::{Problem, Seat, Use};
use lorewright_plugin::{Args, Command, CommandCx, Effect, Info, Kind, Plugin};
use serde_json::json;

pub struct SitePlugin;

/// The plugin, for the app's and the CLI's lists.
pub static SITE: SitePlugin = SitePlugin;

impl Plugin for SitePlugin {
    fn info(&self) -> Info {
        Info {
            id: "site",
            name: "Website",
            about: "`lorewright site`: the vault as a website, with the browser app, every note as HTML, the maps and pictures",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }

    fn uses(&self) -> Vec<Use> {
        vec![
            MAPS.used("The maps, and what is on them"),
            lorewright_lineage_api::KIN.used("The family list on a person's page"),
            lorewright_knowledge_api::CLAIMS.used("A note's claims, on the GM's site"),
            lorewright_handout_api::PAGES.used("Handouts to print, on the GM's site"),
        ]
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command {
            name: "site",
            about: "[--out <dir>] [--public [--allow-unhidden]] [--title <t>] [--repo <owner/name>] [--branch <b>]: write the vault as a website (the browser app, every note as HTML, the map and pictures)",
            help: "",
            effect: Effect::Files,
            group: "",
            args: Some(Args {
                clap: &SiteArgs::command,
                effects: &[],
            }),
            run: &run_site,
        }]
    }
}

/// Write the vault as a website: the browser app, every note as HTML, the maps and pictures.
///
/// `--public` keeps the wiki's hiding rules (no Story/, no `publish: false` notes, and what the
/// switched-on plugins hide: "Behind the screen" with GM notes, secret `[!truth]` callouts with
/// Knowledge). While a plugin that hides secrets is off, a public site that would carry them is
/// refused.
#[derive(Parser)]
#[command(
    name = "site",
    after_help = "Examples:\n  lorewright site --out site\n  lorewright site --out public --public --repo owner/name"
)]
struct SiteArgs {
    /// Folder to write the site into.
    #[arg(long, value_name = "dir", default_value = "site")]
    out: PathBuf,
    /// Keep the wiki's hiding rules (for a site others will read).
    #[arg(long)]
    public: bool,
    /// With --public: write it even though a switched-off plugin's secrets would show.
    #[arg(long)]
    allow_unhidden: bool,
    /// The site's title (default: the vault folder's name).
    #[arg(long, value_name = "t")]
    title: Option<String>,
    /// GitHub repository the app's Edit button saves to.
    #[arg(long, value_name = "owner/name")]
    repo: Option<String>,
    /// The branch the Edit button commits to.
    #[arg(long, value_name = "b", default_value = "master")]
    branch: String,
}

fn run_site(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let a: SiteArgs = cx.parse(args)?;
    if a.public && !a.allow_unhidden {
        let notes = cx
            .vault
            .notes
            .iter()
            .filter(|n| lorewright_site::is_public(&n.rel, n.field("publish")))
            .map(|n| (n.stem.as_str(), n.body.as_str()));
        visibility::refuse_unkept(
            notes,
            visibility::Trust::Public,
            "a public site",
            "--allow-unhidden",
        )?;
    }
    let out = a.out.as_path();
    let title = a.title.unwrap_or_else(|| {
        let root = cx.root.canonicalize().unwrap_or_else(|_| cx.root.to_path_buf());
        root.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Lore".into())
    });
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let maps = maps(cx, out)?;
    let opts = lorewright_site::Options {
        public: a.public,
        title,
        repo: a.repo,
        branch: a.branch,
        thumbnail: Some(Box::new(|from, to, max| {
            lorewright_pictures::shrink(from, to, max).map(|_| ())
        })),
        extras: Some(extras::extras(cx.vault, out, a.public)?),
    };
    let s = lorewright_site::export(cx.vault, out, &opts, maps)?;
    if cx.json {
        return Ok(
            json!({"notes": s.notes, "hidden": s.hidden, "files": s.files, "wasm": s.wasm, "out": out})
                .to_string(),
        );
    }
    if cx.quiet {
        return Ok(String::new());
    }
    Ok(format!(
        "wrote {} notes{} and {} pictures to {}{}",
        s.notes,
        if s.hidden > 0 {
            format!(" ({} kept off the public site)", s.hidden)
        } else {
            String::new()
        },
        s.files,
        out.display(),
        if s.wasm {
            ""
        } else {
            " (without WebAssembly: queries and the edit preview are off)"
        }
    ))
}

/// Every map (`lorewright.places`), each picture shrunk into files/. None when no plugin that is on
/// keeps maps. Asked for as the vault's owner: the export leaves out what readers may not see.
fn maps(cx: &CommandCx, out: &Path) -> Result<Vec<lorewright_site::Map>, String> {
    let seat = Seat::new(cx.vault, cx.schema);
    let all = match MAPS.ask(&seat, &All {}) {
        Ok(all) => all,
        Err(Problem::Unavailable) => return Ok(Vec::new()),
        Err(Problem::Failed(why)) => return Err(why),
    };
    let mut maps = Vec::new();
    for (k, m) in all.into_iter().enumerate() {
        let file = if k == 0 {
            "files/world-map.jpg".to_string()
        } else {
            format!("files/map-{k}.jpg")
        };
        let size = lorewright_pictures::shrink(&cx.root.join(&m.image), &out.join(&file), 4096)?;
        maps.push(lorewright_site::Map {
            name: m.name,
            of: m.of,
            parent: m.parent,
            image: file,
            size,
            features: json!(m.places),
        });
    }
    Ok(maps)
}
