//! The changes the panel and the commands make. Each works on an open change, so it is checked, written
//! and undone as one.

use lorewright_core::ops::Ops;
use lorewright_core::visibility::{HIDDEN_FIELDS, hidden_fields};
use lorewright_core::{Note, Schema};
use lorewright_fields::name_in_link;

use crate::ITEM;
use crate::read::{Group, Item, Setup, goods_field, group_of};

/// Where new items go in a vault that has none.
const FOLDER: &str = "Items";

/// The field of `item` that is to name `to`: the one its traits say links such notes, or else one that
/// takes any note.
fn field_for<'s>(
    set: &'s Setup,
    schema: Option<&Schema>,
    item: &Note,
    to: &Note,
) -> Result<&'s String, String> {
    let group = group_of(set, schema, to);
    let (own, other) = match group {
        Group::Places => (&set.places, &set.owners),
        _ => (&set.owners, &set.places),
    };
    let def = |f: &String| schema.and_then(|s| s.field(&item.traits, f));
    let takes = |f: &&String| def(f).is_some_and(|d| d.to.iter().any(|t| to.is_a(t)));
    if let Some(f) = own.iter().chain(other).find(takes) {
        return Ok(f);
    }
    let known: Vec<&String> = own.iter().filter(|f| def(f).is_some()).collect();
    if let Some(f) = known.iter().find(|f| def(f).is_some_and(|d| d.to.is_empty())) {
        return Ok(f);
    }
    match (known.first(), own.first()) {
        // Its type says who may be there, and this is none of them.
        (Some(f), _) => Err(format!(
            "{} can't go in {}'s {f}, which links to: {}",
            to.stem,
            item.stem,
            def(f).map(|d| d.to.join(", ")).unwrap_or_default()
        )),
        (None, Some(f)) => Ok(f),
        (None, None) => Err("the Inventory plugin's settings name no field for that".into()),
    }
}

fn link(ops: &Ops, rel: &str) -> String {
    format!("[[{}]]", name_in_link(ops.vault(), rel))
}

/// Give an item to a person or a group, or put it in a place; with none, nobody has it any more. Whoever
/// had it goes among those who did. What was kept from the public stays so.
pub fn give(ops: &mut Ops, set: &Setup, item: &Item, to: Option<&str>) -> Result<(), String> {
    let vault = ops.vault();
    let schema = ops.schema();
    let note = &vault.notes[item.index];
    let rel = note.rel.as_str();
    let field = match to {
        Some(to) if to == rel => return Err(format!("{} can't hold itself", note.stem)),
        Some(to) => Some(field_for(set, schema, note, &ops.note(to)?)?),
        None => None,
    };
    let was: Vec<&String> = set.holding().filter(|f| note.value(f).is_some()).collect();
    let secret = was.iter().any(|f| item.is_hidden(f));
    let had: Vec<&(String, usize)> = (item.held.iter())
        .filter(|(_, n)| Some(vault.notes[*n].rel.as_str()) != to)
        .filter(|(_, n)| group_of(set, schema, &vault.notes[*n]) != Group::Places)
        .collect();
    let keeps =
        |f: &&String| note.field(f).is_some() || schema.is_some_and(|s| s.field(&note.traits, f).is_some());
    let bearers = set.bearers.iter().find(keeps);
    let mut hidden = hidden_fields(note);
    if let Some(bearers) = bearers.filter(|_| !had.is_empty()) {
        let known = crate::read::named(vault, item.index, bearers).0;
        let new = had.iter().filter(|(_, n)| !known.contains(n));
        let new: Vec<String> = new.map(|(_, n)| link(ops, &vault.notes[*n].rel)).collect();
        if !new.is_empty() {
            ops.add(rel, bearers, &new)?;
            // Nobody was to know they had it, and a list of who did would tell.
            if had.iter().any(|(f, _)| item.is_hidden(f)) {
                hidden.push(bearers.clone());
            }
        }
    }
    for f in was.iter().filter(|f| Some(**f) != field) {
        ops.clear(rel, f)?;
    }
    if let (Some(field), Some(to)) = (field, to) {
        ops.set(rel, field, [link(ops, to)])?;
        if secret {
            hidden.push(field.clone());
        }
    }
    let gone = |f: &String| {
        let of = |w: &&String| w.eq_ignore_ascii_case(f);
        was.iter().any(of) && !field.is_some_and(|w| of(&w))
    };
    hidden.retain(|f| !gone(f));
    hide_only(ops, rel, &hidden)
}

/// Keep a field of an item from the public, or stop.
pub fn hide(ops: &mut Ops, rel: &str, field: &str, on: bool) -> Result<(), String> {
    let mut hidden = hidden_fields(&ops.note(rel)?);
    hidden.retain(|h| !h.eq_ignore_ascii_case(field));
    if on {
        hidden.push(field.into());
    }
    hide_only(ops, rel, &hidden)
}

fn hide_only(ops: &mut Ops, rel: &str, fields: &[String]) -> Result<(), String> {
    let was = hidden_fields(&ops.note(rel)?);
    let mut now: Vec<&String> = Vec::new();
    for f in fields {
        if !now.iter().any(|n| n.eq_ignore_ascii_case(f)) {
            now.push(f);
        }
    }
    if now.iter().copied().eq(&was) {
        return Ok(());
    }
    if now.is_empty() {
        return ops.clear(rel, HIDDEN_FIELDS);
    }
    let gone: Vec<String> = was.iter().filter(|w| !now.contains(w)).cloned().collect();
    if !gone.is_empty() {
        ops.remove(rel, HIDDEN_FIELDS, &gone)?;
    }
    let new: Vec<String> = now.into_iter().filter(|n| !was.contains(n)).cloned().collect();
    match new.is_empty() {
        true => Ok(()),
        false => ops.add(rel, HIDDEN_FIELDS, &new),
    }
}

/// Make a note for a new item, held by `to`, and say its path.
pub fn add(ops: &mut Ops, set: &Setup, name: &str, to: Option<&str>) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("An item needs a name.".into());
    }
    let usual = ops.usual_folder(ITEM);
    let folder = if usual.is_empty() { FOLDER } else { &usual };
    let typed = ops.schema().is_some_and(|s| s.traits.contains_key(ITEM));
    let traits = if typed { vec![ITEM.to_string()] } else { Vec::new() };
    let rel = ops.create(&traits, name, folder, &[])?;
    if !typed {
        // A vault with no types of its own still has its items, written out by hand.
        ops.add(&rel, "components", &[ITEM.into()])?;
    }
    if let Some(to) = to {
        let mut note = ops.note(&rel)?;
        note.traits = vec![ITEM.into()];
        let field = field_for(set, ops.schema(), &note, &ops.note(to)?)?;
        ops.set(&rel, field, [link(ops, to)])?;
    }
    Ok(rel)
}

/// Add a line of goods to a person, group or place.
pub fn stock(ops: &mut Ops, set: &Setup, holder: &str, line: &str) -> Result<(), String> {
    let line = line.trim();
    if line.is_empty() {
        return Err("Goods need a name.".into());
    }
    let note = ops.note(holder)?;
    let field = goods_field(set, ops.schema(), &note)
        .ok_or_else(|| format!("{} has no field for goods", note.stem))?;
    if note.values(field).iter().any(|v| v == line) {
        return Err(format!("{} has '{line}' already", note.stem));
    }
    ops.add(holder, field, &[line.into()])
}
