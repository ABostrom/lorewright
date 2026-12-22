//! The website plugin: `lorewright site`, the vault written out as a website (the browser app,
//! every note as HTML, the maps and pictures). The writing itself is `lorewright-site`'s, which
//! the web build shares; this crate is the command, the maps it hands over and what
//! other plugins add to a note's page ([`extras`]). Maps, families, claims and handouts come
//! through those plugins' contracts and services, so none of them is linked in here.

mod extras;

use std::path::{Path, PathBuf};

use lorewright_core::visibility;
use lorewright_map_api::places::{All, MAPS};
use lorewright_plugin::contract::{Problem, Seat, Use};
use lorewright_plugin::{Command, CommandCx, Effect, Info, Kind, Plugin};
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
        ]
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command {
            name: "site",
            about: "[--out <dir>] [--public [--allow-unhidden]] [--title <t>] [--repo <owner/name>] [--branch <b>]: write the vault as a website (the browser app, every note as HTML, the map and pictures)",
            help: concat!(
                "`--public` keeps the wiki's hiding rules (no Story/, no `publish: false` notes, and what the switched-on plugins hide: \"Behind the screen\" with GM notes, secret `[!truth]` callouts with Knowledge). While a plugin that hides secrets is off, a public site that would carry them is refused.\n",
                "Options:\n",
                "  --out <dir>             folder to write the site into (default \"site\")\n",
                "  --public                keep the wiki's hiding rules (for a site others will read)\n",
                "  --allow-unhidden        with --public: write it even though a switched-off plugin's secrets would show\n",
                "  --title <t>             the site's title (default: the vault folder's name)\n",
                "  --repo <owner/name>     GitHub repository the app's Edit button saves to\n",
                "  --branch <b>            the branch the Edit button commits to (default \"master\")\n",
                "Examples:\n",
                "  lorewright site --out site\n",
                "  lorewright site --out public --public --repo owner/name"
            ),
            effect: Effect::Files,
            group: "",
            args: None,
            run: &run_site,
        }]
    }
}

/// The words after `site`.
#[derive(Debug, PartialEq)]
struct Args {
    out: PathBuf,
    public: bool,
    allow_unhidden: bool,
    title: Option<String>,
    repo: Option<String>,
    branch: String,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        out: PathBuf::from("site"),
        public: false,
        allow_unhidden: false,
        title: None,
        repo: None,
        branch: "master".into(),
    };
    let mut it = args.iter();
    while let Some(w) = it.next() {
        let (flag, inline) = match w.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v.to_string())),
            _ => (w.as_str(), None),
        };
        let mut value = |name: &str| -> Result<String, String> {
            match &inline {
                Some(v) => Ok(v.clone()),
                None => it.next().cloned().ok_or(format!("{name} needs a value")),
            }
        };
        match flag {
            "--out" => a.out = PathBuf::from(value("--out")?),
            "--title" => a.title = Some(value("--title")?),
            "--repo" => a.repo = Some(value("--repo")?),
            "--branch" => a.branch = value("--branch")?,
            "--public" if inline.is_none() => a.public = true,
            "--allow-unhidden" if inline.is_none() => a.allow_unhidden = true,
            _ if flag.starts_with('-') => return Err(format!("unknown option {w}")),
            _ => return Err(format!("unexpected argument {w} (see `lorewright site --help`)")),
        }
    }
    Ok(a)
}

fn run_site(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let a = parse(args)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn options_parse_like_the_old_flags() {
        let a = parse(&words(
            "--out public --public --title=Lore --repo o/n --branch main",
        ))
        .unwrap();
        assert_eq!(
            a,
            Args {
                out: PathBuf::from("public"),
                public: true,
                allow_unhidden: false,
                title: Some("Lore".into()),
                repo: Some("o/n".into()),
                branch: "main".into(),
            }
        );
        let d = parse(&[]).unwrap();
        assert_eq!(
            (d.out, d.public, d.branch.as_str()),
            (PathBuf::from("site"), false, "master")
        );
        assert!(parse(&words("--out")).is_err());
        assert!(parse(&words("--nope")).is_err());
        assert!(parse(&words("stray")).is_err());
    }
}
