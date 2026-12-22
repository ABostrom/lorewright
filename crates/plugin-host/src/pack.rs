//! Making packages: build a plugin's package crate and write its manifest.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use lorewright_core::Vault;
use lorewright_plugin::manifest::Manifest;

use crate::catalogue::{self, Entry};
use crate::instance::{Call, Instance, Place};

const TARGET: &str = "wasm32-wasip2";

/// What goes with a package besides its manifest and its code, if the crate has them.
const PAPERS: [&str; 2] = ["README.md", "LICENSE"];

/// Build the package crate in `dir` (a cdylib of `lorewright_plugin_kit::export!`), or a workspace of
/// them, and write each one's package to `to/<id>`.
pub fn build(dir: &Path, to: &Path) -> Result<Vec<Manifest>, String> {
    Ok(build_each(dir, to)?.into_iter().map(|(m, _)| m).collect())
}

/// [`build`], with each one's `Cargo.toml`.
fn build_each(dir: &Path, to: &Path) -> Result<Vec<(Manifest, PathBuf)>, String> {
    let toml = dir.join("Cargo.toml");
    let done = cargo()
        .args([
            "build",
            "--release",
            "--target",
            TARGET,
            "--message-format=json-render-diagnostics",
        ])
        .arg("--manifest-path")
        .arg(&toml)
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(no_cargo)?;
    if !done.status.success() {
        return Err(format!(
            "{} didn't build (if the target is missing: rustup target add {TARGET})",
            toml.display()
        ));
    }
    let built = built(&String::from_utf8_lossy(&done.stdout));
    if built.is_empty() {
        return Err(format!("{} made no .wasm: is it a cdylib?", toml.display()));
    }
    // Asking each for its manifest compiles it, which takes seconds: all at once.
    std::thread::scope(|s| {
        let one = |(wasm, toml): &(PathBuf, PathBuf)| {
            let m = package(wasm, to)?;
            papers(toml.parent().unwrap_or(dir), &to.join(&m.id))?;
            Ok((m, toml.clone()))
        };
        let all: Vec<_> = built.iter().map(|b| s.spawn(move || one(b))).collect();
        all.into_iter()
            .map(|t| t.join().unwrap_or_else(|_| Err("packaging failed".into())))
            .collect()
    })
}

/// Copy the README and the licence.
fn papers(from: &Path, to: &Path) -> Result<(), String> {
    for name in PAPERS {
        let (from, to) = (from.join(name), to.join(name));
        if from.is_file() {
            std::fs::copy(&from, &to).map_err(|e| format!("{}: {e}", from.display()))?;
        }
    }
    Ok(())
}

/// The `.wasm` files cargo says it made for the crates themselves, each with its `Cargo.toml`.
fn built(messages: &str) -> Vec<(PathBuf, PathBuf)> {
    messages
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|m| m["reason"] == "compiler-artifact" && m["target"]["kind"][0] == "cdylib")
        .filter_map(|m| {
            let files = m["filenames"].as_array()?;
            let wasm = files
                .iter()
                .filter_map(|f| f.as_str())
                .find(|f| f.ends_with(".wasm"))?;
            Some((wasm.into(), m["manifest_path"].as_str()?.into()))
        })
        .collect()
}

/// Pack the plugin in `dir` for a catalogue: `<out>/<id>-<version>.tar.gz`, and its entry in
/// `<out>/index.json` in the place of an older one. A crate, or a workspace of them, is built first,
/// and its `Cargo.toml` says who made it; a package that is built already is packed as it is.
pub fn pack(dir: &Path, out: &Path) -> Result<Vec<Entry>, String> {
    let made = tempfile::tempdir().map_err(|e| e.to_string())?;
    let all = if dir.join("Cargo.toml").is_file() {
        let about = metadata(&dir.join("Cargo.toml"))?;
        let built = build_each(dir, made.path())?;
        let entry = |(m, toml): (Manifest, PathBuf)| {
            let mut e = Entry::of(&m);
            let mine = about.iter().find(|p| Path::new(&p.manifest_path) == toml);
            if let Some(p) = mine {
                e.authors = p.authors.clone();
                e.repository = p.repository.clone().unwrap_or_default();
            }
            e
        };
        built.into_iter().map(entry).collect()
    } else {
        vec![Entry::of(&copy(dir, made.path())?)]
    };
    let one = |e: Entry| {
        let from = made.path().join(&e.id);
        let names = ["plugin.toml", "plugin.wasm"].into_iter().chain(PAPERS);
        let files: Vec<_> = names
            .map(|n| (n.to_string(), from.join(n)))
            .filter(|(_, p)| p.is_file())
            .collect();
        catalogue::publish(e, &files, out, |i| &mut i.packages)
    };
    all.into_iter().map(one).collect()
}

/// Make `to/<id>` from a package that is built already.
pub fn copy(dir: &Path, to: &Path) -> Result<Manifest, String> {
    let m = package(&dir.join("plugin.wasm"), to)?;
    papers(dir, &to.join(&m.id))?;
    Ok(m)
}

/// What a crate's `Cargo.toml` says about it, with what it takes from its workspace filled in.
#[derive(serde::Deserialize)]
struct Crate {
    manifest_path: String,
    authors: Vec<String>,
    repository: Option<String>,
}

fn metadata(toml: &Path) -> Result<Vec<Crate>, String> {
    #[derive(serde::Deserialize)]
    struct Metadata {
        packages: Vec<Crate>,
    }
    let out = cargo()
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(toml)
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(no_cargo)?;
    if !out.status.success() {
        return Err(format!("{}: cargo can't read it", toml.display()));
    }
    let m: Metadata = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    Ok(m.packages)
}

fn cargo() -> Command {
    Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
}

fn no_cargo(e: std::io::Error) -> String {
    format!("can't run cargo (is Rust installed?): {e}")
}

/// Compile the code of the packages in `dirs` for the computers of `target`, beside it.
pub fn compile(dirs: impl IntoIterator<Item = PathBuf>, target: &str) -> Result<(), String> {
    for dir in dirs {
        let code = crate::engine::compile_for(&dir.join("plugin.wasm"), target)?;
        let to = dir.join(crate::engine::COMPILED);
        std::fs::write(&to, code).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    Ok(())
}

/// Make the package of a built plugin in `to/<id>`, asking it for its manifest.
pub fn package(wasm: &Path, to: &Path) -> Result<Manifest, String> {
    let text = manifest_of(wasm)?;
    let m = Manifest::read(&text).map_err(|e| format!("{}: {e}", wasm.display()))?;
    let dir = to.join(&m.id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // Into place by renaming, so that anything loading it meanwhile sees the old or the new.
    let put = |name: &str, bytes: &[u8]| {
        let to = dir.join(name);
        let mut new = tempfile::Builder::new();
        // Otherwise only whoever made it could read it, on a computer several people use.
        #[cfg(unix)]
        new.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o644));
        new.tempfile_in(&dir)
            .and_then(|mut f| {
                std::io::Write::write_all(&mut f, bytes)?;
                f.persist(&to).map_err(|e| e.error)
            })
            .map(drop)
            .map_err(|e| format!("{}: {e}", to.display()))
    };
    let code = std::fs::read(wasm).map_err(|e| format!("{}: {e}", wasm.display()))?;
    // Compiled from the code that was there before.
    let _ = std::fs::remove_file(dir.join(crate::engine::COMPILED));
    put("plugin.wasm", &code)?;
    put("plugin.toml", text.as_bytes())?;
    Ok(m)
}

/// What a built plugin says it is.
fn manifest_of(wasm: &Path) -> Result<String, String> {
    let nothing = Vault::empty();
    let call = Call::new(&nothing, None, Duration::from_secs(10));
    let code = crate::engine::compiled(wasm)?;
    let mut i = Instance::start("", &code, &Place::of(&call), &Default::default(), &[])?;
    i.run(&call, |p, s| p.plugin()?.call_manifest(s))
        .map_err(|e| format!("{}: {}", wasm.display(), e.why))
}
