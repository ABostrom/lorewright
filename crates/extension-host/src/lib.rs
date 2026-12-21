//! Runs Lorewright extensions: WebAssembly components that third parties write against
//! `lorewright_extension_api`, loaded at run time and registered as ordinary plugins.
//!
//! The design follows Zed's extensions. An extension is a folder with an `extension.toml`, data
//! files (`types/*.toml`) and, if it has code, an `extension.wasm` built for `wasm32-wasip2`.
//! Extensions install once per user, in the app's data folder (`extensions/installed/<id>`);
//! a dev extension is loaded from its own folder. Each vault switches them on or off in
//! `.lorewright/plugins.toml` like any built-in plugin.
//!
//! The sandbox gives an extension no files, environment, network or clock: it reads the vault
//! only through the `vault` interface of `lorewright:extension`, and every call has a fuel and
//! memory budget, so a runaway extension stops with an error instead of hanging the app.

pub mod catalogue;
mod host;
pub mod manifest;
pub mod repo;
pub mod store;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use lorewright_core::check::{Cx, Finding, Level, Rule};
use lorewright_core::{Schema, Vault};
use lorewright_plugin::{
    Action, ActionCx, Audience, BuildCx, BuildStep, Callout, CheckRule, Command, CommandCx, Effect, ExportCx,
    Exporter, Handler, Hidden, Hides, Hook, HookCx, ImportCx, Imported, Importer, Info, Kind, Order, OutFile,
    Plugin, Setting, SettingKind,
};

/// Every panel the loaded extensions declare: (extension, panel id, title), in load order.
pub fn panels() -> Vec<(&'static ExtensionPlugin, String, String)> {
    all()
        .into_iter()
        .flat_map(|p| {
            p.ext
                .manifest
                .panels
                .iter()
                .map(move |(id, d)| (p, id.clone(), d.title.clone()))
        })
        .collect()
}

pub use host::UiNode;
pub use host::lorewright::extension::types::UiKind;

/// A finding as an extension reports it: the note by name, the message, the actions it names.
pub use host::{ActionContext as ExtActionContext, ActionResult as ExtActionResult, Finding as ExtFinding};
pub use manifest::Manifest;
pub use store::{Installed, Source, dev_install, extensions_dir, install_dir, installed, uninstall};

/// One loaded extension. Its code is compiled and started the first time it is called.
///
/// A call never waits for another: each takes an instance that is free, or starts one more. So a
/// slow check in the background can't hold up a completion, a preview or a save's hook, and the
/// time limit on a call is all the time it can take.
pub struct Extension {
    pub manifest: Manifest,
    pub dir: PathBuf,
    pub source: Source,
    pool: Mutex<Pool>,
}

/// An extension's instances that are not in a call.
#[derive(Default)]
struct Pool {
    /// The code they start from, compiled.
    component: Option<wasmtime::component::Component>,
    /// Last used last: calls made one after another keep getting the same one.
    idle: Vec<host::Runtime>,
    /// How many times the extension was stopped. An instance that was in a call at the time is
    /// dropped when the call ends.
    stops: u64,
    /// Lines written with `log`, from every instance.
    log: Vec<String>,
}

/// How many free instances an extension keeps: one for the window, one for background work.
const KEEP_IDLE: usize = 2;
/// How many log lines are kept until someone asks for them.
const KEEP_LOG: usize = 1000;

impl Extension {
    /// Read an extension folder: its manifest and, if present, `extension.wasm`.
    pub fn load(dir: &Path, source: Source) -> Result<Self, String> {
        let manifest = Manifest::load(dir)?;
        Ok(Extension {
            manifest,
            dir: dir.to_path_buf(),
            source,
            pool: Mutex::default(),
        })
    }

    /// The compiled component, if the extension has code.
    pub fn wasm_path(&self) -> Option<PathBuf> {
        let p = self.dir.join("extension.wasm");
        p.is_file().then_some(p)
    }

    /// The pool. Held only to take something out or put it back, never during a call.
    fn pool(&self) -> std::sync::MutexGuard<'_, Pool> {
        self.pool.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Stop the extension's instances, freeing their memory. The next call starts it again.
    pub fn stop(&self) {
        let mut pool = self.pool();
        pool.stops += 1;
        pool.component = None;
        let idle = std::mem::take(&mut pool.idle);
        drop(pool);
        drop(idle);
    }

    /// An instance that isn't in a call, started if there is none, and the pool's `stops` then.
    fn free_runtime(&self) -> Result<(host::Runtime, u64), String> {
        let (component, stops) = {
            let mut pool = self.pool();
            if let Some(rt) = pool.idle.pop() {
                return Ok((rt, pool.stops));
            }
            (pool.component.clone(), pool.stops)
        };
        let id = &self.manifest.id;
        let component = match component {
            Some(c) => c,
            None => {
                let wasm = self
                    .wasm_path()
                    .ok_or_else(|| format!("extension '{id}' has no extension.wasm"))?;
                let c = host::compiled(id, &wasm)?;
                let mut pool = self.pool();
                if pool.stops == stops {
                    pool.component = Some(c.clone());
                }
                c
            }
        };
        let rt = host::Runtime::start(id, &component, self.manifest.wants("repo"))?;
        Ok((rt, stops))
    }

    /// Run `f` on an instance of the extension that nothing else is using.
    fn with_runtime<T>(&self, f: impl FnOnce(&mut host::Runtime) -> Result<T, String>) -> Result<T, String> {
        let (mut rt, stops) = self.free_runtime()?;
        let out = f(&mut rt);
        let mut pool = self.pool();
        pool.log.extend(rt.take_log());
        let over = pool.log.len().saturating_sub(KEEP_LOG);
        pool.log.drain(..over);
        // A trap leaves the instance unusable: the next call starts afresh.
        if !rt.is_broken() && pool.stops == stops && pool.idle.len() < KEEP_IDLE {
            pool.idle.push(rt);
        }
        out
    }

    /// Run one of the extension's checks over the vault.
    pub fn run_check(
        &self,
        check: &str,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<host::Finding>, String> {
        self.check(check, vault, schema).map_err(|(why, _)| why)
    }

    /// [`Extension::run_check`], saying with an error whether it was only out of time.
    fn check(
        &self,
        check: &str,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<host::Finding>, (String, bool)> {
        let mut late = false;
        self.with_runtime(|rt| {
            let found = rt.run_check(check, vault, schema);
            late = rt.timed_out();
            found
        })
        .map_err(|why| (why, late))
    }

    /// Ask the extension which lines of a body to hide (`[visibility] code = true`).
    pub fn run_visibility(&self, body: &str) -> Result<Vec<host::Hidden>, String> {
        self.with_runtime(|rt| rt.run_visibility(body))
    }

    /// Run one of the extension's importers on files read for it.
    pub fn run_import(
        &self,
        importer: &str,
        files: &[host::InFile],
        options: &[(String, String)],
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<host::ImportedNote>, String> {
        self.with_runtime(|rt| rt.run_import(importer, files, options, vault, schema))
    }

    /// Run one of the extension's actions: the edits it asks for, and its line.
    pub fn run_action(
        &self,
        action: &str,
        cx: &host::ActionContext,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<host::ActionResult, String> {
        self.with_runtime(|rt| rt.run_action(action, cx, vault, schema))
    }

    /// The lines of one of the extension's panels, for the open note.
    pub fn run_panel(
        &self,
        panel: &str,
        note: Option<&str>,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<host::UiNode>, String> {
        self.with_runtime(|rt| rt.run_panel(panel, note, vault, schema))
    }

    /// Draw one of the extension's code-block languages as Markdown.
    pub fn run_render(&self, lang: &str, code: &str) -> Result<String, String> {
        self.with_runtime(|rt| rt.run_render(lang, code))
    }

    /// The extension's suggestions while typing.
    pub fn run_complete(
        &self,
        note: Option<&str>,
        line: &str,
        frontmatter: bool,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<host::Completion>, String> {
        self.with_runtime(|rt| rt.run_complete(note, line, frontmatter, vault, schema))
    }

    /// Run one of the extension's build steps: its edits and its report line.
    pub fn run_build_step(
        &self,
        step: &str,
        notes: &[String],
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<host::ActionResult, String> {
        self.with_runtime(|rt| rt.run_build_step(step, notes, vault, schema))
    }

    /// Ask the extension at a hook point.
    pub fn run_hook(
        &self,
        point: &str,
        files: &[String],
        text: Option<&str>,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<host::HookResult, String> {
        self.with_runtime(|rt| rt.run_hook(point, files, text, vault, schema))
    }

    /// Run one of the extension's commands.
    pub fn run_command(
        &self,
        command: &str,
        args: &[String],
        json: bool,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<String, String> {
        self.with_runtime(|rt| rt.run_command(command, args, json, vault, schema))
    }

    /// Run one of the extension's exporters on an export bundle.
    pub fn run_export(
        &self,
        exporter: &str,
        bundle: &str,
        options: &[(String, String)],
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Result<Vec<(String, Vec<u8>)>, String> {
        self.with_runtime(|rt| rt.run_export(exporter, bundle, options, vault, schema))
    }

    /// Lines the extension wrote with `log` since this was last asked.
    pub fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.pool().log)
    }
}

/// Leak a string: plugins describe themselves with `&'static str`, and an extension stays loaded
/// for as long as the program runs.
fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// An extension as a plugin, for the registry. Made once per program run with [`load_all`].
pub struct ExtensionPlugin {
    pub ext: &'static Extension,
    info: Info,
    requires: &'static [&'static str],
    order: Order,
    // What it adds, worked out once: the plugin lists are asked for again and again, and each
    // name in them is leaked.
    types: Vec<&'static str>,
    rules: Vec<&'static dyn CheckRule>,
    actions: Vec<Action>,
    callouts: Vec<Callout>,
    exporters: Vec<Exporter>,
    importers: Vec<Importer>,
    renderers: Vec<lorewright_core::render::Renderer>,
    completers: Vec<lorewright_core::complete::Completer>,
    hides: Option<Hides>,
    build_steps: Vec<BuildStep>,
    settings: Vec<Setting>,
    commands: Vec<Command>,
    /// What the folder held when it was loaded, so [`reload`] keeps an unchanged extension.
    stamp: Stamp,
}

/// The lines an extension hides: the callouts and headings its manifest names, and its code's say.
fn hidden_by(ext: &Extension, body: &str) -> Vec<Hidden> {
    let m = &ext.manifest;
    let mut out = Vec::new();
    if !m.hide.is_empty() {
        for b in lorewright_core::visibility::blocks(body) {
            for h in &m.hide {
                let by_type = h
                    .callout
                    .as_deref()
                    .is_some_and(|c| b.callout().is_some_and(|k| k.eq_ignore_ascii_case(c)));
                let by_title = h
                    .title
                    .as_deref()
                    .is_some_and(|t| b.title().trim().eq_ignore_ascii_case(t.trim()));
                if by_type || by_title {
                    out.push(Hidden {
                        lines: b.lines.clone(),
                        from: audience(&h.from),
                    });
                }
            }
        }
    }
    if m.visibility.code {
        match ext.run_visibility(body) {
            Ok(list) => out.extend(list.into_iter().map(|h| Hidden {
                lines: h.start as usize..h.end as usize,
                from: match h.from {
                    host::lorewright::extension::types::Audience::Public => Audience::Public,
                    host::lorewright::extension::types::Audience::Players => Audience::Players,
                    host::lorewright::extension::types::Audience::Gm => Audience::Gm,
                },
            })),
            // A secret-keeper that fails keeps the whole body from the table.
            Err(_) => out.push(Hidden {
                lines: 0..body.split('\n').count(),
                from: Audience::Players,
            }),
        }
    }
    out
}

/// The manifest's text and the wasm's size and time: what makes a loaded extension stale.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Stamp(String, Option<(u64, Option<std::time::SystemTime>)>);

impl Stamp {
    fn of(dir: &Path) -> Stamp {
        let manifest = std::fs::read_to_string(dir.join("extension.toml")).unwrap_or_default();
        let wasm = std::fs::metadata(dir.join("extension.wasm"))
            .ok()
            .map(|m| (m.len(), m.modified().ok()));
        Stamp(manifest, wasm)
    }
}

impl ExtensionPlugin {
    pub fn new(ext: Extension) -> &'static ExtensionPlugin {
        let ext: &'static Extension = Box::leak(Box::new(ext));
        MADE.write().unwrap_or_else(|e| e.into_inner()).push(ext);
        let m = &ext.manifest;
        let info = Info {
            id: leak(&m.id),
            name: leak(&m.name),
            about: leak(&m.description),
            kind: match m.kind.as_deref() {
                Some("view") => Kind::View,
                Some("world") => Kind::World,
                Some("tool" | "exporter") => Kind::Tool,
                _ => Kind::Rules,
            },
            // Installing an extension is the user's choice to use it.
            on_by_default: true,
            experimental: m.experimental,
        };
        let types = m.types(&ext.dir).into_iter().map(|t| leak(&t)).collect();
        let action_ids: &'static [&'static str] = Box::leak(
            m.actions
                .keys()
                .map(|a| leak(a))
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        );
        let names = |v: &[String]| -> &'static [&'static str] {
            Box::leak(v.iter().map(|s| leak(s)).collect::<Vec<_>>().into_boxed_slice())
        };
        let requires = names(&m.requires);
        let order = Order {
            after: names(&m.after),
            before: names(&m.before),
        };
        let stamp = Stamp::of(&ext.dir);
        let rules = m
            .checks
            .iter()
            .map(|(id, c)| {
                let r: &'static dyn CheckRule = Box::leak(Box::new(ExtensionRule {
                    ext,
                    id: leak(id),
                    kind: leak(&c.kind),
                    level: c.level,
                    actions: action_ids,
                }));
                r
            })
            .collect();
        let callouts = m
            .callouts
            .iter()
            .map(|(name, c)| Callout {
                name: leak(name),
                label: leak(&c.label),
                about: leak(&c.about),
                colour: leak(&c.colour),
                icon: leak(&c.icon),
            })
            .collect();
        let exporters = m
            .exporters
            .iter()
            .map(|(name, e)| Exporter {
                name: leak(name),
                about: leak(&e.about),
                run: &run_extension_export,
            })
            .collect();
        let importers = m
            .importers
            .iter()
            .map(|(name, d)| Importer {
                name: leak(name),
                about: leak(&d.about),
                run: &run_extension_import,
            })
            .collect();
        let renderers = m
            .renderers
            .iter()
            .map(|(lang, d)| lorewright_core::render::Renderer {
                lang: leak(lang),
                about: leak(&d.about),
                run: &run_extension_render,
            })
            .collect();
        let build_steps = m
            .build_steps
            .iter()
            .map(|(name, d)| BuildStep {
                name: leak(name),
                parts: &[],
                about: leak(&d.about),
                run: &run_extension_build_step,
            })
            .collect();
        let settings = m
            .settings
            .iter()
            .map(|(key, d)| Setting {
                key: leak(key),
                label: leak(if d.label.is_empty() { key } else { &d.label }),
                help: leak(&d.help),
                kind: match d.kind.as_str() {
                    "flag" => SettingKind::Flag,
                    "number" => SettingKind::Number {
                        min: d.min,
                        max: d.max,
                    },
                    "choice" => SettingKind::Choice(Box::leak(
                        d.choices
                            .iter()
                            .map(|c| leak(c))
                            .collect::<Vec<_>>()
                            .into_boxed_slice(),
                    )),
                    "note" => SettingKind::Note,
                    "colour" => SettingKind::Colour,
                    _ => SettingKind::Text,
                },
                default: leak(&d.default_text()),
            })
            .collect();
        let commands = m
            .commands
            .iter()
            .map(|(name, c)| Command {
                name: leak(name),
                about: leak(&c.about),
                help: leak(&c.help),
                effect: Effect::Reads,
                group: "",
                args: None,
                run: &run_extension_command,
            })
            .collect();
        let actions = action_ids
            .iter()
            .filter_map(|id| {
                let d = m.actions.get(*id)?;
                Some(Action {
                    id,
                    label: d.label.clone(),
                    about: leak(&d.about),
                    when: &extension_action_offered,
                    run: &run_extension_action,
                })
            })
            .collect();
        let hides = (!m.hide.is_empty() || m.visibility.code)
            .then(|| -> Hides { Box::leak(Box::new(move |body: &str| hidden_by(ext, body))) });
        let completers = if m.completions {
            vec![lorewright_core::complete::Completer {
                name: info.id,
                run: &run_extension_complete,
            }]
        } else {
            Vec::new()
        };
        Box::leak(Box::new(ExtensionPlugin {
            ext,
            info,
            requires,
            order,
            types,
            rules,
            actions,
            callouts,
            exporters,
            importers,
            renderers,
            completers,
            hides,
            build_steps,
            settings,
            commands,
            stamp,
        }))
    }
}

impl Plugin for ExtensionPlugin {
    fn info(&self) -> Info {
        self.info
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn requires(&self) -> &'static [&'static str] {
        self.requires
    }

    fn order(&self) -> Order {
        self.order
    }

    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        self.rules.clone()
    }

    fn types(&self) -> Vec<&'static str> {
        self.types.clone()
    }

    fn exporters(&self) -> Vec<Exporter> {
        self.exporters.clone()
    }

    fn callouts(&self) -> Vec<Callout> {
        self.callouts.clone()
    }

    fn hides(&self) -> Option<Hides> {
        self.hides
    }

    fn importers(&self) -> Vec<Importer> {
        self.importers.clone()
    }

    fn renderers(&self) -> Vec<lorewright_core::render::Renderer> {
        self.renderers.clone()
    }

    fn completions(&self) -> Vec<lorewright_core::complete::Completer> {
        self.completers.clone()
    }

    fn build_steps(&self) -> Vec<BuildStep> {
        self.build_steps.clone()
    }

    fn settings(&self) -> Vec<Setting> {
        self.settings.clone()
    }

    fn hooks(&self) -> Vec<Hook> {
        use lorewright_core::hook::Kind as HookKind;
        self.ext
            .manifest
            .hooks
            .iter()
            .map(|name| {
                // The core's points and the switched-on plugins' (installed, or being gathered with these hooks).
                let point = lorewright_core::hook::point(name);
                let run = match point.map(|p| (p.kind, p.on_failure)) {
                    Some((HookKind::Pipeline, _)) => Handler::Pipeline(&extension_pipeline),
                    Some((HookKind::Gate, on_failure)) => Handler::Gate(&extension_gate, on_failure),
                    // A hook at no point (its plugin is off) or a collect point can't run, but it
                    // is still handed over: installing drops it and says why.
                    Some((HookKind::Event | HookKind::Collect, _)) | None => Handler::Event(&extension_event),
                };
                Hook { point: name, run }
            })
            .collect()
    }

    fn actions(&self) -> Vec<Action> {
        self.actions.clone()
    }

    fn commands(&self) -> Vec<Command> {
        self.commands.clone()
    }
}

/// `public`, `players` or `gm` (the manifest checked it).
fn audience(word: &str) -> Audience {
    match word {
        "public" => Audience::Public,
        "gm" => Audience::Gm,
        _ => Audience::Players,
    }
}

/// The most an importer is handed in one go.
const IMPORT_LIMIT: u64 = 64 << 20;

/// Every extension importer runs through here: read the files under the source (the ones its
/// manifest asks for), hand them over, and turn its notes into [`Imported`].
fn run_extension_import(cx: &ImportCx) -> Result<Vec<Imported>, String> {
    let ext = live()
        .into_iter()
        .find(|e| e.manifest.importers.contains_key(cx.importer))
        .ok_or_else(|| format!("no extension has an importer called '{}'", cx.importer))?;
    let want = &ext.manifest.importers[cx.importer].files;
    let files = read_source(cx.source, want)?;
    let options: Vec<(String, String)> = cx.options.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let notes = ext.run_import(cx.importer, &files, &options, cx.vault, cx.schema)?;
    Ok(notes
        .into_iter()
        .map(|n| Imported {
            name: n.name,
            traits: n.traits,
            folder: n.folder,
            fields: n.fields,
            body: n.body,
        })
        .collect())
}

/// The files under a source (or the one file), `/`-separated from it, skipping hidden folders.
fn read_source(source: &Path, want: &[String]) -> Result<Vec<host::InFile>, String> {
    let fits = |p: &Path| {
        want.is_empty()
            || p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| want.iter().any(|w| w.eq_ignore_ascii_case(e)))
    };
    let mut out = Vec::new();
    let mut total = 0u64;
    let mut take = |path: &Path, rel: String| -> Result<(), String> {
        let contents = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        total += contents.len() as u64;
        if total > IMPORT_LIMIT {
            return Err(format!(
                "more than {} MB to import at once: name a smaller folder",
                IMPORT_LIMIT >> 20
            ));
        }
        out.push(host::InFile { path: rel, contents });
        Ok(())
    };
    if source.is_file() {
        let name = source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        take(source, name)?;
        return Ok(out);
    }
    if !source.is_dir() {
        return Err(format!("{}: no such file or folder", source.display()));
    }
    let mut stack = vec![source.to_path_buf()];
    let mut found = Vec::new();
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for e in entries.flatten() {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if fits(&p) {
                found.push(p);
            }
        }
    }
    found.sort();
    for p in found {
        let rel = p
            .strip_prefix(source)
            .unwrap_or(&p)
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        take(&p, rel)?;
    }
    Ok(out)
}

/// Every extension exporter runs through here, found by the name it was asked for.
fn run_extension_export(cx: &ExportCx) -> Result<Vec<OutFile>, String> {
    let ext = live()
        .into_iter()
        .find(|e| e.manifest.exporters.contains_key(cx.exporter))
        .ok_or_else(|| format!("no extension has an exporter called '{}'", cx.exporter))?;
    let options: Vec<(String, String)> = cx.options.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let files = ext.run_export(cx.exporter, cx.bundle, &options, cx.vault, cx.schema)?;
    Ok(files
        .into_iter()
        .map(|(path, contents)| OutFile { path, contents })
        .collect())
}

/// Every extension command runs through here: find the extension that declares the command by
/// the name it was called with, and call into it.
fn run_extension_command(cx: &CommandCx, args: &[String]) -> Result<String, String> {
    let ext = live()
        .into_iter()
        .find(|e| e.manifest.commands.contains_key(cx.command))
        .ok_or_else(|| format!("no extension has a command called '{}'", cx.command))?;
    ext.run_command(cx.command, args, cx.json, cx.vault, cx.schema)
}

/// Every extension made into a plugin this run and still running, newest last (a reload makes
/// them again). Calls into extensions find their extension here, by what it declares; loading
/// leaves out an extension whose names clash with another's, so the one found is the owner.
static MADE: std::sync::RwLock<Vec<&'static Extension>> = std::sync::RwLock::new(Vec::new());

/// The running extensions, newest first.
fn live() -> Vec<&'static Extension> {
    MADE.read()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .rev()
        .copied()
        .collect()
}

/// An extension stopped, replaced or left out: calls no longer reach it.
fn forget(ext: &'static Extension) {
    MADE.write()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|e| !std::ptr::eq(*e, ext));
}

/// The extension that declares an action, and how it declares it: the newest one made.
fn action_decl(id: &str) -> Option<(&'static Extension, &'static manifest::ActionDecl)> {
    live()
        .into_iter()
        .find_map(|e| e.manifest.actions.get(id).map(|d| (e, d)))
}

/// Whether an extension's action is offered here: on a note with one of its traits, and with
/// text selected if it asks for that.
fn extension_action_offered(cx: &ActionCx) -> bool {
    let Some((_, d)) = action_decl(cx.action) else {
        return false;
    };
    if d.selection && !lorewright_core::action::with_selection(cx) {
        return false;
    }
    if d.traits.is_empty() {
        return true;
    }
    cx.note.is_some_and(|i| {
        let comps = &cx.vault.notes[i].components;
        d.traits
            .iter()
            .any(|t| comps.iter().any(|c| c.eq_ignore_ascii_case(t)))
    })
}

/// Every extension action runs through here: ask the extension for its edits, then make them
/// in the open change.
fn run_extension_action(cx: &ActionCx, ops: &mut lorewright_core::ops::Ops) -> Result<String, String> {
    let (ext, _) =
        action_decl(cx.action).ok_or_else(|| format!("no extension has an action called '{}'", cx.action))?;
    let note = cx.note.map(|i| cx.vault.notes[i].stem.clone());
    let selection = cx.selection.as_ref().map(|r| (r.start as u32, r.end as u32));
    let finding = cx.finding.map(|f| host::Finding {
        note: cx
            .vault
            .index_of(&f.rel)
            .map_or_else(|| f.rel.clone(), |i| cx.vault.notes[i].stem.clone()),
        message: f.message.clone(),
        actions: f.actions.iter().map(|a| a.to_string()).collect(),
    });
    let done = ext.run_action(
        cx.action,
        &host::ActionContext {
            note,
            selection,
            finding,
        },
        cx.vault,
        cx.schema,
    )?;
    apply_edits(done.edits, ops)?;
    Ok(done.message)
}

/// Make an extension's edits in the open change.
fn apply_edits(
    edits: Vec<host::lorewright::extension::types::Edit>,
    ops: &mut lorewright_core::ops::Ops,
) -> Result<(), String> {
    use host::lorewright::extension::types::Edit;
    for e in edits {
        match e {
            Edit::Set(f) => ops.set(&f.note, &f.field, &f.values)?,
            Edit::Add(f) => ops.add(&f.note, &f.field, &f.values)?,
            Edit::Remove(f) => ops.remove(&f.note, &f.field, &f.values)?,
            Edit::SetBody(b) => ops.set_body(&b.note, &b.text)?,
            Edit::Create(n) => {
                let folder = if n.folder.is_empty() {
                    n.traits.first().map(|t| ops.usual_folder(t)).unwrap_or_default()
                } else {
                    n.folder
                };
                ops.create(&n.traits, &n.name, &folder, &n.fields)?;
            }
        }
    }
    Ok(())
}

/// The newest extension made into a plugin with this id.
fn made(id: &str) -> Option<&'static Extension> {
    live().into_iter().find(|e| e.manifest.id == id)
}

/// Every extension renderer runs through here: the newest extension drawing that language.
fn run_extension_render(lang: &str, code: &str) -> Result<String, String> {
    let ext = live()
        .into_iter()
        .find(|e| e.manifest.renderers.keys().any(|k| k.eq_ignore_ascii_case(lang)))
        .ok_or_else(|| format!("no extension draws '{lang}' blocks"))?;
    ext.run_render(lang, code)
}

/// Every extension completer runs through here: the extension named by `cx.plugin`.
fn run_extension_complete(
    cx: &lorewright_core::complete::CompleteCx,
) -> Vec<lorewright_core::complete::Completion> {
    let Some(ext) = made(cx.plugin) else {
        return Vec::new();
    };
    let empty;
    let vault = match cx.vault {
        Some(v) => v,
        None => {
            empty = Vault::empty();
            &empty
        }
    };
    match ext.run_complete(cx.note, cx.line, cx.frontmatter, vault, cx.schema) {
        Ok(list) => list
            .into_iter()
            .map(|c| lorewright_core::complete::Completion {
                label: c.label,
                insert: c.insert,
                replace: c.replace as usize,
                detail: c.detail,
            })
            .collect(),
        Err(e) => {
            lorewright_core::hook::note_trouble("complete", cx.plugin, e);
            Vec::new()
        }
    }
}

/// Every extension build step runs through here.
fn run_extension_build_step(
    cx: &BuildCx,
    ops: &mut lorewright_core::ops::Ops,
) -> Result<Vec<String>, String> {
    let ext = live()
        .into_iter()
        .find(|e| e.manifest.build_steps.contains_key(cx.step))
        .ok_or_else(|| format!("no extension has a build step called '{}'", cx.step))?;
    let done = ext.run_build_step(cx.step, cx.notes, ops.vault(), ops.schema())?;
    apply_edits(done.edits, ops)?;
    Ok(if done.message.is_empty() {
        Vec::new()
    } else {
        vec![format!("{}: {}", cx.step, done.message)]
    })
}

/// An extension's answer at a hook point, run without a vault unless the point gives one.
fn ask_at_hook(cx: &HookCx, text: Option<&str>) -> Result<host::HookResult, String> {
    let ext = made(cx.plugin).ok_or_else(|| format!("no extension called '{}'", cx.plugin))?;
    let empty;
    let vault = match cx.vault {
        Some(v) => v,
        None => {
            empty = Vault::empty();
            &empty
        }
    };
    ext.run_hook(cx.point, cx.files, text, vault, cx.schema)
}

fn extension_pipeline(cx: &HookCx, text: &mut String) -> Result<(), String> {
    match ask_at_hook(cx, Some(text))? {
        host::HookResult::Text(t) => *text = t,
        host::HookResult::Pass => {}
        _ => return Err(format!("{} is a pipeline: answer with text or pass", cx.point)),
    }
    Ok(())
}

fn extension_gate(cx: &HookCx) -> Result<(), String> {
    let on_failure = lorewright_core::hook::on_failure(cx.point);
    match ask_at_hook(cx, None) {
        Ok(host::HookResult::Refuse(why)) => Err(why),
        Ok(host::HookResult::Pass) => Ok(()),
        // An error, a crash, no fuel left or a muddled answer: refused or let through as the
        // point says, like a built-in gate that breaks.
        Ok(_) => cx.gate_failed(on_failure, "failed (a gate answers with refuse or pass)"),
        Err(e) => cx.gate_failed(on_failure, &format!("failed ({e})")),
    }
}

fn extension_event(cx: &HookCx, ops: &mut lorewright_core::ops::Ops) -> Result<(), String> {
    match ask_at_hook(cx, None)? {
        host::HookResult::Edits(edits) => apply_edits(edits, ops),
        host::HookResult::Pass => Ok(()),
        _ => Err(format!("{} is an event: answer with edits or pass", cx.point)),
    }
}

/// A checker rule an extension declares in `[checks.<id>]`.
struct ExtensionRule {
    ext: &'static Extension,
    id: &'static str,
    kind: &'static str,
    level: Level,
    /// The extension's action ids, so a finding's named actions keep their `'static` id.
    actions: &'static [&'static str],
}

impl Rule for ExtensionRule {
    fn kind(&self) -> &'static str {
        self.kind
    }

    fn default_level(&self) -> Level {
        self.level
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        match self.ext.check(self.id, cx.vault, Some(cx.schema)) {
            Ok(found) => {
                for f in found {
                    let rel = match cx.vault.resolve(&f.note) {
                        Some(lorewright_core::vault::Target::Note(i)) => cx.vault.notes[i].rel.clone(),
                        _ => f.note,
                    };
                    let mut finding = Finding::new(&rel, f.message);
                    finding.actions = f
                        .actions
                        .iter()
                        .filter_map(|a| self.actions.iter().find(|x| **x == a.as_str()).copied())
                        .collect();
                    out.push(finding);
                }
            }
            Err((why, late)) => {
                let what = format!("extension '{}' failed: {why}", self.ext.manifest.id);
                out.push(if late {
                    Finding::out_of_time(what)
                } else {
                    Finding::crash(what)
                });
            }
        }
    }
}

/// Every installed and dev extension, as plugins, in id order. Problems loading one are
/// returned beside the rest, so one broken extension never hides the others.
pub fn load_all() -> (Vec<&'static ExtensionPlugin>, Vec<String>) {
    let loaded = LOADED
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default();
    load_keeping(&loaded)
}

/// As [`load_all`], keeping each extension in `before` whose folder hasn't changed (same
/// manifest, same wasm), so reloading costs nothing and its started instance carries on.
fn load_keeping(before: &[&'static ExtensionPlugin]) -> (Vec<&'static ExtensionPlugin>, Vec<String>) {
    let mut out = Vec::new();
    let mut problems = Vec::new();
    for i in installed() {
        if let Some(p) = before
            .iter()
            .find(|p| p.ext.dir == i.dir && p.ext.source == i.source && p.stamp == Stamp::of(&i.dir))
        {
            out.push(*p);
            continue;
        }
        match Extension::load(&i.dir, i.source) {
            Ok(e) => out.push(ExtensionPlugin::new(e)),
            Err(e) => problems.push(format!("{}: {e}", i.dir.display())),
        }
    }
    // Calls into an extension find it by what it declares (a command's name, an exporter's...),
    // so each id and each name may belong to one extension only: a later one that clashes is
    // left out, and said so, rather than having the first one's code run in its name.
    let mut kept: Vec<&'static ExtensionPlugin> = Vec::new();
    for p in out {
        match clash(&kept, &p.ext.manifest) {
            Some(why) => {
                problems.push(format!("{}: {why}", p.ext.dir.display()));
                forget(p.ext);
            }
            None => kept.push(p),
        }
    }
    (kept, problems)
}

/// What an extension's manifest has that an extension already kept has too, if anything.
fn clash(kept: &[&'static ExtensionPlugin], m: &manifest::Manifest) -> Option<String> {
    for k in kept {
        let o = &k.ext.manifest;
        if o.id == m.id {
            return Some(format!(
                "another extension is called '{}' ({})",
                m.id,
                k.ext.dir.display()
            ));
        }
        let same = |what: &str, a: Vec<&String>, b: Vec<&String>| {
            a.into_iter()
                .find(|x| b.iter().any(|y| y.eq_ignore_ascii_case(x)))
                .map(|x| format!("its {what} '{x}' is '{}''s too", o.id))
        };
        let names = [
            same(
                "command",
                m.commands.keys().collect(),
                o.commands.keys().collect(),
            ),
            same(
                "exporter",
                m.exporters.keys().collect(),
                o.exporters.keys().collect(),
            ),
            same(
                "importer",
                m.importers.keys().collect(),
                o.importers.keys().collect(),
            ),
            same(
                "build step",
                m.build_steps.keys().collect(),
                o.build_steps.keys().collect(),
            ),
            same("action", m.actions.keys().collect(), o.actions.keys().collect()),
            same("panel", m.panels.keys().collect(), o.panels.keys().collect()),
            same(
                "renderer",
                m.renderers.keys().collect(),
                o.renderers.keys().collect(),
            ),
        ];
        if let Some(why) = names.into_iter().flatten().next() {
            return Some(why);
        }
    }
    None
}

static LOADED: std::sync::RwLock<Option<Vec<&'static ExtensionPlugin>>> = std::sync::RwLock::new(None);

/// The extensions on this computer, loaded on first ask and kept until [`reload`]. The CLI and
/// the app ask for the list more than once.
pub fn all() -> Vec<&'static ExtensionPlugin> {
    if let Some(list) = LOADED.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return list.clone();
    }
    reload()
}

/// Look at the extensions folder again, after an install, update or removal, so the change
/// takes effect without a restart. An unchanged extension is kept as it was. One that changed
/// or went is stopped, which frees its memory; only its small description stays behind, since
/// plugin lists may still hold it.
pub fn reload() -> Vec<&'static ExtensionPlugin> {
    let before = LOADED
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default();
    let (list, problems) = load_keeping(&before);
    for p in problems {
        eprintln!("extension not loaded: {p}");
    }
    for old in &before {
        if !list.iter().any(|p| std::ptr::eq(*p, *old)) {
            old.ext.stop();
            forget(old.ext);
        }
    }
    *LOADED.write().unwrap_or_else(|e| e.into_inner()) = Some(list.clone());
    list
}

/// The versions of `lorewright:extension` this host runs. Like Zed, a new version gets its own
/// `wit/since_vX` folder and the host keeps running extensions built for the older ones.
pub const API_VERSIONS: &[&str] = &["0.1.0", "0.1.1"];
