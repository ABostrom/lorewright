//! `inventory` lists who has what, and `move-item` moves one thing.

use lorewright_core::Vault;
use lorewright_plugin::clap::{self, CommandFactory, Parser};
use lorewright_plugin::{Args, Command, CommandCx, Effect};
use serde_json::{Value as Json, json};

use crate::read::{Holder, Inventory, Item, about};
use crate::write;

type Res = Result<String, String>;

const GROUP: &str = "Inventory";

pub const RECIPES: &str = "\
lorewright inventory \"Wren Marrin\"              # the items and goods one person has
lorewright inventory --rarity rare --json       # who has the rare items
lorewright move-item \"Tide Bell\" \"Old Harbour\"  # give an item to somebody, or put it somewhere";

pub fn commands() -> Vec<Command> {
    vec![
        Command::new(
            "inventory",
            "[who] [--rarity r]: the items and goods each person, group and place has",
            &run_inventory,
        )
        .group(GROUP)
        .args(Args::new(&InventoryArgs::command)),
        Command::new(
            "move-item",
            "<item> <to> | <item> --no-holder: give an item to somebody, or put it somewhere",
            &run_move,
        )
        .effect(Effect::Writes)
        .group(GROUP)
        .args(Args::new(&MoveArgs::command)),
    ]
}

/// The items and goods each person, group and place has. Without a name: all of them, and the items
/// with no holder.
#[derive(Parser)]
#[command(
    name = "inventory",
    after_help = "Examples:\n  lorewright inventory\n  lorewright inventory \"Old Harbour\" --json\n  lorewright inventory --rarity legendary"
)]
struct InventoryArgs {
    /// Only this person, group or place.
    who: Option<String>,
    /// Only items of this rarity.
    #[arg(long, value_name = "rarity")]
    rarity: Option<String>,
}

/// Give an item to a person or a group, or put it in a place. Whoever had it is added to the item's
/// earlier bearers, and a holder kept in `hidden_fields` stays hidden.
#[derive(Parser)]
#[command(
    name = "move-item",
    after_help = "Examples:\n  lorewright move-item \"Tide Bell\" \"Wren Marrin\"\n  lorewright move-item \"Tide Bell\" --no-holder --dry-run"
)]
struct MoveArgs {
    /// The item.
    item: String,
    /// Who gets it, or where it goes.
    #[arg(required_unless_present = "no_holder", conflicts_with = "no_holder")]
    to: Option<String>,
    /// Leave it with no holder.
    #[arg(long)]
    no_holder: bool,
}

fn item_json(vault: &Vault, item: &Item) -> Json {
    let note = &vault.notes[item.index];
    let held = item.held.iter().map(
        |(field, h)| json!({ "note": vault.notes[*h].rel, "field": field, "hidden": item.is_hidden(field) }),
    );
    let said = item
        .said
        .iter()
        .map(|(field, words)| json!({ "text": words, "field": field, "hidden": item.is_hidden(field) }));
    json!({
        "note": note.rel, "name": note.stem, "rarity": item.rarity, "about": about(note),
        "held": held.chain(said).collect::<Vec<_>>(),
    })
}

fn item_line(vault: &Vault, item: &Item, secret: bool) -> String {
    let note = &vault.notes[item.index];
    let mut said = vec![item.rarity.clone(), about(note)];
    if item.held.is_empty() {
        said.extend(item.said.iter().map(|(_, w)| w.clone()));
    }
    said.push(if secret { "GM only".into() } else { String::new() });
    said.retain(|s| !s.is_empty());
    match said.is_empty() {
        true => format!("  {}", note.stem),
        false => format!("  {}  ({})", note.stem, said.join("; ")),
    }
}

fn run_inventory(cx: &CommandCx, args: &[String]) -> Res {
    let InventoryArgs { who, rarity } = cx.parse(args)?;
    let v = cx.vault;
    let inv = Inventory::read(v, cx.schema)?;
    let wanted = |i: &&usize| (rarity.as_ref()).is_none_or(|r| inv.items[**i].rarity.eq_ignore_ascii_case(r));
    let one = who.map(|w| cx.find(&w)).transpose()?;
    let whole = rarity.is_none();
    let mut holders: Vec<Holder> = match one {
        Some(i) => vec![inv.holder(v, cx.schema, i)],
        None => (inv.holders.iter())
            .map(|h| inv.holder(v, cx.schema, h.index))
            .collect(),
    };
    for h in &mut holders {
        h.items = h.items.iter().filter(wanted).copied().collect();
        if !whole {
            h.goods.clear();
        }
    }
    holders.retain(|h| one.is_some() || !h.items.is_empty() || !h.goods.is_empty());
    let loose: Vec<usize> = match one {
        Some(_) => Vec::new(),
        None => inv.loose().iter().filter(wanted).copied().collect(),
    };
    if cx.json {
        let of = |items: &[usize]| {
            items
                .iter()
                .map(|i| item_json(v, &inv.items[*i]))
                .collect::<Vec<_>>()
        };
        let holders = holders.iter().map(|h| {
            let note = &v.notes[h.index];
            let goods: Vec<&str> = h.goods.iter().map(|g| g.text.as_str()).collect();
            json!({ "note": note.rel, "name": note.stem, "group": h.group.title().to_lowercase(),
                "items": of(&h.items), "goods": goods })
        });
        return Ok(json!({ "holders": holders.collect::<Vec<_>>(), "no_holder": of(&loose) }).to_string());
    }
    let mut out = Vec::new();
    for h in &holders {
        out.push(v.notes[h.index].stem.clone());
        let items = h.items.iter().map(|i| &inv.items[*i]);
        out.extend(items.map(|i| item_line(v, i, i.secretly_with(h.index))));
        out.extend(h.goods.iter().map(|g| format!("  {}", g.text)));
        if h.items.is_empty() && h.goods.is_empty() {
            out.push("  nothing".into());
        }
    }
    if !loose.is_empty() {
        out.push("No holder".into());
        out.extend(loose.iter().map(|i| {
            let item = &inv.items[*i];
            item_line(v, item, item.said.iter().any(|(f, _)| item.is_hidden(f)))
        }));
    }
    match out.is_empty() {
        true => Ok("No items.".into()),
        false => Ok(out.join("\n")),
    }
}

fn run_move(cx: &CommandCx, args: &[String]) -> Res {
    let MoveArgs {
        item,
        to,
        no_holder: _,
    } = cx.parse(args)?;
    let v = cx.vault;
    let inv = Inventory::read(v, cx.schema)?;
    let note = &v.notes[cx.find(&item)?];
    let item = (inv.item(v, &note.rel)).ok_or_else(|| format!("'{item}' is a note, but not an item"))?;
    let to = to.map(|t| cx.find(&t)).transpose()?.map(|i| &v.notes[i]);
    let label = format!("{} to {}", note.stem, to.map_or("no holder", |t| &t.stem));
    cx.report_change(&label, |ops| {
        write::give(ops, &inv.set, item, to.map(|t| t.rel.as_str()))
    })
}
