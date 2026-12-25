//! The panel: everybody and every place that has something on the left, what the one chosen has in the
//! middle, and the item chosen on the right. The same items can be seen as one table.

use std::collections::BTreeSet;
use std::ops::Range;

use lorewright_core::note::plain_links;
use lorewright_core::{Note, Schema, Vault};
use lorewright_panel::{
    Cx, Dock, Event, Node, Panel, PanelSpec, Props, Saved, Value, badge, button, card, choice, column,
    divider, heading, icon_button, input, item as list_item, list, menu, nothing, option, pick_note, row,
    scroll, select, space, text,
};
use lorewright_parts::{
    Narrow, UNDO, bar, beside, count, foot, in_new_tab, open_note, open_options, page, section, side,
    title_case, undo, undone,
};
use serde::{Deserialize, Serialize};

use crate::read::{Group, Holder, Inventory, Item, about, goods_field, named, one_note};
use crate::rumours::{Case, rumours};
use crate::write;

pub fn spec() -> PanelSpec {
    PanelSpec::new("inventory.board", "Inventory", Dock::Centre, &|_, saved| {
        Box::new(InventoryPanel {
            // What another version wrote is no reason not to open.
            kept: serde_json::from_str(&saved.own).unwrap_or_default(),
            ..Default::default()
        })
    })
    .tip("Items and goods, by holder")
    .icon("backpack")
    .keys(&UNDO)
}

/// In place of a holder's path: what nobody has. No note can be called this.
const NOBODY: &str = "-";

/// The colours of the rarities, the commonest first. Any beyond these wear the last.
const HUES: [&str; 6] = ["muted", "#6FB36F", "#6C9BD2", "#9A8BD0", "accent", "danger"];

/// What the panel keeps while it is shut.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// All items as a table, rather than by who has them.
    all: bool,
    /// Only items of this rarity.
    rarity: String,
    holder: String,
}

#[derive(Default)]
struct InventoryPanel {
    kept: Kept,
    narrow: Narrow,
    /// The item on the right, by path.
    item: Option<String>,
    /// A new item is being named, or a line of goods written; and what couldn't be used, with why.
    naming: Naming,
    refused: Option<(String, String)>,
    /// The rows of the list or the table, as last drawn.
    rows: Vec<Line>,
}

#[derive(Default, PartialEq)]
enum Naming {
    #[default]
    Nothing,
    Item,
    Goods,
}

enum Line {
    Head(&'static str),
    /// A holder or an item, by its row's key and its path.
    Note(String),
    Nobody,
}

impl Line {
    fn key(&self) -> String {
        match self {
            Line::Head(t) => format!("head:{t}"),
            Line::Note(rel) => format!("row:{rel}"),
            Line::Nobody => format!("row:{NOBODY}"),
        }
    }
}

fn gm_only() -> Node {
    badge("GM only")
        .colour("warning")
        .tip("Left out of handouts, exports and the public website")
}

fn rarity(inv: &Inventory, item: &Item) -> Option<Node> {
    let hue = HUES[inv.set.rank(&item.rarity).min(HUES.len() - 1)];
    (!item.rarity.is_empty()).then(|| badge(title_case(&item.rarity)).colour(hue))
}

/// The traits of the notes that can hold an item, for the picker; none: any note can.
fn can_hold(inv: &Inventory, schema: Option<&Schema>) -> Vec<String> {
    let Some(schema) = schema else { return Vec::new() };
    let mut all: BTreeSet<String> = inv.set.people.iter().cloned().collect();
    all.extend(
        schema
            .traits
            .iter()
            .filter(|(_, t)| t.place)
            .map(|(name, _)| name.clone()),
    );
    let item = schema.traits.get(crate::ITEM);
    let holds = inv.set.holding().filter_map(|f| item?.fields.get(f));
    all.extend(holds.flat_map(|f| f.to.clone()));
    all.retain(|t| schema.traits.contains_key(t));
    all.into_iter().collect()
}

/// A field as a heading says it.
fn label(field: &str) -> String {
    match field {
        "bearers" | "historical_bearers" => "Carried by".into(),
        "created_by" => "Maker".into(),
        "attunement" => "Attunement".into(),
        _ => title_case(&field.replace(['_', '-'], " ")),
    }
}

/// What the side shows by itself, or is no business of the item's.
const NOT_SHOWN: [&str; 14] = [
    "components",
    "type",
    "types",
    "template",
    "kind",
    "rarity",
    "condition",
    "publish",
    "hidden_fields",
    "status",
    "tags",
    "aliases",
    "created",
    "updated",
];

impl InventoryPanel {
    /// Open on the note that is open: what it has, or who has it.
    fn start_at(&mut self, cx: &Cx) {
        let Some(open) = cx.note else { return };
        let Ok(inv) = Inventory::read(cx.vault, cx.schema) else {
            return;
        };
        let path = |i: usize| cx.vault.notes[i].rel.clone();
        if let Some(item) = inv.item(cx.vault, &open.rel) {
            self.kept.holder = item.held.first().map_or(NOBODY.into(), |(_, h)| path(*h));
            self.item = Some(open.rel.clone());
        } else if inv
            .holders
            .iter()
            .any(|h| cx.vault.notes[h.index].rel == open.rel)
        {
            self.kept.holder = open.rel.clone();
        }
    }

    fn wanted(&self, item: &Item) -> bool {
        self.kept.rarity.is_empty() || item.rarity == self.kept.rarity
    }

    /// The holders to list, in order, with how many items of theirs are wanted.
    fn listed<'i>(&self, inv: &'i Inventory, cx: &Cx) -> Vec<(&'i Holder, usize)> {
        let fits = self.narrow.fits(cx.schema);
        let shown = |h: &&'i Holder| {
            let name = |i: usize| cx.vault.notes[i].stem.clone();
            let theirs = || h.items.iter().map(|i| &inv.items[*i]);
            let words = || theirs().map(|i| name(i.index)).chain([name(h.index)]).collect();
            fits(&cx.vault.notes[h.index], &words)
                || theirs().any(|i| fits(&cx.vault.notes[i.index], &|| vec![name(i.index)]))
        };
        let number = |h: &'i Holder| h.items.iter().filter(|i| self.wanted(&inv.items[**i])).count();
        let some = |n: usize| n > 0 || self.kept.rarity.is_empty();
        let all = inv.holders.iter().filter(shown).map(|h| (h, number(h)));
        all.filter(|(_, n)| some(*n)).collect()
    }

    fn holders(&mut self, inv: &Inventory, cx: &Cx) -> Node {
        let listed = self.listed(inv, cx);
        let mut rows = Vec::new();
        for group in Group::ALL {
            let mut these = listed.iter().filter(|(h, _)| h.group == group).peekable();
            if these.peek().is_some() {
                rows.push(Line::Head(group.title()));
            }
            rows.extend(these.map(|(h, _)| Line::Note(cx.vault.notes[h.index].rel.clone())));
        }
        if self.narrow.is_empty() && inv.loose().iter().any(|i| self.wanted(&inv.items[*i])) {
            rows.extend([Line::Head("Other"), Line::Nobody]);
        }
        self.rows = rows;
        let chosen = vec![format!("row:{}", self.kept.holder)];
        let these = list("holders", self.rows.len(), 28.)
            .prop("select", "one")
            .prop("selected", chosen)
            .grow();
        column([
            self.narrow
                .view("query", "rarity == rare")
                .prop("placeholder", "Filter…")
                .prop("grow", false),
            these,
        ])
        .gap(6.)
        .pad(8.)
        .width(240.)
    }

    fn table(&mut self, inv: &Inventory, cx: &Cx) -> Node {
        let fits = self.narrow.fits(cx.schema);
        let these = inv.items.iter().filter(|i| self.wanted(i)).filter(|i| {
            let note = &cx.vault.notes[i.index];
            fits(note, &|| {
                vec![
                    note.stem.clone(),
                    about(note),
                    i.rarity.clone(),
                    holders_of(cx.vault, i),
                ]
            })
        });
        self.rows = these
            .map(|i| Line::Note(cx.vault.notes[i.index].rel.clone()))
            .collect();
        if self.rows.is_empty() {
            return nothing("No items here.").grow();
        }
        let head =
            |field: &str, label: &str| Node::new("column-head").prop("value", field).prop("text", label);
        let chosen: Vec<String> = self.item.iter().map(|i| format!("row:{i}")).collect();
        Node::new("table")
            .key("items")
            .prop("count", self.rows.len())
            .prop("row-height", 28)
            .prop("select", "one")
            .prop("selected", chosen)
            .grow()
            .children([
                head("name", "Item").prop("min-width", 180).prop("grow", 2),
                head("rarity", "Rarity").width(110.),
                head("about", "Kind").prop("min-width", 120).grow(),
                head("held", "Holder").prop("min-width", 140).grow(),
            ])
    }

    fn bar(&self, inv: &Inventory) -> Node {
        let view = if self.kept.all { "all" } else { "held" };
        let mut rarities = vec![option("", "Any rarity")];
        rarities.extend(inv.rarities().into_iter().map(|r| option(r, title_case(r))));
        let filter = match self.kept.all {
            true => self.narrow.view("query", "rarity == rare"),
            false => space().grow(),
        };
        let new = button("new", "Add item").small().style("primary").icon("plus");
        let generate = (!self.kept.all && self.kept.holder != NOBODY).then(|| {
            button("generate", "Generate")
                .small()
                .icon("dices")
                .tip("Open Generate, starting from this holder")
        });
        bar([
            choice(
                "view",
                view,
                [option("held", "By holder"), option("all", "All items")],
            )
            .prop("small", true),
            select("rarity", &self.kept.rarity, rarities).prop("small", true),
            filter,
        ]
        .into_iter()
        .chain(generate)
        .chain([new]))
    }

    /// The box for a new item's name, or a line of goods.
    fn namer(&self, key: &str, hint: &str) -> Node {
        let typed = self.refused.as_ref();
        row([
            input(key, typed.map_or("", |(t, _)| t))
                .prop("placeholder", hint)
                .prop("enter", true)
                .prop("focus", true)
                .maybe("error", typed.map(|(_, why)| why.clone()))
                .grow(),
            button("add", "Add").small().prop("enter", true),
            icon_button("stop", "x", "Cancel").small(),
        ])
    }

    fn face(&self, inv: &Inventory, item: &Item, holder: Option<usize>, cx: &Cx) -> Node {
        let n = &cx.vault.notes[item.index];
        let chosen = self.item.as_deref() == Some(n.rel.as_str());
        let secret = match holder {
            Some(h) => item.secretly_with(h),
            None => item.said.iter().any(|(f, _)| item.is_hidden(f)),
        };
        let name = [text(&n.stem).style("strong").prop("lines", 2).grow()];
        let labels = secret.then(gm_only).into_iter().chain(rarity(inv, item));
        let mut said = vec![about(n)];
        if holder.is_none() {
            said.extend(item.said.iter().map(|(_, w)| w.clone()));
        }
        said.retain(|s| !s.is_empty());
        let said = (!said.is_empty()).then(|| text(said.join(" · ")).small().muted().prop("lines", 2));
        card(
            [row(name.into_iter().chain(labels)).gap(6.)]
                .into_iter()
                .chain(said),
        )
        .key(format!("item:{}", n.rel))
        .prop("clicks", true)
        .prop("drag", format!("note:{}", n.rel))
        .prop("border", if chosen { "accent" } else { "border" })
        .gap(4.)
        .child(options(item, &n.rel))
    }

    /// What the holder chosen has.
    fn held(&self, inv: &Inventory, cx: &Cx) -> Node {
        let nobody = self.kept.holder == NOBODY;
        let index = cx.vault.index_of(&self.kept.holder);
        if index.is_none() && !nobody {
            let naming = (self.naming == Naming::Item).then(|| self.namer("name", "Item name"));
            let none = match inv.items.is_empty() {
                true => "No items yet.",
                false => "Choose a holder on the left.",
            };
            return column(naming.into_iter().chain([nothing(none)])).pad(12.).grow();
        }
        let has = index.map(|i| inv.holder(cx.vault, cx.schema, i));
        let items = match &has {
            Some(h) => h.items.clone(),
            None => inv.loose(),
        };
        let faces = (items.iter())
            .map(|i| &inv.items[*i])
            .filter(|i| self.wanted(i))
            .map(|i| self.face(inv, i, index, cx));
        let mut faces: Vec<Node> = faces.collect();
        if faces.is_empty() {
            faces.push(nothing("No items.").pad(0.));
        }
        let mut rows = match index {
            Some(i) => {
                let n = &cx.vault.notes[i];
                let what = plain_links(&who(n));
                let what = (!what.is_empty()).then(|| text(what).small().muted());
                let head = row([heading(2, &n.stem).grow(), open_note(&n.rel)]);
                [head].into_iter().chain(what).collect()
            }
            None => vec![heading(2, "No holder")],
        };
        rows.push(section("Items"));
        rows.extend((self.naming == Naming::Item).then(|| self.namer("name", "Item name")));
        rows.push(column(faces).gap(8.));
        if let (Some(i), Some(h)) = (index, &has) {
            let may = goods_field(&inv.set, cx.schema, &cx.vault.notes[i]).is_some();
            if may {
                rows.push(section("Goods"));
            }
            for (at, g) in h.goods.iter().enumerate() {
                let (what, much) = g.parts();
                rows.push(
                    row([
                        text(plain_links(what)).grow(),
                        text(much).muted(),
                        icon_button(format!("drop:{at}"), "x", "Remove")
                            .small()
                            .style("ghost"),
                    ])
                    .prop("pad-x", 8),
                );
                rows.push(divider());
            }
            match self.naming {
                Naming::Goods if may => rows.push(self.namer("goods", "Such as: lamp oil, 3 flasks")),
                _ if may => rows.push(row([button("new-goods", "Add goods").small().icon("plus")])),
                _ => {}
            }
        }
        scroll(&format!("held:{}", self.kept.holder), rows)
            .pad(14.)
            .gap(8.)
            .grow()
    }

    /// The item chosen.
    fn beside(&self, inv: &Inventory, cx: &Cx) -> Option<Node> {
        let item = inv.item(cx.vault, self.item.as_deref()?)?;
        let n = &cx.vault.notes[item.index];
        let link = |i: usize| cx.link(&cx.vault.notes[i]);
        let mut rows = vec![row([heading(3, &n.stem).grow()]
            .into_iter()
            .chain(rarity(inv, item)))];
        let what = about(n);
        rows.extend((!what.is_empty()).then(|| text(what).small().muted()));
        let pick = pick_note(
            format!("move:{}", n.rel),
            "Move to…",
            format!("Move {} to", n.stem),
        )
        .prop("style", "primary")
        .small();
        let to = can_hold(inv, cx.schema);
        rows.push(row([
            if to.is_empty() {
                pick
            } else {
                pick.prop("traits", to)
            },
            open_note(&n.rel),
            menu(format!("more:{}", n.rel), "", choices(item))
                .icon("ellipsis")
                .style("ghost")
                .small()
                .tip("More"),
        ]));
        let badge_of = |field: &str| item.is_hidden(field).then(gm_only);
        let line = |field: &str, what: Node| row([what.grow()].into_iter().chain(badge_of(field)));
        for (field, holder) in &item.held {
            let place = inv.set.places.contains(field);
            rows.push(section(if place { "Place" } else { "Holder" }));
            rows.push(line(field, link(*holder)));
        }
        for (field, said) in &item.said {
            rows.push(section("Place"));
            rows.push(line(field, text(said)));
        }
        if item.held.is_empty() && item.said.is_empty() {
            rows.push(section("Holder"));
            rows.push(text("None").muted());
        }
        let own = |k: &str| {
            let set = [&inv.set.owners, &inv.set.places, &inv.set.history];
            NOT_SHOWN.iter().any(|f| k.eq_ignore_ascii_case(f))
                || set.iter().any(|s| s.iter().any(|f| f == k))
        };
        for (field, _) in n.meta.iter().filter(|(k, _)| !own(k)) {
            let values = n.values(field).into_iter().filter(|v| !v.trim().is_empty());
            // One that is a note, by a link or its bare name, opens it.
            let values: Vec<Node> = (values.map(|v| match one_note(cx.vault, item.index, &v) {
                Some(i) => link(i),
                None => text(plain_links(&v)),
            }))
            .collect();
            if values.is_empty() {
                continue;
            }
            rows.push(section(&label(field)));
            let last = values.len() - 1;
            for (i, v) in values.into_iter().enumerate() {
                rows.push(if i == last { line(field, v) } else { v });
            }
        }
        let mut past = Vec::new();
        for field in &inv.set.history {
            let (notes, said) = named(cx.vault, item.index, field);
            let when = |i: &usize| cx.vault.notes[*i].value("date").unwrap_or_default().to_string();
            let linked = notes.iter().map(|i| (link(*i), when(i)));
            let words = said.iter().map(|s| (text(s), String::new()));
            for (what, when) in linked.chain(words) {
                let name = text(label(field)).small().muted().width(84.);
                let when = (!when.is_empty()).then(|| text(when).small().muted());
                past.push(divider());
                past.push(row([name, what.grow()]
                    .into_iter()
                    .chain(when)
                    .chain(badge_of(field))));
            }
        }
        if !past.is_empty() {
            rows.push(section("History"));
            rows.extend(past);
        }
        rows.extend(self.told(inv, item, cx));
        Some(side(&n.rel, rows).width(320.))
    }

    /// What people say of the item, and whether it is so.
    fn told(&self, inv: &Inventory, item: &Item, cx: &Cx) -> Vec<Node> {
        let all = match rumours(cx.vault, cx.schema, inv) {
            Ok(all) => all,
            Err(why) => return vec![section("Rumours"), text(why).small().muted()],
        };
        let mut rows = Vec::new();
        for r in all.iter().filter(|r| inv.items[r.item].index == item.index) {
            let name = |i: usize| cx.vault.notes[i].stem.as_str();
            let tellers: Vec<&str> = r.tellers.iter().map(|i| name(*i)).collect();
            // The teller has a line of their own, so a name that ends in them is cut short.
            let told = (tellers.first()).and_then(|t| name(r.index).strip_suffix(&format!(", says {t}")));
            let link = cx
                .link(&cx.vault.notes[r.index])
                .prop("text", told.unwrap_or(name(r.index)));
            let hue = match r.case {
                Case::True => "success",
                Case::OutOfDate => "warning",
                Case::Mistaken => "#6C9BD2",
                Case::Lie => "danger",
                Case::Unsettled => "muted",
            };
            rows.push(divider());
            rows.push(row([
                link.grow(),
                badge(r.case.word())
                    .colour(hue)
                    .tip("Worked out from the item's own note"),
            ]));
            if !tellers.is_empty() {
                rows.push(text(format!("Told by {}", tellers.join(", "))).small().muted());
            }
        }
        if !rows.is_empty() {
            rows.insert(0, section("Rumours"));
        }
        rows
    }

    fn foot(&self, inv: &Inventory, cx: &Cx) -> Node {
        let index = cx.vault.index_of(&self.kept.holder).filter(|_| !self.kept.all);
        let has = index.map(|i| inv.holder(cx.vault, cx.schema, i));
        let (items, goods) = match (&has, self.kept.all) {
            (Some(h), _) => (h.items.clone(), h.goods.len()),
            (None, true) => ((0..inv.items.len()).collect(), 0),
            (None, false) => (inv.loose(), 0),
        };
        let secret = |i: &&usize| {
            let item = &inv.items[**i];
            inv.set.holding().any(|f| item.is_hidden(f)) && !(item.held.is_empty() && item.said.is_empty())
        };
        let secrets = items.iter().filter(secret).count();
        let mut said = vec![count(items.len(), "item")];
        if goods > 0 {
            said.push(format!("{goods} goods"));
        }
        if secrets > 0 {
            said.push(format!("{secrets} GM only"));
        }
        foot([text(said.join(" · ")).small().muted()])
    }

    /// A holder chosen before may have no note any more, as when it was renamed: start again at the first.
    fn settle(&mut self, inv: &Inventory, cx: &Cx) {
        if self.kept.holder != NOBODY && cx.vault.index_of(&self.kept.holder).is_none() {
            let first = inv.holders.first().map(|h| cx.vault.notes[h.index].rel.clone());
            self.kept.holder = first.unwrap_or_default();
        }
    }

    /// Choose a holder, and the first thing they have.
    fn go_to(&mut self, holder: &str, cx: &Cx) {
        self.kept.holder = holder.into();
        (self.naming, self.refused) = (Naming::Nothing, None);
        let Ok(inv) = Inventory::read(cx.vault, cx.schema) else {
            return;
        };
        let items = match cx.vault.index_of(holder) {
            Some(i) => inv.holder(cx.vault, cx.schema, i).items,
            None => inv.loose(),
        };
        let first = items.iter().map(|i| &inv.items[*i]).find(|i| self.wanted(i));
        self.item = first.map(|i| cx.vault.notes[i.index].rel.clone());
    }

    fn give(&mut self, item: &str, to: Option<&str>, cx: &mut Cx) {
        let done = Inventory::read(cx.vault, cx.schema).and_then(|inv| {
            let item = inv
                .item(cx.vault, item)
                .ok_or("That item isn't there any more.")?;
            let name = |rel: &str| cx.vault.index_of(rel).map(|i| cx.vault.notes[i].stem.clone());
            let to_name = to.and_then(name).unwrap_or("no holder".into());
            let label = format!("{} to {to_name}", cx.vault.notes[item.index].stem);
            cx.change("change", &label, |ops| write::give(ops, &inv.set, item, to))
        });
        if let Err(why) = done {
            cx.say_error(why);
        }
    }

    /// Do what was picked from an item's menu.
    fn pick(&mut self, item: &str, what: &str, cx: &mut Cx) {
        match what.split_once(':').unwrap_or((what, "")) {
            (how @ ("open" | "tab"), _) => cx.open_as(item, how == "tab", how == "open"),
            ("nobody", _) => self.give(item, None, cx),
            (how @ ("hide" | "show"), field) => {
                let label = format!("{how} {field}");
                let done = cx.change("change", &label, |ops| {
                    write::hide(ops, item, field, how == "hide")
                });
                if let Err(why) = done {
                    cx.say_error(why);
                }
            }
            (what @ ("rename" | "delete"), _) => cx.ask(what, Props::new().with("note", item)),
            _ => cx.same(),
        }
    }

    /// A new item's name, or a line of goods, was typed.
    fn typed(&mut self, what: &str, goods: bool, cx: &mut Cx) {
        self.refused = None;
        if what.trim().is_empty() {
            return;
        }
        let holder =
            Some(self.kept.holder.as_str()).filter(|h| !self.kept.all && cx.vault.index_of(h).is_some());
        let done = Inventory::read(cx.vault, cx.schema).and_then(|inv| {
            let set = &inv.set;
            if goods {
                let holder = holder.ok_or("Choose a holder first.")?;
                let label = format!("goods: {}", what.trim());
                return cx.change("change", &label, |ops| write::stock(ops, set, holder, what));
            }
            let mut made = String::new();
            cx.change_here("change", &format!("new item: {}", what.trim()), |ops| {
                made = write::add(ops, set, what, holder)?;
                Ok(())
            })?;
            self.item = Some(made);
            Ok(())
        });
        match done {
            Err(why) => self.refused = Some((what.into(), why)),
            Ok(()) if !goods => self.naming = Naming::Nothing,
            // Goods often come several at once.
            Ok(()) => {}
        }
    }

    fn remove_goods(&mut self, at: usize, cx: &mut Cx) {
        let Some(holder) = cx.vault.index_of(&self.kept.holder) else {
            return;
        };
        let done = Inventory::read(cx.vault, cx.schema).and_then(|inv| {
            let goods = inv.holder(cx.vault, cx.schema, holder).goods;
            let good = goods.get(at).ok_or("That line has changed.")?;
            let rel = &cx.vault.notes[holder].rel;
            cx.change("change", &format!("without {}", good.text), |ops| {
                ops.remove(rel, &good.field, std::slice::from_ref(&good.text))
            })
        });
        if let Err(why) = done {
            cx.say_error(why);
        }
    }

    fn clicked(&mut self, key: &str, cx: &mut Cx) {
        match key.split_once(':').unwrap_or((key, "")) {
            ("new", _) => {
                (self.naming, self.refused) = (Naming::Item, None);
            }
            // Generate starts from the open note.
            ("generate", _) => {
                let holder = self.kept.holder.clone();
                cx.open_as(&holder, false, false);
                cx.hand("generate", "");
            }
            ("new-goods", _) => (self.naming, self.refused) = (Naming::Goods, None),
            ("stop", _) => (self.naming, self.refused) = (Naming::Nothing, None),
            // Its input has sent the text already.
            ("add", _) => {}
            ("item", rel) => self.item = Some(rel.into()),
            ("drop", at) => {
                if let Ok(at) = at.parse() {
                    self.remove_goods(at, cx);
                }
            }
            ("open", rel) => cx.open_as(rel, false, true),
            _ => cx.same(),
        }
    }

    fn changed(&mut self, key: &str, value: Value, done: bool, cx: &mut Cx) {
        let Value::Text(words) = value else {
            return cx.same();
        };
        match key.split_once(':').unwrap_or((key, "")) {
            ("view", _) => self.kept.all = words == "all",
            ("rarity", _) => self.kept.rarity = words,
            ("query", _) => {
                self.narrow.typed(words, done);
            }
            (what @ ("name" | "goods"), _) => self.typed(&words, what == "goods", cx),
            ("move", item) => self.give(item, Some(&words), cx),
            ("menu" | "more", item) => self.pick(item, &words, cx),
            _ => cx.same(),
        }
    }
}

/// What a holder is, in a few words: a role or a kind, and where they are.
fn who(n: &Note) -> String {
    let first = |fields: &[&str]| {
        fields
            .iter()
            .find_map(|f| n.values(f).into_iter().find(|v| !v.is_empty()))
    };
    let what = first(&["kind", "profession", "role", "scale", "size"]).or(n.traits.first().cloned());
    let at = first(&["location", "inside", "province"]);
    what.into_iter().chain(at).collect::<Vec<_>>().join(" · ")
}

fn holders_of(vault: &Vault, item: &Item) -> String {
    let notes = item.held.iter().map(|(_, h)| vault.notes[*h].stem.clone());
    let all: Vec<String> = notes.chain(item.said.iter().map(|(_, w)| w.clone())).collect();
    all.join(", ")
}

/// What can be done with an item besides moving it.
fn choices(item: &Item) -> Vec<Node> {
    let mut out = Vec::new();
    let mut fields: Vec<&String> = Vec::new();
    for (f, _) in item.held.iter() {
        fields.push(f);
    }
    fields.extend(item.said.iter().map(|(f, _)| f));
    fields.dedup();
    if !fields.is_empty() {
        out.push(option("nobody", "Remove holder"));
    }
    for f in fields {
        let (key, words) = match item.is_hidden(f) {
            true => ("show", format!("Show {} to players", f.replace('_', " "))),
            false => ("hide", format!("Make {} GM only", f.replace('_', " "))),
        };
        out.push(option(format!("{key}:{f}"), words));
    }
    if !out.is_empty() {
        out.push(divider());
    }
    out.push(option("rename", "Rename…"));
    out.push(option("delete", "Delete…").prop("danger", true));
    out
}

fn options(item: &Item, rel: &str) -> Node {
    Node::new("context-menu")
        .key(format!("menu:{rel}"))
        .children(open_options())
        .child(divider())
        .children(choices(item))
}

impl Panel for InventoryPanel {
    fn view(&mut self, cx: &Cx) -> Node {
        let inv = match Inventory::read(cx.vault, cx.schema) {
            Ok(inv) => inv,
            Err(why) => return nothing(format!("Can't show the inventory: {why}.")),
        };
        self.settle(&inv, cx);
        let main = if self.kept.all {
            let table = self.table(&inv, cx);
            let naming = (self.naming == Naming::Item).then(|| self.namer("name", "Item name").pad(12.));
            column(naming.into_iter().chain([table])).gap(0.).grow()
        } else {
            let left = self.holders(&inv, cx);
            row([left, divider().prop("axis", "y"), self.held(&inv, cx)])
                .align("stretch")
                .gap(0.)
                .grow()
        };
        page(
            self.bar(&inv),
            beside(main, self.beside(&inv, cx)),
            Some(self.foot(&inv, cx)),
        )
    }

    fn rows(&mut self, table: &str, range: Range<usize>, cx: &Cx) -> Vec<Node> {
        let Ok(inv) = Inventory::read(cx.vault, cx.schema) else {
            return Vec::new();
        };
        let cell = |t: &str| text(t).prop("lines", 1);
        let number = |n: usize| text(n.to_string()).small().muted();
        let some = self.rows.iter().skip(range.start).take(range.len());
        let node = |line: &Line| match line {
            Line::Head(title) => list_item(line.key(), [text(*title).small().style("strong").muted()]),
            Line::Nobody => {
                let n = inv
                    .loose()
                    .iter()
                    .filter(|i| self.wanted(&inv.items[**i]))
                    .count();
                list_item(line.key(), [cell("No holder").grow(), number(n)])
                    .prop("accept", vec!["note".to_string()])
            }
            Line::Note(rel) if table == "items" => {
                let Some(item) = inv.item(cx.vault, rel) else {
                    return list_item(line.key(), []);
                };
                let n = &cx.vault.notes[item.index];
                let secret = inv.set.holding().any(|f| item.is_hidden(f));
                let held = [cell(&holders_of(cx.vault, item)).grow()];
                list_item(
                    line.key(),
                    [
                        cell(&n.stem),
                        row(rarity(&inv, item)),
                        cell(&about(n)).muted(),
                        row(held.into_iter().chain(secret.then(gm_only))),
                        options(item, rel),
                    ],
                )
                .prop("drag", format!("note:{rel}"))
            }
            Line::Note(rel) => {
                let Some(i) = cx.vault.index_of(rel) else {
                    return list_item(line.key(), []);
                };
                let has = inv.holder(cx.vault, cx.schema, i);
                let n = has.items.iter().filter(|i| self.wanted(&inv.items[**i])).count();
                list_item(line.key(), [cell(&cx.vault.notes[i].stem).grow(), number(n)])
                    .prop("accept", vec!["note".to_string()])
            }
        };
        some.map(node).collect()
    }

    fn keys(&mut self, _: &str, range: Range<usize>, _: &Cx) -> Vec<String> {
        let some = self.rows.iter().skip(range.start).take(range.len());
        some.map(Line::key).collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Clicked(click) if in_new_tab(&click) => match click.key.strip_prefix("item:") {
                Some(rel) => cx.open_as(rel, true, false),
                None => cx.same(),
            },
            Event::Clicked(click) => self.clicked(&click.key, cx),
            Event::Command { name, .. } if name == "undo" => undo(cx),
            Event::Changed { key, value, done, .. } => self.changed(&key, value, done, cx),
            Event::Selected { key, keys, .. } => {
                let Some(rel) = keys.last().and_then(|k| k.strip_prefix("row:")) else {
                    return;
                };
                match key.as_str() {
                    "holders" => self.go_to(rel, cx),
                    _ => self.item = Some(rel.into()),
                }
            }
            Event::Opened { row, .. } => match row.strip_prefix("row:").filter(|r| *r != NOBODY) {
                Some(rel) => cx.open_as(rel, false, true),
                None => cx.same(),
            },
            Event::Dropped(drop) => {
                let item = drop.items.iter().find_map(|i| i.strip_prefix("note:"));
                if let (Some(item), Some(to)) = (item, drop.key.strip_prefix("row:")) {
                    self.give(item, Some(to).filter(|t| *t != NOBODY), cx);
                }
            }
            Event::Done {
                key, result: Ok(a), ..
            } if key == "undo" => undone(cx, &a),
            Event::Done { result: Err(why), .. } => cx.say_error(why),
            Event::Started => {
                self.start_at(cx);
                if let Ok(inv) = Inventory::read(cx.vault, cx.schema) {
                    self.settle(&inv, cx);
                }
                if self.item.is_none() {
                    let holder = self.kept.holder.clone();
                    self.go_to(&holder, cx);
                }
            }
            Event::VaultChanged | Event::SettingsChanged => {}
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        Saved::own(serde_json::to_string(&self.kept).unwrap_or_default())
    }
}
