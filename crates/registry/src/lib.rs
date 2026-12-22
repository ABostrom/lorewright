//! Every plugin built into Lorewright, listed once. The CLI and the app both take their plugins
//! from here, so a plugin added to [`list`] is a command, a check, a build step and (with the
//! `ui` feature) a panel everywhere at once.

/// What packaged plugins have printed since this was last asked, for whoever is writing one.
pub use lorewright_plugin_host::take_log;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use lorewright_plugin::{Plugin, Plugins, Settings};

/// What a plugin with panels is listed as. Without the `ui` feature its panels aren't built, so it
/// is a plugin like the rest.
#[cfg(feature = "ui")]
type WithPanels = dyn lorewright_plugin_ui::UiPlugin;
#[cfg(not(feature = "ui"))]
type WithPanels = dyn Plugin;

/// One line of the list: a plugin, and whether it has panels.
enum Entry {
    Plain(&'static dyn Plugin),
    Panels(&'static WithPanels),
    /// Lorewright's own work rather than a plugin's, listed here so that it has a switch and its
    /// commands: no package runs in its place.
    Native(&'static dyn Plugin),
}

impl Entry {
    fn plugin(&self) -> &'static dyn Plugin {
        match *self {
            Entry::Plain(p) | Entry::Native(p) => p,
            Entry::Panels(p) => p as &'static dyn Plugin,
        }
    }
}

/// The one list of built-in plugins. Its order is the order everything runs and is shown in: checks,
/// build steps, commands, and the panels' buttons. (A plugin's own `order` and `requires` can still
/// move it, see [`lorewright_plugin::ordered`]; the buttons keep this order.)
fn list() -> Vec<Entry> {
    use Entry::{Native, Panels, Plain};
    vec![
        // The structural checks first, so their findings head the report.
        Plain(&lorewright_vault_rules::VAULT_RULES),
        // The core panels: plugins like the rest, so a vault can switch any of them off. Before the
        // other panels, as the ☰ menu's Panels list keeps them at its head, after the note.
        Panels(&lorewright_outliner::OUTLINER),
        Panels(&lorewright_details::DETAILS),
        Panels(&lorewright_browser::BROWSER),
        // Before the other build steps, so its map steps run first in `lorewright build`.
        Panels(&lorewright_map::MAP),
        Plain(&lorewright_lore_rules::LORE_RULES),
        Plain(&lorewright_gm_notes::GM_NOTES),
        Panels(&lorewright_graph::GRAPH),
        Plain(&lorewright_ties::TIES),
        Panels(&lorewright_lineage::LINEAGE),
        Plain(&lorewright_roles::ROLES),
        Panels(&lorewright_knowledge::KNOWLEDGE),
        Plain(&lorewright_knowledge::CLAIM_TOOLS),
        Panels(&lorewright_generate::GENERATE),
        Panels(&lorewright_timeline::TIMELINE),
        Panels(&lorewright_handout::HANDOUT),
        Panels(&lorewright_calendar::CALENDAR),
        Plain(&lorewright_sync_plugin::SYNC),
        Panels(&lorewright_publish::PUBLISH),
        Panels(&lorewright_publish::HISTORY),
        Native(&lorewright_exchange::EXCHANGE),
        Plain(&lorewright_export::EXPORT),
        Plain(&lorewright_import::IMPORT),
        Plain(&lorewright_site_plugin::SITE),
        Plain(&lorewright_rpg_pack::RPG_PACK),
        // Experimental, off by default.
        Plain(&lorewright_stamp::STAMP),
        Plain(&lorewright_writing_aids::WRITING_AIDS),
        Panels(&lorewright_ext_panels::EXT_PANELS),
        Plain(&lorewright_widget_gallery::WIDGET_GALLERY),
    ]
}

/// The built-in plugins, in the list's order.
pub fn built_in() -> Vec<&'static dyn Plugin> {
    list().iter().map(Entry::plugin).collect()
}

/// Where Lorewright's own plugins are as packages: `$LOREWRIGHT_PACKAGES`, or `packages` beside the
/// program.
fn packages_dir() -> Option<std::path::PathBuf> {
    if let Some(dir) = std::env::var_os("LOREWRIGHT_PACKAGES") {
        return (!dir.is_empty()).then(|| dir.into());
    }
    let dir = std::env::current_exe().ok()?.with_file_name("packages");
    dir.is_dir().then_some(dir)
}

/// Lorewright's own plugins that are packages, by id; the same ones for as long as it runs.
fn packages() -> &'static BTreeMap<&'static str, &'static dyn Plugin> {
    static ALL: OnceLock<BTreeMap<&'static str, &'static dyn Plugin>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out = BTreeMap::new();
        for e in packages_dir()
            .and_then(|d| std::fs::read_dir(d).ok())
            .into_iter()
            .flatten()
            .flatten()
        {
            if !e.path().join("plugin.toml").is_file() {
                continue;
            }
            match lorewright_plugin_host::Package::load(&e.path(), true) {
                Ok(p) => {
                    out.insert(p.info().id, p as &'static dyn Plugin);
                }
                Err(why) => eprintln!("package not loaded: {why}"),
            }
        }
        out
    })
}

/// Lorewright's own plugins as they run: the package of each that has one, or else the one built in.
pub fn bundled() -> Vec<&'static dyn Plugin> {
    let packages = packages();
    list()
        .iter()
        .map(|e| match e {
            Entry::Native(p) => *p,
            e => {
                let p = e.plugin();
                packages.get(p.info().id).copied().unwrap_or(p)
            }
        })
        .collect()
}

/// Every plugin: Lorewright's own, then each extension installed on this computer.
pub fn all() -> Plugins {
    let mut list = bundled();
    for e in lorewright_extension_host::all() {
        let id = e.info().id;
        // A built-in plugin's id is taken: such an extension is left out, never run in its name.
        if list.iter().any(|p| p.info().id == id) {
            eprintln!("extension not loaded: '{id}' is a built-in plugin's name");
            continue;
        }
        list.push(e);
    }
    Plugins::new(list)
}

/// Install what the vault's switched-on plugins add ([`Plugins::install`]), and record the
/// built-in plugins it leaves off with what they would hide, so public output can refuse to go
/// out without them ([`lorewright_core::visibility::unkept`]). Returns the settings files that
/// wouldn't read.
pub fn install(all: &Plugins, settings: &Settings, root: Option<&std::path::Path>) -> Vec<String> {
    let trouble = all.install(settings, root);
    keep_watch(all, settings);
    trouble
}

/// Lorewright's own plugins that keep secrets, known even when their packages are missing.
const KEEPERS: &[&str] = &["gm-notes", "knowledge"];

/// Record who would keep secrets and isn't running: Lorewright's own plugins that are off in
/// `settings`, with their hiders, and any keeper that is off or not installed. An extension that is
/// off is never run, so one of those counts as hiding everything it might.
pub fn keep_watch(all: &Plugins, settings: &Settings) {
    use lorewright_core::visibility::{Idle, set_idle};
    let mine = bundled();
    let off = |id: &str| !all.runs(settings, id);
    let mut idle: Vec<Idle> = mine
        .iter()
        .filter(|p| off(p.info().id))
        .filter_map(|p| {
            let info = p.info();
            Some(Idle {
                id: info.id,
                name: info.name,
                hider: std::sync::Arc::new(OffHider(p.hides()?)),
            })
        })
        .collect();
    let known = |id: &str| mine.iter().any(|p| p.info().id == id);
    let keepers = KEEPERS
        .iter()
        .copied()
        .chain(settings.keepers.iter().map(String::as_str));
    for id in keepers {
        if off(id) && !known(id) && !idle.iter().any(|p| p.id == id) {
            // Leaked once for each such name: they are few, and kept in the vault's settings.
            let id = lorewright_plugin::manifest::leak(id);
            idle.push(Idle {
                id,
                name: all.get(id).map_or(id, |p| p.info().name),
                hider: std::sync::Arc::new(AllHider),
            });
        }
    }
    set_idle(idle);
}

/// Stands for a keeper that can't be asked.
struct AllHider;

impl lorewright_core::visibility::Hider for AllHider {
    fn hidden(&self, body: &str) -> Vec<lorewright_core::visibility::Hidden> {
        if body.trim().is_empty() {
            return Vec::new();
        }
        vec![lorewright_core::visibility::Hidden {
            lines: 0..body.split('\n').count(),
            from: lorewright_core::visibility::Trust::Shared,
        }]
    }
}

/// A switched-off plugin's [`Plugin::hides`], asked only to see what would go out. If it crashes, it
/// is taken to hide the whole note, so the output is stopped rather than let through.
struct OffHider(lorewright_plugin::Hides);

impl lorewright_core::visibility::Hider for OffHider {
    fn hidden(&self, body: &str) -> Vec<lorewright_core::visibility::Hidden> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (self.0)(body))).unwrap_or_else(|_| {
            vec![lorewright_core::visibility::Hidden {
                lines: 0..body.split('\n').count(),
                from: lorewright_core::visibility::Trust::Full,
            }]
        })
    }
}

/// The plugins with panels, in the order their buttons appear.
#[cfg(feature = "ui")]
pub fn with_views() -> Vec<&'static dyn lorewright_plugin_ui::UiPlugin> {
    list()
        .into_iter()
        .filter_map(|e| match e {
            Entry::Plain(_) | Entry::Native(_) => None,
            Entry::Panels(p) => Some(p),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switched_off_built_ins_are_watched_for_the_secrets_they_keep() {
        let all = Plugins::new(built_in());
        let mut settings = Settings::default();
        keep_watch(&all, &settings);
        let idle = lorewright_core::visibility::idle();
        assert!(!idle.iter().any(|p| p.id == "gm-notes" || p.id == "knowledge"));
        settings.plugins.insert("gm-notes".into(), false);
        keep_watch(&all, &settings);
        let idle = lorewright_core::visibility::idle();
        let gm = idle
            .iter()
            .find(|p| p.id == "gm-notes")
            .expect("gm-notes is watched while off");
        let body = "Open.\n> [!note] Behind the screen\n> The GM's.";
        assert!(!gm.hider.hidden(body).is_empty());
        lorewright_core::visibility::set_idle(Vec::new());
    }
    use lorewright_plugin::Kind;

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = built_in().iter().map(|p| p.info().id).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }

    #[test]
    fn view_plugins_are_listed_with_their_panels() {
        for e in list() {
            if let Entry::Plain(p) | Entry::Native(p) = e {
                let info = p.info();
                assert!(
                    info.kind != Kind::View,
                    "{} is a view, so list it as Panels",
                    info.id
                );
            }
        }
    }

    #[cfg(feature = "ui")]
    #[test]
    fn every_panel_plugin_has_a_view() {
        for p in with_views() {
            assert!(
                !p.views().is_empty(),
                "{} is listed as Panels but has none",
                p.info().id
            );
        }
    }

    /// A view that takes queries is offered while its plugin is on, and only then.
    #[cfg(feature = "ui")]
    #[test]
    fn views_that_take_queries_follow_their_plugins() {
        use lorewright_plugin_ui::takers;
        let views = with_views();
        let labels = |off: &str| -> Vec<String> {
            takers(&views, |id| id != off)
                .iter()
                .map(|t| t.label(0))
                .collect()
        };
        let mut all = labels("");
        all.sort();
        assert_eq!(all, ["Show in browser", "Show in graph", "Show on timeline"]);
        assert!(!labels("timeline").contains(&"Show on timeline".to_string()));
        let timeline = takers(&views, |id| id == "timeline")[0];
        assert_eq!(timeline.label(3), "Show 3 on timeline");
    }

    /// Only this crate links the plugins. Every other crate (another plugin's, the website's, the
    /// core's) reads what a plugin offers through its service, declared in a contract crate beside
    /// the plugin (`lorewright-map-api`), or shares a model crate (`lorewright-calendar-model`), so
    /// any plugin can go without another failing to build. Dev-dependencies don't count.
    #[test]
    fn nothing_else_links_a_plugin_crate() {
        fn manifests(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() && !p.ends_with("src") && !p.ends_with("target") {
                    manifests(&p, out);
                } else if p.ends_with("Cargo.toml") {
                    out.push(p);
                }
            }
        }
        let plugins: Vec<String> = built_in()
            .iter()
            .map(|p| p.type_path().split("::").next().unwrap().replace('_', "-"))
            .collect();
        let mut files = Vec::new();
        manifests(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".."),
            &mut files,
        );
        let (mut seen, mut wrong) = (0, Vec::new());
        for file in files {
            let manifest: toml::Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
            let name = manifest["package"]["name"].as_str().unwrap();
            if name == env!("CARGO_PKG_NAME") {
                continue;
            }
            seen += 1;
            let deps = manifest.get("dependencies").and_then(|d| d.as_table());
            for dep in deps.into_iter().flat_map(|d| d.keys()) {
                if plugins.contains(dep) {
                    wrong.push(format!(
                        "{name} links the plugin crate {dep}: read its service instead"
                    ));
                }
            }
        }
        assert!(seen > plugins.len() / 2, "looked at only {seen} crates");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// A plugin's manifest is written when it is packed and read when it is loaded: nothing may be
    /// lost on the way, and a command's help must read as if it were built in.
    #[test]
    fn every_plugin_survives_its_manifest() {
        use lorewright_plugin::manifest::{ArgsSpec, CommandSpec, Manifest};
        for p in built_in() {
            let m = Manifest::of(p, "1.0.0");
            let back = Manifest::read(&m.to_toml()).unwrap_or_else(|e| panic!("{}: {e}", m.id));
            assert_eq!(m, back);
            for (spec, was) in m.commands.iter().zip(p.commands()) {
                let CommandSpec { args, .. } = spec;
                let now = spec.command(was.run);
                assert_eq!(
                    (now.name, now.about, now.help, now.effect, now.group),
                    (was.name, was.about, was.help, was.effect, was.group)
                );
                let Some(was) = was.args else {
                    assert!(args.is_none());
                    continue;
                };
                let now = now.args.unwrap();
                assert_eq!(now.effects, was.effects);
                let (mut now, mut was) = ((now.clap)(), (was.clap)());
                assert_eq!(ArgsSpec::of(&now), ArgsSpec::of(&was));
                now.build();
                was.build();
                assert_eq!(helps(&now), helps(&was));
            }
        }
    }

    /// The help of a command and everything under it.
    fn helps(c: &lorewright_plugin::clap::Command) -> Vec<String> {
        let mut c = c.clone();
        let mut out = vec![c.render_help().to_string(), c.render_long_help().to_string()];
        out.extend(c.get_subcommands().flat_map(helps));
        out
    }

    /// Every panel in one of Lorewright's roles, in each of the role's modes, keeps only what another
    /// panel in that role can start from.
    #[test]
    fn panels_keep_what_their_role_promises() {
        use lorewright_panel::{Driver, Props, Saved, roles};
        for spec in built_in().into_iter().flat_map(|p| p.panels()) {
            // A role of a plugin's own (`plugin.name`) promises nothing to others.
            let Some(role) = roles::known(spec.role) else {
                assert!(spec.role.contains('.'), "{}", spec.role);
                continue;
            };
            for mode in role.modes {
                let shared = Props::new().with("mode", *mode);
                let shared = if role.query {
                    shared.with("query", "character")
                } else {
                    shared
                };
                let saved = Saved {
                    shared: shared.clone(),
                    own: "what another plugin wrote".into(),
                };
                let d = Driver::reopen(spec.make, saved, lorewright_core::Vault::empty(), None);
                let kept = d.panel().save();
                assert_eq!(role.problems(&kept), [""; 0]);
                assert_eq!(kept.shared, shared, "{}", spec.role);
            }
        }
    }

    #[test]
    fn built_in_plugins_do_not_clash() {
        let plugins = Plugins::new(built_in());
        let mut all_on = lorewright_plugin::Settings::default();
        for p in plugins.all() {
            all_on.set(&p.info(), true);
        }
        let clashes = plugins.installed(&all_on, None).clashes;
        assert!(clashes.is_empty(), "{clashes:?}");
    }

    /// The in-tree extensions that between them add every kind of thing an extension can, or none
    /// where wasm32-wasip2 isn't installed.
    fn extensions() -> Vec<&'static dyn Plugin> {
        use lorewright_extension_host::{Extension, ExtensionPlugin, Source, store};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extensions");
        let mut out: Vec<&'static dyn Plugin> = Vec::new();
        for name in ["test-extension", "status-checks", "csv-export"] {
            match store::build(&dir.join(name)) {
                Ok(_) => out.push(ExtensionPlugin::new(
                    Extension::load(&dir.join(name), Source::Dev).unwrap(),
                )),
                Err(e) if e.contains("rustup target add") || e.contains("can't run cargo") => {
                    eprintln!("skipped: {e}");
                    return Vec::new();
                }
                Err(e) => panic!("{e}"),
            }
        }
        out
    }

    /// What of `p`'s is there to be found, asking the way the rest of Lorewright asks: through
    /// the getters, of whatever is installed on this thread.
    fn found(p: &'static dyn Plugin) -> Vec<String> {
        use lorewright_core::{action, check, hook, render, snapshot};
        let id = p.info().id;
        let now = snapshot::current();
        let mut out = Vec::new();
        let mut look = |what: &str, name: &str, there: bool| {
            if there {
                out.push(format!("{what} {name}"));
            }
        };
        look("switch", id, lorewright_plugin::is_running(id));
        for r in p.check_rules() {
            let there = check::rules().iter().any(|x| x.kind() == r.kind());
            look("rule", r.kind(), there && check::order().contains(&r.kind()));
        }
        for t in p.types() {
            let first = t.lines().next().unwrap_or_default();
            look("type", first, now.types.iter().any(|x| std::ptr::eq(*x, t)));
        }
        for e in p.exporters() {
            let there = lorewright_plugin::exporters().iter().any(|x| x.name == e.name);
            look("exporter", e.name, there);
        }
        for i in p.importers() {
            let there = lorewright_plugin::importers().iter().any(|x| x.name == i.name);
            look("importer", i.name, there);
        }
        for c in p.callouts() {
            look("callout", c.name, lorewright_plugin::callout(c.name).is_some());
        }
        for a in p.actions() {
            look("action", a.id, action::get(a.id).is_some());
        }
        for pt in p.points() {
            look("hook point", pt.name, hook::point(pt.name).is_some());
        }
        for h in p.hooks() {
            let there = hook::at(h.point).iter().any(|x| x.plugin == id);
            look("hook", h.point, there);
        }
        for s in p.services() {
            let owner = lorewright_plugin::service_owner(s.name);
            look("service", s.name, owner == Some(id));
        }
        for c in p.contracts() {
            let offers = lorewright_plugin::offers().unwrap();
            let there = offers
                .contracts
                .iter()
                .any(|(owner, x)| *owner == id && x.name == c.name);
            look("contract", c.name, there);
        }
        for r in p.renderers() {
            let there = render::renderers().iter().any(|(owner, _)| *owner == id);
            look("renderer", r.lang, there);
        }
        for c in p.completions() {
            let there = now.completers.iter().any(|(owner, _)| *owner == id);
            look("completer", c.name, there);
        }
        for c in p.commands() {
            look("command", c.name, lorewright_plugin::command(c.name).is_some());
        }
        for b in p.build_steps() {
            let there = lorewright_plugin::build_steps()
                .iter()
                .any(|(owner, _)| *owner == id);
            look("build step", b.name, there);
        }
        for s in p.settings() {
            let there = lorewright_plugin::config::value(id, s.key).is_some();
            look("setting", s.key, there);
        }
        out
    }

    /// How many things `p` says it adds: what [`found`] should find while it is on.
    fn declared(p: &'static dyn Plugin) -> usize {
        1 + p.check_rules().len()
            + p.types().len()
            + p.exporters().len()
            + p.importers().len()
            + p.callouts().len()
            + p.actions().len()
            + p.points().len()
            + p.hooks().len()
            + p.services().len()
            + p.contracts().len()
            + p.renderers().len()
            + p.completions().len()
            + p.commands().len()
            + p.build_steps().len()
            + p.settings().len()
    }

    /// Everything a plugin adds can be got at while it is on, and none of it once it is off:
    /// its commands, build steps, rules, traits, exporters, importers, callouts, actions, hook
    /// points, hooks, services, renderers, completers, settings and what it hides. Asked through
    /// the getters everything else uses, for every built-in plugin and for extensions. (Its
    /// panels go too: the app makes them from the same switches, and the desktop e2e flow checks
    /// that.)
    #[test]
    fn a_plugin_switched_off_leaves_nothing_behind() {
        let mut list = built_in();
        list.extend(extensions());
        let plugins = Plugins::new(list);
        let mut all_on = lorewright_plugin::Settings::default();
        for p in plugins.all() {
            all_on.set(&p.info(), true);
        }
        plugins.installed(&all_on, None).with(|| {
            for p in plugins.all() {
                let (id, there) = (p.info().id, found(*p));
                assert_eq!(
                    there.len(),
                    declared(*p),
                    "{id} is on, but only this is there: {there:?}"
                );
            }
        });
        for p in plugins.all() {
            let id = p.info().id;
            let mut off = all_on.clone();
            off.set(&p.info(), false);
            plugins.installed(&off, None).with(|| {
                let left = found(*p);
                assert!(left.is_empty(), "{id} is off but left behind: {left:?}");
                // One hider for each plugin running that hides anything, so none for this one.
                let now = lorewright_core::snapshot::current();
                let running = lorewright_plugin::offers().unwrap().running.clone();
                let hiding = |id: &&str| plugins.get(id).is_some_and(|p| p.hides().is_some());
                assert_eq!(now.hiders.len(), running.iter().filter(|id| hiding(id)).count());
                // And whatever requires it goes quiet with it.
                for other in plugins.needed_by(id) {
                    assert!(!running.contains(&other), "{other} runs without {id}");
                }
            });
        }
    }
}
