//! Somebody who moves, in the Generate panel: who goes with them, and what becomes of what they leave.

use lorewright_core::vault::Target;
use lorewright_gen::moving::{self, Fate, Left, Moving, Relative};
use lorewright_panel::{Cx, Node, Value, button, choice, column, option, pick_note, row, space, text};

use crate::panel::{GeneratePanel, small, strong};

impl GeneratePanel {
    fn moving(&self, id: &str) -> Option<Moving> {
        let Some(Ok(out)) = &self.out else { return None };
        out.moves.iter().find(|m| m.id == id).cloned()
    }

    pub(crate) fn move_pressed(&mut self, what: &str, id: &str, cx: &mut Cx) -> bool {
        if what == "stay" {
            self.change(|_, r| Ok(moving::stay(r, id)), cx);
        }
        what == "stay"
    }

    /// A tick beside a relative, or what becomes of something left. False when it is neither.
    pub(crate) fn move_told(&mut self, key: &str, value: &Value, cx: &mut Cx) -> bool {
        let (what, rest) = key.split_once(':').unwrap_or((key, ""));
        let Some((id, which)) = rest.split_once('=') else {
            return false;
        };
        let said = match value {
            Value::Text(t) => t.as_str(),
            _ => "",
        };
        match what {
            "comes" => {
                let Some(m) = self.moving(id) else { return true };
                let all = m.household.iter().chain(&m.family);
                let comes = |r: &&Relative| r.moves != (r.note == which);
                let who = all.filter(comes).map(|r| r.note.clone()).collect();
                self.change(|_, r| Ok(moving::with(r, id, who)), cx);
            }
            "fate" | "give" => {
                let fate = match (what, said) {
                    ("fate", "empty") => Fate::Empty,
                    ("fate", "keep") => Fate::Keep,
                    // The picker gives a path.
                    ("give", path) => match cx.vault.resolve(path) {
                        Some(Target::Note(i)) => Fate::Give(cx.vault.notes[i].stem.clone()),
                        _ => return true,
                    },
                    (_, name) => Fate::Give(name.to_string()),
                };
                self.change(|_, r| Ok(moving::leave(r, id, which, fate)), cx);
            }
            _ => return false,
        }
        true
    }
}

/// One move.
pub(crate) fn card(m: &Moving) -> Node {
    let title = format!("{} moves from {} to {}", m.who, m.from, m.to);
    let stay = button(format!("stay:{}", m.id), format!("Stay in {}", m.from));
    let mut all = vec![row([strong(title), space().grow(), stay.small()]).prop("wrap", true)];
    for (name, who) in [("Household", &m.household), ("Other family", &m.family)] {
        if !who.is_empty() {
            all.push(small(name));
            all.extend(who.iter().map(|r| relative(m, r)));
        }
    }
    if !m.left.is_empty() {
        all.push(small(format!("Left behind in {}", m.from)));
        all.extend(m.left.iter().map(|l| left(m, l)));
    }
    column(all)
        .gap(3.5)
        .pad(7.)
        .prop("border", "accent")
        .prop("rounded", 5.)
}

fn relative(m: &Moving, r: &Relative) -> Node {
    let tick = Node::new("checkbox").key(format!("comes:{}={}", m.id, r.note));
    let age = r.age.map(|a| format!(", {a}")).unwrap_or_default();
    row([
        tick.prop("text", r.note.as_str()).prop("on", r.moves).width(200.),
        small(format!("{}{age}", r.relation)).width(160.),
        small(r.lives.as_deref().unwrap_or_default()).grow(),
    ])
}

fn left(m: &Moving, l: &Left) -> Node {
    let at = format!("{}={}", m.id, l.id);
    // Their own link to the place: nobody else can have it.
    let own = l.note == m.who || l.to.iter().all(|t| *t == m.from);
    let value = match &l.fate {
        Fate::Empty => "empty",
        Fate::Keep => "keep",
        Fate::Give(to) => to.as_str(),
    };
    let mut ways = vec![option("empty", "Leave empty"), option("keep", "Keep")];
    let mut to: Vec<&str> = l.heirs.iter().map(String::as_str).collect();
    if let Fate::Give(who) = &l.fate
        && !to.contains(&who.as_str())
    {
        to.push(who);
    }
    ways.extend(to.into_iter().map(|h| option(h, format!("Give to {h}"))));
    let mut what = vec![choice(format!("fate:{at}"), value, ways).prop("small", true)];
    if !own {
        what.push(
            pick_note(
                format!("give:{at}"),
                "Choose note",
                format!("Choose who takes {}", l.note),
            )
            .small(),
        );
    }
    row([
        text(l.note.as_str()).width(200.),
        small(format!("{}: {}", l.field, l.to.join(", "))).width(160.),
        row(what).prop("wrap", true).gap(5.).grow(),
    ])
}
