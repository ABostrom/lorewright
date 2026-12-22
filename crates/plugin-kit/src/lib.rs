//! Turns a [`Plugin`] into a package Lorewright runs in a sandbox.
//!
//! The plugin itself is written as any other (docs/Plugins.md); nothing in it knows where it runs.
//! A package is a small crate beside it, built for `wasm32-wasip2`:
//!
//! ```toml
//! [lib]
//! crate-type = ["cdylib"]
//! ```
//! ```ignore
//! lorewright_plugin_kit::export!(lorewright_ties::TIES);
//! ```
//!
//! In the sandbox the plugin has a copy of the vault in memory, kept in step by Lorewright, and sees
//! `docs`, `.types`, `.lorewright` and the folders it asked for ([`lorewright_plugin::Needs`]) as
//! files under `/vault`. Its changes to notes go to Lorewright to be checked and written. When the
//! vault it is shown has been cut for some readers, the files aren't there at all.

pub use lorewright_core as core;
pub use lorewright_core::glob;
pub use lorewright_panel as panel;
pub use lorewright_plugin as plugin;
pub use lorewright_plugin::Plugin;

#[cfg(target_arch = "wasm32")]
mod guest;

/// Make this crate the package of a plugin, given as the `static` it is.
#[macro_export]
macro_rules! export {
    ($plugin:expr) => {
        #[cfg(target_arch = "wasm32")]
        #[unsafe(no_mangle)]
        extern "Rust" fn __lorewright_plugin() -> (&'static dyn $crate::Plugin, &'static str) {
            (&$plugin, env!("CARGO_PKG_VERSION"))
        }
        // So that a test build, which has no use for the plugin, doesn't call it dead code.
        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() -> &'static dyn $crate::Plugin = || &$plugin;
    };
}
