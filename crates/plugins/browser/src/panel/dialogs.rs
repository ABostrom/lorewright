//! What the menu asks before it changes notes. Each change is one undoable step over every picked
//! note.

use std::collections::BTreeSet;

use lorewright_panel::*;

use super::Browser;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum What {
    Move,
    Set,
    Add,
    Delete,
}

/// An open dialog.
pub(super) struct Asking {
    what: What,
    /// The notes it is about, by path: what was picked when it opened.
    notes: Vec<String>,
    /// What is typed in its box.
    pub text: String,
    /// The folder a move starts from.
    start: String,
}

pub(super) fn counted(n: usize, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}

impl Browser {
    pub(super) fn ask(&mut self, what: What, cx: &mut Cx) {
        let picked = self.picked_notes(cx).into_iter();
        let notes: Vec<String> = picked.map(|i| cx.vault.notes[i].rel.clone()).collect();
        let Some(first) = notes.first() else { return };
        let folder = first.rsplit_once('/').map_or("", |(f, _)| f).to_string();
        self.asking = Some(Asking {
            what,
            text: if what == What::Move {
                folder.clone()
            } else {
                String::new()
            },
            start: folder,
            notes,
        });
    }

    pub(super) fn dialog(&self, cx: &Cx) -> Option<Node> {
        let a = self.asking.as_ref()?;
        let (title, hint, ok, placeholder) = match a.what {
            What::Move => (
                "Move to folder",
                "A folder under docs/, parts split by /. A new folder is made if needed. Links don't change.",
                "Move",
                "",
            ),
            What::Set => (
                "Set a field",
                "field: value. Commas make a list (allies: [[A]], [[B]]); nothing after the colon clears it. \
                 Undo last change (Ctrl Alt Z) puts it back.",
                "Set",
                "status: canon",
            ),
            What::Add => (
                "Add a trait",
                "A trait such as region, feature or faction. Notes that have it already are left as they are.",
                "Add",
                "feature",
            ),
            What::Delete => return Some(delete_dialog(&a.notes, cx)),
        };
        let body = [
            input("dialog-text", a.text.clone())
                .prop("placeholder", placeholder)
                .prop("focus", true),
            text(hint).style("small").muted(),
            row([button("dialog-ok", ok).style("primary").prop("enter", true)]).prop("justify", "end"),
        ];
        Some(dialog("dialog", title, body).width(440.).gap(8.))
    }

    /// The dialog's button.
    pub(super) fn dialog_ok(&mut self, cx: &mut Cx) {
        let Some(a) = &self.asking else { return };
        let (text, notes) = (a.text.trim(), &a.notes);
        let asked = match a.what {
            What::Move => {
                let to = text.trim_matches('/');
                if to == a.start {
                    self.asking = None;
                    return;
                }
                cx.change("move", &format!("move to {to}"), |ops| {
                    each(notes, |rel| ops.move_to(rel, to))
                })
            }
            What::Set => {
                let Some((field, value)) = text.split_once(':') else {
                    cx.say("Write it as field: value, e.g. status: canon");
                    return;
                };
                let field = field.trim();
                let values = value.split(',').map(str::trim).filter(|v| !v.is_empty());
                let values: Vec<String> = values.map(str::to_string).collect();
                let label = format!("set {field} on {}", counted(notes.len(), "note"));
                cx.change("set", &label, |ops| {
                    each(notes, |rel| ops.set(rel, field, &values))
                })
            }
            What::Add => {
                let t = text.to_lowercase();
                if t.is_empty() {
                    self.asking = None;
                    return;
                }
                let label = format!("add {t} to {}", counted(notes.len(), "note"));
                let add = [t];
                cx.change("add", &label, |ops| each(notes, |rel| ops.retype(rel, &add, &[])))
            }
            What::Delete => {
                let label = match notes.as_slice() {
                    [one] => format!("delete {}", stem(one)),
                    many => format!("delete {} notes", many.len()),
                };
                cx.change_warned("delete", &label, |ops| {
                    notes.iter().try_for_each(|rel| ops.delete(rel))
                })
            }
        };
        let key = match a.what {
            What::Move => "move",
            What::Delete => "delete",
            _ => "set",
        };
        if let Err(e) = asked {
            self.done(key, Err(e), cx);
        }
    }

    /// How a change went. A dialog whose change was refused stays, to put it right.
    pub(super) fn done(&mut self, key: &str, result: Result<Answer, String>, cx: &mut Cx) {
        if key == "delete" || result.is_ok() {
            self.asking = None;
        }
        match (key, result) {
            ("delete", Ok(a)) => cx.say(format!(
                "{}. Undo last change (Ctrl Alt Z) brings them back.",
                a.line
            )),
            (_, Ok(a)) => cx.say(a.line),
            ("delete", Err(e)) => cx.say_error(format!("Not deleted: {e}")),
            ("move", Err(e)) => cx.say_error(format!("Not moved: {e}")),
            (_, Err(e)) => cx.say_error(format!("Nothing changed: {e}")),
        }
    }
}

fn stem(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel).trim_end_matches(".md")
}

/// Do it to every note, saying which one it failed on.
fn each(notes: &[String], mut act: impl FnMut(&str) -> Result<(), String>) -> Result<(), String> {
    (notes.iter()).try_for_each(|rel| act(rel).map_err(|e| format!("{}: {e}", stem(rel))))
}

/// Links to deleted notes stay and show as unwritten, so say how many there are.
fn delete_dialog(notes: &[String], cx: &Cx) -> Node {
    let gone: BTreeSet<usize> = (notes.iter()).filter_map(|r| cx.vault.index_of(r)).collect();
    let linking: BTreeSet<usize> = (gone.iter())
        .flat_map(|&i| cx.vault.backlinks(i))
        .filter(|b| !gone.contains(b))
        .collect();
    let title = match notes {
        [one] => format!("Delete “{}”?", stem(one)),
        many => format!("Delete {} notes?", many.len()),
    };
    let links = match linking.len() {
        0 => "Nothing else links to them.".to_string(),
        1 => "1 other note links to them. Its links stay, and show as notes still to write.".to_string(),
        k => format!("{k} other notes link to them. Their links stay, and show as notes still to write."),
    };
    let mut names: Vec<&str> = notes.iter().map(|r| stem(r)).take(8).collect();
    if notes.len() > 8 {
        names.push("…");
    }
    let undo = "Undo last change (Ctrl Alt Z) brings them back.";
    let body = [
        text(names.join(", ")),
        text(format!("{links} {undo}")).muted(),
        row([
            button("dialog-cancel", "Keep them").style("ghost"),
            button("dialog-ok", "Delete").style("danger"),
        ])
        .gap(8.)
        .prop("justify", "end"),
    ];
    dialog("dialog", title, body)
        .prop("danger", true)
        .width(440.)
        .gap(4.)
}
