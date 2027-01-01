//! One running copy of a plugin: what it may see, what it may call, and for how long.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use lorewright_core::{Schema, Vault, ops, snapshot, visibility};
use lorewright_panel::Around;
use lorewright_plugin::contract::{self, Problem, Seat};
use lorewright_plugin::{Needs, Outcome, Terms, Trust, Writer, manifest};
use wasmtime::component::{Component, HasSelf, InstancePre, Linker, ResourceTable};
use wasmtime::{Store, StoreLimits, StoreLimitsBuilder, UpdateDeadline};
use wasmtime_wasi::{FsPerms, WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};

use crate::engine::{TICK, engine};
use crate::news::Told;
use crate::wire::{from_change, to_problem, to_trust};
use crate::wit::Everything;
use crate::wit::exports::lorewright::plugin as out;
use crate::wit::lorewright::plugin as wit;

/// The most memory one instance may hold.
const MEMORY: usize = 1 << 30;
/// How much of what a plugin prints is kept: enough for a crash's message.
const PRINTED: usize = 16 << 10;

/// Hears a job's progress.
pub type Tell<'a> = dyn Fn(&str, Option<f32>) -> bool + 'a;

/// What a call is about, and whatever it may reach outside, lent for as long as it lasts.
#[derive(Clone, Copy)]
pub struct Call<'a> {
    pub vault: &'a Vault,
    pub schema: Option<&'a Schema>,
    /// The open note's path.
    pub note: Option<&'a str>,
    pub reader: Trust,
    /// The user asked to see what would happen, and nothing is to be written.
    pub dry_run: bool,
    /// How changes are written, and how the user asked for them to be, for the calls that may.
    pub writer: Option<(&'a dyn Writer, Terms)>,
    /// What the rest of the window has, for a panel.
    pub around: Option<&'a Around>,
    /// Hears how far a job has got, and says whether to go on.
    pub tell: Option<&'a Tell<'a>>,
    /// It may write in the folders it names, so one that isn't there yet is made for it.
    pub makes: bool,
    /// It is stopped after this long.
    pub limit: Duration,
}

impl<'a> Call<'a> {
    pub fn new(vault: &'a Vault, schema: Option<&'a Schema>, limit: Duration) -> Self {
        Call {
            vault,
            schema,
            note: None,
            reader: Trust::Full,
            dry_run: false,
            writer: None,
            around: None,
            tell: None,
            makes: false,
            limit,
        }
    }
}

/// Why a call has no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    pub why: String,
    /// It ran out of time, which may be the computer's fault and not the plugin's.
    pub late: bool,
}

impl From<String> for Broken {
    fn from(why: String) -> Self {
        Broken { why, late: false }
    }
}

/// Where an instance looks, and for whom. One that has answered for one level of trust never answers
/// for another: it could remember.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub root: PathBuf,
    /// The notes' folder, which is the root itself in a vault with no `docs`.
    pub docs: PathBuf,
    /// Only one that answers for a reader who may see everything sees files at all.
    pub reader: Trust,
    /// A dry run: it may write nowhere.
    pub dry_run: bool,
    /// The folders it may write that are there, and since when. An instance started before one was
    /// wouldn't see it.
    pub made: Vec<(&'static str, Option<SystemTime>)>,
    /// Folders outside the vault for one call: where each is, where the plugin sees it, and whether
    /// it may write there.
    pub lent: Vec<(PathBuf, String, bool)>,
}

impl Place {
    pub fn of(call: &Call) -> Place {
        Place {
            root: call.vault.root.clone(),
            docs: call.vault.docs.clone(),
            reader: call.reader,
            dry_run: call.dry_run,
            made: Vec::new(),
            lent: Vec::new(),
        }
    }

    /// See to the folders it may write, making them if it is about to.
    pub fn make(&mut self, needs: &Needs, make: bool) -> Result<(), String> {
        if self.reader != Trust::Full || self.root.as_os_str().is_empty() {
            return Ok(());
        }
        for f in needs.write {
            let real = self.root.join(f);
            if make && !self.dry_run {
                std::fs::create_dir_all(&real).map_err(|e| format!("{}: {e}", real.display()))?;
            }
            if let Ok(m) = real.metadata()
                && m.is_dir()
            {
                self.made.push((f, m.created().ok()));
            }
        }
        Ok(())
    }

    /// What the plugin says, with the vault where it really is. `json`: it is JSON, so what is put in
    /// must be written as JSON has it.
    pub fn outside(&self, text: &str, json: bool) -> String {
        rename(text, "/vault", &self.root.display().to_string(), json)
    }

    /// Where the plugin finds the notes' folder.
    fn docs_inside(&self) -> &'static str {
        if self.docs == self.root {
            "/vault"
        } else {
            "/vault/docs"
        }
    }

    /// The folders it sees, by where: read, or written too.
    fn folders(&self, needs: &Needs) -> Vec<(PathBuf, String, FsPerms)> {
        let mut out = Vec::new();
        for (real, inside, write) in &self.lent {
            let perms = if *write && !self.dry_run {
                FsPerms::ReadWrite
            } else {
                FsPerms::ReadOnly
            };
            out.push((real.clone(), inside.clone(), perms));
        }
        if self.reader != Trust::Full || self.root.as_os_str().is_empty() {
            return out;
        }
        let mut names: Vec<String> = [".types", ".lorewright"].map(String::from).to_vec();
        let all = needs.read.contains(&"*");
        if self.docs != self.root {
            names.push("docs".into());
        }
        if self.docs == self.root || all {
            // Never a hidden folder such as `.git`, whose settings can hold a password.
            for e in std::fs::read_dir(&self.root).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if !name.starts_with('.') && e.path().is_dir() {
                    names.push(name);
                }
            }
        }
        names.extend(needs.read.iter().filter(|f| **f != "*").map(|f| f.to_string()));
        names.retain(|n| !needs.write.contains(&n.as_str()));
        names.sort();
        names.dedup();
        let may = if self.dry_run {
            FsPerms::ReadOnly
        } else {
            FsPerms::ReadWrite
        };
        let write = needs.write.iter().map(|f| (f.to_string(), may));
        for (name, perms) in names.into_iter().map(|n| (n, FsPerms::ReadOnly)).chain(write) {
            let real = if name == "docs" {
                self.docs.clone()
            } else {
                self.root.join(&name)
            };
            if real.is_dir() {
                out.push((real, format!("/vault/{name}"), perms));
            }
        }
        out
    }
}

/// [`Call`] with its lifetimes taken off, to sit in the store while the call lasts.
#[derive(Clone, Copy)]
struct Lent {
    vault: *const Vault,
    schema: Option<*const Schema>,
    writer: Option<(*const dyn Writer, Terms)>,
    around: Option<*const Around>,
    tell: Option<*const Tell<'static>>,
    reader: Trust,
    dry_run: bool,
}

// SAFETY: a `Lent` is only in the store between the start and the end of one `Instance::run`, on the
// thread that runs it, and that function holds the borrows it was made from all the while.
unsafe impl Send for Lent {}

pub struct State {
    wasi: WasiCtx,
    table: ResourceTable,
    limits: StoreLimits,
    lent: Option<Lent>,
    /// How long Lorewright and other plugins took over what this call asked them. It isn't the
    /// plugin's time, so its deadline moves on by as much.
    owed: Duration,
    about: wit::context::Call,
    told: Told,
    told_around: Option<Around>,
    needs: Needs,
    uses: &'static [&'static str],
    docs: &'static str,
    id: &'static str,
}

impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

impl State {
    /// What the call may reach. Imports only run during a call, so it is always there; a plugin that
    /// finds a way round that gets an error.
    fn lent(&self) -> Result<Seat<'_>, String> {
        let l = self.lent.ok_or("no call is running")?;
        // SAFETY: see `Lent`.
        let (vault, schema) = unsafe { (&*l.vault, l.schema.map(|s| &*s)) };
        Ok(Seat::new(vault, schema).reader(l.reader).dry_run(l.dry_run))
    }

    /// Do something the plugin asked for, on Lorewright's time.
    fn hosting<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let start = Instant::now();
        let out = f(self);
        self.owed += start.elapsed();
        out
    }
}

impl wit::types::Host for State {}

impl wit::context::Host for State {
    fn current(&mut self) -> wit::context::Call {
        self.about.clone()
    }

    fn log(&mut self, line: String) {
        crate::note_log(self.id, line);
    }

    fn progress(&mut self, line: String, part: Option<f32>) -> bool {
        // SAFETY: see `Lent`.
        let tell = self.lent.and_then(|l| l.tell).map(|t| unsafe { &*t });
        tell.is_none_or(|t| t(&line, part))
    }
}

impl State {
    fn may_ask(&self, contract: &str) -> Result<(), Problem> {
        if self.uses.contains(&contract) {
            return Ok(());
        }
        Err(Problem::Failed(format!(
            "the plugin '{}' doesn't say that it uses '{contract}'",
            self.id
        )))
    }
}

impl wit::vault::Host for State {
    fn catch_up(&mut self) -> wit::vault::News {
        let Some(l) = self.lent else {
            return wit::vault::News {
                fresh: false,
                docs: String::new(),
                notes: Vec::new(),
                gone: Vec::new(),
                files: None,
                planned: None,
                types: None,
                more: Vec::new(),
            };
        };
        // SAFETY: see `Lent`.
        let (vault, schema) = unsafe { (&*l.vault, l.schema.map(|s| &*s)) };
        self.told.news(vault, schema, self.docs)
    }

    fn rows(&mut self, query: String, fields: Vec<String>) -> Result<Vec<wit::vault::Row>, String> {
        use lorewright_core::query;
        let seat = self.lent()?;
        let q = match query.trim() {
            "" => None,
            q => Some(query::parse(q)?),
        };
        let values = |n: &lorewright_core::Note, f: &String| match f.as_str() {
            "components" => n.traits.clone(),
            "name" => vec![n.stem.clone()],
            f => match n.field(f) {
                None | Some("") => Vec::new(),
                Some(raw) => {
                    let items = lorewright_core::fm::list_items(raw);
                    if items.is_empty() {
                        vec![raw.to_string()]
                    } else {
                        items
                    }
                }
            },
        };
        Ok(seat
            .vault
            .notes
            .iter()
            .filter(|n| q.as_ref().is_none_or(|q| query::matches(q, n, seat.schema)))
            .map(|n| wit::vault::Row {
                note: n.rel.clone(),
                fields: fields.iter().map(|f| values(n, f)).collect(),
                more: Vec::new(),
            })
            .collect())
    }

    fn text(&mut self, path: String) -> Option<String> {
        let seat = self.lent().ok().filter(|s| s.reader == Trust::Full)?;
        if seat.vault.index_of(&path).is_none() && !crate::scope::is_canvas(seat.vault, &path) {
            return None;
        }
        seat.vault.read_file(&path)
    }

    fn hides(&mut self, body: String, keeper_off: Option<String>) -> Vec<wit::types::Hidden> {
        let found = self.hosting(|s| match keeper_off {
            Some(id) => visibility::idle()
                .iter()
                .filter(|k| k.id == id)
                .flat_map(|k| k.hider.hidden(&body))
                .collect::<Vec<_>>(),
            // Its own it knows, and asking it again from inside its own call would go round.
            None => (snapshot::current().hiders.iter())
                .filter(|h| h.plugin() != s.id)
                .flat_map(|h| h.hidden(&body))
                .collect(),
        });
        found
            .into_iter()
            .map(|h| wit::types::Hidden {
                start: h.lines.start as u32,
                end: h.lines.end as u32,
                level: to_trust(h.from),
                more: Vec::new(),
            })
            .collect()
    }

    fn apply(
        &mut self,
        change: wit::types::Change,
        terms: wit::vault::Terms,
    ) -> Result<wit::vault::Applied, String> {
        self.hosting(|s| s.written(change, terms))
    }
}

impl State {
    fn written(
        &self,
        change: wit::types::Change,
        terms: wit::vault::Terms,
    ) -> Result<wit::vault::Applied, String> {
        let seat = self.lent()?;
        // SAFETY: see `Lent`.
        let writer = self.lent.and_then(|l| l.writer).map(|(w, t)| (unsafe { &*w }, t));
        let (writer, asked) = writer.ok_or("changes can only be made at once from a command or a job")?;
        // A dry run stays one whatever the plugin says, and only the user can force a change through.
        let terms = Terms::new(terms.dry_run || asked.dry_run, terms.force && asked.force);
        let change = crate::scope::checked(seat.vault, &self.needs, from_change(change))?;
        let a = writer.apply(seat.vault, seat.schema, change, terms)?;
        Ok(wit::vault::Applied {
            outcome: match a.outcome {
                Outcome::Unchanged => wit::vault::Outcome::Unchanged,
                Outcome::Shown => wit::vault::Outcome::Shown,
                Outcome::Written => wit::vault::Outcome::Written,
                Outcome::Refused => wit::vault::Outcome::Refused,
            },
            why: a.why,
            files: a.files,
            diff: a.diff,
            errors_before: a.errors_before as u32,
            errors_after: a.errors_after as u32,
            more: Vec::new(),
        })
    }
}

impl wit::desk::Host for State {
    fn look(&mut self) -> Option<wit::desk::Around> {
        // SAFETY: see `Lent`.
        let now = self.lent.and_then(|l| l.around).map(|a| unsafe { &*a })?;
        if self.told_around.as_ref() == Some(now) {
            return None;
        }
        self.told_around = Some(now.clone());
        Some(wit::desk::Around {
            takers: now
                .takers
                .iter()
                .map(|t| wit::desk::Taker {
                    role: t.role.clone(),
                    place: t.takes.place.clone(),
                    about: t.takes.about.clone(),
                    picked: t.takes.picked,
                    more: Vec::new(),
                })
                .collect(),
            shared: now.shared.clone().into_iter().collect(),
            findings: now
                .findings
                .iter()
                .map(|p| wit::desk::Found {
                    kind: p.kind.clone(),
                    message: p.message.clone(),
                    warning: p.warning,
                    more: match p.fix.is_empty() {
                        true => Vec::new(),
                        false => crate::wire::to_props(
                            lorewright_panel::Props::new()
                                .with("id", p.id.clone())
                                .with("fix", p.fix.clone()),
                        ),
                    },
                })
                .collect(),
            views: serde_json::to_string(&now.views).unwrap_or_default(),
            more: Vec::new(),
        })
    }
}

impl wit::contracts::Host for State {
    fn ask(
        &mut self,
        contract: String,
        version: String,
        function: String,
        json: String,
    ) -> Result<String, wit::types::Problem> {
        self.hosting(|s| {
            s.lent()
                .map_err(Problem::Failed)
                .and_then(|seat| s.may_ask(&contract).map(|()| seat))
                .and_then(|seat| contract::ask(&seat, &contract, &version, &function, &json))
                .map_err(to_problem)
        })
    }

    fn ask_all(
        &mut self,
        contract: String,
        version: String,
        function: String,
        json: String,
    ) -> Vec<(String, String)> {
        self.hosting(|s| {
            s.lent()
                .and_then(|seat| s.may_ask(&contract).map(|()| seat).map_err(|e| e.to_string()))
                .map(|seat| contract::ask_all(&seat, &contract, &version, &function, &json))
                .unwrap_or_default()
        })
    }
}

/// Keeps the end of what a plugin prints, which is where a crash says why.
#[derive(Clone, Default)]
struct Printed(Arc<Mutex<Vec<u8>>>);

impl Printed {
    fn add(&self, bytes: &[u8]) {
        let mut b = self.0.lock().unwrap_or_else(|e| e.into_inner());
        b.extend_from_slice(bytes);
        let over = b.len().saturating_sub(PRINTED);
        b.drain(..over);
    }

    fn take(&self) -> String {
        let b = std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()));
        String::from_utf8_lossy(&b).trim().to_string()
    }
}

impl wasmtime_wasi::cli::IsTerminal for Printed {
    fn is_terminal(&self) -> bool {
        false
    }
}

impl wasmtime_wasi::cli::StdoutStream for Printed {
    fn async_stream(&self) -> Box<dyn tokio::io::AsyncWrite + Send + Sync> {
        Box::new(self.clone())
    }
}

impl tokio::io::AsyncWrite for Printed {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        self.add(buf);
        std::task::Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}

/// The rustc panic message in what was printed, without where in the code it was.
fn panic_words(printed: &str) -> Option<&str> {
    let (_, after) = printed.rsplit_once("panicked at ")?;
    let (_, words) = after.split_once('\n')?;
    words.lines().next().filter(|l| !l.is_empty())
}

/// The interfaces a plugin has, each looked up by name. One built before an interface was added, or in
/// another language with only those it needs, goes without the rest.
macro_rules! exports {
    ($($name:ident),*) => {
        pub struct Exports { $($name: Result<out::$name::Guest, String>),* }

        impl Exports {
            fn of(pre: &InstancePre<State>, store: &mut Ctx, i: &wasmtime::component::Instance) -> wasmtime::Result<Self> {
                Ok(Exports {
                    $($name: match out::$name::GuestIndices::new(pre) {
                        Ok(at) => Ok(at.load(&mut *store, i)?),
                        Err(e) => Err(format!("{e:#}")),
                    }),*
                })
            }

            $(pub fn $name(&self) -> wasmtime::Result<&out::$name::Guest> {
                self.$name.as_ref().map_err(|why| wasmtime::Error::msg(why.clone()))
            })*
        }
    };
}
exports!(
    plugin,
    checks,
    commands,
    actions,
    jobs,
    build_steps,
    hooks,
    visibility,
    renderers,
    completions,
    exporters,
    importers,
    provides,
    panels
);

pub struct Instance {
    store: Store<State>,
    plugin: Exports,
    printed: Printed,
    broken: bool,
}

impl Instance {
    /// `uses`: the contracts it may ask for.
    pub fn start(
        id: &'static str,
        code: &Component,
        place: &Place,
        needs: &Needs,
        uses: &'static [&'static str],
    ) -> Result<Self, String> {
        let engine = engine();
        let mut linker: Linker<State> = Linker::new(engine);
        let link = |e: wasmtime::Error| format!("{e:#}");
        wasmtime_wasi::p2::add_to_linker_sync(&mut linker).map_err(link)?;
        Everything::add_to_linker::<State, HasSelf<State>>(&mut linker, |s| s).map_err(link)?;
        let printed = Printed::default();
        let mut wasi = WasiCtxBuilder::new();
        wasi.stdout(printed.clone()).stderr(printed.clone());
        for (real, inside, perms) in place.folders(needs) {
            wasi.preopened_dir(&real, &inside, perms)
                .map_err(|e| format!("{}: {e:#}", real.display()))?;
        }
        let state = State {
            wasi: wasi.build(),
            table: ResourceTable::new(),
            limits: StoreLimitsBuilder::new().memory_size(MEMORY).build(),
            lent: None,
            owed: Duration::ZERO,
            about: wit::context::Call {
                note: None,
                reader: wit::types::Trust::Public,
                dry_run: false,
                today: String::new(),
                settings: Vec::new(),
                keepers_off: Vec::new(),
                props: Vec::new(),
            },
            told: Told::default(),
            told_around: None,
            needs: *needs,
            uses,
            docs: place.docs_inside(),
            id,
        };
        let mut store = Store::new(engine, state);
        store.limiter(|s| &mut s.limits);
        store.epoch_deadline_callback(|mut s| {
            Ok(match std::mem::take(&mut s.data_mut().owed) {
                Duration::ZERO => UpdateDeadline::Interrupt,
                more => UpdateDeadline::Continue(ticks(more)),
            })
        });
        store.set_epoch_deadline(ticks(Duration::from_secs(10)));
        let mut start = || {
            let pre = linker.instantiate_pre(code)?;
            let instance = pre.instantiate(&mut store)?;
            Exports::of(&pre, &mut store, &instance)
        };
        let plugin = start().map_err(|e: wasmtime::Error| format!("it can't start: {e:#}"))?;
        Ok(Instance {
            store,
            plugin,
            printed,
            broken: false,
        })
    }

    /// It crashed or was stopped, and can't be used again.
    pub fn is_broken(&self) -> bool {
        self.broken
    }

    /// Make one call into the plugin: `f` gets its functions and the store to call them with.
    pub fn run<T>(
        &mut self,
        call: &Call,
        f: impl FnOnce(&Exports, &mut Ctx) -> wasmtime::Result<T>,
    ) -> Result<T, Broken> {
        if self.broken {
            return Err(Broken::from("it has stopped".to_string()));
        }
        // SAFETY: only the lifetimes change, and `Lent` says how long these are used for.
        let (writer, tell) = unsafe {
            (
                call.writer.map(|(w, terms)| {
                    let w = std::mem::transmute::<*const dyn Writer, *const (dyn Writer + 'static)>(w);
                    (w, terms)
                }),
                call.tell.map(|t| {
                    std::mem::transmute::<
                        *const dyn Fn(&str, Option<f32>) -> bool,
                        *const (dyn Fn(&str, Option<f32>) -> bool + 'static),
                    >(t)
                }),
            )
        };
        let state = self.store.data_mut();
        state.about = wit::context::Call {
            note: call.note.map(str::to_string),
            reader: to_trust(call.reader),
            dry_run: call.dry_run,
            today: ops::today(),
            settings: settings(state.id),
            keepers_off: visibility::idle()
                .iter()
                .filter(|k| k.id != state.id)
                .map(|k| (k.id.to_string(), k.name.to_string()))
                .collect(),
            props: vec![
                wit::types::Prop {
                    name: "lorewright".into(),
                    value: wit::types::Value::Text(manifest::API.into()),
                },
                wit::types::Prop {
                    name: manifest::CARDS.into(),
                    value: wit::types::Value::Texts(manifest::cards_out()),
                },
            ],
        };
        state.lent = Some(Lent {
            vault: call.vault,
            schema: call.schema.map(|s| s as *const Schema),
            writer,
            around: call.around.map(|a| a as *const Around),
            tell,
            reader: call.reader,
            dry_run: call.dry_run,
        });
        state.owed = Duration::ZERO;
        let limit = LIMIT.get().map_or(call.limit, |l| l.min(call.limit));
        self.store.set_epoch_deadline(ticks(limit));
        let out = {
            let (plugin, store) = (&self.plugin, &mut self.store);
            lorewright_core::crash::catch(|| f(plugin, store))
        };
        // Before anything else: what was lent is only there for the length of the call.
        self.store.data_mut().lent = None;
        let printed = self.printed.take();
        let trap = match out {
            Ok(Ok(t)) => {
                for line in printed.lines().filter(|l| !l.is_empty()) {
                    crate::note_log(self.store.data().id, line.to_string());
                }
                return Ok(t);
            }
            Ok(Err(trap)) => trap,
            Err(why) => {
                self.broken = true;
                return Err(format!("Lorewright failed while answering it ({why})").into());
            }
        };
        self.broken = true;
        let late = trap.downcast_ref::<wasmtime::Trap>() == Some(&wasmtime::Trap::Interrupt);
        let why = if late {
            format!("it took more than {} s and was stopped", limit.as_secs_f32())
        } else if let Some(words) = panic_words(&printed) {
            format!("it crashed ({words})")
        } else {
            format!("it crashed ({trap:#})")
        };
        Err(Broken { why, late })
    }
}

thread_local! {
    static LIMIT: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

/// Run `f` with no call into a plugin on this thread allowed longer than this.
pub fn with_limit<T>(limit: Duration, f: impl FnOnce() -> T) -> T {
    struct Back(Option<Duration>);
    impl Drop for Back {
        fn drop(&mut self) {
            LIMIT.set(self.0);
        }
    }
    let _back = Back(LIMIT.replace(Some(limit)));
    f()
}

/// The store, as the generated functions take it.
pub type Ctx = Store<State>;

/// The plugin's settings that aren't at their default.
fn settings(id: &str) -> Vec<(String, String)> {
    lorewright_plugin::offers()
        .and_then(|o| o.settings.get(id).cloned())
        .map(|s| s.values.into_iter().collect())
        .unwrap_or_default()
}

fn ticks(d: Duration) -> u64 {
    (d.as_millis() / TICK.as_millis()).max(1) as u64
}

/// `text` with the path `inside` as `real`, wherever it stands as a whole path or the start of one.
pub fn rename(text: &str, inside: &str, real: &str, json: bool) -> String {
    let real = if json {
        let quoted = serde_json::Value::from(real).to_string();
        quoted[1..quoted.len() - 1].to_string()
    } else {
        real.to_string()
    };
    let part_of_name = |c: char| c.is_alphanumeric() || "/_-.".contains(c);
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (at, _) in text.match_indices(inside) {
        let end = at + inside.len();
        let before = text[..at].chars().next_back();
        let after = text[end..].chars().next();
        if before.is_some_and(part_of_name) || after.is_some_and(|c| c.is_alphanumeric() || "_-".contains(c))
        {
            continue;
        }
        out.push_str(&text[done..at]);
        out.push_str(&real);
        done = end;
    }
    out.push_str(&text[done..]);
    out
}

#[cfg(test)]
mod tests {
    use super::rename;

    #[test]
    fn a_path_is_renamed_only_where_it_is_one() {
        let to = |text, json| rename(text, "/vault", r"C:\Lore", json);
        assert_eq!(
            to("wrote /vault/a.txt and '/vault'", false),
            r"wrote C:\Lore/a.txt and 'C:\Lore'"
        );
        assert_eq!(to(r#"{"out":"/vault/a"}"#, true), r#"{"out":"C:\\Lore/a"}"#);
        let other = "/vaults https://x.org/vault/a /vault-2 my/vault";
        assert_eq!(to(other, false), other);
    }
}
