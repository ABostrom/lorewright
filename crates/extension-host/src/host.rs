//! The sandbox: one wasmtime store per extension, the `vault` interface it may call, and the
//! budgets each call runs under.

use std::path::Path;
use std::sync::OnceLock;

use lorewright_core::vault::Target;
use lorewright_core::{Note, Schema, Vault};
use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder};
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};

wasmtime::component::bindgen!({
    path: "../extension-api/wit/since_v0.1.1",
    world: "extension",
});

/// Fuel for one call: roughly instructions. Enough for a rule over tens of thousands of notes;
/// a loop that never ends runs out and stops.
const FUEL_PER_CALL: u64 = 20_000_000_000;
/// How often the time-limit clock ticks.
const TICK: std::time::Duration = std::time::Duration::from_millis(10);
/// The longest one call may take, by the clock: a call answering the editor or a save.
pub const QUICK_CALL: std::time::Duration = std::time::Duration::from_secs(5);
/// The longest a command, export, import or build step may take: these work over a whole vault.
pub const LONG_CALL: std::time::Duration = std::time::Duration::from_secs(120);

/// The most memory one instance of an extension may hold.
const MEMORY_LIMIT: usize = 512 << 20;

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut c = Config::new();
        c.wasm_component_model(true);
        c.consume_fuel(true);
        c.epoch_interruption(true);
        let engine = Engine::new(&c).expect("wasmtime engine");
        // The clock behind each call's time limit: one tick every TICK.
        let weak = engine.weak();
        std::thread::Builder::new()
            .name("extension-clock".into())
            .spawn(move || {
                while let Some(e) = weak.upgrade() {
                    std::thread::sleep(TICK);
                    e.increment_epoch();
                }
            })
            .expect("extension clock thread");
        engine
    })
}

/// The vault a call may read, lent for the length of one call.
#[derive(Clone, Copy)]
struct Lent {
    vault: *const Vault,
    schema: *const Schema,
}

// SAFETY: `Lent` is only set by `Runtime::call`, which holds the `&Vault` and `&Schema` it points
// at for the whole call and clears it before returning; the store is used from one thread at a
// time (whoever makes the call has taken the instance out of the extension's pool).
unsafe impl Send for Lent {}

struct State {
    wasi: WasiCtx,
    table: ResourceTable,
    limits: StoreLimits,
    lent: Option<Lent>,
    log: Vec<String>,
    /// Asked for the `repo` capability.
    repo_allowed: bool,
    /// Git answers, by question, for the commit checked out when they were asked.
    repo_cache: std::collections::HashMap<String, Result<Vec<String>, String>>,
    /// The repository root and checked-out commit, found once per call (git can be slow to
    /// start on a big repository).
    repo_now: Option<Result<(std::path::PathBuf, String), String>>,
    /// The extension's id, to look up its settings.
    id: String,
}

impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

impl State {
    fn vault(&self) -> Option<&Vault> {
        // SAFETY: see `Lent`.
        self.lent.map(|l| unsafe { &*l.vault })
    }

    fn schema(&self) -> Option<&Schema> {
        self.lent
            .and_then(|l| (!l.schema.is_null()).then(|| unsafe { &*l.schema }))
    }

    fn note(&self, name: &str) -> Option<&Note> {
        let v = self.vault()?;
        match v.resolve(name)? {
            Target::Note(i) => v.notes.get(i),
            Target::File => None,
        }
    }
}

/// A link's target name: `[[Pyrosia|the continent]]` -> `Pyrosia`.
fn link_name(v: &str) -> String {
    let v = lorewright_core::note::scalar(v);
    let v = v.trim();
    match v.strip_prefix("[[").and_then(|r| r.strip_suffix("]]")) {
        Some(inner) => {
            let t = inner.split('|').next().unwrap_or(inner);
            let t = t.split('#').next().unwrap_or(t);
            t.rsplit('/').next().unwrap_or(t).trim().to_string()
        }
        None => v.to_string(),
    }
}

impl lorewright::extension::types::Host for State {}

impl lorewright::extension::vault::Host for State {
    fn note_names(&mut self) -> Vec<String> {
        self.vault()
            .map(|v| v.notes.iter().map(|n| n.stem.clone()).collect())
            .unwrap_or_default()
    }

    fn note_path(&mut self, note: String) -> Option<String> {
        self.note(&note).map(|n| n.rel.clone())
    }

    fn components(&mut self, note: String) -> Vec<String> {
        self.note(&note).map(|n| n.components.clone()).unwrap_or_default()
    }

    fn field_names(&mut self, note: String) -> Vec<String> {
        self.note(&note)
            .map(|n| n.meta.iter().map(|(k, _)| k.clone()).collect())
            .unwrap_or_default()
    }

    fn field(&mut self, note: String, name: String) -> Option<String> {
        self.note(&note).and_then(|n| n.field(&name)).map(str::to_string)
    }

    fn field_values(&mut self, note: String, name: String) -> Vec<String> {
        self.note(&note).map(|n| values_of(n, &name)).unwrap_or_default()
    }

    fn body(&mut self, note: String) -> Option<String> {
        self.note(&note).map(|n| n.body.clone())
    }

    fn links(&mut self, note: String) -> Vec<String> {
        let Some(n) = self.note(&note) else {
            return Vec::new();
        };
        let mut seen = std::collections::BTreeSet::new();
        let mut out = Vec::new();
        let texts = n.meta.iter().map(|(_, v)| v.as_str()).chain([n.body.as_str()]);
        for t in texts {
            for l in lorewright_core::note::links(t) {
                let name = l.rsplit('/').next().unwrap_or(&l).to_string();
                if seen.insert(name.to_lowercase()) {
                    out.push(name);
                }
            }
        }
        out
    }

    fn query(&mut self, expr: String) -> Result<Vec<String>, String> {
        let e = lorewright_core::query::parse(&expr)?;
        let schema = self.schema();
        Ok(self
            .vault()
            .map(|v| {
                v.notes
                    .iter()
                    .filter(|n| lorewright_core::query::matches(&e, n, schema))
                    .map(|n| n.stem.clone())
                    .collect()
            })
            .unwrap_or_default())
    }

    fn rows(
        &mut self,
        expr: String,
        fields: Vec<String>,
    ) -> Result<Vec<lorewright::extension::vault::Row>, String> {
        let e = if expr.trim().is_empty() {
            None
        } else {
            Some(lorewright_core::query::parse(&expr)?)
        };
        let schema = self.schema();
        let Some(v) = self.vault() else {
            return Ok(Vec::new());
        };
        Ok(v.notes
            .iter()
            .filter(|n| {
                e.as_ref()
                    .is_none_or(|e| lorewright_core::query::matches(e, n, schema))
            })
            .map(|n| lorewright::extension::vault::Row {
                note: n.stem.clone(),
                fields: fields
                    .iter()
                    .map(|f| match f.as_str() {
                        "components" => n.components.clone(),
                        f => values_of(n, f),
                    })
                    .collect(),
            })
            .collect())
    }
}

/// A field's values, one per list item, with quotes and `[[ ]]` taken off links.
fn values_of(n: &Note, name: &str) -> Vec<String> {
    let Some(raw) = n.field(name) else {
        return Vec::new();
    };
    let items = lorewright_core::fm::list_items(raw);
    let items = if items.is_empty() {
        vec![raw.to_string()]
    } else {
        items
    };
    items
        .iter()
        .map(|i| link_name(i))
        .filter(|i| !i.is_empty() && i != "[]" && i != "''")
        .collect()
}

impl State {
    /// The repository root and the commit checked out, when this extension may read them.
    fn repo_now(&mut self) -> Result<(std::path::PathBuf, String), String> {
        if !self.repo_allowed {
            return Err("this extension didn't ask for the 'repo' capability in its extension.toml".into());
        }
        if self.repo_now.is_none() {
            let v = self.vault().ok_or("no vault")?;
            let found = crate::repo::root(&v.root).and_then(|root| {
                let head = crate::repo::head(&root)?;
                Ok((root, head))
            });
            self.repo_now = Some(found);
        }
        self.repo_now.clone().expect("set above")
    }

    fn repo_root(&mut self) -> Result<std::path::PathBuf, String> {
        self.repo_now().map(|(root, _)| root)
    }

    /// One git answer, kept until the checked-out commit changes.
    fn cached(
        &mut self,
        kind: &str,
        arg: &str,
        f: impl FnOnce(&std::path::Path) -> Result<Vec<String>, String>,
    ) -> Result<Vec<String>, String> {
        let (root, head) = self.repo_now()?;
        let key = format!("{kind}\0{}\0{head}\0{arg}", root.display());
        if let Some(r) = self.repo_cache.get(&key) {
            return r.clone();
        }
        let r = f(&root);
        if self.repo_cache.len() > 4096 {
            self.repo_cache.clear();
        }
        self.repo_cache.insert(key, r.clone());
        r
    }
}

impl lorewright::extension::repo::Host for State {
    fn root(&mut self) -> Result<String, String> {
        self.repo_root().map(|p| p.to_string_lossy().into_owned())
    }

    fn head(&mut self) -> Result<String, String> {
        self.repo_now().map(|(_, head)| head)
    }

    fn has_commit(&mut self, rev: String) -> bool {
        let r = rev.clone();
        self.cached("has", &rev, move |root| {
            Ok(if crate::repo::has_commit(root, &r) {
                vec![r]
            } else {
                Vec::new()
            })
        })
        .is_ok_and(|v| !v.is_empty())
    }

    fn files(&mut self, prefix: String) -> Result<Vec<String>, String> {
        let p = prefix.clone();
        self.cached("files", &prefix, move |root| crate::repo::files(root, &p))
    }

    fn changed_since(&mut self, rev: String) -> Result<Vec<String>, String> {
        let r = rev.clone();
        self.cached("changed", &rev, move |root| crate::repo::changed_since(root, &r))
    }
}

impl ExtensionImports for State {
    fn log(&mut self, message: String) {
        self.log.push(message);
    }

    fn setting(&mut self, key: String) -> Option<String> {
        lorewright_plugin::config::value(&self.id, &key)
    }
}

/// The extension's component, compiled. Compiling with Cranelift is the slow part of starting an
/// extension, so the result is kept in memory for the rest of the run, and on disk (in the
/// extensions folder's `compiled/`, by the wasm's SHA-256 and this build's engine) for the next
/// run: a CLI call no longer compiles every extension it touches.
pub fn compiled(id: &str, wasm: &Path) -> Result<Component, String> {
    use sha2::{Digest, Sha256};
    use std::hash::{Hash, Hasher};
    use std::sync::{Arc, Mutex};
    type Slot = Arc<Mutex<Option<Component>>>;
    static MEMO: OnceLock<Mutex<std::collections::HashMap<String, Slot>>> = OnceLock::new();
    let engine = engine();
    let bytes =
        std::fs::read(wasm).map_err(|e| format!("extension '{id}': can't read {}: {e}", wasm.display()))?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    engine.precompile_compatibility_hash().hash(&mut h);
    let key = format!("{:x}-{:016x}", Sha256::digest(&bytes), h.finish());
    let dir = crate::store::extensions_dir().join("compiled");
    let file = dir.join(format!("{key}.cwasm"));
    let slot = MEMO
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(key.clone())
        .or_default()
        .clone();
    // Held while compiling, so two first calls at once compile it once; other extensions carry on.
    let mut known = slot.lock().unwrap_or_else(|e| e.into_inner());
    let component = match known.clone() {
        Some(c) => c,
        None => {
            // SAFETY: the file was written by `Component::serialize` below, for an engine with
            // the same compatibility hash (it is in the name). It sits in the user's own app
            // data, beside the extensions themselves; anything able to change it could change
            // Lorewright too. A file that doesn't load is ignored and compiled afresh.
            let cached = file
                .is_file()
                .then(|| unsafe { Component::deserialize_file(engine, &file) }.ok())
                .flatten();
            match cached {
                Some(c) => c,
                None => Component::from_binary(engine, &bytes)
                    .map_err(|e| format!("extension '{id}': not a Lorewright extension component: {e}"))?,
            }
        }
    };
    // Best effort: a cache that can't be written only costs the next run a compile.
    if !file.is_file()
        && let Ok(out) = component.serialize()
        && std::fs::create_dir_all(&dir).is_ok()
    {
        let tmp = dir.join(format!("{key}.{}.tmp", std::process::id()));
        if std::fs::write(&tmp, out).is_ok() && std::fs::rename(&tmp, &file).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
    *known = Some(component.clone());
    Ok(component)
}

/// A started extension: one instance, for one call at a time.
pub struct Runtime {
    store: Store<State>,
    bindings: Extension,
    broken: bool,
    timed_out: bool,
}

impl Runtime {
    pub fn start(id: &str, component: &Component, repo_allowed: bool) -> Result<Self, String> {
        let engine = engine();
        let mut linker: Linker<State> = Linker::new(engine);
        // WASI with nothing in it: no files, environment, arguments or network. Rust's standard
        // library needs the interfaces to exist even when an extension never uses them.
        wasmtime_wasi::p2::add_to_linker_sync(&mut linker).map_err(|e| e.to_string())?;
        Extension::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s).map_err(|e| e.to_string())?;
        let state = State {
            wasi: WasiCtxBuilder::new().build(),
            table: ResourceTable::new(),
            limits: StoreLimitsBuilder::new().memory_size(MEMORY_LIMIT).build(),
            lent: None,
            log: Vec::new(),
            repo_allowed,
            repo_cache: Default::default(),
            repo_now: None,
            id: id.to_string(),
        };
        let mut store = Store::new(engine, state);
        store.limiter(|s| &mut s.limits);
        store.set_fuel(FUEL_PER_CALL).map_err(|e| e.to_string())?;
        store.set_epoch_deadline((QUICK_CALL.as_millis() / TICK.as_millis()) as u64);
        let bindings = Extension::instantiate(&mut store, component, &linker).map_err(|e| {
            format!(
                "extension '{id}' can't start: {e:#}. It may be built for another version of \
                 lorewright_extension_api than this Lorewright supports ({})",
                crate::API_VERSIONS.join(", ")
            )
        })?;
        bindings
            .call_init_extension(&mut store)
            .map_err(|e| format!("extension '{id}' failed to start: {e:#}"))?;
        Ok(Runtime {
            store,
            bindings,
            broken: false,
            timed_out: false,
        })
    }

    pub fn is_broken(&self) -> bool {
        self.broken
    }

    /// Whether the last call was stopped by the clock (rather than by its own doing).
    pub fn timed_out(&self) -> bool {
        self.timed_out
    }

    pub fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.store.data_mut().log)
    }

    /// Lend the vault, refill the fuel, make one call, take the vault back.
    fn call<T>(
        &mut self,
        vault: &Vault,
        schema: Option<&Schema>,
        f: impl FnOnce(&Extension, &mut Store<State>) -> wasmtime::Result<Result<T, String>>,
    ) -> Result<T, String> {
        self.call_within(QUICK_CALL, vault, schema, f)
    }

    /// Run one call into the extension with the vault lent to it, within `limit` by the clock
    /// and [`FUEL_PER_CALL`] by work. The loan always ends with the call, a panic included.
    fn call_within<T>(
        &mut self,
        limit: std::time::Duration,
        vault: &Vault,
        schema: Option<&Schema>,
        f: impl FnOnce(&Extension, &mut Store<State>) -> wasmtime::Result<Result<T, String>>,
    ) -> Result<T, String> {
        self.timed_out = false;
        self.store.data_mut().repo_now = None;
        self.store.data_mut().lent = Some(Lent {
            vault,
            schema: schema.map_or(std::ptr::null(), |s| s),
        });
        let ticks = (limit.as_millis() / TICK.as_millis()).max(1) as u64;
        self.store.set_epoch_deadline(ticks);
        let fuel = self.store.set_fuel(FUEL_PER_CALL);
        let (bindings, store) = (&self.bindings, &mut self.store);
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match fuel {
            Ok(()) => f(bindings, store),
            Err(e) => Err(e),
        }));
        // Before anything else: the vault is only lent for the length of the call.
        self.store.data_mut().lent = None;
        let out = match out {
            Ok(o) => o,
            Err(_) => {
                self.broken = true;
                return Err("Lorewright failed while answering the extension (a bug in Lorewright)".into());
            }
        };
        match out {
            Ok(r) => r,
            Err(trap) => {
                self.broken = true;
                let ran_out = self.store.get_fuel().is_ok_and(|f| f == 0);
                let timed_out = trap.downcast_ref::<wasmtime::Trap>() == Some(&wasmtime::Trap::Interrupt);
                Err(if ran_out {
                    "ran out of fuel (a loop that never ends, or too much work for one call)".to_string()
                } else if timed_out {
                    self.timed_out = true;
                    format!("took too long (more than {} s)", limit.as_secs_f32())
                } else {
                    format!("crashed: {trap:#}")
                })
            }
        }
    }

    pub fn run_check(
        &mut self,
        check: &str,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<Finding>, String> {
        self.call(vault, schema, |b, s| b.call_run_check(s, check))
    }

    pub fn run_visibility(&mut self, body: &str) -> Result<Vec<Hidden>, String> {
        let empty = Vault::empty();
        self.call(&empty, None, |b, s| b.call_run_visibility(s, body))
    }

    pub fn run_import(
        &mut self,
        importer: &str,
        files: &[InFile],
        options: &[(String, String)],
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<ImportedNote>, String> {
        self.call_within(LONG_CALL, vault, schema, |b, s| {
            b.call_run_import(s, importer, files, options)
        })
    }

    pub fn run_action(
        &mut self,
        action: &str,
        cx: &ActionContext,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<ActionResult, String> {
        self.call(vault, schema, |b, s| b.call_run_action(s, action, cx))
    }

    pub fn run_panel(
        &mut self,
        panel: &str,
        note: Option<&str>,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<UiNode>, String> {
        self.call(vault, schema, |b, s| b.call_run_panel(s, panel, note))
    }

    pub fn run_render(&mut self, lang: &str, code: &str) -> Result<String, String> {
        let empty = Vault::empty();
        self.call(&empty, None, |b, s| b.call_run_render(s, lang, code))
    }

    pub fn run_complete(
        &mut self,
        note: Option<&str>,
        line: &str,
        frontmatter: bool,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<Completion>, String> {
        self.call(vault, schema, |b, s| {
            b.call_run_complete(s, note, line, frontmatter).map(Ok)
        })
    }

    pub fn run_build_step(
        &mut self,
        step: &str,
        notes: &[String],
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<ActionResult, String> {
        self.call_within(LONG_CALL, vault, schema, |b, s| {
            b.call_run_build_step(s, step, notes)
        })
    }

    pub fn run_hook(
        &mut self,
        point: &str,
        files: &[String],
        text: Option<&str>,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<HookResult, String> {
        self.call(vault, schema, |b, s| b.call_run_hook(s, point, files, text))
    }

    pub fn run_command(
        &mut self,
        command: &str,
        args: &[String],
        json: bool,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<String, String> {
        self.call_within(LONG_CALL, vault, schema, |b, s| {
            b.call_run_command(s, command, args, json)
        })
    }
}

impl Runtime {
    pub fn run_export(
        &mut self,
        exporter: &str,
        bundle: &str,
        options: &[(String, String)],
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<(String, Vec<u8>)>, String> {
        let files: Vec<lorewright::extension::types::OutFile> =
            self.call_within(LONG_CALL, vault, schema, |b, s| {
                b.call_run_export(s, exporter, bundle, options)
            })?;
        Ok(files.into_iter().map(|f| (f.path, f.contents)).collect())
    }
}
