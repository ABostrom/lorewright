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
    path: "../extension-api/wit/since_v0.1.0",
    world: "extension",
});

/// Fuel for one call: roughly instructions. Enough for a rule over tens of thousands of notes;
/// a loop that never ends runs out and stops.
const FUEL_PER_CALL: u64 = 20_000_000_000;
/// The most memory one extension may hold.
const MEMORY_LIMIT: usize = 512 << 20;

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut c = Config::new();
        c.wasm_component_model(true);
        c.consume_fuel(true);
        Engine::new(&c).expect("wasmtime engine")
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
// time (it sits behind the extension's mutex).
unsafe impl Send for Lent {}

struct State {
    wasi: WasiCtx,
    table: ResourceTable,
    limits: StoreLimits,
    lent: Option<Lent>,
    log: Vec<String>,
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
        let Some(n) = self.note(&note) else {
            return Vec::new();
        };
        let raw = match n.field(&name) {
            Some(v) => v,
            None => return Vec::new(),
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
}

impl ExtensionImports for State {
    fn log(&mut self, message: String) {
        self.log.push(message);
    }
}

/// A started extension.
pub struct Runtime {
    store: Store<State>,
    bindings: Extension,
    broken: bool,
}

impl Runtime {
    pub fn start(id: &str, wasm: &Path) -> Result<Self, String> {
        let engine = engine();
        let component = Component::from_file(engine, wasm)
            .map_err(|e| format!("extension '{id}': not a Lorewright extension component: {e}"))?;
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
        };
        let mut store = Store::new(engine, state);
        store.limiter(|s| &mut s.limits);
        store.set_fuel(FUEL_PER_CALL).map_err(|e| e.to_string())?;
        let bindings = Extension::instantiate(&mut store, &component, &linker).map_err(|e| {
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
        })
    }

    pub fn is_broken(&self) -> bool {
        self.broken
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
        self.store.data_mut().lent = Some(Lent {
            vault,
            schema: schema.map_or(std::ptr::null(), |s| s),
        });
        let fuel = self.store.set_fuel(FUEL_PER_CALL);
        let out = match fuel {
            Ok(()) => f(&self.bindings, &mut self.store),
            Err(e) => Err(e),
        };
        self.store.data_mut().lent = None;
        match out {
            Ok(r) => r,
            Err(trap) => {
                self.broken = true;
                let ran_out = self.store.get_fuel().is_ok_and(|f| f == 0);
                Err(if ran_out {
                    "ran out of fuel (a loop that never ends, or too much work for one call)".to_string()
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
    ) -> Result<Vec<(String, String)>, String> {
        let found: Vec<Finding> = self.call(vault, schema, |b, s| b.call_run_check(s, check))?;
        Ok(found.into_iter().map(|f| (f.note, f.message)).collect())
    }

    pub fn run_command(
        &mut self,
        command: &str,
        args: &[String],
        json: bool,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<String, String> {
        self.call(vault, schema, |b, s| b.call_run_command(s, command, args, json))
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
        let files: Vec<lorewright::extension::types::OutFile> = self.call(vault, schema, |b, s| {
            b.call_run_export(s, exporter, bundle, options)
        })?;
        Ok(files.into_iter().map(|f| (f.path, f.contents)).collect())
    }
}
