//! Pins follow their notes. The maps are keyed by note name, so a rename has to carry the name over:
//! [`follow`] does as part of the rename. A pin can still be left behind (the note renamed with this
//! plugin off, or in another app): [`StalePin`] finds those, and `relink-pin` ([`relink`]) mends them.

use std::path::Path;

use lorewright_core::action::{Action, ActionCx};
use lorewright_core::check::{Cx, Finding, Level, Rule};
use lorewright_core::hook::HookCx;
use lorewright_core::ops::Ops;
use lorewright_core::tx::{Journal, NameChanges};
use lorewright_core::vault::{Target, Vault, closest};

use crate::atlas::file_name;

/// The vault's map files (`maps/**/*.json`), as transaction paths: relative to docs/, which the
/// maps sit beside. A change being checked counts as made.
fn map_files(vault: &Vault) -> Vec<String> {
    let up = if vault.docs == vault.root { "" } else { "../" };
    let mut out = Vec::new();
    let mut stack = vec!["maps".to_string()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(vault.root.join(&dir))
            .into_iter()
            .flatten()
            .flatten()
        {
            let Ok(name) = e.file_name().into_string() else {
                continue;
            };
            if e.path().is_dir() {
                stack.push(format!("{dir}/{name}"));
            } else if name.ends_with(".json") {
                out.push(format!("{up}{dir}/{name}"));
            }
        }
    }
    for (rel, there) in vault.planned_files() {
        out.retain(|r| r != rel);
        if there && rel.starts_with(&format!("{up}maps/")) && rel.ends_with(".json") {
            out.push(rel.to_string());
        }
    }
    out.sort();
    out
}

/// What a map file names: the place it is a map of, and the places on it.
fn names(text: &str) -> Option<(Option<String>, Vec<String>)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    // Sorted: whether serde_json keeps the file's order depends on what else is in the build.
    let mut places: Vec<String> = v.get("features")?.as_object()?.keys().cloned().collect();
    places.sort();
    Some((v.get("of").and_then(|s| s.as_str()).map(str::to_string), places))
}

/// At `note.renamed`: carry the note's places on the maps over to the new name, and a map of its own
/// (`maps/<Old>.json`, `"of": "Old"`) with it.
pub fn follow(cx: &HookCx, ops: &mut Ops) -> Result<(), String> {
    let Some((old, new)) = cx.renamed() else {
        return Ok(());
    };
    let changed = map_files(ops.vault())
        .iter()
        .filter(|rel| carry(ops, rel, old, new))
        .count();
    if changed > 0 {
        ops.log.push(format!("moved {old} to {new} on {changed} map(s)"));
    }
    Ok(())
}

/// Put `new` where one map file says `old`; whether it changed. The file is edited as text, so its
/// layout, and so its diff, stays as it was.
fn carry(ops: &mut Ops, rel: &str, old: &str, new: &str) -> bool {
    let Some(text) = ops.tx_mut().read(rel) else {
        return false;
    };
    let Some((of, places)) = names(&text) else {
        return false;
    };
    let has = |n: &str| places.iter().any(|p| p == n);
    let q = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let (qo, qn) = (q(old), q(new));
    let mut out = text.clone();
    if has(old) && !has(new) {
        // The place's key: the only `"Old": {` or `"Old":{` that opens an object.
        let re =
            regex::Regex::new(&format!(r#"(?m)^(\s*){}(\s*:\s*\{{)"#, regex::escape(&qo))).expect("escaped");
        out = re
            .replace(&out, |c: &regex::Captures| format!("{}{qn}{}", &c[1], &c[2]))
            .into_owned();
    }
    let mut to = rel.to_string();
    if of.as_deref() == Some(old) {
        let re = regex::Regex::new(&format!(r#""of"(\s*:\s*){}"#, regex::escape(&qo))).expect("escaped");
        out = re
            .replace(&out, |c: &regex::Captures| format!("\"of\"{}{qn}", &c[1]))
            .into_owned();
    }
    // Its own map's file is named after it.
    if let Some((dir, file)) = rel.rsplit_once('/')
        && file == file_name(old)
    {
        let next = format!("{dir}/{}", file_name(new));
        if ops.tx_mut().read(&next).is_none() {
            to = next;
        }
    }
    if to != rel {
        ops.tx_mut().delete(rel);
    } else if out == text {
        return false;
    }
    ops.tx_mut().write(&to, out);
    true
}

/// How it is known that a name on a map is a note that has gone.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Why {
    /// The journal says the note was renamed to this one.
    Renamed(usize),
    /// This note has the name as an alias.
    Alias(usize),
    /// This note's name is close.
    Guess(usize),
    /// The journal says the note was deleted.
    Deleted,
}

/// A name on a map that was a note's and isn't any more.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stale {
    /// The map file, as a transaction path.
    file: String,
    name: String,
    why: Why,
    /// The note is on that map under its own name already, so there is nothing to carry over.
    twice: bool,
}

impl Stale {
    fn note(&self) -> Option<usize> {
        match self.why {
            Why::Renamed(i) | Why::Alias(i) | Why::Guess(i) => Some(i),
            Why::Deleted => None,
        }
    }

    fn message(&self, vault: &Vault) -> String {
        let file = self.file.trim_start_matches("../");
        let old = &self.name;
        let known = |i: usize, how: &str| {
            let new = &vault.notes[i].stem;
            if self.twice {
                format!("{file} has '{old}' ({how} {new}), and {new} too: take one off the map")
            } else {
                format!("{file} still says '{old}' ({how} {new})")
            }
        };
        match self.why {
            Why::Renamed(i) => known(i, "renamed to"),
            Why::Alias(i) => known(i, "an alias of"),
            Why::Guess(i) => format!(
                "{file} has '{old}', which has no note: did you mean {}?",
                vault.notes[i].stem
            ),
            Why::Deleted => format!("'{old}' is on the map, but its note was deleted"),
        }
    }
}

/// Every stale name on the vault's maps. A name with no sign of ever having been a note is left out:
/// it is a place still to be written, which the build's map report lists. `history` is only asked
/// for when some name has no note.
fn stale(vault: &Vault, history: impl FnOnce() -> Vec<NameChanges>) -> Vec<Stale> {
    let note = |n: &str| match vault.resolve(n) {
        Some(Target::Note(i)) => Some(i),
        _ => None,
    };
    let mut lost: Vec<(String, String, Vec<usize>)> = Vec::new();
    for file in map_files(vault) {
        let Some((of, places)) = vault.read_file(&file).as_deref().and_then(names) else {
            continue;
        };
        let here: Vec<usize> = places.iter().filter_map(|p| note(p)).collect();
        for n in places.iter().filter(|p| note(p).is_none()) {
            lost.push((file.clone(), n.clone(), here.clone()));
        }
        if let Some(of) = of.filter(|o| note(o).is_none() && !places.contains(o)) {
            lost.push((file.clone(), of, Vec::new()));
        }
    }
    if lost.is_empty() {
        return Vec::new();
    }
    let history = history();
    lost.into_iter()
        .filter_map(|(file, name, here)| {
            let (now, deleted) = trace(&history, &name);
            let why = if let Some(i) = note(&now) {
                Why::Renamed(i)
            } else if let Some(i) = alias_of(vault, &name) {
                Why::Alias(i)
            } else if let Some(i) = closest(
                &name,
                vault
                    .notes
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !here.contains(i))
                    .map(|(_, n)| n.stem.as_str()),
            )
            .and_then(|s| note(&s))
            {
                Why::Guess(i)
            } else if deleted {
                Why::Deleted
            } else {
                return None;
            };
            let mut s = Stale {
                file,
                name,
                why,
                twice: false,
            };
            s.twice = s.note().is_some_and(|i| here.contains(&i));
            Some(s)
        })
        .collect()
}

/// What a name became through the journal's renames, and whether that note was deleted last.
fn trace(history: &[NameChanges], name: &str) -> (String, bool) {
    let mut now = name.to_string();
    let mut deleted = false;
    for h in history {
        for (from, to) in &h.renamed {
            if *from == now {
                now = to.clone();
                deleted = false;
            }
        }
        deleted |= h.deleted.contains(&now);
    }
    (now, deleted)
}

/// The one note with this alias; None if there are several.
fn alias_of(vault: &Vault, name: &str) -> Option<usize> {
    let mut hits = vault.notes.iter().enumerate().filter(|(_, n)| {
        n.field("aliases").is_some_and(|v| {
            lorewright_core::fm::list_items(v)
                .iter()
                .any(|a| lorewright_core::note::scalar(a).trim().eq_ignore_ascii_case(name))
        })
    });
    let first = hits.next()?.0;
    hits.next().is_none().then_some(first)
}

fn journal(root: &Path) -> Vec<NameChanges> {
    Journal::for_vault(root)
        .map(|j| j.name_changes())
        .unwrap_or_default()
}

/// A place on a map whose note has been renamed or deleted since.
pub struct StalePin;

impl Rule for StalePin {
    fn kind(&self) -> &'static str {
        "stale map pin"
    }
    fn default_level(&self) -> Level {
        Level::Warning
    }
    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        for s in stale(cx.vault, || journal(&cx.vault.root)) {
            // On the note it belongs to, where there is one; else on the map file.
            let rel = s.note().map_or(s.file.trim_start_matches("../"), |i| {
                cx.vault.notes[i].rel.as_str()
            });
            let mut f = Finding::new(rel, s.message(cx.vault));
            f.guess = matches!(s.why, Why::Guess(_));
            if s.note().is_some() && !s.twice {
                f.actions.push(RELINK);
            }
            out.push(f);
        }
    }
}

const RELINK: &str = "relink-pin";

/// The action that mends a stale pin.
pub fn relink() -> Action {
    Action {
        id: RELINK,
        label: "Relink its map pin".into(),
        about: "put this note's name on the map places left under its old one",
        when: |cx| cx.note.is_some() && (cx.finding.is_some() || !mine(cx).is_empty()),
        run: relink_run,
    }
}

/// The stale pins an action is about: the finding's, else all that belong to the note.
fn mine(cx: &ActionCx) -> Vec<Stale> {
    stale(cx.vault, || journal(&cx.vault.root))
        .into_iter()
        .filter(|s| s.note().is_some() && s.note() == cx.note && !s.twice)
        .filter(|s| cx.finding.is_none_or(|f| f.message == s.message(cx.vault)))
        .collect()
}

fn relink_run(cx: &ActionCx, ops: &mut Ops) -> Result<String, String> {
    let new = cx.note_name().ok_or("pick the note the pin belongs to")?;
    let mut done = Vec::new();
    for s in mine(cx) {
        if carry(ops, &s.file, &s.name, new) {
            done.push(format!("'{}'", s.name));
        }
    }
    if done.is_empty() {
        return Err(format!("no map place could be relinked to {new}"));
    }
    done.dedup();
    Ok(format!("relinked {} to {new} on the map", done.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lorewright_core::hook::{self, Handler, Hook, Installed};
    use lorewright_core::{Gate, Journal, Vault};
    use lorewright_plugin::Plugin as _;

    #[test]
    fn a_rename_carries_map_places_while_map_is_on() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        for dir in ["docs", "maps"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("docs/Greyvale.md"), "# Greyvale\n").unwrap();
        std::fs::write(root.join("docs/Millford.md"), "Near [[Greyvale]].\n").unwrap();
        let world = "{\n  \"features\": {\n    \"Greyvale\": {\n      \"kind\": \"point\",\n      \"at\": [0.1, 0.2]\n    },\n    \"Millford\": {\n      \"kind\": \"point\",\n      \"at\": [0.3, 0.4]\n    }\n  }\n}\n";
        std::fs::write(root.join("maps/world.json"), world).unwrap();
        let own = "{\n  \"of\": \"Greyvale\",\n  \"features\": {}\n}\n";
        std::fs::write(root.join("maps/Greyvale.json"), own).unwrap();
        let read = |f: &str| std::fs::read_to_string(root.join("maps").join(f)).unwrap();
        let journal = Journal::open(root.join("journal")).unwrap();
        let rename = || {
            let vault = Vault::open(root).unwrap();
            let mut ops = Ops::new(&vault, None, "rename");
            ops.rename("Greyvale", "Grey Vale", false).unwrap();
            ops.plan().commit(Gate::Block, Some(&journal)).unwrap();
        };
        let undo = || journal.undo(&Vault::open(root).unwrap()).unwrap();

        // Map off: nothing listens, so the core leaves the map files alone.
        hook::set_hooks(Vec::new());
        rename();
        assert_eq!(read("world.json"), world);
        assert_eq!(read("Greyvale.json"), own);
        undo();

        // Map on, with the hooks the plugin itself lists.
        let hooks: Vec<Hook> = crate::MAP.hooks();
        assert!(matches!(hooks[0].run, Handler::Event(_)));
        hook::set_hooks(
            hooks
                .into_iter()
                .map(|hook| Installed { plugin: "map", hook })
                .collect(),
        );
        rename();
        assert_eq!(read("world.json"), world.replace("\"Greyvale\"", "\"Grey Vale\""));
        assert!(!root.join("maps/Greyvale.json").exists());
        assert!(read("Grey Vale.json").contains("\"of\": \"Grey Vale\""));

        // One undo takes back the note and the maps.
        undo();
        assert!(root.join("docs/Greyvale.md").exists());
        assert_eq!(read("world.json"), world);
        assert_eq!(read("Greyvale.json"), own);
        assert!(!root.join("maps/Grey Vale.json").exists());
        hook::set_hooks(Vec::new());
    }

    fn vault(notes: &[(&str, &str)], maps: &[(&str, &str)]) -> (tempfile::TempDir, Vault) {
        let d = tempfile::tempdir().unwrap();
        for (dir, ext, files) in [("docs", "md", notes), ("maps", "json", maps)] {
            for (name, text) in files {
                let p = d.path().join(dir).join(format!("{name}.{ext}"));
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, text).unwrap();
            }
        }
        let v = Vault::open(d.path()).unwrap();
        (d, v)
    }

    fn world(names: &[&str]) -> String {
        let feats: Vec<String> = names
            .iter()
            .map(|n| format!("    \"{n}\": {{ \"kind\": \"point\", \"at\": [0.1, 0.2] }}"))
            .collect();
        format!("{{\n  \"features\": {{\n{}\n  }}\n}}\n", feats.join(",\n"))
    }

    #[test]
    fn stale_pins_are_told_from_places_still_to_be_written() {
        let map = world(&[
            "Oldford",
            "Ashwik",
            "Lost",
            "Vale Keep",
            "Newton",
            "Unwritten Hold",
        ]);
        let own = "{\n  \"of\": \"Oldford\",\n  \"features\": {}\n}\n";
        let (_d, v) = vault(
            &[
                ("Newford", ""),
                ("Ashwick", ""),
                ("Keep", "---\naliases:\n  - Vale Keep\n---\n"),
                ("Newton", ""),
            ],
            &[("world", &map), ("towns/Oldford", own)],
        );
        let to = |a: &str, b: &str| (a.to_string(), b.to_string());
        let history = vec![
            NameChanges {
                renamed: vec![to("Oldford", "Midford")],
                deleted: vec!["Lost".into()],
            },
            NameChanges {
                renamed: vec![to("Midford", "Newford")],
                deleted: vec![],
            },
        ];
        let said: Vec<String> = stale(&v, || history).iter().map(|s| s.message(&v)).collect();
        assert_eq!(
            said,
            [
                "maps/towns/Oldford.json still says 'Oldford' (renamed to Newford)",
                "maps/world.json has 'Ashwik', which has no note: did you mean Ashwick?",
                "'Lost' is on the map, but its note was deleted",
                "maps/world.json still says 'Oldford' (renamed to Newford)",
                "maps/world.json still says 'Vale Keep' (an alias of Keep)",
            ]
        );
    }

    #[test]
    fn a_finding_relinks_its_own_pin() {
        let (d, v) = vault(
            &[
                ("Keep", "---\naliases:\n  - Old Keep\n---\n"),
                ("Hall", "---\naliases:\n  - Old Hall\n---\n"),
            ],
            &[("world", &world(&["Old Keep", "Old Hall", "Hall"]))],
        );
        let schema = lorewright_core::Schema::default();
        let mut found = Vec::new();
        StalePin.check(&Cx::new(&v, &schema), &mut found);
        assert_eq!(found.len(), 2);
        // Hall is on the map twice, so nothing is offered: which place is right is the user's call.
        let hall = found.iter().find(|f| f.rel == "Hall.md").unwrap();
        assert!(hall.actions.is_empty() && hall.message.contains("take one off"));
        let keep = found.iter().find(|f| f.rel == "Keep.md").unwrap();
        assert_eq!(keep.actions, [RELINK]);

        let mut cx = ActionCx::new(&v, None, v.index_of("Keep.md"), RELINK);
        cx.finding = Some(keep);
        let mut ops = Ops::new(&v, None, "fix");
        lorewright_core::action::run(&relink(), &cx, &mut ops).unwrap();
        ops.plan().commit(Gate::Block, None).unwrap();
        assert_eq!(
            std::fs::read_to_string(d.path().join("maps/world.json")).unwrap(),
            world(&["Keep", "Old Hall", "Hall"])
        );
    }
}
