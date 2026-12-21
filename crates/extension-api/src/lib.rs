//! Write a Lorewright extension in Rust.
//!
//! An extension is a crate built as a `cdylib` for `wasm32-wasip2`. It implements [`Extension`]
//! and names its type with [`register_extension!`]; its `extension.toml` declares the checks and
//! commands it answers for. Lorewright runs it sandboxed: it reads the vault through [`vault`]
//! and nothing else (no files, network or clock).
//!
//! ```ignore
//! use lorewright_extension_api::{self as lw, Extension, Finding};
//!
//! struct Stubs;
//!
//! impl Extension for Stubs {
//!     fn new() -> Self {
//!         Stubs
//!     }
//!
//!     fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
//!         match check {
//!             "stub-in-canon" => Ok(Vec::new()),
//!             _ => Err(format!("no check called {check}")),
//!         }
//!     }
//! }
//!
//! lw::register_extension!(Stubs);
//! ```

use std::sync::OnceLock;

wit_bindgen::generate!({
    // `register_extension!` exports this itself, so it can make the extension first.
    skip: ["init-extension"],
    path: "./wit/since_v0.1.0",
});

pub use lorewright::extension::types::Level;

/// The version of the interface this crate builds against.
pub const API_VERSION: &str = "0.1.0";

/// Read the vault. Notes are named by their name, which is unique across a vault.
pub mod vault {
    use crate::lorewright::extension::vault as host;

    /// Every note's name, in vault order.
    pub fn note_names() -> Vec<String> {
        host::note_names()
    }

    /// A note's path from the vault's root.
    pub fn note_path(note: &str) -> Option<String> {
        host::note_path(note)
    }

    /// The note's components.
    pub fn components(note: &str) -> Vec<String> {
        host::components(note)
    }

    /// Whether the note has a component.
    pub fn has_component(note: &str, component: &str) -> bool {
        host::components(note)
            .iter()
            .any(|c| c.eq_ignore_ascii_case(component))
    }

    /// The frontmatter keys a note has, in file order.
    pub fn field_names(note: &str) -> Vec<String> {
        host::field_names(note)
    }

    /// A frontmatter field's raw text, as written.
    pub fn field(note: &str, name: &str) -> Option<String> {
        host::field(note, name)
    }

    /// A field's values, one per list item, with quotes and `[[ ]]` taken off.
    pub fn field_values(note: &str, name: &str) -> Vec<String> {
        host::field_values(note, name)
    }

    /// The note's text below the frontmatter.
    pub fn body(note: &str) -> Option<String> {
        host::body(note)
    }

    /// Names of the notes this note links to.
    pub fn links(note: &str) -> Vec<String> {
        host::links(note)
    }

    /// Notes matching a Lorewright query, by name.
    pub fn query(expr: &str) -> Result<Vec<String>, String> {
        host::query(expr)
    }
}

impl Finding {
    /// A finding on a note.
    pub fn new(note: impl Into<String>, message: impl Into<String>) -> Self {
        Finding {
            note: note.into(),
            message: message.into(),
        }
    }
}

/// A Lorewright extension. Implement only what its extension.toml declares.
pub trait Extension: Send + Sync {
    /// Make the extension. Called once, when it loads.
    fn new() -> Self
    where
        Self: Sized;

    /// Run the checker rule declared as `[checks.<check>]`.
    fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
        Err(format!("this extension has no check called '{check}'"))
    }

    /// Run the command declared as `[commands.<command>]` with the words after its name.
    /// Return what to print; give JSON when `json` is set.
    fn run_command(&self, command: &str, args: &[String], json: bool) -> Result<String, String> {
        let _ = (args, json);
        Err(format!("this extension has no command called '{command}'"))
    }
}

/// Name the type that is the extension. Use once, at the crate's root.
#[macro_export]
macro_rules! register_extension {
    ($extension:ty) => {
        #[unsafe(export_name = "init-extension")]
        pub extern "C" fn __init_extension() {
            $crate::register_extension(|| Box::new(<$extension as $crate::Extension>::new()));
        }
    };
}

static EXTENSION: OnceLock<Box<dyn Extension>> = OnceLock::new();

#[doc(hidden)]
pub fn register_extension(make: fn() -> Box<dyn Extension>) {
    let _ = EXTENSION.set(make());
}

fn extension() -> &'static dyn Extension {
    EXTENSION
        .get()
        .map(|e| e.as_ref())
        .expect("register_extension! was not called")
}

struct Component;

impl Guest for Component {
    fn run_check(check: String) -> Result<Vec<Finding>, String> {
        extension().run_check(&check)
    }

    fn run_command(command: String, args: Vec<String>, json: bool) -> Result<String, String> {
        extension().run_command(&command, &args, json)
    }
}

export!(Component);
