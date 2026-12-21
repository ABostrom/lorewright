---
components: [guide]
status: done
summary: A checker rule in Rust, compiled to WebAssembly, loaded from its folder
area: "[[Plugins and extensions]]"
audience: developer
uses:
  - "[[Extensions]]"
  - "[[Extension manifest]]"
  - "[[lorewright extension]]"
next: "[[Write an exporter]]"
---
# Write an extension

## Before you start

Rust (stable) and the WebAssembly target: `rustup target add wasm32-wasip2`.

## Steps

1. **Make the folder**:

   ```
   my-extension/
     extension.toml
     Cargo.toml      # crate-type = ["cdylib"], depends on lorewright_extension_api
     src/lib.rs
     types/          # optional
   ```

2. **Declare** a check in `extension.toml` ([[Extension manifest]]).
3. **Answer** it in `src/lib.rs`:

   ```rust
   use lorewright_extension_api::{self as lw, Extension, Finding, vault};

   struct Mine;

   impl Extension for Mine {
       fn new() -> Self {
           Mine
       }

       fn run_check(&self, check: &str) -> Result<Vec<Finding>, String> {
           match check {
               "empty-canon" => Ok(vault::query("status == canon")?
                   .into_iter()
                   .filter(|n| vault::body(n).unwrap_or_default().trim().is_empty())
                   .map(|n| Finding::new(n, "marked canon but has no text yet"))
                   .collect()),
               _ => Err(format!("no check called '{check}'")),
           }
       }
   }

   lw::register_extension!(Mine);
   ```

4. **Build and load it** from its folder:

   ```
   lorewright extension install-dev my-extension
   lorewright check
   ```

   Or **Install from folder…** on the [[Plugins page]]. After rebuilding, restart the app (the
   command line picks it up at once).
5. **Share it**: `lorewright extension pack my-extension --out <catalogue>` ([[Extension catalogue]]).

[[status-checks]] is a complete example with two checks and a command.

## What next

[[Write an exporter]].
