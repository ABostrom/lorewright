//! `lorewright package`: make, build, share and install plugins in a sandbox (docs/Packages.md).

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Subcommand;
use lorewright_plugin_host::catalogue::{self, Index, Status};
use lorewright_plugin_host::{Manifest, new, pack};
use lorewright_registry::packages;
use serde_json::json;

#[derive(Subcommand)]
pub enum PackageCmd {
    /// Create a plugin: a small Rust crate that builds, runs and has a test. The folder's name is the
    /// plugin's id.
    #[command(after_help = "Examples:\n  lorewright package new word-count")]
    New {
        /// The folder to make.
        dir: PathBuf,
        /// Build it with the plugin kit of this checkout of Lorewright instead of the published one.
        #[arg(long, value_name = "folder")]
        lorewright: Option<PathBuf>,
    },
    /// Build a plugin's crate, or a workspace of them, into packages: a folder each, with plugin.toml
    /// and plugin.wasm.
    #[command(
        after_help = "Examples:\n  lorewright package build word-count\n  lorewright package build packages --out target/packages"
    )]
    Build {
        /// The crate's folder.
        dir: PathBuf,
        /// Where the packages go, each in a folder named after its id (default: target/packages in the
        /// crate's folder).
        #[arg(long, value_name = "folder")]
        out: Option<PathBuf>,
    },
    /// Pack a plugin as <id>-<version>.tar.gz into a catalogue folder and add it to that folder's
    /// index.json (what the catalogue's CI runs). A crate is built first.
    #[command(after_help = "Examples:\n  lorewright package pack word-count --out catalogue")]
    Pack {
        /// The crate's folder, or a built package's.
        dir: PathBuf,
        /// The catalogue folder.
        #[arg(long, value_name = "folder")]
        out: PathBuf,
    },
    /// Install a plugin from its folder, for every vault on this computer. A crate is built first.
    /// Install it again to update it.
    #[command(after_help = "Examples:\n  lorewright package install word-count")]
    Install {
        /// The crate's folder, or a built package's.
        dir: PathBuf,
    },
    /// Remove an installed plugin.
    #[command(after_help = "Examples:\n  lorewright package uninstall word-count")]
    Uninstall {
        /// The plugin's id.
        id: String,
    },
    /// The packages installed on this computer, and any this Lorewright can't run.
    List,
    /// The packages in the catalogue, and which are installed or have an update.
    Catalogue,
    /// Install a package from the catalogue, or update it.
    #[command(after_help = "Examples:\n  lorewright package get csv-export")]
    Get {
        /// The package's id in the catalogue.
        id: String,
    },
    /// Install every update the catalogue has for the packages installed here.
    Update,
}

/// The catalogue, and where it was read from.
fn index() -> Result<(Index, String), String> {
    let src = catalogue::index_source();
    match catalogue::fetch(&src) {
        Ok(index) => Ok((index, src)),
        Err(e) if catalogue::unpublished(&src, &e) => Err(
            "the catalogue of shared plugins isn't open yet. `lorewright package install <folder>` \
             installs one you have"
                .into(),
        ),
        Err(e) => Err(e),
    }
}

fn word(s: &Status) -> String {
    match s {
        Status::NotInstalled => "-".into(),
        Status::Installed => "installed".into(),
        Status::UpdateAvailable { installed } => format!("update from {installed}"),
    }
}

pub fn run(cmd: &PackageCmd, json: bool) -> Result<ExitCode, String> {
    let named = |m: &Manifest| format!("{} {}", m.id, m.version);
    match cmd {
        PackageCmd::New { dir, lorewright } => {
            let id = new::create(dir, lorewright.as_deref())?;
            let at = dir.display();
            println!("Made the plugin '{id}' in {at}. Next: lorewright package install \"{at}\"");
        }
        PackageCmd::Build { dir, out } => {
            let out = out.clone().unwrap_or_else(|| dir.join("target").join("packages"));
            for m in pack::build(dir, &out)? {
                println!("Built {} in {}", named(&m), out.join(&m.id).display());
            }
        }
        PackageCmd::Pack { dir, out } => {
            for e in pack::pack(dir, out)? {
                let archive = out.join(&e.archive);
                let index = out.join("index.json");
                println!(
                    "Packed {} {} as {} (sha256 {}); index: {}",
                    e.id,
                    e.version,
                    archive.display(),
                    e.sha256,
                    index.display()
                );
            }
        }
        PackageCmd::Install { dir } => {
            let m = packages::install(dir)?;
            let to = packages::installed_dir().join(&m.id);
            println!("Installed {} into {}", named(&m), to.display());
        }
        PackageCmd::Uninstall { id } => {
            packages::uninstall(id)?;
            println!("Removed {id}");
        }
        PackageCmd::List => list(json),
        PackageCmd::Catalogue => {
            let (index, src) = index()?;
            let rows: Vec<_> = index
                .packages
                .iter()
                .map(|e| (e, packages::status(e), e.runs_here()))
                .collect();
            if json {
                let o: Vec<_> = rows
                    .iter()
                    .map(|(e, s, runs)| json!({"id": e.id, "name": e.name, "version": e.version, "description": e.description, "provides": e.provides, "status": word(s), "runs_here": runs}))
                    .collect();
                println!("{}", json!({"packages": o, "index": src}));
            } else if rows.is_empty() {
                println!("The catalogue has no packages ({src}).");
            }
            for (e, s, runs) in rows.iter().filter(|_| !json) {
                let s = match runs {
                    true => word(s),
                    false => format!("for {}", e.api_version),
                };
                println!("{:<20} {:<8} {:<18} {}", e.id, e.version, s, e.description);
            }
        }
        PackageCmd::Get { id } => {
            let (index, src) = index()?;
            let e = index.packages.iter().find(|e| &e.id == id);
            let e = e.ok_or_else(|| format!("the catalogue has no package called '{id}'"))?;
            println!("Installed {}", named(&packages::get(e, &src)?));
        }
        PackageCmd::Update => {
            let (index, src) = index()?;
            let updates = packages::updates(&index);
            if updates.is_empty() {
                println!("The catalogue has no updates for the packages installed here.");
            }
            for e in updates {
                println!("Updated {}", named(&packages::get(e, &src)?));
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn list(json: bool) {
    let folder = packages::installed_dir();
    let mut rows = Vec::new();
    for id in packages::ids() {
        let (m, trouble) = match packages::read(&id) {
            None => continue,
            Some(Err(e)) => (Manifest::default(), e),
            Some(Ok(m)) => {
                let problems = m.problems().join("; ");
                (m, problems)
            }
        };
        rows.push((id, m, trouble));
    }
    if json {
        let o: Vec<_> = rows
            .iter()
            .map(|(id, m, trouble)| {
                let mut o = json!({"id": id, "name": m.name, "version": m.version, "dir": folder.join(id)});
                if !trouble.is_empty() {
                    o["error"] = json!(trouble);
                }
                o
            })
            .collect();
        println!("{}", json!({"packages": o, "folder": folder}));
    } else if rows.is_empty() {
        println!("No packages installed ({}).", folder.display());
    } else {
        for (id, m, trouble) in rows {
            let about = match trouble.is_empty() {
                true => m.about,
                false => format!("can't run: {trouble}"),
            };
            println!("{id:<20} {:<8} {about}", m.version);
        }
    }
}
