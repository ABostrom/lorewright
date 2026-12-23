//! A package as a [`Plugin`]: what it declares from its manifest, what it does through its sandbox.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use lorewright_core::check::{Cx, Finding, Fix, Level, Rule};
use lorewright_core::complete::{CompleteCx, Completer, Completion};
use lorewright_core::hook::{self, OnFailure};
use lorewright_core::ops::{Change, Ops};
use lorewright_core::render::Renderer;
use lorewright_core::{Vault, visibility};
use lorewright_panel::{Answer, PanelSpec};
use lorewright_plugin::contract::{Contract, Problem, Seat};
use lorewright_plugin::manifest::{CommandSpec, Manifest, leak, leak_list};
use lorewright_plugin::{
    Action, ActionCx, BuildCx, BuildStep, Callout, CheckRule, Command, CommandCx, Effect, ExportCx, Exporter,
    Handler, Hidden, Hides, Hook, HookCx, ImportCx, Imported, Importer, Info, Job, JobCx, Kind, Needs, Order,
    OutFile, Picture, Plugin, Point, Setting, Terms, Trust,
};

use crate::instance::{Broken, Call, Ctx, Exports, Instance, Place, rename};
use crate::panel::Remote;
use crate::wire::{from_change, from_problem, from_trust, to_edit};
use crate::wit::exports::lorewright::plugin as out;
use crate::wit::lorewright::plugin::types as wt;

/// How long a call may take while something waits on it: an action, a panel, a check.
pub(crate) const QUICK: Duration = Duration::from_secs(5);
/// A handler at a save, which the person typing waits for.
const SAVE: Duration = Duration::from_secs(1);
/// Every rule over every note; a save checks too, off the window's thread.
const CHECK: Duration = Duration::from_secs(30);
/// A command, an export, an import, a build step: work over a whole vault.
const LONG: Duration = Duration::from_secs(120);
/// A job says how far it has got and can be stopped, so this only ends one that never would.
const JOB: Duration = Duration::from_secs(60 * 60);

/// How many instances not in a call are kept: one each for the window and background work, and one
/// for readers who see less.
const KEEP: usize = 3;
/// How many calls into one plugin may run at once.
const MOST: usize = 12;

/// A packaged plugin. It stays in memory once loaded, as plugins do; [`Package::stop`] frees the
/// rest of what it holds.
pub struct Package {
    pub dir: PathBuf,
    pub manifest: Manifest,
    /// It came with Lorewright, rather than being installed by the user.
    pub bundled: bool,
    id: &'static str,
    parts: OnceLock<Parts>,
    pool: Mutex<Pool>,
    /// The actions offered at the last place asked about: a menu asks once for each.
    offered: Mutex<Option<(Spot, Vec<String>)>>,
}

#[derive(Default)]
struct Pool {
    idle: Vec<(Place, Instance)>,
    busy: usize,
    /// Goes up when the package is stopped, so instances in a call then are dropped after it.
    stops: u64,
}

/// Where an action would act: the vault's state, the note, the selection, the finding.
type Spot = (u64, Option<String>, Option<(u32, u32)>, Option<String>);

/// What the package adds, made once: plugins are asked for their lists again and again.
struct Parts {
    info: Info,
    requires: &'static [&'static str],
    order: Order,
    needs: Needs,
    types: Vec<&'static str>,
    settings: Vec<Setting>,
    rules: Vec<&'static dyn CheckRule>,
    commands: Vec<Command>,
    actions: Vec<Action>,
    jobs: Vec<Job>,
    build_steps: Vec<BuildStep>,
    exporters: Vec<Exporter>,
    importers: Vec<Importer>,
    renderers: Vec<Renderer>,
    completers: Vec<Completer>,
    callouts: Vec<Callout>,
    points: Vec<Point>,
    hooks: Vec<Hook>,
    contracts: Vec<Contract>,
    uses: &'static [&'static str],
    panels: Vec<PanelSpec>,
    hides: Option<Hides>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The vault for calls that come without one. It is one value, so an instance that has seen it need
/// not be told again.
static NO_VAULT: LazyLock<Vault> = LazyLock::new(Vault::empty);

impl Package {
    /// Read the package in `dir`. Its code is only compiled and started when something calls it.
    pub fn load(dir: &Path, bundled: bool) -> Result<&'static Package, String> {
        let path = dir.join("plugin.toml");
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let manifest = Manifest::read(&text).map_err(|e| format!("{}: {e}", dir.display()))?;
        if !dir.join("plugin.wasm").is_file() && !(bundled && crate::together::Together::of(dir).is_some()) {
            return Err(format!("{}: there is no plugin.wasm", dir.display()));
        }
        let me: &'static Package = Box::leak(Box::new(Package {
            dir: dir.to_path_buf(),
            id: leak(&manifest.id),
            manifest,
            bundled,
            parts: OnceLock::new(),
            pool: Mutex::default(),
            offered: Mutex::default(),
        }));
        let _ = me.parts.set(Parts::of(me));
        Ok(me)
    }

    fn parts(&self) -> &Parts {
        self.parts.get().expect("set as it was loaded")
    }

    pub(crate) fn needs(&self) -> &Needs {
        &self.parts().needs
    }

    /// Start an instance looking at `place`.
    pub(crate) fn start(&self, place: &Place) -> Result<Instance, String> {
        let code = match self.bundled {
            true => crate::engine::shipped(&self.dir)?,
            false => crate::engine::compiled(&self.dir.join("plugin.wasm"))?,
        };
        Instance::start(self.id, &code, place, self.needs(), self.parts().uses)
    }

    /// Start it and ask what it is, to know that it runs here and is the plugin its `plugin.toml`
    /// says. A release's package must also have the compiled code it came with in use.
    pub fn try_out(&self) -> Result<(), String> {
        if self.bundled {
            crate::engine::check_shipped(&self.dir)?;
        }
        let call = Call::new(&NO_VAULT, None, LONG);
        let said = self
            .call(&call, |p, s| p.plugin()?.call_manifest(s))
            .map_err(|e| self.failed(e))?;
        match Manifest::read(&said)? == self.manifest {
            true => Ok(()),
            false => Err(format!(
                "{}: plugin.toml isn't what the plugin says of itself",
                self.id
            )),
        }
    }

    /// Stop its instances and free their memory. The next call starts another.
    pub fn stop(&self) {
        let idle = {
            let mut pool = lock(&self.pool);
            pool.stops += 1;
            std::mem::take(&mut pool.idle)
        };
        drop(idle);
    }

    /// Make a call on an instance nothing else is using.
    fn call<T>(
        &self,
        call: &Call,
        f: impl FnOnce(&Exports, &mut Ctx) -> wasmtime::Result<T>,
    ) -> Result<T, Broken> {
        self.call_at(Place::of(call), call, f)
    }

    fn call_at<T>(
        &self,
        mut place: Place,
        call: &Call,
        f: impl FnOnce(&Exports, &mut Ctx) -> wasmtime::Result<T>,
    ) -> Result<T, Broken> {
        /// Counts a call out again, however it ends.
        struct Busy<'a>(&'a Mutex<Pool>);
        impl Drop for Busy<'_> {
            fn drop(&mut self) {
                lock(self.0).busy -= 1;
            }
        }
        place.make(self.needs(), call.makes)?;
        let (kept, stops) = {
            let mut pool = lock(&self.pool);
            if pool.busy >= MOST {
                return Err("too many calls into it are running already".to_string().into());
            }
            pool.busy += 1;
            let i = pool.idle.iter().rposition(|(p, _)| *p == place);
            (i.map(|i| pool.idle.remove(i).1), pool.stops)
        };
        let _busy = Busy(&self.pool);
        let mut instance = match kept {
            Some(i) => i,
            None => self.start(&place)?,
        };
        let answer = instance.run(call, f);
        // A folder the user pointed at is for that one import.
        if !instance.is_broken() && place.lent.is_empty() {
            let mut pool = lock(&self.pool);
            if pool.stops == stops {
                pool.idle.push((place, instance));
                let spare = (pool.idle.len() > KEEP).then(|| pool.idle.remove(0));
                drop(pool);
                drop(spare);
            }
        }
        answer
    }

    /// `the plugin 'ties': it crashed (..)`, for errors shown on their own.
    pub(crate) fn failed(&self, e: Broken) -> String {
        format!("the plugin '{}' failed: {}", self.id, e.why)
    }

    /// A call whose own answer may be an error too.
    fn ask<T>(
        &self,
        call: &Call,
        f: impl FnOnce(&Exports, &mut Ctx) -> wasmtime::Result<Result<T, String>>,
    ) -> Result<T, String> {
        self.call(call, f).map_err(|e| self.failed(e))?
    }

    /// A change it gave back, if it may make it.
    fn change(&self, vault: &Vault, change: wt::Change) -> Result<Change, String> {
        self.vetted(vault, from_change(change))
    }

    pub(crate) fn vetted(&self, vault: &Vault, change: Change) -> Result<Change, String> {
        crate::scope::checked(vault, self.needs(), change)
            .map_err(|why| format!("the plugin '{}': {why}", self.id))
    }

    fn command(&self, cx: &CommandCx, words: &[String]) -> Result<String, String> {
        let spec = self.manifest.commands.iter().find(|c| c.name == cx.command);
        let call = Call {
            dry_run: cx.dry_run,
            makes: spec.is_some_and(|c| makes(c, words)),
            writer: Some((cx.writer, Terms::new(cx.dry_run, cx.force))),
            ..Call::new(cx.vault, cx.schema, LONG)
        };
        // The files and folders its words name are lent to it, and nothing else outside the vault is.
        let paths = spec
            .and_then(|c| c.args.as_ref())
            .map(|a| a.paths(words))
            .unwrap_or_default();
        let named: Vec<PathBuf> = paths.iter().map(|&(i, at)| words[i][at..].into()).collect();
        let lent = Lending::of(&named)?;
        let mut words = words.to_vec();
        for (&(i, at), inside) in paths.iter().zip(&lent.inside) {
            words[i].replace_range(at.., inside);
        }
        let place = Place {
            lent: lent.folders.clone(),
            ..Place::of(&call)
        };
        let asked = out::commands::Call {
            name: cx.command.into(),
            words,
            json: cx.json,
            dry_run: cx.dry_run,
            force: cx.force,
            quiet: cx.quiet,
            more: Vec::new(),
        };
        let real = place.clone();
        let outside = |text: &str| real.outside(&lent.outside(text, cx.json), cx.json);
        let a = self
            .call_at(place, &call, |p, s| p.commands()?.call_run(s, &asked))
            .map_err(|e| self.failed(e))?
            .map_err(|e| outside(&e))?;
        lent.give_back()?;
        a.errors.iter().for_each(|line| cx.warn(outside(line)));
        cx.exit.set(a.exit);
        Ok(outside(&a.text))
    }

    fn offers(&self, cx: &ActionCx) -> bool {
        let place = spot(cx, |rel| rel.to_string());
        let message = cx.finding.map(|f| f.message.clone());
        let here: Spot = (
            cx.vault.stamp(),
            place.note.clone(),
            place.selection,
            message.clone(),
        );
        let mut last = lock(&self.offered);
        if last.as_ref().is_none_or(|(at, _)| *at != here) {
            let call = Call::new(cx.vault, cx.schema, QUICK);
            let ids = self.call(&call, |p, s| {
                p.actions()?.call_offered(s, &place, message.as_deref())
            });
            let ids = ids.unwrap_or_else(|e| {
                hook::note_trouble("actions", self.id, e.why);
                Vec::new()
            });
            *last = Some((here, ids));
        }
        last.as_ref()
            .is_some_and(|(_, ids)| ids.iter().any(|id| id == cx.action))
    }

    fn act(&self, cx: &ActionCx, ops: &mut Ops) -> Result<String, String> {
        // It must see what this change already holds, or it would answer about older text.
        let vault = ops.so_far();
        let place = spot(cx, |rel| ops.follow(rel));
        let message = cx.finding.map(|f| f.message.as_str());
        let call = Call::new(&vault, cx.schema, QUICK);
        let (line, change) = self.ask(&call, |p, s| p.actions()?.call_run(s, cx.action, &place, message))?;
        ops.stage(self.change(&vault, change)?)?;
        Ok(line)
    }

    fn job(&self, cx: &JobCx, json: &str) -> Result<Answer, String> {
        let call = Call {
            writer: Some((cx.writer, Terms::default())),
            tell: Some(cx.tell),
            makes: true,
            ..Call::new(cx.vault, cx.schema, JOB)
        };
        let picked = Lending::of(cx.picked)?;
        let place = Place {
            lent: picked.folders.clone(),
            ..Place::of(&call)
        };
        let real = place.clone();
        let outside = |text: &str| real.outside(&picked.outside(text, false), false);
        let done = self
            .call_at(place, &call, |p, s| {
                p.jobs()?.call_run(s, cx.job, json, &picked.inside)
            })
            .map_err(|e| self.failed(e))?
            .map_err(|e| outside(&e))?;
        picked.give_back()?;
        let mut answer = Answer::new(outside(&done.line));
        answer.json = done.json;
        Ok(answer)
    }

    fn build(&self, cx: &BuildCx, ops: &mut Ops) -> Result<Vec<String>, String> {
        let vault = ops.so_far();
        let asked = out::build_steps::Build {
            step: cx.step.into(),
            steps: cx.steps.iter().map(|s| s.to_string()).collect(),
            notes: cx.notes.to_vec(),
            dry_run: cx.dry_run,
            more: Vec::new(),
        };
        let call = Call {
            dry_run: cx.dry_run,
            makes: true,
            ..Call::new(&vault, ops.schema(), LONG)
        };
        let (lines, change) = self.ask(&call, |p, s| p.build_steps()?.call_run(s, &asked))?;
        ops.stage(self.change(&vault, change)?)?;
        Ok(lines)
    }

    fn export(&self, cx: &ExportCx) -> Result<Vec<OutFile>, String> {
        let vault = visibility::for_reader(cx.vault, cx.reader);
        let asked = out::exporters::Request {
            name: cx.exporter.into(),
            notes: cx.notes.iter().map(|&i| cx.vault.notes[i].rel.clone()).collect(),
            bundle: cx.bundle.into(),
            options: cx.options.clone().into_iter().collect(),
            more: Vec::new(),
        };
        let call = Call {
            reader: cx.reader,
            ..Call::new(&vault, cx.schema, LONG)
        };
        let files = self.ask(&call, |p, s| p.exporters()?.call_run(s, &asked))?;
        Ok(files
            .into_iter()
            .map(|f| OutFile::new(f.path, f.contents))
            .collect())
    }

    fn import(&self, cx: &ImportCx) -> Result<Vec<Imported>, String> {
        let io = |e: std::io::Error| format!("{}: {e}", cx.source.display());
        let source = cx.source.canonicalize().map_err(io)?;
        let name = source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        // One file goes by itself into a folder of its own, so that its neighbours stay unseen.
        let alone;
        let (folder, inside) = if source.is_dir() {
            (source.clone(), "/source".to_string())
        } else {
            alone = tempfile::tempdir().map_err(io)?;
            std::fs::copy(&source, alone.path().join(&name)).map_err(io)?;
            (alone.path().to_path_buf(), format!("/source/{name}"))
        };
        let call = Call::new(cx.vault, cx.schema, LONG);
        let place = Place {
            lent: vec![(folder, "/source".into(), false)],
            ..Place::of(&call)
        };
        let asked = out::importers::Request {
            name: cx.importer.into(),
            source: inside,
            options: cx.options.clone().into_iter().collect(),
            more: Vec::new(),
        };
        let notes = self
            .call_at(place, &call, |p, s| p.importers()?.call_run(s, &asked))
            .map_err(|e| self.failed(e))??;
        Ok(notes
            .into_iter()
            .map(|n| {
                let mut note = Imported::new(n.name);
                note.traits = n.traits;
                note.folder = n.folder;
                note.fields = n.fields;
                note.body = n.body;
                let texts = |name: &str| {
                    n.more.iter().find_map(|p| match &p.value {
                        wt::Value::Texts(t) if p.name == name => Some(t.clone()),
                        _ => None,
                    })
                };
                let [from, names] = lorewright_plugin_wire::PICTURES.map(|p| texts(p).unwrap_or_default());
                note.pictures = from
                    .into_iter()
                    .zip(names)
                    .map(|(f, n)| Picture::new(f, n))
                    .collect();
                note
            })
            .collect())
    }

    fn render(&self, language: &str, code: &str) -> Result<String, String> {
        let call = Call::new(&NO_VAULT, None, QUICK);
        self.ask(&call, |p, s| p.renderers()?.call_run(s, language, code))
    }

    fn complete(&self, name: &str, cx: &CompleteCx) -> Vec<Completion> {
        let vault = cx.vault.unwrap_or(&NO_VAULT);
        let note = cx.note.and_then(|n| match vault.resolve(n)? {
            lorewright_core::vault::Target::Note(i) => Some(vault.notes[i].rel.as_str()),
            _ => None,
        });
        let call = Call {
            note,
            ..Call::new(vault, cx.schema, SAVE)
        };
        let list = self.call(&call, |p, s| {
            p.completions()?.call_run(s, name, cx.line, cx.frontmatter)
        });
        match list {
            Ok(list) => list
                .into_iter()
                .map(|c| Completion::new(c.label, c.insert, c.replace as usize).detail(c.detail))
                .collect(),
            Err(e) => {
                hook::note_trouble("complete", self.id, e.why);
                Vec::new()
            }
        }
    }

    fn hides(&self, body: &str) -> Vec<Hidden> {
        let call = Call::new(&NO_VAULT, None, QUICK);
        let list = self.ask(&call, |p, s| p.visibility()?.call_run(s, body));
        match list {
            Ok(list) => list
                .into_iter()
                .map(|h| Hidden::new(h.start as usize..h.end as usize, from_trust(h.level)))
                .collect(),
            Err(why) => {
                hook::note_trouble("visibility", self.id, format!("{why}; the whole note is hidden"));
                // A keeper of secrets that can't answer keeps them all.
                vec![Hidden::new(0..body.split('\n').count(), Trust::Shared)]
            }
        }
    }

    fn at_hook(&self, cx: &HookCx, text: Option<&str>, vault: &Vault) -> Result<out::hooks::Answer, String> {
        let asked = out::hooks::Moment {
            point: cx.point.into(),
            files: cx.files.to_vec(),
            edits: cx.edits.iter().cloned().map(to_edit).collect(),
            text: text.map(str::to_string),
            more: Vec::new(),
        };
        let saving = [hook::NOTE_BEFORE_SAVE, hook::NOTE_SAVING].contains(&cx.point);
        let limit = if saving { SAVE } else { QUICK };
        self.ask(&Call::new(vault, cx.schema, limit), |p, s| {
            p.hooks()?.call_run(s, &asked)
        })
    }

    fn pipeline(&self, cx: &HookCx, text: &mut String) -> Result<(), String> {
        match self.at_hook(cx, Some(text), cx.vault.unwrap_or(&NO_VAULT))? {
            out::hooks::Answer::Text(t) => *text = t,
            out::hooks::Answer::Pass => {}
            _ => {
                return Err(format!(
                    "{} changes text, and it answered something else",
                    cx.point
                ));
            }
        }
        Ok(())
    }

    fn gate(&self, cx: &HookCx, on_failure: OnFailure) -> Result<(), String> {
        match self.at_hook(cx, None, cx.vault.unwrap_or(&NO_VAULT)) {
            Ok(out::hooks::Answer::Refuse(why)) => Err(why),
            Ok(out::hooks::Answer::Pass) => Ok(()),
            // No answer isn't a no: refused or let through as the point and the handler say.
            Ok(_) => cx.gate_failed(on_failure, "failed (a gate refuses or passes)"),
            Err(why) => cx.gate_failed(on_failure, &format!("failed ({why})")),
        }
    }

    fn event(&self, cx: &HookCx, ops: &mut Ops) -> Result<(), String> {
        let vault = ops.so_far();
        match self.at_hook(cx, None, &vault)? {
            out::hooks::Answer::Change(c) => ops.stage(self.change(&vault, c)?),
            out::hooks::Answer::Pass => Ok(()),
            _ => Err(format!(
                "{} is an event, and it answered something else",
                cx.point
            )),
        }
    }

    fn answer(&self, contract: &str, seat: &Seat, function: &str, json: &str) -> Result<String, Problem> {
        let call = Call {
            reader: seat.reader,
            dry_run: seat.dry_run,
            ..Call::new(seat.vault, seat.schema, LONG)
        };
        self.call(&call, |p, s| {
            p.provides()?.call_answer(s, contract, function, json)
        })
        .map_err(|e| Problem::Failed(self.failed(e)))?
        .map_err(from_problem)
    }

    /// What its rules find, those that this check runs. They run in one call, so that they can share their work.
    fn check(&self, cx: &Cx) -> Result<HashMap<String, Result<Vec<Finding>, String>>, Broken> {
        let kinds = self.manifest.rules.iter().map(|r| &r.kind);
        let rules: Vec<String> = kinds.filter(|k| cx.runs(k)).cloned().collect();
        let call = Call::new(cx.vault, Some(cx.schema), CHECK);
        let found = self.call(&call, |p, s| p.checks()?.call_run(s, &rules))?;
        Ok(found
            .into_iter()
            .map(|(rule, found)| (rule, found.map(|list| list.into_iter().map(finding).collect())))
            .collect())
    }
}

/// Files and folders from outside the vault, lent to a plugin for one call. A folder is lent as it is; a
/// file goes by itself in a folder of its own, so that its neighbours stay unseen, and what the plugin
/// makes of it is copied back.
pub(crate) struct Lending {
    /// As the plugin sees each, in the order given.
    pub inside: Vec<String>,
    pub folders: Vec<(PathBuf, String, bool)>,
    /// Files: the copy, when it was made, and the real one.
    files: Vec<(PathBuf, Option<std::time::SystemTime>, PathBuf)>,
    names: Vec<(String, String)>,
    _made: Vec<tempfile::TempDir>,
}

impl Lending {
    pub fn of(paths: &[PathBuf]) -> Result<Lending, String> {
        let mut out = Lending {
            inside: Vec::new(),
            folders: Vec::new(),
            files: Vec::new(),
            names: Vec::new(),
            _made: Vec::new(),
        };
        for (i, path) in paths.iter().enumerate() {
            let bad = |e: std::io::Error| format!("{}: {e}", path.display());
            let mut inside = format!("/picked/{i}");
            let folder = if path.is_dir() {
                path.canonicalize().map_err(bad)?
            } else {
                let name = path
                    .file_name()
                    .ok_or_else(|| format!("{} isn't a file", path.display()))?;
                let made = tempfile::tempdir().map_err(bad)?;
                let copy = made.path().join(name);
                if path.exists() {
                    std::fs::copy(path, &copy).map_err(bad)?;
                }
                out.files.push((copy.clone(), changed(&copy), path.clone()));
                out.folders
                    .push((made.path().to_path_buf(), inside.clone(), true));
                inside = format!("{inside}/{}", name.to_string_lossy());
                out._made.push(made);
                out.names.push((inside.clone(), path.display().to_string()));
                out.inside.push(inside);
                continue;
            };
            out.folders.push((folder, inside.clone(), true));
            out.names.push((inside.clone(), path.display().to_string()));
            out.inside.push(inside);
        }
        Ok(out)
    }

    /// Put files the plugin wrote where the user picked.
    pub fn give_back(&self) -> Result<(), String> {
        for (copy, then, real) in &self.files {
            let bad = |e: std::io::Error| format!("{}: {e}", real.display());
            // As it is itself, not what a link there leads to: that could be any file on the computer.
            let Ok(kind) = copy.symlink_metadata().map(|m| m.file_type()) else {
                continue;
            };
            if kind.is_symlink() {
                return Err(format!("{}: the plugin left a link in its place", real.display()));
            }
            if kind.is_file() && changed(copy) != *then {
                put(copy, real).map_err(bad)?;
            } else if kind.is_dir() {
                // It wasn't there, and the plugin made a folder of it.
                std::fs::create_dir_all(real).map_err(bad)?;
                for made in lorewright_core::walk::files(copy, |_, _| true).map_err(bad)? {
                    let to = real.join(made.strip_prefix(copy).unwrap_or(&made));
                    put(&made, &to).map_err(|e| format!("{}: {e}", to.display()))?;
                }
            }
        }
        Ok(())
    }

    /// What the plugin says, with the real names of what it was lent.
    pub fn outside(&self, text: &str, json: bool) -> String {
        self.names.iter().fold(text.to_string(), |t, (inside, real)| {
            rename(&t, inside, real, json)
        })
    }
}

fn put(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(folder) = to.parent().filter(|f| !f.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::copy(from, to).map(|_| ())
}

fn changed(p: &Path) -> Option<std::time::SystemTime> {
    p.metadata().ok()?.modified().ok()
}

/// Whether a command run with these words may write something.
fn makes(c: &CommandSpec, words: &[String]) -> bool {
    let reads = Effect::Reads.name();
    let flagged = |flag: &Option<String>| flag.as_ref().is_none_or(|f| words.contains(f));
    (c.effect != reads && flagged(&c.effect_flag))
        || (c.effects.iter()).any(|[name, effect, _]| effect != reads && words.contains(name))
}

/// Where an action acts, with its note's path as `now` says it is.
fn spot(cx: &ActionCx, now: impl Fn(&str) -> String) -> out::actions::Place {
    out::actions::Place {
        note: cx.note.map(|i| now(&cx.vault.notes[i].rel)),
        selection: cx.selection.as_ref().map(|r| (r.start as u32, r.end as u32)),
        more: Vec::new(),
    }
}

fn finding(f: out::checks::Finding) -> Finding {
    let mut finding = Finding::new(&f.note, f.message);
    finding.fixes = f
        .fixes
        .into_iter()
        .filter_map(|x| {
            Some(Fix::new(
                leak(&x.name),
                x.note,
                Fix::OPS.iter().copied().find(|o| *o == x.op)?,
                x.field,
                x.value,
            ))
        })
        .collect();
    finding.actions = f.actions.iter().map(|a| leak(a)).collect();
    finding.guess = f.guess;
    finding
}

/// One of a package's rules.
struct PackageRule {
    of: &'static Package,
    kind: &'static str,
    level: Level,
}

/// What a package found, or how it broke, for all of its rules in one check.
type Found = Arc<OnceLock<Result<HashMap<String, Result<Vec<Finding>, String>>, Broken>>>;

/// What each package found in one check, filled in by whichever of its rules comes first.
#[derive(Default)]
struct AllFound(Mutex<HashMap<&'static str, Found>>);

impl Rule for PackageRule {
    fn kind(&self) -> &'static str {
        self.kind
    }

    fn default_level(&self) -> Level {
        self.level
    }

    fn check(&self, cx: &Cx, out: &mut Vec<Finding>) {
        let all = cx.shared(|_| AllFound::default());
        let mine = lock(&all.0).entry(self.of.id).or_default().clone();
        match mine.get_or_init(|| self.of.check(cx)) {
            Ok(found) => match found.get(self.kind) {
                Some(Ok(list)) => out.extend(list.iter().cloned()),
                Some(Err(why)) => out.push(Finding::crash(format!("the plugin '{}': {why}", self.of.id))),
                None => out.push(Finding::crash(format!(
                    "the plugin '{}' said nothing about this rule",
                    self.of.id
                ))),
            },
            Err(e) => {
                let what = self.of.failed(e.clone());
                out.push(if e.late {
                    Finding::out_of_time(what)
                } else {
                    Finding::crash(what)
                });
            }
        }
    }
}

/// A closure kept for as long as the program runs, as plugins hold theirs.
macro_rules! keep {
    ($f:expr) => {
        Box::leak(Box::new($f))
    };
}

impl Parts {
    fn of(me: &'static Package) -> Parts {
        let m = &me.manifest;
        Parts {
            info: {
                let mut info = Info::new(
                    me.id,
                    leak(&m.name),
                    leak(&m.about),
                    Kind::named(&m.kind).unwrap_or(Kind::Tool),
                );
                info.on_by_default = m.on_by_default;
                info.experimental = m.experimental;
                info
            },
            requires: leak_list(&m.requires),
            order: Order::ANY.after(leak_list(&m.after)).before(leak_list(&m.before)),
            needs: m.needs.needs(),
            types: m.types.iter().map(|t| leak(t)).collect(),
            settings: m.settings.iter().map(|s| s.setting()).collect(),
            rules: m
                .rules
                .iter()
                .map(|r| {
                    let rule: &'static PackageRule = keep!(PackageRule {
                        of: me,
                        kind: leak(&r.kind),
                        level: r.level,
                    });
                    rule as &'static dyn CheckRule
                })
                .collect(),
            commands: m
                .commands
                .iter()
                .map(|c| {
                    c.command(keep!(
                        move |cx: &CommandCx, words: &[String]| me.command(cx, words)
                    ))
                })
                .collect(),
            actions: m
                .actions
                .iter()
                .map(|a| {
                    Action::new(
                        leak(&a.id),
                        a.label.clone(),
                        leak(&a.about),
                        keep!(move |cx: &ActionCx, ops: &mut Ops| me.act(cx, ops)),
                    )
                    .when(keep!(move |cx: &ActionCx| me.offers(cx)))
                })
                .collect(),
            jobs: m
                .jobs
                .iter()
                .map(|j| {
                    Job::new(
                        leak(&j.name),
                        leak(&j.about),
                        keep!(move |cx: &JobCx, json: &str| me.job(cx, json)),
                    )
                })
                .collect(),
            build_steps: m
                .build_steps
                .iter()
                .map(|s| {
                    BuildStep::new(
                        leak(&s.name),
                        leak(&s.about),
                        keep!(move |cx: &BuildCx, ops: &mut Ops| me.build(cx, ops)),
                    )
                    .parts(leak_list(&s.parts))
                })
                .collect(),
            exporters: m
                .exporters
                .iter()
                .map(|e| {
                    Exporter::new(
                        leak(&e.name),
                        leak(&e.about),
                        keep!(move |cx: &ExportCx| me.export(cx)),
                    )
                })
                .collect(),
            importers: m
                .importers
                .iter()
                .map(|e| {
                    Importer::new(
                        leak(&e.name),
                        leak(&e.about),
                        keep!(move |cx: &ImportCx| me.import(cx)),
                    )
                })
                .collect(),
            renderers: m
                .renderers
                .iter()
                .map(|r| {
                    Renderer::new(
                        leak(&r.name),
                        leak(&r.about),
                        keep!(move |language: &str, code: &str| me.render(language, code)),
                    )
                })
                .collect(),
            completers: m
                .completions
                .iter()
                .map(|name| Completer::new(leak(name), keep!(move |cx: &CompleteCx| me.complete(name, cx))))
                .collect(),
            callouts: m.callouts.iter().map(|c| c.callout()).collect(),
            points: m.points.iter().map(|p| p.point()).collect(),
            hooks: m
                .hooks
                .iter()
                .map(|h| {
                    let refuse = if h.refuse {
                        OnFailure::Refuse
                    } else {
                        OnFailure::Allow
                    };
                    let point = leak(&h.point);
                    Hook::new(
                        point,
                        match h.kind.as_str() {
                            "pipeline" => Handler::Pipeline(keep!(
                                move |cx: &HookCx, text: &mut String| me.pipeline(cx, text)
                            )),
                            "gate" => Handler::Gate(
                                keep!(
                                    move |cx: &HookCx| me.gate(cx, refuse.stricter(hook::on_failure(point)))
                                ),
                                refuse,
                            ),
                            _ => Handler::Event(keep!(move |cx: &HookCx, ops: &mut Ops| me.event(cx, ops))),
                        },
                    )
                })
                .collect(),
            uses: leak_list(&m.uses.iter().map(|u| u.name.clone()).collect::<Vec<_>>()),
            contracts: m
                .contracts
                .iter()
                .map(|c| {
                    let name = leak(&c.name);
                    Contract::new(name, leak(&c.version), leak(&c.about))
                        .pass_on(move |seat, function, json| me.answer(name, seat, function, json))
                })
                .collect(),
            panels: m
                .panels
                .iter()
                .map(|p| {
                    let role = leak(&p.role);
                    let keys: Vec<_> = p.keys.iter().map(|(k, c)| (leak(k), leak(c))).collect();
                    {
                        let mut spec = PanelSpec::new(
                            role,
                            leak(&p.title),
                            p.home,
                            keep!(move |cx: &lorewright_panel::Cx,
                                        saved|
                                  -> Box<dyn lorewright_panel::Panel> {
                                Box::new(Remote::open(me, role, cx, saved))
                            }),
                        );
                        spec.tip = leak(&p.tip);
                        spec.icon = leak(&p.icon);
                        spec.slots = p.slots.clone();
                        spec.takes = p.takes.clone();
                        spec.keys = Box::leak(keys.into_boxed_slice());
                        spec.was = leak_list(&p.was);
                        spec.block = leak(&p.block);
                        spec
                    }
                })
                .collect(),
            hides: m
                .hides
                .then(|| -> Hides { keep!(move |body: &str| me.hides(body)) }),
        }
    }
}

impl Plugin for Package {
    fn info(&self) -> Info {
        self.parts().info
    }
    fn is_package(&self) -> bool {
        !self.bundled
    }
    fn check_rules(&self) -> Vec<&'static dyn CheckRule> {
        self.parts().rules.clone()
    }
    fn commands(&self) -> Vec<Command> {
        self.parts().commands.clone()
    }
    fn recipes(&self) -> &'static str {
        leak(&self.manifest.recipes)
    }
    fn types(&self) -> Vec<&'static str> {
        self.parts().types.clone()
    }
    fn build_steps(&self) -> Vec<BuildStep> {
        self.parts().build_steps.clone()
    }
    fn exporters(&self) -> Vec<Exporter> {
        self.parts().exporters.clone()
    }
    fn callouts(&self) -> Vec<Callout> {
        self.parts().callouts.clone()
    }
    fn hides(&self) -> Option<Hides> {
        self.parts().hides
    }
    fn actions(&self) -> Vec<Action> {
        self.parts().actions.clone()
    }
    fn importers(&self) -> Vec<Importer> {
        self.parts().importers.clone()
    }
    fn renderers(&self) -> Vec<Renderer> {
        self.parts().renderers.clone()
    }
    fn completions(&self) -> Vec<Completer> {
        self.parts().completers.clone()
    }
    fn settings(&self) -> Vec<Setting> {
        self.parts().settings.clone()
    }
    fn panels(&self) -> Vec<PanelSpec> {
        self.parts().panels.clone()
    }
    fn jobs(&self) -> Vec<Job> {
        self.parts().jobs.clone()
    }
    fn needs(&self) -> Needs {
        self.parts().needs
    }
    fn order(&self) -> Order {
        self.parts().order
    }
    fn requires(&self) -> &'static [&'static str] {
        self.parts().requires
    }
    fn contracts(&self) -> Vec<Contract> {
        self.parts().contracts.clone()
    }
    fn hooks(&self) -> Vec<Hook> {
        self.parts().hooks.clone()
    }
    fn points(&self) -> Vec<Point> {
        self.parts().points.clone()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_never_handed_back() {
        let dir = tempfile::tempdir().unwrap();
        let (file, secret) = (dir.path().join("letter.txt"), dir.path().join("secret.txt"));
        std::fs::write(&file, "come soon").unwrap();
        std::fs::write(&secret, "mine").unwrap();
        let new = dir.path().join("new");
        let lent = Lending::of(&[file.clone(), new.clone()]).unwrap();
        // A folder made where there was nothing, with a link in it.
        let made = &lent.files[1].0;
        std::fs::create_dir(made).unwrap();
        std::fs::write(made.join("a.txt"), "a").unwrap();
        std::os::unix::fs::symlink(&secret, made.join("b.txt")).unwrap();
        lent.give_back().unwrap();
        assert!(new.join("a.txt").is_file());
        assert!(!new.join("b.txt").exists());
        let copy = &lent.files[0].0;
        std::fs::remove_file(copy).unwrap();
        std::os::unix::fs::symlink(&secret, copy).unwrap();
        assert!(lent.give_back().unwrap_err().contains("link"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "come soon");
    }
}
