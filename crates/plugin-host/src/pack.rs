//! Making packages: build a plugin's package crate and write its manifest.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use lorewright_core::Vault;
use lorewright_plugin::manifest::Manifest;

use crate::instance::{Call, Instance, Place};

const TARGET: &str = "wasm32-wasip2";

/// Build the package crate in `dir` (a cdylib of `lorewright_plugin_kit::export!`), or a workspace of
/// them, and write each one's package to `to/<id>`.
pub fn build(dir: &Path, to: &Path) -> Result<Vec<Manifest>, String> {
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
    let built = built(&String::from_utf8_lossy(&done.stdout));
    if built.is_empty() {
        return Err(format!("{} made no .wasm: is it a cdylib?", toml.display()));
    }
    // Asking each for its manifest compiles it, which takes seconds: all at once.
    std::thread::scope(|s| {
        let all: Vec<_> = built.iter().map(|w| s.spawn(|| package(w, to))).collect();
        all.into_iter()
            .map(|t| t.join().unwrap_or_else(|_| Err("packaging failed".into())))
            .collect()
    })
}

/// The `.wasm` files cargo says it made for the crates themselves.
fn built(messages: &str) -> Vec<PathBuf> {
    messages
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|m| m["reason"] == "compiler-artifact" && m["target"]["kind"][0] == "cdylib")
        .filter_map(|m| {
            let files = m["filenames"].as_array()?;
            files
                .iter()
                .filter_map(|f| f.as_str())
                .find(|f| f.ends_with(".wasm"))
                .map(PathBuf::from)
        })
        .collect()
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
    let mut i = Instance::start("", &code, &Place::of(&call), &Default::default(), &[])?;
    i.run(&call, |p, s| p.lorewright_plugin_plugin().call_manifest(s))
        .map_err(|e| format!("{}: {}", wasm.display(), e.why))
}
