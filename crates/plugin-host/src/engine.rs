//! The one wasmtime engine, and packages compiled for it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use wasmtime::component::Component;
use wasmtime::{Config, Engine};

/// How often the clock behind the time limits ticks.
pub const TICK: Duration = Duration::from_millis(10);

pub fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut c = Config::new();
        c.wasm_component_model(true);
        c.epoch_interruption(true);
        let engine = Engine::new(&c).expect("wasmtime engine");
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
fn cache() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("lorewright").join("plugins"))
}

/// A package's code, compiled. Compiling is the slow part of starting a plugin (up to seconds for a
/// big one), so each is compiled once and kept, by the hash of its bytes and this build's engine.
pub fn compiled(wasm: &Path) -> Result<Component, String> {
    use sha2::{Digest, Sha256};
    use std::hash::{Hash, Hasher};
    type Slot = Arc<Mutex<Option<Component>>>;
    static KNOWN: OnceLock<Mutex<HashMap<String, Slot>>> = OnceLock::new();
    let engine = engine();
    let bytes = std::fs::read(wasm).map_err(|e| format!("can't read {}: {e}", wasm.display()))?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    engine.precompile_compatibility_hash().hash(&mut h);
    let key = format!("{:x}-{:016x}", Sha256::digest(&bytes), h.finish());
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
            let c = Component::from_binary(engine, &bytes)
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
