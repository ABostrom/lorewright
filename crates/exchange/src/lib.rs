//! Export and import: Lorewright's own half of them. The `export` command picks the notes, cuts what
//! the audience mustn't see and writes the files; the `import` command turns notes from elsewhere
//! into one checked, undoable change. The formats are plugins' ([`Plugin::exporters`],
//! [`Plugin::importers`]).
//!
//! This is a plugin so that its commands are listed like any other's, but it is always built in,
//! never a package: what readers may see mustn't depend on which plugins are installed, and a
//! plugin in its sandbox can't run another's formats.

pub mod export;
pub mod import;

use lorewright_plugin::{Command, Info, Kind, Plugin};

pub struct Exchange;
pub static EXCHANGE: Exchange = Exchange;

impl Plugin for Exchange {
    fn info(&self) -> Info {
        Info {
            id: "exchange",
            name: "Export and import",
            about: "`lorewright export` and `lorewright import`: notes out to other tools and in from elsewhere, in the formats plugins bring",
            kind: Kind::Tool,
            on_by_default: true,
            experimental: false,
        }
    }

    fn commands(&self) -> Vec<Command> {
        vec![export::command(), import::command()]
    }
}

/// `--opt key=value` settings; one with no value is `true`.
fn options(given: &[String]) -> std::collections::BTreeMap<String, String> {
    given
        .iter()
        .map(|kv| kv.split_once('=').unwrap_or((kv, "true")))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

/// The formats on offer, one a line, for a command given none.
fn listed(formats: &[(&str, &str)], plugin: &str) -> String {
    if formats.is_empty() {
        return format!("\n  none (`lorewright plugins --on {plugin}` brings Lorewright's own)");
    }
    formats
        .iter()
        .map(|(name, about)| format!("\n  {name:<10} {about}"))
        .collect()
}
