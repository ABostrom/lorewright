//! Extension panels: one panel in the app that shows every panel the switched-on extensions
//! declare (`[panels.<id>]` in `extension.toml`), one tab each.
//!
//! An extension answers `run-panel` with a flat list of lines (headings, text, note links,
//! fields, action buttons); this plugin draws them and asks again when the open note or the
//! vault changes. The same lines are printed by `lorewright panel`, so an agent or a test sees
//! exactly what the panel shows. Experimental, off by default.

use std::path::Path;

use lorewright_core::{Schema, Vault};
use lorewright_extension_host::{ExtensionPlugin, UiKind, UiNode};
use lorewright_plugin::{Command, CommandCx, Effect, Info, Kind, Plugin, Settings};

#[cfg(feature = "ui")]
pub mod view;

pub struct ExtPanels;

pub static EXT_PANELS: ExtPanels = ExtPanels;

impl Plugin for ExtPanels {
    fn info(&self) -> Info {
        Info {
            id: "ext-panels",
            name: "Extension panels",
            about: "Shows the panels that installed extensions bring, one tab each, for the open note",
            kind: Kind::View,
            on_by_default: false,
            experimental: true,
        }
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command {
            name: "panel",
            about: "[<panel>] [--note <note>]: an extension's panel as text, or the list of panels",
            help: concat!(
                "Arguments:\n",
                "  <panel>            the panel's id, or extension:panel when two share an id\n",
                "Options:\n",
                "  --note <note>      the note it is drawn for (the panel's open note)\n",
                "With no panel, lists every panel the switched-on extensions declare. With one, prints its lines as the app draws them: headings, text, `[[note]]` links, field: value, and [action] buttons.\n",
                "Examples:\n",
                "  lorewright panel\n",
                "  lorewright panel roster --note Millford\n",
                "  lorewright panel roster --json"
            ),
            effect: Effect::Reads,
            group: "",
            args: None,
            run: &run_panel_command,
        }]
    }
}

/// One panel an extension declares.
#[derive(Clone)]
pub struct PanelRef {
    pub ext: &'static ExtensionPlugin,
    pub id: String,
    pub title: String,
}

impl PanelRef {
    /// `extension:panel`, unique across extensions.
    pub fn key(&self) -> String {
        format!("{}:{}", self.ext.ext.manifest.id, self.id)
    }

    /// Ask the extension for the panel's lines, for note `note` (an index into the vault).
    pub fn lines(
        &self,
        vault: &Vault,
        schema: Option<&Schema>,
        note: Option<usize>,
    ) -> Result<Vec<UiNode>, String> {
        let name = note.and_then(|i| vault.notes.get(i)).map(|n| n.stem.clone());
        self.ext.ext.run_panel(&self.id, name.as_deref(), vault, schema)
    }
}

/// The panels of the extensions switched on in the vault at `root`, in load order.
pub fn panels(root: &Path) -> Vec<PanelRef> {
    let settings = Settings::load(root).unwrap_or_default();
    lorewright_extension_host::panels()
        .into_iter()
        .filter(|(p, _, _)| settings.is_on(&p.info()))
        .map(|(ext, id, title)| PanelRef { ext, id, title })
        .collect()
}

/// The note a `note` line points at: its target, or its text when the target is empty.
pub fn note_target(n: &UiNode) -> &str {
    if n.target.is_empty() { &n.text } else { &n.target }
}

/// One line as plain text, indented two spaces per depth.
pub fn line_text(n: &UiNode) -> String {
    let pad = "  ".repeat(n.depth as usize);
    let body = match n.kind {
        UiKind::Heading => format!("## {}", n.text),
        UiKind::Text => n.text.clone(),
        UiKind::Muted => format!("({})", n.text),
        UiKind::Note => {
            let t = note_target(n);
            if t == n.text {
                format!("[[{t}]]")
            } else {
                format!("[[{t}|{}]]", n.text)
            }
        }
        UiKind::Action => format!("[{}] -> {}", n.text, n.target),
        UiKind::Field => format!("{}: {}", n.text, n.target),
        UiKind::Divider => "---".into(),
    };
    format!("{pad}{body}")
}

fn kind_word(k: UiKind) -> &'static str {
    match k {
        UiKind::Heading => "heading",
        UiKind::Text => "text",
        UiKind::Muted => "muted",
        UiKind::Note => "note",
        UiKind::Action => "action",
        UiKind::Field => "field",
        UiKind::Divider => "divider",
    }
}

fn run_panel_command(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let mut note = None;
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--note" {
            note = Some(it.next().ok_or("--note wants a note")?.clone());
        } else if let Some(v) = a.strip_prefix("--note=") {
            note = Some(v.to_string());
        } else {
            rest.push(a.clone());
        }
    }
    let list = panels(cx.root);
    let Some(want) = rest.first() else {
        if cx.json {
            let v: Vec<_> = list
                .iter()
                .map(|p| serde_json::json!({"key": p.key(), "id": p.id, "title": p.title, "extension": p.ext.ext.manifest.id}))
                .collect();
            return serde_json::to_string(&v).map_err(|e| e.to_string());
        }
        if list.is_empty() {
            return Ok("No switched-on extension declares a panel.".into());
        }
        return Ok(list
            .iter()
            .map(|p| format!("{}  {}\n", p.key(), p.title))
            .collect());
    };
    if rest.len() > 1 {
        return Err("panel wants one panel".into());
    }
    let found: Vec<_> = list
        .iter()
        .filter(|p| p.id == *want || p.key() == *want)
        .collect();
    let p = match found.as_slice() {
        [p] => *p,
        [] => return Err(format!("no panel '{want}' (see `lorewright panel`)")),
        _ => {
            return Err(format!(
                "two extensions have a panel '{want}': name it extension:panel"
            ));
        }
    };
    let i = match &note {
        None => None,
        Some(name) => match cx.vault.resolve(name) {
            Some(lorewright_core::vault::Target::Note(i)) => Some(i),
            _ => return Err(format!("no note '{name}'")),
        },
    };
    let lines = p.lines(cx.vault, cx.schema, i)?;
    if cx.json {
        let v: Vec<_> = lines
            .iter()
            .map(|n| serde_json::json!({"kind": kind_word(n.kind), "text": n.text, "target": n.target, "depth": n.depth}))
            .collect();
        return serde_json::to_string(&v).map_err(|e| e.to_string());
    }
    Ok(lines.iter().map(|n| line_text(n) + "\n").collect())
}

#[cfg(feature = "ui")]
impl lorewright_plugin_ui::UiPlugin for ExtPanels {
    fn views(&self) -> Vec<lorewright_plugin_ui::ViewSpec> {
        vec![lorewright_plugin_ui::ViewSpec {
            // Saved layouts find the panel by this name: never change it.
            panel: "ExtensionPanels",
            label: "Extensions",
            tooltip: "Panels that installed extensions bring",
            home: lorewright_plugin_ui::DockPlacement::Right,
            slots: &[],
            takes: None,
            make: view::make,
        }]
    }
}
