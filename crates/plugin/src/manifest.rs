//! What a plugin declares, as plain data: the `plugin.toml` in a plugin's package. Lorewright reads
//! it to list a plugin, draw its settings, print its commands' help and draw its buttons, all
//! without starting it.
//!
//! Nobody writes one by hand. Packing a plugin asks it for its manifest, which [`Manifest::of`]
//! reads off the same [`Plugin`] that runs, so the two can't disagree. The host
//! turns the parts back into what a [`Plugin`] gives ([`CommandSpec::command`] and the like), with
//! everything that runs sent on to the sandbox.

use lorewright_core::Schema;
use lorewright_core::check::Level;
use lorewright_core::hook::{Kind as HookKind, OnFailure, Point};
use lorewright_panel::{Dock, Slot, Takes};
use serde::{Deserialize, Serialize};

use crate::{Args, Callout, Command, Effect, Handler, Kind, Needs, Plugin, Setting, SettingKind, clap};

/// The version of the plugin interface this build speaks. It runs plugins built for the same major
/// version and a minor one no newer than its own; while there is a `-` in it, the interface is still
/// changing and only the very same one will do.
pub const API: &str = "2.0.0-alpha.1";

fn yes() -> bool {
    true
}
fn is_true(b: &bool) -> bool {
    *b
}
fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    /// The plugin interface it was built for ([`API`]).
    pub api: String,
    pub about: String,
    pub kind: String,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub on_by_default: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub experimental: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub recipes: String,
    /// It says which lines of a note are hidden from whom.
    #[serde(skip_serializing_if = "is_false")]
    pub hides: bool,
    /// Trait schemas, as `.types` file text.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<String>,
    pub needs: NeedsSpec,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<SettingSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RuleSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<CommandSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<ActionSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub jobs: Vec<Named>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub build_steps: Vec<StepSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exporters: Vec<Named>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub importers: Vec<Named>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub renderers: Vec<Named>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub completions: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub callouts: Vec<CalloutSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<PointSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<HookSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contracts: Vec<ContractSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<PanelEntry>,
}

/// Something with a name and a line on what it does.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub name: String,
    #[serde(default)]
    pub about: String,
}

/// [`Needs`], as the manifest holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NeedsSpec {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub read: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub write: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SettingSpec {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub help: String,
    /// `flag`, `number`, `text`, `choice`, `note` or `colour`.
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    pub default: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleSpec {
    /// The finding kind, as shown in reports.
    pub kind: String,
    pub level: Level,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct CommandSpec {
    pub name: String,
    pub about: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub help: String,
    /// `read`, `write`, `files`, `git` or `computer`.
    pub effect: String,
    /// The flag it needs before it changes anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect_flag: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// Sub-commands that change something else: name, effect, flag (or empty).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<[String; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<ArgsSpec>,
}

/// A command's arguments: enough of its clap definition for Lorewright to check the words and print
/// the help. The plugin reads them again with its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct ArgsSpec {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub long_about: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_help: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_long_help: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub needs_sub: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub needs_words: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<ArgSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subs: Vec<ArgsSpec>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct ArgSpec {
    pub id: String,
    /// Neither `long` nor `short`: it goes by its place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub long: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<char>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub long_help: Option<String>,
    /// `set`, `append`, `flag`, `no-flag` or `count`.
    pub action: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub value_names: Vec<String>,
    /// How many values, least and most (none: no limit).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub least: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub most: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub default: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Named>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delimiter: Option<char>,
    #[serde(skip_serializing_if = "is_false")]
    pub required: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub hyphens: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub rest: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Arguments it can't be given with, by id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_with: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionSpec {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub about: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepSpec {
    pub name: String,
    #[serde(default)]
    pub about: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalloutSpec {
    pub name: String,
    pub label: String,
    pub about: String,
    pub colour: String,
    pub icon: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointSpec {
    pub name: String,
    /// `collect`, `pipeline`, `gate` or `event`.
    pub kind: String,
    pub about: String,
    /// A gate here that breaks counts as a no.
    #[serde(default, skip_serializing_if = "is_false")]
    pub refuse: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookSpec {
    pub point: String,
    /// `pipeline`, `gate` or `event`.
    pub kind: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub refuse: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractSpec {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub about: String,
}

/// A [`lorewright_panel::PanelSpec`], without the panel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PanelEntry {
    pub role: String,
    pub title: String,
    #[serde(default)]
    pub tip: String,
    #[serde(default)]
    pub icon: String,
    pub home: Dock,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub was: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<Takes>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<Slot>,
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

impl Manifest {
    /// What a plugin declares. `version` is its package's own.
    pub fn of(p: &dyn Plugin, version: &str) -> Manifest {
        let info = p.info();
        let order = p.order();
        let needs = p.needs();
        let named = |name: &str, about: &str| Named {
            name: name.into(),
            about: about.into(),
        };
        Manifest {
            id: info.id.into(),
            name: info.name.into(),
            version: version.into(),
            api: API.into(),
            about: info.about.into(),
            kind: info.kind.name().into(),
            on_by_default: info.on_by_default,
            experimental: info.experimental,
            requires: strings(p.requires()),
            after: strings(order.after),
            before: strings(order.before),
            recipes: p.recipes().into(),
            hides: p.hides().is_some(),
            types: strings(&p.types()),
            needs: NeedsSpec {
                read: strings(needs.read),
                write: strings(needs.write),
            },
            settings: p.settings().iter().map(SettingSpec::of).collect(),
            rules: p
                .check_rules()
                .iter()
                .map(|r| RuleSpec {
                    kind: r.kind().into(),
                    level: r.default_level(),
                })
                .collect(),
            commands: p.commands().iter().map(CommandSpec::of).collect(),
            actions: p
                .actions()
                .into_iter()
                .map(|a| ActionSpec {
                    id: a.id.into(),
                    label: a.label,
                    about: a.about.into(),
                })
                .collect(),
            jobs: p.jobs().iter().map(|j| named(j.name, j.about)).collect(),
            build_steps: p
                .build_steps()
                .iter()
                .map(|s| StepSpec {
                    name: s.name.into(),
                    about: s.about.into(),
                    parts: strings(s.parts),
                })
                .collect(),
            exporters: p.exporters().iter().map(|e| named(e.name, e.about)).collect(),
            importers: p.importers().iter().map(|e| named(e.name, e.about)).collect(),
            renderers: p.renderers().iter().map(|e| named(e.lang, e.about)).collect(),
            completions: p.completions().iter().map(|c| c.name.to_string()).collect(),
            callouts: p
                .callouts()
                .iter()
                .map(|c| CalloutSpec {
                    name: c.name.into(),
                    label: c.label.into(),
                    about: c.about.into(),
                    colour: c.colour.into(),
                    icon: c.icon.into(),
                })
                .collect(),
            points: p
                .points()
                .iter()
                .map(|p| PointSpec {
                    name: p.name.into(),
                    kind: p.kind.word().into(),
                    about: p.about.into(),
                    refuse: p.on_failure == OnFailure::Refuse,
                })
                .collect(),
            hooks: p
                .hooks()
                .iter()
                .map(|h| HookSpec {
                    point: h.point.into(),
                    kind: h.run.kind().word().into(),
                    refuse: matches!(h.run, Handler::Gate(_, OnFailure::Refuse)),
                })
                .collect(),
            contracts: p
                .contracts()
                .iter()
                .map(|c| ContractSpec {
                    name: c.name.into(),
                    version: c.version.into(),
                    about: c.about.into(),
                })
                .collect(),
            panels: p
                .panels()
                .into_iter()
                .map(|s| PanelEntry {
                    role: s.role.into(),
                    title: s.title.into(),
                    tip: s.tip.into(),
                    icon: s.icon.into(),
                    home: s.home,
                    keys: s
                        .keys
                        .iter()
                        .map(|(a, b)| (a.to_string(), b.to_string()))
                        .collect(),
                    was: strings(s.was),
                    takes: s.takes,
                    slots: s.slots,
                })
                .collect(),
        }
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("a manifest is plain data")
    }

    /// Read a `plugin.toml`, or say what is wrong with it.
    pub fn read(text: &str) -> Result<Manifest, String> {
        let m: Manifest = toml::from_str(text).map_err(|e| format!("plugin.toml: {e}"))?;
        let problems = m.problems();
        if problems.is_empty() {
            Ok(m)
        } else {
            Err(format!("plugin.toml: {}", problems.join("; ")))
        }
    }

    /// What would stop Lorewright from using it.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let plain = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        };
        if !plain(&self.id) {
            out.push(format!(
                "the id '{}' should be lowercase letters, digits and dashes",
                self.id
            ));
        }
        if self.version.is_empty() {
            out.push("it has no version".into());
        }
        if !runs(API, &self.api) {
            out.push(format!(
                "it was built for version {} of the plugin interface, and this Lorewright has {API}",
                if self.api.is_empty() { "?" } else { &self.api }
            ));
        }
        if Kind::named(&self.kind).is_none() {
            out.push(format!("'{}' isn't a kind of plugin", self.kind));
        }
        for s in &self.settings {
            match s.setting_kind() {
                None => out.push(format!(
                    "the setting '{}' is of no known kind ({})",
                    s.key, s.kind
                )),
                Some(k) => {
                    if let Err(e) = k.check(&s.default)
                        && !(s.default.is_empty() && matches!(k, SettingKind::Colour))
                    {
                        out.push(format!("the setting '{}': its default {e}", s.key));
                    }
                }
            }
        }
        for c in &self.commands {
            let all = std::iter::once((&c.name, &c.effect)).chain(c.effects.iter().map(|[n, e, _]| (n, e)));
            for (name, effect) in all {
                if Effect::named(effect, None).is_none() {
                    out.push(format!("the command '{name}' has an unknown effect ('{effect}')"));
                }
            }
        }
        for h in &self.hooks {
            if !matches!(h.kind.as_str(), "pipeline" | "gate" | "event") {
                out.push(format!(
                    "the hook at '{}' is of no known kind ({})",
                    h.point, h.kind
                ));
            }
        }
        for p in &self.points {
            if point_kind(&p.kind).is_none() {
                out.push(format!("the point '{}' is of no known kind ({})", p.name, p.kind));
            }
        }
        for f in self.needs.read.iter().chain(&self.needs.write) {
            // Hidden folders hold settings and other programs' files: to be read at most.
            let hidden = self.needs.write.contains(f) && f.split('/').any(|p| p.starts_with('.'));
            if hidden || !folder_ok(f) {
                out.push(format!("'{f}' isn't a folder of the vault it may ask for"));
            }
        }
        if let Err(e) = Schema::from_texts(self.types.iter().map(String::as_str)) {
            out.push(e);
        }
        out
    }
}

/// Whether a Lorewright that speaks `mine` runs a plugin built for `theirs`.
fn runs(mine: &str, theirs: &str) -> bool {
    fn parts(v: &str) -> Option<(u32, u32)> {
        let mut p = v.split('.');
        Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?))
    }
    if mine.contains('-') || theirs.contains('-') {
        return mine == theirs;
    }
    match (parts(mine), parts(theirs)) {
        (Some(m), Some(t)) => m.0 == t.0 && t.1 <= m.1,
        _ => false,
    }
}

/// A folder a plugin may ask for: inside the vault, named plainly, and not the git repository.
fn folder_ok(f: &str) -> bool {
    !f.is_empty()
        && !f.contains(['\\', ':'])
        && f.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
        && !f
            .split('/')
            .next()
            .is_some_and(|p| p.eq_ignore_ascii_case(".git") || p.eq_ignore_ascii_case(".obsidian"))
}

pub(crate) fn point_kind(word: &str) -> Option<HookKind> {
    [
        HookKind::Collect,
        HookKind::Pipeline,
        HookKind::Gate,
        HookKind::Event,
    ]
    .into_iter()
    .find(|k| k.word() == word)
}

impl SettingSpec {
    fn of(s: &Setting) -> SettingSpec {
        let (mut min, mut max, mut choices) = (None, None, Vec::new());
        match s.kind {
            SettingKind::Number { min: a, max: b } => (min, max) = (a, b),
            SettingKind::Choice(list) => choices = strings(list),
            _ => {}
        }
        SettingSpec {
            key: s.key.into(),
            label: s.label.into(),
            help: s.help.into(),
            kind: s.kind.word().into(),
            min,
            max,
            choices,
            default: s.default.into(),
        }
    }

    fn setting_kind(&self) -> Option<SettingKind> {
        Some(match self.kind.as_str() {
            "flag" => SettingKind::Flag,
            "number" => SettingKind::Number {
                min: self.min,
                max: self.max,
            },
            "text" => SettingKind::Text,
            "choice" => SettingKind::Choice(leak_list(&self.choices)),
            "note" => SettingKind::Note,
            "colour" => SettingKind::Colour,
            _ => return None,
        })
    }

    /// The setting, leaking its words: for a plugin being loaded.
    pub fn setting(&self) -> Setting {
        Setting {
            key: leak(&self.key),
            label: leak(&self.label),
            help: leak(&self.help),
            kind: self.setting_kind().unwrap_or(SettingKind::Text),
            default: leak(&self.default),
        }
    }
}

/// Text kept for as long as Lorewright runs. Plugins are asked for their names all the time and
/// hold them as `&'static str`; a plugin loaded from a package gets the same this way, once each.
pub fn leak(s: &str) -> &'static str {
    use std::collections::HashSet;
    use std::sync::{LazyLock, Mutex};
    static KEPT: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Default::default);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = kept.get(s) {
        return s;
    }
    let s: &'static str = Box::leak(s.to_string().into_boxed_str());
    kept.insert(s);
    s
}

pub fn leak_list(list: &[String]) -> &'static [&'static str] {
    if list.is_empty() {
        return &[];
    }
    Box::leak(list.iter().map(|s| leak(s)).collect())
}

impl CommandSpec {
    fn of(c: &Command) -> CommandSpec {
        let effect = |e: Effect| (e.name().to_string(), e.flag().map(str::to_string));
        let (name, flag) = effect(c.effect);
        CommandSpec {
            name: c.name.into(),
            about: c.about.into(),
            help: c.help.into(),
            effect: name,
            effect_flag: flag,
            group: c.group.into(),
            effects: c
                .args
                .iter()
                .flat_map(|a| a.effects)
                .map(|(sub, e)| {
                    let (name, flag) = effect(*e);
                    [sub.to_string(), name, flag.unwrap_or_default()]
                })
                .collect(),
            args: c.args.map(|a| ArgsSpec::of(&(a.clap)())),
        }
    }

    /// The command, leaking its words, with `run` for what it does.
    pub fn command(&self, run: crate::CommandRun) -> Command {
        let effect = |name: &str, flag: Option<&str>| Effect::named(name, flag).unwrap_or(Effect::Computer);
        let args = self.args.clone().map(|spec| {
            let effects: Vec<(&'static str, Effect)> = self
                .effects
                .iter()
                .map(|[sub, e, flag]| {
                    (
                        leak(sub),
                        effect(e, Some(flag).filter(|f| !f.is_empty()).map(|f| f.as_str())),
                    )
                })
                .collect();
            Args {
                clap: Box::leak(Box::new(move || spec.clap())),
                effects: Box::leak(effects.into_boxed_slice()),
            }
        });
        Command {
            name: leak(&self.name),
            about: leak(&self.about),
            help: leak(&self.help),
            effect: effect(&self.effect, self.effect_flag.as_deref()),
            group: leak(&self.group),
            args,
            run,
        }
    }
}

impl ArgsSpec {
    pub fn of(c: &clap::Command) -> ArgsSpec {
        let text = |s: Option<&clap::builder::StyledStr>| s.map(|s| s.to_string());
        ArgsSpec {
            name: c.get_name().into(),
            about: text(c.get_about()),
            long_about: text(c.get_long_about()),
            after_help: text(c.get_after_help()),
            after_long_help: text(c.get_after_long_help()),
            needs_sub: c.is_subcommand_required_set(),
            needs_words: c.is_arg_required_else_help_set(),
            args: c.get_arguments().map(|a| ArgSpec::of(a, c)).collect(),
            subs: c.get_subcommands().map(ArgsSpec::of).collect(),
        }
    }

    /// The clap definition again.
    pub fn clap(&self) -> clap::Command {
        let mut c = clap::Command::new(leak(&self.name))
            .subcommand_required(self.needs_sub)
            .arg_required_else_help(self.needs_words)
            .args(self.args.iter().map(ArgSpec::clap))
            .subcommands(self.subs.iter().map(ArgsSpec::clap));
        if let Some(t) = &self.about {
            c = c.about(t.clone());
        }
        if let Some(t) = &self.long_about {
            c = c.long_about(t.clone());
        }
        if let Some(t) = &self.after_help {
            c = c.after_help(t.clone());
        }
        if let Some(t) = &self.after_long_help {
            c = c.after_long_help(t.clone());
        }
        c
    }
}

impl ArgSpec {
    fn of(a: &clap::Arg, c: &clap::Command) -> ArgSpec {
        use clap::ArgAction::*;
        let takes = a.get_action().takes_values();
        let num = a.get_num_args();
        ArgSpec {
            id: a.get_id().to_string(),
            long: a.get_long().map(str::to_string),
            short: a.get_short(),
            help: a.get_help().map(|s| s.to_string()),
            long_help: a.get_long_help().map(|s| s.to_string()),
            action: match a.get_action() {
                Append => "append",
                SetTrue => "flag",
                SetFalse => "no-flag",
                Count => "count",
                _ => "set",
            }
            .into(),
            value_names: a
                .get_value_names()
                .unwrap_or_default()
                .iter()
                .map(|n| n.to_string())
                .collect(),
            least: num.map(|n| n.min_values()),
            most: num.map(|n| n.max_values()).filter(|n| *n != usize::MAX),
            default: if takes {
                a.get_default_values()
                    .iter()
                    .map(|v| v.to_string_lossy().into_owned())
                    .collect()
            } else {
                Vec::new()
            },
            choices: if takes {
                a.get_possible_values()
                    .iter()
                    .filter(|v| !v.is_hide_set())
                    .map(|v| Named {
                        name: v.get_name().into(),
                        about: v.get_help().map(|h| h.to_string()).unwrap_or_default(),
                    })
                    .collect()
            } else {
                Vec::new()
            },
            delimiter: a.get_value_delimiter(),
            required: a.is_required_set(),
            hyphens: a.is_allow_hyphen_values_set() || a.is_allow_negative_numbers_set(),
            rest: a.is_trailing_var_arg_set(),
            hidden: a.is_hide_set(),
            not_with: c
                .get_arg_conflicts_with(a)
                .iter()
                .map(|o| o.get_id().to_string())
                .collect(),
        }
    }

    fn clap(&self) -> clap::Arg {
        use clap::ArgAction::*;
        let mut a = clap::Arg::new(leak(&self.id))
            .action(match self.action.as_str() {
                "append" => Append,
                "flag" => SetTrue,
                "no-flag" => SetFalse,
                "count" => Count,
                _ => Set,
            })
            .required(self.required)
            .allow_hyphen_values(self.hyphens)
            .trailing_var_arg(self.rest)
            .hide(self.hidden);
        if let Some(l) = &self.long {
            a = a.long(leak(l));
        }
        if let Some(s) = self.short {
            a = a.short(s);
        }
        if let Some(t) = &self.help {
            a = a.help(t.clone());
        }
        if let Some(t) = &self.long_help {
            a = a.long_help(t.clone());
        }
        if !self.value_names.is_empty() {
            a = a.value_names(leak_list(&self.value_names));
        }
        match (self.least, self.most) {
            (Some(l), Some(m)) => a = a.num_args(l..=m),
            (Some(l), None) => a = a.num_args(l..),
            _ => {}
        }
        if !self.default.is_empty() {
            a = a.default_values(leak_list(&self.default));
        }
        if !self.choices.is_empty() {
            let list = self.choices.iter().map(|c| {
                let v = clap::builder::PossibleValue::new(leak(&c.name));
                if c.about.is_empty() {
                    v
                } else {
                    v.help(leak(&c.about))
                }
            });
            a = a.value_parser(clap::builder::PossibleValuesParser::new(list));
        }
        if let Some(d) = self.delimiter {
            a = a.value_delimiter(d);
        }
        if !self.not_with.is_empty() {
            a = a.conflicts_with_all(leak_list(&self.not_with));
        }
        a
    }
}

impl CalloutSpec {
    pub fn callout(&self) -> Callout {
        Callout {
            name: leak(&self.name),
            label: leak(&self.label),
            about: leak(&self.about),
            colour: leak(&self.colour),
            icon: leak(&self.icon),
        }
    }
}

impl PointSpec {
    pub fn point(&self) -> Point {
        Point {
            on_failure: if self.refuse {
                OnFailure::Refuse
            } else {
                OnFailure::Allow
            },
            ..Point::new(
                leak(&self.name),
                point_kind(&self.kind).unwrap_or(HookKind::Event),
                leak(&self.about),
            )
        }
    }
}

impl NeedsSpec {
    pub fn needs(&self) -> Needs {
        Needs {
            read: leak_list(&self.read),
            write: leak_list(&self.write),
        }
    }
}
