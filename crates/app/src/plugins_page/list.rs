//! What the Plugins page lists: the plugins this vault can use and the catalogue's, each told the
//! same way, whether it is built in, a package, or not installed yet.

use lorewright_plugin::manifest::{CommandSpec, Manifest};
use lorewright_plugin_host::catalogue::{Entry, Index};
use lorewright_plugin_ui::Kind;

/// What a plugin is for, as the page sorts them: its [`Kind`], with exporters apart from the
/// other tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Views,
    Rules,
    Worlds,
    Tools,
    Exporters,
}

impl Group {
    pub const ALL: [Group; 5] = [
        Group::Views,
        Group::Rules,
        Group::Worlds,
        Group::Tools,
        Group::Exporters,
    ];

    fn of(kind: Option<&str>, exports: bool) -> Group {
        match kind.and_then(Kind::named) {
            Some(Kind::View) => Group::Views,
            Some(Kind::Rules) => Group::Rules,
            Some(Kind::World) => Group::Worlds,
            _ if exports => Group::Exporters,
            _ => Group::Tools,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Group::Views => "Views",
            Group::Rules => "Rules",
            Group::Worlds => "World packs",
            Group::Tools => "Tools",
            Group::Exporters => "Exporters",
        }
    }

    /// Its picture, by its name in the icon set.
    pub fn icon(self) -> &'static str {
        match self {
            Group::Views => "panels-top-left",
            Group::Rules => "list-checks",
            Group::Worlds => "globe",
            Group::Tools => "wrench",
            Group::Exporters => "upload",
        }
    }

    /// Its colour on dark themes, and on light ones.
    pub fn colours(self) -> (&'static str, &'static str) {
        match self {
            Group::Views => ("#5AA6E8", "#1F5F99"),
            Group::Rules => ("#E6B24A", "#7B540A"),
            Group::Worlds => ("#7CC7A0", "#24694A"),
            Group::Tools => ("#C98AE0", "#7A3A94"),
            Group::Exporters => ("#E8702A", "#9A4217"),
        }
    }
}

/// Where a plugin is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Lorewright's own.
    Own,
    /// Installed by the user.
    Installed,
    /// In the catalogue only.
    Catalogue,
}

/// One plugin, as the page shows it.
#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub about: String,
    pub group: Group,
    pub place: Place,
    /// Who made it, when that is known.
    pub by: String,
    /// Its own version; none for what is part of Lorewright.
    pub version: Option<String>,
    pub experimental: bool,
    /// How much it brings, in a few words: "2 panels", "1 command".
    pub brings: Vec<String>,
    /// What it brings by name, a line for each sort.
    pub adds: Vec<String>,
    /// What it may do.
    pub asks: Vec<String>,
    pub repository: String,
    /// Its place in the catalogue, if it has one.
    pub entry: Option<Entry>,
}

const NOTES: &str = "Read and change this vault's notes (Undo takes a change back)";

impl Item {
    pub fn of(m: &Manifest, place: Place) -> Item {
        Item {
            id: m.id.clone(),
            name: m.name.clone(),
            about: told(&m.about),
            group: Group::of(Some(&m.kind), !m.exporters.is_empty()),
            place,
            by: if place == Place::Own { "Lorewright" } else { "" }.into(),
            version: (place != Place::Own).then(|| m.version.clone()),
            experimental: m.experimental,
            brings: Entry::of(m).provides,
            adds: adds(m),
            asks: asks(m),
            repository: String::new(),
            entry: None,
        }
    }

    /// One that isn't installed.
    fn offered(e: &Entry) -> Item {
        let exports = e.provides.iter().any(|p| p.contains("export format"));
        Item {
            id: e.id.clone(),
            name: e.name.clone(),
            about: told(&e.description),
            group: Group::of(e.kind.as_deref(), exports),
            place: Place::Catalogue,
            by: e.authors.join(", "),
            version: Some(e.version.clone()),
            experimental: false,
            brings: e.provides.clone(),
            adds: e.provides.clone(),
            asks: std::iter::once(NOTES.to_string())
                .chain(e.capabilities.iter().map(|c| asked(c)))
                .collect(),
            repository: e.repository.clone(),
            entry: Some(e.clone()),
        }
    }

    pub fn matches(&self, group: Option<Group>, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        let words = [&self.id, &self.name, &self.about, &self.by];
        group.is_none_or(|g| g == self.group)
            && (query.is_empty() || words.iter().any(|w| w.to_lowercase().contains(&query)))
    }

    /// "Lorewright · built in", "Ana Reyes · v1.2.0".
    pub fn byline(&self) -> String {
        let version = self.version.as_ref().map(|v| format!("v{v}"));
        let place = match self.place {
            Place::Own => Some("built in".to_string()),
            _ => version,
        };
        let by = Some(self.by.clone()).filter(|b| !b.is_empty());
        by.into_iter().chain(place).collect::<Vec<_>>().join(" · ")
    }
}

/// `here`, with what the catalogue knows of them, and after them the ones only it has.
pub fn with_catalogue(mut here: Vec<Item>, index: Option<&Index>) -> Vec<Item> {
    let mut entries: Vec<&Entry> = index.map_or_else(Vec::new, |i| i.packages.iter().collect());
    entries.sort_by_key(|e| e.name.to_lowercase());
    for e in entries {
        match here.iter_mut().find(|i| i.id == e.id) {
            // The name of one of Lorewright's own: it can't be installed.
            Some(i) if i.place == Place::Own => {}
            Some(i) => {
                i.by = e.authors.join(", ");
                i.repository = e.repository.clone();
                i.entry = Some(e.clone());
            }
            None => here.push(Item::offered(e)),
        }
    }
    here
}

/// A plugin's line about itself as plain words: the page doesn't draw Markdown.
fn told(about: &str) -> String {
    let plain = about.replace('`', "");
    let mut letters = plain.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => plain,
    }
}

/// What `new` asks for that the version installed, `old`, didn't.
pub fn asks_more(old: Option<&Manifest>, new: &Entry) -> Vec<String> {
    let had = old.map(|m| Entry::of(m).capabilities).unwrap_or_default();
    let more = new.capabilities.iter().filter(|c| !had.contains(c));
    more.map(|c| asked(c)).collect()
}

/// A capability from the catalogue ("writes files in maps"), after "asks to".
fn asked(capability: &str) -> String {
    for (is, to) in [("writes ", "Write "), ("reads ", "Read "), ("uses ", "Use ")] {
        if let Some(rest) = capability.strip_prefix(is) {
            return format!("{to}{rest}");
        }
    }
    capability.to_string()
}

fn asks(m: &Manifest) -> Vec<String> {
    let mut out = vec![NOTES.to_string()];
    out.extend(Entry::of(m).capabilities.iter().map(|c| asked(c)));
    for (effect, line) in [
        ("files", "Write files outside the notes, with its commands"),
        ("git", "Use the vault's git repository"),
        ("computer", "Change what is installed on this computer"),
    ] {
        let has = |c: &CommandSpec| c.effect == effect || c.effects.iter().any(|[_, e, _]| e == effect);
        if m.commands.iter().any(has) {
            out.push(line.into());
            out.dedup();
        }
    }
    out
}

fn adds(m: &Manifest) -> Vec<String> {
    // A type's file is TOML with its name near the top.
    let type_name = |text: &String| {
        let line = text.lines().find_map(|l| l.strip_prefix("name"))?;
        Some(
            line.trim_start()
                .strip_prefix('=')?
                .trim()
                .trim_matches('"')
                .to_string(),
        )
    };
    let sorts: [(&str, &str, Vec<String>); 10] = [
        (
            "Panel",
            "Panels",
            m.panels.iter().map(|p| p.title.clone()).collect(),
        ),
        (
            "Command",
            "Commands",
            m.commands.iter().map(|c| c.name.clone()).collect(),
        ),
        (
            "Check",
            "Checks",
            m.rules.iter().map(|r| r.kind.clone()).collect(),
        ),
        (
            "Action",
            "Actions",
            m.actions.iter().map(|a| a.label.clone()).collect(),
        ),
        (
            "Build step",
            "Build steps",
            m.build_steps.iter().map(|s| s.name.clone()).collect(),
        ),
        (
            "Exports to",
            "Exports to",
            m.exporters.iter().map(|e| e.name.clone()).collect(),
        ),
        (
            "Imports from",
            "Imports from",
            m.importers.iter().map(|i| i.name.clone()).collect(),
        ),
        ("Type", "Types", m.types.iter().filter_map(type_name).collect()),
        (
            "Callout",
            "Callouts",
            m.callouts.iter().map(|c| c.label.clone()).collect(),
        ),
        (
            "Setting",
            "Settings",
            m.settings.iter().map(|s| s.label.clone()).collect(),
        ),
    ];
    let mut out: Vec<String> = sorts
        .into_iter()
        .filter(|(.., names)| !names.is_empty())
        .map(|(one, many, names)| format!("{}: {}", if names.len() == 1 { one } else { many }, some(&names)))
        .collect();
    out.extend(
        m.renderers
            .iter()
            .map(|r| format!("Draws {} code blocks", r.name)),
    );
    if !m.completions.is_empty() {
        out.push("Suggestions while you type".into());
    }
    if m.hides {
        out.push("Keeps some lines from readers".into());
    }
    out
}

/// The names in a line, the first few if there are many.
fn some(names: &[String]) -> String {
    const MOST: usize = 8;
    match names.len() {
        n if n > MOST + 1 => format!("{} and {} more", names[..MOST].join(", "), n - MOST),
        _ => names.join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, capabilities: &[&str]) -> Entry {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": id, "version": "1.1.0", "description": "Days between places",
            "authors": ["Ana"], "kind": "tool", "provides": ["1 export format"],
            "capabilities": capabilities, "archive": "", "sha256": "",
        }))
        .unwrap()
    }

    fn manifest(id: &str, write: &[&str]) -> Manifest {
        let mut m = Manifest {
            id: id.into(),
            name: id.into(),
            version: "1.0.0".into(),
            kind: "view".into(),
            ..Default::default()
        };
        m.needs.write = write.iter().map(|w| w.to_string()).collect();
        m
    }

    #[test]
    fn the_catalogue_adds_to_what_is_here() {
        let here = vec![
            Item::of(&manifest("map", &[]), Place::Own),
            Item::of(&manifest("mine", &[]), Place::Installed),
        ];
        let index = Index {
            packages: vec![entry("travel", &[]), entry("mine", &[]), entry("map", &[])],
            ..Default::default()
        };
        let all = with_catalogue(here, Some(&index));
        let told: Vec<_> = all.iter().map(|i| (i.id.as_str(), i.byline())).collect();
        assert_eq!(
            told,
            [
                ("map", "Lorewright · built in".to_string()),
                ("mine", "Ana · v1.0.0".into()),
                ("travel", "Ana · v1.1.0".into()),
            ]
        );
        // One of Lorewright's own never takes an entry that has its name.
        assert!(all[0].entry.is_none() && all[1].entry.is_some());
        assert_eq!(all[2].group, Group::Exporters);
    }

    #[test]
    fn found_by_kind_and_words() {
        let i = Item::offered(&entry("travel", &[]));
        assert!(i.matches(None, "") && i.matches(Some(Group::Exporters), " DAYS "));
        assert!(!i.matches(Some(Group::Views), "") && !i.matches(None, "dragon"));
    }

    #[test]
    fn a_line_about_itself_is_plain_words() {
        assert_eq!(told("`lorewright site`: a website"), "Lorewright site: a website");
        assert_eq!(told(""), "");
    }

    #[test]
    fn an_update_says_what_more_it_asks_for() {
        let new = entry("mine", &["writes files in maps"]);
        assert_eq!(
            asks_more(Some(&manifest("mine", &[])), &new),
            ["Write files in maps"]
        );
        assert!(asks_more(Some(&manifest("mine", &["maps"])), &new).is_empty());
    }

    /// Every built-in plugin can be told: something it adds, and a picture that is in the icon set.
    #[test]
    fn built_in_plugins_say_what_they_add() {
        for p in lorewright_registry::built_in() {
            let i = Item::of(&Manifest::of(p, ""), Place::Own);
            assert!(!i.name.is_empty() && !i.about.is_empty(), "{}", i.id);
            assert!(
                i.adds.iter().all(|a| !a.ends_with(": ")),
                "{}: {:?}",
                i.id,
                i.adds
            );
        }
    }
}
