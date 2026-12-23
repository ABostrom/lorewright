//! The map inside a note: a ` ```system-map ` block, or one that every note of a kind carries. It is written
//! as a table's block is (`lorewright-note-block`):
//!
//! ````markdown
//! ```system-map
//! title: What the weather touches
//! near: 1
//! ```
//! ````

use std::collections::BTreeSet;

use lorewright_core::{Schema, Vault};
use lorewright_drawing::{NOTE, still};
use lorewright_fields::name_in_link;
use lorewright_note_block::Spec;
use lorewright_parts::count;

use crate::draw;
use crate::facts::Fact;
use crate::model::{Fields, Systems};
use crate::plan;

/// The language of a map's block.
pub const LANG: &str = "system-map";
/// Those of every block's keys that a map has a use for, and its own: how many steps from the note's own system
/// to go, and whether to draw what is only linked to.
const SHARED: &[&str] = &["title", "from", "where", "via"];
const KEYS: &[&str] = &["near", "mentions"];

pub struct InNote {
    /// The note it is in, by path.
    pub this: Option<String>,
    pub spec: Spec,
    /// How many steps from the note's own system.
    near: Option<usize>,
    pub mentions: Option<bool>,
    /// Why it can't be shown.
    problem: Option<String>,
}

impl InNote {
    pub fn new(text: &str, this: Option<String>) -> InNote {
        let mut out = InNote {
            this,
            spec: Spec::default(),
            near: None,
            mentions: None,
            problem: None,
        };
        out.problem = out.read(text).err();
        out
    }

    fn read(&mut self, text: &str) -> Result<(), String> {
        self.spec = Spec::read_some(text, SHARED, KEYS)?;
        self.near = match self.spec.own("near") {
            "" => None,
            n => Some((n.parse().ok().filter(|n| *n > 0)).ok_or_else(|| {
                format!("“near” is how many steps away to go, like “near: 1”, and not “{n}”")
            })?),
        };
        self.mentions = match self.spec.own("mentions").to_lowercase().as_str() {
            "" => None,
            "yes" | "true" | "on" => Some(true),
            "no" | "false" | "off" => Some(false),
            other => return Err(format!("“mentions” is yes or no, and not “{other}”")),
        };
        Ok(())
    }

    /// The system whose own note this is in.
    pub fn home(&self, systems: &Systems) -> Option<usize> {
        systems.named(self.this.as_deref()?)
    }

    /// The systems it shows.
    pub fn shown(
        &self,
        vault: &Vault,
        schema: Option<&Schema>,
        systems: &Systems,
    ) -> Result<BTreeSet<usize>, String> {
        if let Some(why) = &self.problem {
            return Err(why.clone());
        }
        let this = self.this.as_ref().and_then(|t| vault.index_of(t));
        let picked = self.spec.pick(vault, schema, this)?;
        let picked: BTreeSet<usize> = picked.notes().collect();
        let home = self.home(systems);
        let mut shown: BTreeSet<usize> = (0..systems.all.len())
            .filter(|&s| picked.contains(&systems.all[s].index))
            .collect();
        // A block finds other notes than the one it is in. On a map that one is among the rest.
        if self.spec.via.is_empty() && (self.near.is_some() || self.spec.query.is_empty()) {
            shown.extend(home);
        }
        if let Some(steps) = self.near {
            let home = home.ok_or("“near” is for the note of a system, and this isn't one")?;
            let close = systems.near(home, steps);
            shown.retain(|s| close.contains(s));
        }
        Ok(shown)
    }

    /// The same as a query, for the map in its own tab.
    pub fn query(&self, vault: &Vault, systems: &Systems, shown: &BTreeSet<usize>) -> String {
        if self.near.is_some() {
            let one = |s: &usize| format!("path == \"{}\"", systems.all[*s].note);
            return shown.iter().map(one).collect::<Vec<_>>().join(" || ");
        }
        let this = self.this.as_ref().map(|t| name_in_link(vault, t));
        let kinds: Vec<String> = self.spec.from.iter().map(|k| format!("traits == {k}")).collect();
        let kinds = (!kinds.is_empty()).then(|| format!("({})", kinds.join(" || ")));
        let ask = self.spec.ask(this.as_deref());
        let ask = (!ask.is_empty()).then_some(ask);
        kinds.into_iter().chain(ask).collect::<Vec<_>>().join(" && ")
    }
}

/// The block as a picture, for the website, exports and handouts. It has the systems and what they use
/// alone: which are behind their code, or have open tasks, is for the app, where it is still true tomorrow.
/// `whole`: the reader may see the whole vault.
pub fn picture(
    text: &str,
    vault: &Vault,
    schema: Option<&Schema>,
    this: Option<String>,
    whole: bool,
) -> Result<String, String> {
    let here = InNote::new(text, this);
    let fields = Fields {
        // For anybody else, the name of a note that isn't there may be one that is kept from them.
        unwritten: whole,
        ..Fields::set()
    };
    let systems = Systems::read(vault, schema, &fields)?;
    let shown = here.shown(vault, schema, &systems)?;
    if shown.is_empty() {
        return Ok(String::new());
    }
    let facts = vec![Fact::default(); systems.all.len()];
    let mentions = here.mentions.unwrap_or(!systems.says_uses());
    let plan = plan::plan(&systems, &facts, &shown, mentions);
    let shapes = draw::shapes(&systems, &facts, &plan, here.home(&systems));
    let to = |key: &str| draw::note(key).map(|n| format!("{NOTE}{}", name_in_link(vault, n)));
    let drawing = still(shapes, plan.corners(), to).about(in_words(&systems, &shown));
    let title = match here.spec.title.as_str() {
        "" => String::new(),
        title => format!("**{title}**\n\n"),
    };
    Ok(format!("{title}{}\n", drawing.markdown()))
}

/// What the picture shows, for those who can't see it.
fn in_words(systems: &Systems, shown: &BTreeSet<usize>) -> String {
    let name = |s: &usize| systems.all[*s].name.as_str();
    let uses = shown.iter().filter_map(|s| {
        let to = systems.all[*s].uses.iter().filter(|t| shown.contains(t));
        let to: Vec<&str> = to.map(name).collect();
        (!to.is_empty()).then(|| format!("{} uses {}.", name(s), to.join(", ")))
    });
    let names: Vec<&str> = shown.iter().map(name).collect();
    let first = format!("A map of {}: {}.", count(shown.len(), "system"), names.join(", "));
    std::iter::once(first).chain(uses).collect::<Vec<_>>().join(" ")
}
