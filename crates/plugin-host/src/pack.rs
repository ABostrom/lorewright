//! Making packages: build a plugin's package crate and write its manifest.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use lorewright_core::Vault;
use lorewright_plugin::manifest::Manifest;

use crate::instance::{Call, Instance, Place};

const TARGET: &str = "wasm32-wasip2";

/// Build the package crates in `dirs` (each a cdylib of `lorewright_plugin_kit::export!`) and write
/// each one's package to `to/<id>`. They are built together, so they share the work.
pub fn build(dirs: &[PathBuf], to: &Path) -> Result<Vec<Manifest>, String> {
    let mut out = Vec::new();
    for dir in dirs {
        let toml = dir.join("Cargo.toml");
        let done = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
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
            .map_err(|e| format!("can't run cargo (is Rust installed?): {e}"))?;
        if !done.status.success() {
            return Err(format!(
                "{} didn't build (if the target is missing: rustup target add {TARGET})",
                toml.display()
            ));
        }
        let wasm = built(&String::from_utf8_lossy(&done.stdout))
            .ok_or_else(|| format!("{} made no .wasm: is it a cdylib?", toml.display()))?;
        out.push(package(&wasm, to)?);
    }
    Ok(out)
}

/// The `.wasm` cargo says it made, last of all.
fn built(messages: &str) -> Option<PathBuf> {
    messages
        .lines()
        .rev()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|m| m["reason"] == "compiler-artifact")
        .find_map(|m| {
            let files = m["filenames"].as_array()?;
            let wasm = files
                .iter()
                .filter_map(|f| f.as_str())
                .find(|f| f.ends_with(".wasm"))?;
            Some(PathBuf::from(wasm))
        })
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
        tempfile::NamedTempFile::new_in(&dir)
            .and_then(|mut f| {
                std::io::Write::write_all(&mut f, bytes)?;
                f.persist(&to).map_err(|e| e.error)
            })
            .map(drop)
            .map_err(|e| format!("{}: {e}", to.display()))
    };
    let code = std::fs::read(wasm).map_err(|e| format!("{}: {e}", wasm.display()))?;
    put("plugin.wasm", &code)?;
    put("plugin.toml", text.as_bytes())?;
    Ok(m)
}

/// What a built plugin says it is.
fn manifest_of(wasm: &Path) -> Result<String, String> {
    let nothing = Vault::empty();
    let call = Call::new(&nothing, None, Duration::from_secs(10));
    let code = crate::engine::compiled(wasm)?;
    let mut i = Instance::start("", &code, &Place::of(&call), &Default::default())?;
    i.run(&call, |p, s| p.lorewright_plugin_plugin().call_manifest(s))
        .map_err(|e| format!("{}: {}", wasm.display(), e.why))
}
