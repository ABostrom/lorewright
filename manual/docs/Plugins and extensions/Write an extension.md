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

[[status-checks]] is a complete example with two checks, a command and an action.

## Offer a fix

A check can offer an action to mend what it found. Declare it in `extension.toml`
(`[actions.mark-draft] label = "Mark as a draft"`), name it on the finding, and answer with edits:

```rust
Ok(vec![Finding::new("Kas", "a stub with 60 words").with_action("mark-draft")])

fn run_action(&self, action: &str, cx: &ActionContext) -> Result<ActionResult, String> {
    // cx.note: the open note; cx.selection: (start, end) in its body; cx.finding: what to mend.
    let note = cx.note.clone().or_else(|| cx.finding.as_ref().map(|f| f.note.clone()))
        .ok_or("open a note first")?;
    Ok(ActionResult::new(format!("{note} is now a draft"),
        vec![Edit::set(&note, "status", &["draft"])]))
}
```

Edits are data (`Edit::set`, `add`, `remove`, `set_body`, `create`): Lorewright makes them as one
checked change the user can preview and undo ([[Actions]]).

## What next

[[Write an exporter]].
