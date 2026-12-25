//! Generators: make new notes from rules kept in the vault.
//!
//! The engine knows only pickers, lists, name grammars and context. What a project generates (and
//! what its fields mean) is data in the vault:
//!
//! - `gen = { ... }` on a field in `.types/<trait>.toml`: how that field is picked whenever a note of
//!   the trait is generated.
//! - `.lorewright/generators/<name>.toml`: a preset. `makes` the traits, `[from.<trait>]` what a
//!   starting note of that trait passes on, `[fields]` pickers that override the trait's own, and
//!   `name` how the note is named.
//! - `.lorewright/lists/<name>.toml`: a named list of values, optionally grouped into `[axes]` whose
//!   members exclude each other.
//! - `.lorewright/names/<name>.toml`: a name grammar (parts, patterns, forbidden rules).
//!
//! Code: `config` loads and checks those files, `generate` drafts one note, `pick` holds the
//! matching helpers pickers share, `choices` what a field could be
//! instead, `options` what a run is told about its stages, `moving` who
//! comes along with somebody who moves, `names` the echo check, `here` what the map says about a point,
//! `pipeline` chains drafts into a run, `rules` the validators and fixers, `service` the API the
//! app and CLI call.
//!
//! A picker is one of:
//!
//! | Picker | Picks |
//! |---|---|
//! | `"ask"` / `{ ask = true }` | nothing: the user fills it in |
//! | `"blank"` | nothing |
//! | `"<text>"` / `{ value = ... }` | that value (`{field}` and `{its.field}` are filled in) |
//! | `{ table = { a = 3, b = 1 } }` or `{ table = ["a", "b"] }` | one entry, by weight |
//! | `{ query = "<query>" }` | a link to a note the query matches |
//! | `{ query = "<query>", field = "race" }` | a value of `race` among the notes it matches, by how common it is |
//! | `{ copy = "its.culture" }` | a field of the starting note (or of a note it links to: `its.province.continent`) |
//! | `{ pick = ["a", "b"], n = [2, 3], exclude = [["a", "b"]] }` | several, never two from one `exclude` group |
//! | `{ list = "<list>", n = 2 }` | several from a named list, at most one per axis |
//! | `{ names = "{culture}\|common", kind = "person" }` | a name from the first grammar that exists |
//! | `{ range = [16, "{its.age} - 18"] }` | a whole number between two sums |
//! | `{ on = "{age}", cases = { "<16" = "blank", _ = ... } }` | a switch: the first matching case decides |
//! | `{ group = "cultures", of = ["{controlled_by}"] }` | the list group the first value is in |
//!
//! Any picker can add `chance = 0.3` (else blank), `else = { ... }` and `gap = "..."` (docs/Generators.md
//! has the full reference). Pickers only fill fields that are still empty:
//! what the starting note passes on wins, and `--set` wins over everything. Nothing here writes
//! prose: generated notes get their template's empty headings and `status: draft`.

use lorewright_core::note::links;

mod choices;
mod config;
pub mod existing;
mod generate;
pub mod moving;
mod names;
pub mod options;
mod pick;
pub mod pipeline;
pub mod rules;
pub mod service;
pub mod threads;
pub use choices::{Choice, Choices};
pub use options::{Limit, Options, Saved};
pub use service::Generators;
pub mod here;
pub mod world;
pub use world::World;

/// A small, fast, seedable generator (SplitMix64), so `--seed` gives the same result everywhere.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    /// Seeded from the clock.
    pub fn from_time() -> Self {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x5eed);
        Rng(t)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// 0.0 <= x < 1.0
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// 0 <= x < n
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    /// An index into `weights`, by weight. None when nothing has weight.
    pub fn weighted(&mut self, weights: &[f64]) -> Option<usize> {
        let total: f64 = weights.iter().filter(|w| **w > 0.0).sum();
        if total <= 0.0 {
            return None;
        }
        let mut r = self.unit() * total;
        for (i, w) in weights.iter().enumerate() {
            if *w <= 0.0 {
                continue;
            }
            if r < *w {
                return Some(i);
            }
            r -= w;
        }
        weights.iter().rposition(|w| *w > 0.0)
    }
}

pub use config::*;
pub use generate::*;
pub use names::*;
pub use pick::*;

#[cfg(test)]
mod tests;
