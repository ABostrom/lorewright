//! The plugin's side of the sandbox: every exported function brings the copy of the vault up to date,
//! then calls the [`Plugin`] as Lorewright would natively.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lorewright_core::check::{self, Finding};
use lorewright_core::hook::HookCx;
use lorewright_core::ops::{self, Ops};
use lorewright_core::visibility::{Hidden, Hider, Idle, set_idle};
use lorewright_core::{Note, Schema, Vault, snapshot};
use lorewright_panel::{Around, Cx, Found, Panel, Taker, Takes};
use lorewright_plugin::contract::{self, Problem, Seat};
use lorewright_plugin::manifest::{CARDS, Manifest, cards_in, leak};
use lorewright_plugin::{
    ActionCx, Applied, BuildCx, CommandCx, ExportCx, Handler, ImportCx, JobCx, Outcome, Plugin, Plugins,
    Settings, Terms, Trust, Writer,
};

mod wit {
    wit_bindgen::generate!({
        path: "../plugin-wire/wit",
        world: "everything",
    });
}

mod wire {
    lorewright_plugin_wire::conversions! {
        types: super::wit::lorewright::plugin::types,
        panels: super::wit::exports::lorewright::plugin::panels
    }
}

use wire::*;
use wit::exports::lorewright::plugin as out;
use wit::lorewright::plugin as host;

unsafe extern "Rust" {
    fn __lorewright_plugin() -> (&'static dyn Plugin, &'static str);
}

fn exported() -> (&'static dyn Plugin, &'static str) {
    // SAFETY: `export!` defines it, once, in the crate being built.
    unsafe { __lorewright_plugin() }
}

fn me() -> &'static dyn Plugin {
    exported().0
}

/// The copy of the vault, and what the call being answered says about itself.
struct Here {
    vault: Vault,
    schema: Option<Schema>,
    call: host::context::Call,
    /// What a panel is told of the rest of the window.
    around: Around,
    /// The settings now installed.
    settings: Option<Vec<(String, String)>>,
    /// How callouts are shown, as it was told when it last installed.
    cards: Vec<String>,
}

thread_local! {
    static HERE: RefCell<Here> = RefCell::new(Here {
        vault: Vault::empty(),
        schema: None,
        call: host::context::Call {
            note: None,
            reader: host::types::Trust::Public,
            dry_run: false,
            today: String::new(),
            settings: Vec::new(),
            keepers_off: Vec::new(),
            props: Vec::new(),
        },
        settings: None,
        cards: Vec::new(),
        around: Around::default(),
    });
}

/// Get ready for a call and run it: the day, the settings and, when it reads the vault, the copy.
fn call<T>(reads_vault: bool, f: impl FnOnce(&Here) -> T) -> T {
    HERE.with(|h| {
        {
            let mut h = h.borrow_mut();
            let now = host::context::current();
            if h.call.keepers_off != now.keepers_off {
                keepers_off(&now.keepers_off);
            }
            h.call = now;
            ops::set_today(Some(h.call.today.clone()));
            let cards = cards(&h.call);
            if h.settings.as_ref() != Some(&h.call.settings) || h.cards != cards {
                install(&h.call.settings, &cards);
                h.settings = Some(h.call.settings.clone());
                h.cards = cards;
            }
            if reads_vault {
                h.catch_up();
            }
        }
        f(&h.borrow())
    })
}

/// How every plugin's callouts are shown, as the call says; nothing from a Lorewright before 2.1.
fn cards(call: &host::context::Call) -> Vec<String> {
    let told = call.props.iter().find(|p| p.name == CARDS);
    match told.map(|p| &p.value) {
        Some(host::types::Value::Texts(t)) => t.clone(),
        _ => Vec::new(),
    }
}

/// What Lorewright would install, with this plugin the only one there is but for how the others'
/// callouts are shown.
fn install(settings: &[(String, String)], cards: &[String]) {
    contract::set_outside(Box::new(Outside));
    let id = me().info().id;
    let mut on = Settings::default();
    on.plugins.insert(id.into(), true);
    let mut new = Plugins::alone(me()).installed(&on, None);
    if let Some(mine) = new.offers.settings.get_mut(id) {
        mine.values = settings.iter().cloned().collect();
    }
    let mut snapshot = new.into_snapshot();
    snapshot.hiders.push(Arc::new(Others { off: None }));
    if !cards.is_empty() {
        snapshot.cards = cards_in(cards);
    }
    snapshot::install(snapshot);
}

/// What other plugins hide, asked of Lorewright: so that text cut here is cut as it is outside.
struct Others {
    /// Only this one, which is off.
    off: Option<String>,
}

impl Hider for Others {
    fn hidden(&self, body: &str) -> Vec<Hidden> {
        host::vault::hides(body, self.off.as_deref())
            .into_iter()
            .map(|h| Hidden::new(h.start as usize..h.end as usize, from_trust(h.level)))
            .collect()
    }
}

/// Know which plugins that hide things are off.
fn keepers_off(list: &[(String, String)]) {
    let off = list.iter().map(|(id, name)| Idle {
        id: leak(id),
        name: leak(name),
        hider: Arc::new(Others {
            off: Some(id.clone()),
        }),
    });
    set_idle(off.collect());
}

impl Here {
    fn catch_up(&mut self) {
        if let Some(a) = host::desk::look() {
            let mut around = Around::default();
            around.takers = a
                .takers
                .into_iter()
                .map(|t| {
                    let takes = Takes::new(t.place, t.about);
                    Taker::new(t.role, if t.picked { takes.picked() } else { takes })
                })
                .collect();
            around.shared = a.shared.into_iter().collect();
            around.findings = a
                .findings
                .into_iter()
                .map(|p| {
                    let more = from_props(p.more);
                    let word = |name| more.text(name).unwrap_or_default();
                    Found::new(p.kind, p.message, p.warning).fix(word("id"), word("fix"))
                })
                .collect();
            around.views = serde_json::from_str(&a.views).unwrap_or_default();
            self.around = around;
        }
        let news = host::vault::catch_up();
        let changed = news.fresh
            || !news.notes.is_empty()
            || !news.gone.is_empty()
            || news.files.is_some()
            || news.planned.is_some()
            || news.types.is_some();
        if !changed {
            return;
        }
        let notes = news
            .notes
            .into_iter()
            .map(|n| Note::from_parts(n.path, n.frontmatter, n.fields, n.body_line as usize, n.body))
            .collect();
        if news.fresh {
            let files = news.files.unwrap_or_default();
            self.vault = Vault::assemble(PathBuf::from("/vault"), PathBuf::from(news.docs), notes, files);
            self.vault.or_read_from(host::vault::text);
        } else {
            self.vault.sync(notes, &news.gone);
            if let Some(files) = news.files {
                self.vault.set_files(files);
            }
        }
        if let Some(planned) = news.planned {
            self.vault.set_planned(planned);
        }
        if let Some(types) = news.types {
            self.schema = serde_json::from_str(&types).unwrap_or_else(|e| {
                host::context::log(&format!("can't read the vault's types: {e}"));
                None
            });
        }
    }

    fn schema(&self) -> Option<&Schema> {
        self.schema.as_ref()
    }

    /// The open note.
    fn note(&self) -> Option<usize> {
        self.vault.index_of(self.call.note.as_ref()?)
    }

    fn reader(&self) -> Trust {
        from_trust(self.call.reader)
    }

    fn root(&self) -> &Path {
        &self.vault.root
    }

    fn panel(&self) -> Cx<'_> {
        Cx::new(
            &self.vault,
            self.schema(),
            self.note().map(|i| &self.vault.notes[i]),
        )
        .with(&self.around)
    }

    /// Notes by path, in the order given.
    fn notes(&self, paths: &[String]) -> Vec<usize> {
        let at: std::collections::HashMap<&str, usize> = self
            .vault
            .notes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.rel.as_str(), i))
            .collect();
        paths.iter().filter_map(|p| at.get(p.as_str()).copied()).collect()
    }
}

fn missing(what: &str, name: &str) -> String {
    format!("this plugin has no {what} '{name}'")
}

/// Contracts other plugins provide.
struct Outside;

impl contract::Outside for Outside {
    fn ask(&self, contract: &str, version: &str, function: &str, json: &str) -> Result<String, Problem> {
        host::contracts::ask(contract, version, function, json).map_err(from_problem)
    }

    fn ask_all(&self, contract: &str, version: &str, function: &str, json: &str) -> Vec<(String, String)> {
        host::contracts::ask_all(contract, version, function, json)
    }
}

/// Lorewright checks and writes changes.
struct HostWriter;

impl Writer for HostWriter {
    fn apply(
        &self,
        _: &Vault,
        _: Option<&Schema>,
        change: ops::Change,
        terms: Terms,
    ) -> Result<Applied, String> {
        let terms = host::vault::Terms {
            dry_run: terms.dry_run,
            force: terms.force,
            more: Vec::new(),
        };
        let a = host::vault::apply(&to_change(change), &terms)?;
        let mut applied = Applied::default();
        applied.outcome = match a.outcome {
            host::vault::Outcome::Unchanged => Outcome::Unchanged,
            host::vault::Outcome::Shown => Outcome::Shown,
            host::vault::Outcome::Written => Outcome::Written,
            host::vault::Outcome::Refused => Outcome::Refused,
        };
        applied.why = a.why;
        applied.files = a.files;
        applied.diff = a.diff;
        applied.errors_before = a.errors_before as usize;
        applied.errors_after = a.errors_after as usize;
        Ok(applied)
    }
}

struct Kit;

impl out::plugin::Guest for Kit {
    fn manifest() -> String {
        let (plugin, version) = exported();
        Manifest::of(plugin, version).to_toml()
    }
}

impl out::checks::Guest for Kit {
    fn run(rules: Vec<String>) -> Vec<(String, Result<Vec<out::checks::Finding>, String>)> {
        call(true, |here| {
            let nothing = Schema::default();
            let cx = check::Cx::new(&here.vault, here.schema().unwrap_or(&nothing));
            let mine = me().check_rules();
            let run = |kind: &str| {
                let rule = mine.iter().find(|r| r.kind() == kind);
                let rule = rule.ok_or_else(|| missing("rule", kind))?;
                let mut found = Vec::new();
                rule.check(&cx, &mut found);
                Ok(found.into_iter().map(to_finding).collect())
            };
            rules
                .into_iter()
                .map(|kind| {
                    let found = run(&kind);
                    (kind, found)
                })
                .collect()
        })
    }
}

fn to_finding(f: Finding) -> out::checks::Finding {
    out::checks::Finding {
        note: f.rel,
        message: f.message,
        actions: f.actions.iter().map(|a| a.to_string()).collect(),
        fixes: f
            .fixes
            .into_iter()
            .map(|x| out::checks::Fix {
                name: x.name.into(),
                note: x.rel,
                op: x.op.into(),
                field: x.field,
                value: x.value,
            })
            .collect(),
        guess: f.guess,
        more: Vec::new(),
    }
}

impl out::commands::Guest for Kit {
    fn run(c: out::commands::Call) -> Result<out::commands::Answer, String> {
        call(true, |here| {
            let command = me().commands().into_iter().find(|x| x.name == c.name);
            let command = command.ok_or_else(|| missing("command", &c.name))?;
            let cx = CommandCx::new(here.root(), &here.vault, here.schema(), &c.name)
                .json(c.json)
                .dry_run(c.dry_run)
                .force(c.force)
                .quiet(c.quiet)
                .writer(&HostWriter);
            let text = (command.run)(&cx, &c.words);
            let errors = cx.warnings.take();
            match text {
                Ok(text) => Ok(out::commands::Answer {
                    text,
                    errors,
                    exit: cx.exit.get(),
                    more: Vec::new(),
                }),
                // What it had to say goes with the reason it failed.
                Err(why) => Err(errors.into_iter().chain([why]).collect::<Vec<_>>().join("\n")),
            }
        })
    }
}

/// An action's context, from where the user is.
fn acting<'a>(
    here: &'a Here,
    place: &out::actions::Place,
    finding: Option<&'a Finding>,
    id: &'a str,
) -> ActionCx<'a> {
    let note = place.note.as_ref().and_then(|n| here.vault.index_of(n));
    let mut cx = ActionCx::new(&here.vault, here.schema(), note, id);
    cx.selection = place.selection.map(|(a, b)| a as usize..b as usize);
    cx.finding = finding;
    cx
}

/// The finding an action mends, as far as the action needs it.
fn finding(place: &out::actions::Place, message: Option<String>) -> Option<Finding> {
    message.map(|m| Finding::new(place.note.as_deref().unwrap_or_default(), m))
}

impl out::actions::Guest for Kit {
    fn offered(place: out::actions::Place, message: Option<String>) -> Vec<String> {
        call(true, |here| {
            let f = finding(&place, message);
            me().actions()
                .into_iter()
                .filter(|a| (a.when)(&acting(here, &place, f.as_ref(), a.id)))
                .map(|a| a.id.to_string())
                .collect()
        })
    }

    fn run(
        id: String,
        place: out::actions::Place,
        message: Option<String>,
    ) -> Result<(String, host::types::Change), String> {
        call(true, |here| {
            let action = me().actions().into_iter().find(|a| a.id == id);
            let action = action.ok_or_else(|| missing("action", &id))?;
            let f = finding(&place, message);
            let mut ops = Ops::new(&here.vault, here.schema(), action.label.clone());
            let line = (action.run)(&acting(here, &place, f.as_ref(), &id), &mut ops)?;
            Ok((line, to_change(ops.into_change())))
        })
    }
}

impl out::jobs::Guest for Kit {
    fn run(name: String, json: String, picked: Vec<String>) -> Result<out::jobs::Done, String> {
        call(true, |here| {
            let job = me().jobs().into_iter().find(|j| j.name == name);
            let job = job.ok_or_else(|| missing("job", &name))?;
            let picked: Vec<PathBuf> = picked.into_iter().map(PathBuf::from).collect();
            let cx = JobCx::new(
                &here.vault,
                here.schema(),
                &name,
                &HostWriter,
                &picked,
                &host::context::progress,
            );
            let done = (job.run)(&cx, &json)?;
            Ok(out::jobs::Done {
                line: done.line,
                json: done.json,
                more: Vec::new(),
            })
        })
    }
}

impl out::build_steps::Guest for Kit {
    fn run(b: out::build_steps::Build) -> Result<(Vec<String>, host::types::Change), String> {
        call(true, |here| {
            let step = me().build_steps().into_iter().find(|s| s.name == b.step);
            let step = step.ok_or_else(|| missing("build step", &b.step))?;
            let steps: Vec<&str> = b.steps.iter().map(String::as_str).collect();
            let cx = BuildCx::new(&b.step, &steps, &b.notes, b.dry_run);
            let mut ops = Ops::new(&here.vault, here.schema(), "build");
            let lines = (step.run)(&cx, &mut ops)?;
            Ok((lines, to_change(ops.into_change())))
        })
    }
}

impl out::hooks::Guest for Kit {
    fn run(m: out::hooks::Moment) -> Result<out::hooks::Answer, String> {
        use out::hooks::Answer;
        call(true, |here| {
            let edits: Vec<_> = m.edits.into_iter().map(from_edit).collect();
            let mut cx = HookCx::new(&m.point);
            cx.plugin = me().info().id;
            cx.root = Some(here.root());
            cx.vault = Some(&here.vault);
            cx.schema = here.schema();
            cx.files = &m.files;
            cx.edits = &edits;
            let mut text = m.text;
            let mut ops = Ops::new(&here.vault, here.schema(), m.point.clone());
            for h in me().hooks().into_iter().filter(|h| h.point == m.point) {
                match h.run {
                    Handler::Pipeline(run) => run(&cx, text.get_or_insert_default())?,
                    Handler::Gate(run, _) => {
                        if let Err(why) = run(&cx) {
                            return Ok(Answer::Refuse(why));
                        }
                    }
                    Handler::Event(run) => run(&cx, &mut ops)?,
                }
            }
            Ok(match text {
                Some(t) => Answer::Text(t),
                None => match ops.into_change() {
                    c if c.is_empty() => Answer::Pass,
                    c => Answer::Change(to_change(c)),
                },
            })
        })
    }
}

impl out::visibility::Guest for Kit {
    fn run(body: String) -> Result<Vec<host::types::Hidden>, String> {
        call(false, |_| {
            let hides = me().hides().ok_or("this plugin hides nothing")?;
            Ok(hides(&body)
                .into_iter()
                .map(|h| host::types::Hidden {
                    start: h.lines.start as u32,
                    end: h.lines.end as u32,
                    level: to_trust(h.from),
                    more: Vec::new(),
                })
                .collect())
        })
    }
}

impl out::renderers::Guest for Kit {
    fn run(language: String, code: String) -> Result<String, String> {
        call(false, |_| {
            let mut mine = me().renderers().into_iter();
            let r = mine.find(|r| r.lang.eq_ignore_ascii_case(&language));
            (r.ok_or_else(|| missing("renderer for", &language))?.run)(&language, &code)
        })
    }
}

impl out::completions::Guest for Kit {
    fn run(name: String, line: String, frontmatter: bool) -> Vec<out::completions::Suggestion> {
        call(true, |here| {
            let Some(c) = me().completions().into_iter().find(|c| c.name == name) else {
                return Vec::new();
            };
            let mut cx = lorewright_core::complete::CompleteCx::new(&line);
            cx.plugin = me().info().id;
            cx.vault = Some(&here.vault);
            cx.schema = here.schema();
            cx.note = here.note().map(|i| here.vault.notes[i].stem.as_str());
            cx.frontmatter = frontmatter;
            (c.run)(&cx)
                .into_iter()
                .map(|s| out::completions::Suggestion {
                    label: s.label,
                    insert: s.insert,
                    replace: s.replace as u32,
                    detail: s.detail,
                    more: Vec::new(),
                })
                .collect()
        })
    }
}

impl out::exporters::Guest for Kit {
    fn run(r: out::exporters::Request) -> Result<Vec<host::types::File>, String> {
        call(true, |here| {
            let e = me().exporters().into_iter().find(|e| e.name == r.name);
            let e = e.ok_or_else(|| missing("exporter", &r.name))?;
            let notes = here.notes(&r.notes);
            let options = r.options.into_iter().collect();
            let cx = ExportCx::new(
                &here.vault,
                here.schema(),
                &notes,
                here.reader(),
                &r.bundle,
                &r.name,
                &options,
            );
            Ok((e.run)(&cx)?
                .into_iter()
                .map(|f| host::types::File {
                    path: f.path,
                    contents: f.contents,
                })
                .collect())
        })
    }
}

impl out::importers::Guest for Kit {
    fn run(r: out::importers::Request) -> Result<Vec<out::importers::Note>, String> {
        call(true, |here| {
            let i = me().importers().into_iter().find(|i| i.name == r.name);
            let i = i.ok_or_else(|| missing("importer", &r.name))?;
            let options = r.options.into_iter().collect();
            let cx = ImportCx::new(
                &here.vault,
                here.schema(),
                Path::new(&r.source),
                &options,
                &r.name,
            );
            Ok((i.run)(&cx)?
                .into_iter()
                .map(|n| out::importers::Note {
                    name: n.name,
                    traits: n.traits,
                    folder: n.folder,
                    fields: n.fields,
                    body: n.body,
                    more: lorewright_plugin_wire::PICTURES
                        .iter()
                        .zip([
                            n.pictures.iter().map(|p| p.from.clone()).collect(),
                            n.pictures.iter().map(|p| p.name.clone()).collect(),
                        ])
                        .filter(|_| !n.pictures.is_empty())
                        .map(|(name, texts)| host::types::Prop {
                            name: name.to_string(),
                            value: host::types::Value::Texts(texts),
                        })
                        .collect(),
                })
                .collect())
        })
    }
}

impl out::provides::Guest for Kit {
    fn answer(contract: String, function: String, json: String) -> Result<String, host::types::Problem> {
        call(true, |here| {
            let seat = Seat::new(&here.vault, here.schema())
                .reader(here.reader())
                .dry_run(here.call.dry_run);
            let c = me().contracts().into_iter().find(|c| c.name == contract);
            c.ok_or(Problem::Unavailable)
                .and_then(|c| c.run(&seat, &function, &json))
                .map_err(to_problem)
        })
    }
}

impl out::panels::Guest for Kit {
    type Panel = Open;
}

/// A panel that is open.
pub struct Open(RefCell<Box<dyn Panel>>);

impl out::panels::GuestPanel for Open {
    fn new(role: String, saved: out::panels::Saved) -> Self {
        call(true, |here| {
            let spec = me().panels().into_iter().find(|p| p.role == role);
            let spec = spec.unwrap_or_else(|| panic!("{}", missing("panel", &role)));
            Open(RefCell::new((spec.make)(&here.panel(), from_saved(saved))))
        })
    }

    fn view(&self) -> out::panels::Shown {
        call(true, |here| {
            let mut p = self.0.borrow_mut();
            out::panels::Shown {
                tree: to_nodes(p.view(&here.panel())),
                status: p.status().map(to_status),
                unsaved: p.unsaved(),
                more: Vec::new(),
            }
        })
    }

    fn layer(&self, canvas: String, layer: String) -> Vec<out::panels::Shape> {
        call(true, |here| {
            let shapes = self.0.borrow_mut().layer(&canvas, &layer, &here.panel());
            shapes.into_iter().map(to_shape).collect()
        })
    }

    fn rows(&self, key: String, start: u32, end: u32) -> Vec<Vec<out::panels::Node>> {
        call(true, |here| {
            let range = start as usize..end as usize;
            let rows = self.0.borrow_mut().rows(&key, range, &here.panel());
            rows.into_iter().map(to_nodes).collect()
        })
    }

    fn keys(&self, key: String, start: u32, end: u32) -> Vec<String> {
        call(true, |here| {
            let range = start as usize..end as usize;
            self.0.borrow_mut().keys(&key, range, &here.panel())
        })
    }

    fn blob(&self, name: String) -> Vec<u8> {
        call(true, |here| self.0.borrow_mut().blob(&name, &here.panel()))
    }

    fn event(&self, event: out::panels::Event) -> (Vec<out::panels::Request>, bool) {
        call(true, |here| {
            let mut cx = here.panel();
            self.0.borrow_mut().event(from_event(event), &mut cx);
            let (requests, redraw) = cx.finish();
            (requests.into_iter().map(to_request).collect(), redraw)
        })
    }

    fn save(&self) -> out::panels::Saved {
        to_saved(self.0.borrow().save())
    }
}

wit::export!(Kit with_types_in wit);
