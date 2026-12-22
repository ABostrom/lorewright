//! The one wasmtime engine, and packages compiled for it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use wasmtime::component::Component;
use wasmtime::{Config, Engine};

use crate::together::Together;

/// How often the clock behind the time limits ticks.
pub const TICK: Duration = Duration::from_millis(10);

fn config() -> Config {
    let mut c = Config::new();
    c.wasm_component_model(true);
    c.epoch_interruption(true);
    c
}

pub fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let engine = Engine::new(&config()).expect("wasmtime engine");
        let weak = engine.weak();
        std::thread::Builder::new()
            .name("plugin-clock".into())
            .spawn(move || {
                while let Some(e) = weak.upgrade() {
                    e.increment_epoch();
                    drop(e);
                    std::thread::sleep(TICK);
                }
            })
            .expect("plugin clock thread");
        engine
    })
}

/// Where compiled packages are kept, so that the next run needn't compile them again.
pub(crate) fn cache() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("lorewright").join("plugins"))
}

/// Compile a package's code for the computers of `target` (`x86_64-pc-windows-msvc`), whichever this
/// one is, using only what every one of them has. See [`COMPILED`].
pub fn compile_for(wasm: &Path, target: &str) -> Result<Vec<u8>, String> {
    let why = |e: wasmtime::Error| format!("can't compile {} for {target}: {e:#}", wasm.display());
    let mut c = config();
    c.target(target).map_err(why)?;
    let bytes = std::fs::read(wasm).map_err(|e| format!("can't read {}: {e}", wasm.display()))?;
    let engine = Engine::new(&c).map_err(why)?;
    engine.precompile_component(&bytes).map_err(why)
}

/// A release's own packages come compiled, so that nothing is compiled on the first start: this beside
/// each `plugin.wasm`, or both of them [together](crate::together) in one file. What this Lorewright
/// can't use is compiled here as any other.
pub const COMPILED: &str = "plugin.cwasm";

/// The code of a package that came with Lorewright: as it was compiled for the release, if it was.
pub fn shipped(dir: &Path) -> Result<Component, String> {
    if let Some(Ok(c)) = ready(dir) {
        return Ok(c);
    }
    let wasm = dir.join("plugin.wasm");
    match Together::of(dir).filter(|_| !wasm.is_file()) {
        Some(t) => compiled_bytes(&t.read(dir, "plugin.wasm")?, &wasm),
        None => compiled(&wasm),
    }
}

fn ready(dir: &Path) -> Option<wasmtime::Result<Component>> {
    let file = |f: &Path| {
        // SAFETY: it came with the program, in the program's own folder, or was unpacked from there
        // into the user's own app data, which is trusted as in `compiled_bytes`.
        f.is_file()
            .then(|| unsafe { Component::deserialize_file(engine(), f) })
    };
    if let Some(c) = file(&dir.join(COMPILED)) {
        return Some(c);
    }
    let t = Together::of(dir)?;
    let kept = t
        .unpacked()
        .and_then(|to| file(&to.join(dir.file_name()?).join(COMPILED)));
    if let Some(c) = kept {
        return Some(c);
    }
    // Nowhere to unpack it to, or someone has since tidied it away.
    let bytes = t.read(dir, COMPILED).ok()?;
    // SAFETY: it came with the program, in the program's own folder.
    Some(unsafe { Component::deserialize(engine(), bytes) })
}

/// An error if the compiled code in `dir` can't be used here, which [`shipped`] makes up for without
/// a word.
pub fn check_shipped(dir: &Path) -> Result<(), String> {
    match ready(dir) {
        Some(Err(e)) => Err(format!("can't use {}: {e:#}", dir.join(COMPILED).display())),
        None if !dir.join("plugin.wasm").is_file() => Err(format!("no compiled code for {}", dir.display())),
        _ => Ok(()),
    }
}

/// A package's code, compiled. Compiling is the slow part of starting a plugin (up to seconds for a
/// big one), so each is compiled once and kept, by the hash of its bytes and this build's engine.
pub fn compiled(wasm: &Path) -> Result<Component, String> {
    let bytes = std::fs::read(wasm).map_err(|e| format!("can't read {}: {e}", wasm.display()))?;
    compiled_bytes(&bytes, wasm)
}

/// [`compiled`], of the `bytes` that `wasm` has.
fn compiled_bytes(bytes: &[u8], wasm: &Path) -> Result<Component, String> {
    use sha2::{Digest, Sha256};
    use std::hash::{Hash, Hasher};
    type Slot = Arc<Mutex<Option<Component>>>;
    static KNOWN: OnceLock<Mutex<HashMap<String, Slot>>> = OnceLock::new();
    let engine = engine();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    engine.precompile_compatibility_hash().hash(&mut h);
    let key = format!("{:x}-{:016x}", Sha256::digest(bytes), h.finish());
    let slot = KNOWN
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(key.clone())
        .or_default()
        .clone();
    // Held while compiling, so two first calls at once compile it once; other plugins carry on.
    let mut known = slot.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(c) = &*known {
        return Ok(c.clone());
    }
    let file = cache().map(|dir| dir.join(format!("{key}.cwasm")));
    let kept = file.as_ref().filter(|f| f.is_file()).and_then(|f| {
        // SAFETY: `keep` below wrote it, for an engine with the same compatibility hash (it is in
        // the name). It sits in the user's own app data beside the packages; anything able to change
        // it could change Lorewright too. A file that doesn't load is ignored and made afresh.
        unsafe { Component::deserialize_file(engine, f) }.ok()
    });
    let component = match kept {
        Some(c) => c,
        None => {
            let c = Component::from_binary(engine, bytes)
                .map_err(|e| format!("{} isn't a Lorewright plugin: {e:#}", wasm.display()))?;
            if let Some(f) = file {
                keep(&c, &f);
            }
            c
        }
    };
    *known = Some(component.clone());
    Ok(component)
}

/// Best effort: a cache that can't be written only costs the next run a compile.
fn keep(c: &Component, file: &Path) {
    let Some(dir) = file.parent() else { return };
    if let Ok(bytes) = c.serialize()
        && std::fs::create_dir_all(dir).is_ok()
        && let Ok(mut tmp) = tempfile::NamedTempFile::new_in(dir)
        && std::io::Write::write_all(&mut tmp, &bytes).is_ok()
    {
        let _ = tmp.persist(file);
    }
    // Each new version leaves the old one's file behind; one still wanted is only compiled again.
    let month = Duration::from_secs(30 * 24 * 60 * 60);
    for old in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let age = old.metadata().and_then(|m| m.modified()).map(|t| t.elapsed());
        if matches!(age, Ok(Ok(age)) if age > month) {
            let _ = std::fs::remove_file(old.path());
        }
    }
}
