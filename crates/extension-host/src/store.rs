//! Where extensions live on this computer, and installing them.
//!
//! As in Zed, extensions are installed once per user, not per vault:
//!
//! ```text
//! <data folder>/Lorewright/extensions/
//!   installed/<id>/     extension.toml, extension.wasm, types/...   (from the catalogue)
//!   dev.toml            [dev] <id> = "<folder>"                      (dev extensions)
//! ```
//!
//! `LOREWRIGHT_EXTENSIONS_DIR` moves the whole folder (tests, portable installs).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::manifest::Manifest;

/// Where an extension was loaded from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Installed into the data folder.
    Installed,
    /// Loaded from its own folder while it is being written.
    Dev,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Installed => "installed",
            Source::Dev => "dev",
        }
    }
}

/// An extension folder found on this computer.
#[derive(Debug, Clone)]
pub struct Installed {
    pub id: String,
    pub dir: PathBuf,
    pub source: Source,
}

pub fn extensions_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("LOREWRIGHT_EXTENSIONS_DIR") {
        return PathBuf::from(d);
    }
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Lorewright")
        .join("extensions")
}

pub fn install_dir(id: &str) -> PathBuf {
    extensions_dir().join("installed").join(id)
}

#[derive(Default, Deserialize, Serialize)]
struct DevFile {
    #[serde(default)]
    dev: BTreeMap<String, PathBuf>,
}

fn dev_path() -> PathBuf {
    extensions_dir().join("dev.toml")
}

fn read_dev() -> DevFile {
    std::fs::read_to_string(dev_path())
        .ok()
        .and_then(|t| toml::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_dev(d: &DevFile) -> Result<(), String> {
    let p = dev_path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = toml::to_string(d).map_err(|e| e.to_string())?;
    std::fs::write(&p, text).map_err(|e| format!("can't write {}: {e}", p.display()))
}

/// Every extension on this computer, by id. A dev extension takes the place of an installed
/// one with the same id, as in Zed.
pub fn installed() -> Vec<Installed> {
    let mut by_id: BTreeMap<String, Installed> = BTreeMap::new();
    if let Ok(rd) = std::fs::read_dir(extensions_dir().join("installed")) {
        for e in rd.flatten() {
            let dir = e.path();
            if dir.join("extension.toml").is_file() {
                let id = e.file_name().to_string_lossy().to_string();
                by_id.insert(
                    id.clone(),
                    Installed {
                        id,
                        dir,
                        source: Source::Installed,
                    },
                );
            }
        }
    }
    for (id, dir) in read_dev().dev {
        by_id.insert(
            id.clone(),
            Installed {
                id,
                dir,
                source: Source::Dev,
            },
        );
    }
    by_id.into_values().collect()
}

/// The crate name from a `Cargo.toml`, as cargo names its output (`-` becomes `_`).
fn crate_name(dir: &Path) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Cargo {
        package: Package,
    }
    #[derive(Deserialize)]
    struct Package {
        name: String,
    }
    let text = std::fs::read_to_string(dir.join("Cargo.toml")).map_err(|e| e.to_string())?;
    let c: Cargo = toml::from_str(&text).map_err(|e| format!("Cargo.toml: {e}"))?;
    Ok(c.package.name.replace('-', "_"))
}

/// Build an extension folder's Rust code for `wasm32-wasip2` and put the component beside its
/// manifest as `extension.wasm`. A folder with no `Cargo.toml` is data only: nothing to build.
/// Returns the component's path, if it has one.
pub fn build(dir: &Path) -> Result<Option<PathBuf>, String> {
    Manifest::load(dir)?;
    if !dir.join("Cargo.toml").is_file() {
        return Ok(None);
    }
    let name = crate_name(dir)?;
    let target = "wasm32-wasip2";
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["build", "--release", "--target", target])
        .current_dir(dir)
        .output()
        .map_err(|e| format!("can't run cargo (is Rust installed?): {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let hint = if err.contains(target) && err.contains("rustup target add") {
            format!("\nrun: rustup target add {target}")
        } else {
            String::new()
        };
        return Err(format!("cargo build failed:\n{err}{hint}"));
    }
    let built = dir
        .join("target")
        .join(target)
        .join("release")
        .join(format!("{name}.wasm"));
    // Copy beside it, then rename into place: anything loading extension.wasm meanwhile (the
    // app, a parallel test) sees the old file or the new one, never half of one.
    let to = dir.join("extension.wasm");
    let tmp = dir.join(format!(".extension.wasm.{}.tmp", std::process::id()));
    std::fs::copy(&built, &tmp).map_err(|e| format!("can't copy {}: {e}", built.display()))?;
    std::fs::rename(&tmp, &to).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("can't put {} in place: {e}", to.display())
    })?;
    Ok(Some(to))
}

/// Install a dev extension: build it and load it from its own folder from now on.
pub fn dev_install(dir: &Path) -> Result<Manifest, String> {
    let dir = dir
        .canonicalize()
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    build(&dir)?;
    let m = Manifest::load(&dir)?;
    let mut d = read_dev();
    d.dev.insert(m.id.clone(), dir);
    write_dev(&d)?;
    Ok(m)
}

/// Copy a built extension folder into the data folder: what installing from the catalogue does
/// once its archive is unpacked.
pub fn install_built(dir: &Path) -> Result<Manifest, String> {
    let m = Manifest::load(dir)?;
    let to = install_dir(&m.id);
    if to.exists() {
        std::fs::remove_dir_all(&to).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    for f in ["extension.toml", "extension.wasm", "README.md", "LICENSE"] {
        let from = dir.join(f);
        if from.is_file() {
            std::fs::copy(&from, to.join(f)).map_err(|e| e.to_string())?;
        }
    }
    let types = dir.join("types");
    if types.is_dir() {
        std::fs::create_dir_all(to.join("types")).map_err(|e| e.to_string())?;
        for e in std::fs::read_dir(&types).map_err(|e| e.to_string())?.flatten() {
            if e.path().is_file() {
                std::fs::copy(e.path(), to.join("types").join(e.file_name())).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(m)
}

/// Remove an extension: forget a dev one, or delete an installed one's folder.
pub fn uninstall(id: &str) -> Result<Source, String> {
    let mut d = read_dev();
    if d.dev.remove(id).is_some() {
        write_dev(&d)?;
        return Ok(Source::Dev);
    }
    let dir = install_dir(id);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        return Ok(Source::Installed);
    }
    Err(format!("no extension called '{id}' is installed"))
}
