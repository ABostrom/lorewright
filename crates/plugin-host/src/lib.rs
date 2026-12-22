//! Runs packaged plugins.
//!
//! A package is a folder with `plugin.toml` (its [`Manifest`]) and `plugin.wasm`, built with
//! `lorewright-plugin-kit`. [`Package::load`] reads one and gives a [`Plugin`] like any other: what it
//! declares comes from the manifest, and everything it runs goes to an instance of its code in a
//! sandbox. So the checker, the CLI and the app don't know which plugins are packages.
//!
//! What the sandbox allows (see [`instance`]): the vault it was shown and what other plugins offer as
//! contracts, files only where its manifest says, no network, no other programs, a memory limit, and
//! a time limit on every call. A plugin that crashes or hangs loses that one instance; the next call
//! starts another.

mod adapter;
pub mod catalogue;
mod engine;
mod instance;
pub mod new;
mod news;
pub mod pack;
mod panel;
mod scope;
mod together;

pub use adapter::Package;
pub use instance::with_limit;
pub use lorewright_plugin::manifest::Manifest;
pub use together::put_together;

/// The functions `plugin.wit` describes, from the host's side.
mod wit {
    wasmtime::component::bindgen!({
        path: "../plugin-wire/wit",
        world: "everything",
    });
}

mod wire {
    lorewright_plugin_wire::conversions! {
        types: super::wit::lorewright::plugin::types,
        panels: super::wit::exports::lorewright::plugin::panels
    }
}

/// How many log lines are kept until someone asks for them.
const KEEP_LOG: usize = 1000;

static LOG: std::sync::Mutex<Vec<(&'static str, String)>> = std::sync::Mutex::new(Vec::new());

fn note_log(plugin: &'static str, line: String) {
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if log.len() >= KEEP_LOG {
        log.remove(0);
    }
    log.push((plugin, line));
}

/// What packaged plugins have logged or printed since this was last asked, each with its plugin.
pub fn take_log() -> Vec<(&'static str, String)> {
    std::mem::take(&mut LOG.lock().unwrap_or_else(|e| e.into_inner()))
}
