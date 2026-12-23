//! The panel in its window: it shows the last tree the panel gave, sends it what the user does, and
//! carries on when the panel is slow or has crashed.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::Vault;
use lorewright_panel::{Click, Event, Mods, Node, PanelSpec, Props, Status, Value};
use lorewright_plugin_ui::{Handoff, HostEvent, MadeView, StatusButton, ViewId};

use crate::canvas::{self, Canvas};
use crate::control::Controls;
use crate::draw::Place;
use crate::env::{Env, Topics};
use crate::list::ListState;
use crate::over::Over;
use crate::runner::{Ask, LIMIT, Left, Runner, Said, Tree, World};
use crate::store;

/// How a panel is doing.
enum Up {
    /// There is no vault, so no panel either.
    Shut,
    Running,
    /// It crashed or took too long: why.
    Failed(String),
}

/// What waits until the panel has answered the event with the number beside it.
pub(crate) enum After {
    /// Press the button with this key.
    Press(String),
    /// Open the menu of this row or widget, here.
    Menu {
        list: Option<String>,
        on: String,
        at: Point<Pixels>,
    },
}

pub struct PanelView {
    pub(crate) spec: PanelSpec,
    pub(crate) env: Env,
    pub(crate) focus: FocusHandle,
    pub(crate) canvas_host: Rc<dyn canvas::Host>,
    up: Up,
    /// It has shown something since it was last started.
    shown: bool,
    runner: Option<Runner>,
    hearing: Option<Task<()>>,
    /// What the panel was last told of the app.
    pub(crate) world: Option<Arc<World>>,
    pub(crate) tree: Arc<Node>,
    /// The last event the tree answers.
    pub(crate) seq: u64,
    status: Option<Status>,
    unsaved: bool,
    slow: bool,
    watching: bool,
    saving: Option<Task<()>>,
    after: Vec<(u64, After)>,
    pub(crate) controls: Controls,
    pub(crate) lists: HashMap<String, ListState>,
    pub(crate) canvases: HashMap<String, Entity<Canvas>>,
    /// The panel's own pictures; None while one is asked for.
    pub(crate) blobs: HashMap<String, Option<Arc<Image>>>,
    /// The vault's pictures by file, and the file to draw for each; None while a smaller copy of one
    /// too large for the screen is being made.
    pub(crate) pictures: HashMap<PathBuf, Option<Arc<std::path::Path>>>,
    /// The callouts folded or opened by hand, by the place of the Markdown they are in.
    pub(crate) folds: HashMap<u64, crate::callouts::Folds>,
    pub(crate) over: Over,
    pub(crate) jobs: crate::ask::Jobs,
    /// The waits it asked for, by key.
    pub(crate) waits: HashMap<String, Task<()>>,
    /// Where it was last drawn, for what has to fit in it.
    pub(crate) bounds: Bounds<Pixels>,
    _subs: Vec<Subscription>,
}

impl PanelView {
    pub fn new(spec: PanelSpec, env: Env, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let me = cx.entity().downgrade();
        let handle = window.window_handle();
        let heard = me.clone();
        let host = env.host.clone();
        let hear = host.subscribe(
            cx,
            Box::new(move |ev, cx| {
                let heard = heard.clone();
                // Its window may be gone, and it with it.
                let _ = handle.update(cx, |_, window, cx| {
                    let _ = heard.update(cx, |v, cx| v.host_event(ev, window, cx));
                });
            }),
        );
        let topics = Topics::entity(cx);
        let shared = cx.subscribe(&topics, |v, _, topic: &Arc<str>, cx| v.topic_changed(topic, cx));
        let closed = cx.on_release(|v, cx| v.save(cx));
        let quits = cx.on_app_quit(|v, cx| {
            v.save(cx);
            let done = v.runner.as_ref().map(Runner::when_idle);
            let timer = cx.background_executor().clone();
            // The app waits for this, but only for a moment.
            async move {
                while done.as_ref().is_some_and(|idle| !idle()) {
                    timer.timer(Duration::from_millis(5)).await;
                }
            }
        });
        crate::keys::bind(&spec, cx);
        let mut v = PanelView {
            spec,
            env,
            focus: cx.focus_handle(),
            canvas_host: Rc::new(CanvasHost(me)),
            up: Up::Shut,
            shown: false,
            runner: None,
            hearing: None,
            world: None,
            tree: Arc::default(),
            seq: 0,
            status: None,
            unsaved: false,
            slow: false,
            watching: false,
            saving: None,
            after: Vec::new(),
            controls: Controls::default(),
            lists: HashMap::new(),
            canvases: HashMap::new(),
            blobs: HashMap::new(),
            pictures: HashMap::new(),
            folds: HashMap::new(),
            over: Over::default(),
            jobs: Default::default(),
            waits: HashMap::new(),
            bounds: Bounds::default(),
            _subs: vec![hear, shared, closed, quits],
        };
        v.start(false, window, cx);
        v
    }

    /// Make the panel, for the vault that is open. `afresh`: without what it kept, for a panel
    /// that can't get past it.
    pub(crate) fn start(&mut self, afresh: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.over.close_all(window, cx);
        self.runner = None;
        self.hearing = None;
        self.saving = None;
        self.shown = false;
        self.slow = false;
        self.seq = 0;
        self.after.clear();
        self.controls = Controls::default();
        self.lists.clear();
        self.canvases.clear();
        self.blobs.clear();
        self.waits.clear();
        self.status = None;
        self.unsaved = false;
        self.tree = Arc::default();
        self.up = Up::Shut;
        self.world = self.env.world(cx).map(Arc::new);
        cx.notify();
        let Some(world) = self.world.clone() else { return };
        let (role, plugin, root) = (self.spec.role, self.env.plugin, &world.vault.root);
        let keeps = self.env.keeps.as_ref().filter(|_| self.env.inline.is_none());
        let (left, keep) = match keeps {
            Some(dir) => (
                match afresh {
                    true => Left::default(),
                    false => store::load(dir, root, role, plugin),
                },
                store::keep(dir, root, role, plugin),
            ),
            None => {
                let mut left = Left::default();
                if let Some(block) = &self.env.inline {
                    let props = Props::new().with("block", block.text.clone());
                    left.shared = props.with("note", block.note.clone());
                }
                (left, Arc::new(|_: &Left| {}) as _)
            }
        };
        self.controls.cameras = left.cameras.clone();
        let (runner, said) = Runner::start(role, self.spec.make, left, world, keep);
        self.runner = Some(runner);
        self.up = Up::Running;
        self.hearing = Some(cx.spawn_in(window, async move |this, cx| {
            while let Ok(said) = said.recv().await {
                let heard = this.update_in(cx, |v, window, cx| v.hear(said, window, cx));
                if heard.is_err() {
                    break;
                }
            }
        }));
        self.watch(cx);
    }

    /// Ask the panel something; 0 when there is none to ask.
    pub(crate) fn ask(&mut self, ask: Ask, cx: &mut Context<Self>) -> u64 {
        let Some(runner) = &mut self.runner else { return 0 };
        let seq = runner.ask(ask);
        self.watch(cx);
        seq
    }

    pub fn send(&mut self, mut event: Event, cx: &mut Context<Self>) -> u64 {
        if let Event::Dropped(d) = &mut event {
            // The panel gets a name for each file, and only a job the path.
            for item in &mut d.items {
                if let Some(path) = item.strip_prefix("file:") {
                    *item = format!("file:{}", self.jobs.name_for(path.into()));
                }
            }
        }
        // What it leads to should see what was typed: a click doesn't take the keyboard out of a box.
        match &event {
            Event::Clicked(c) => self.finish_all(Some(&c.key), cx),
            Event::Selected { .. } | Event::Opened { .. } | Event::Dropped(_) => self.finish_all(None, cx),
            _ => {}
        }
        self.ask(Ask::Event(event, None), cx)
    }

    /// Tell it of an event that comes with a change in what it can see.
    pub(crate) fn tell(&mut self, event: Event, cx: &mut Context<Self>) -> u64 {
        let Some(world) = self.env.world(cx).map(Arc::new) else {
            return 0;
        };
        self.world = Some(world.clone());
        self.ask(Ask::Event(event, Some(world)), cx)
    }

    pub(crate) fn clicked(&mut self, key: &str, ev: &ClickEvent, cx: &mut Context<Self>) {
        self.send(Event::Clicked(click(key, ev, cx)), cx);
    }

    /// A control has a new value, shown at once and taken back if the panel doesn't agree.
    pub(crate) fn changed(&mut self, key: &str, value: Value, done: bool, cx: &mut Context<Self>) -> u64 {
        let event = Event::changed(key, value.clone(), done);
        let seq = self.send(event, cx);
        self.controls.pending.insert(key.into(), (value, seq));
        cx.notify();
        seq
    }

    /// Do `what` once the panel has answered event `seq`.
    pub(crate) fn after(&mut self, seq: u64, what: After) {
        self.after.push((seq, what));
    }

    fn host_event(&mut self, ev: HostEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            HostEvent::VaultOpened => {
                let same = |a: &Arc<Vault>, b: &Arc<Vault>| Arc::ptr_eq(a, b);
                let now = self.env.host.shared_vault(cx).map(|(v, _)| v);
                // One made as the vault opened has seen it already.
                let seen = match (&self.world, &now) {
                    (Some(w), Some(v)) => same(&w.vault, v),
                    (None, None) => true,
                    _ => false,
                };
                if !seen {
                    self.start(false, window, cx);
                }
            }
            _ if self.runner.is_none() => {
                // A failed one starts from the app as it is by then.
            }
            HostEvent::Reloaded | HostEvent::NoteSaved => {
                self.tell(Event::VaultChanged, cx);
            }
            HostEvent::NoteOpened => {
                self.tell(Event::NoteOpened, cx);
            }
            HostEvent::QueryHandedOver => {
                if let Some(Handoff::Query(q)) = self.env.host.take(ViewId(self.env.seat), cx) {
                    self.send(Event::Query(q), cx);
                }
            }
            HostEvent::ViewsChanged => {
                self.tell(Event::ViewsChanged, cx);
            }
            HostEvent::SettingsChanged => {
                self.tell(Event::SettingsChanged, cx);
            }
            HostEvent::ViewChosen(k) => {
                let chosen = self.env.host.saved_views(cx).and_then(|v| v.list.get(k));
                if let Some(v) = chosen.filter(|_| self.env.shows_views) {
                    let (name, query) = (v.name.clone(), v.query.clone());
                    self.tell(Event::view(name, query), cx);
                }
            }
            HostEvent::Checked | HostEvent::Other => self.look(cx),
        }
    }

    /// Something no event names may have changed: the checker's findings, or which panels are there.
    fn look(&mut self, cx: &mut Context<Self>) {
        let (Some(now), Some(old)) = (self.env.world(cx), self.world.clone()) else {
            return;
        };
        if now.around.findings != old.around.findings {
            self.tell(Event::Checked, cx);
        } else if now.around != old.around {
            let now = Arc::new(now);
            self.world = Some(now.clone());
            self.ask(Ask::Look(now), cx);
        }
    }

    fn topic_changed(&mut self, topic: &str, cx: &mut Context<Self>) {
        let Some(world) = self.env.world(cx) else { return };
        let json = world.around.shared.get(topic).cloned();
        let topic = topic.to_string();
        self.tell(Event::shared(topic, json), cx);
    }

    fn hear(&mut self, said: Said, window: &mut Window, cx: &mut Context<Self>) {
        match said {
            Said::Tree(tree) => self.show(tree, window, cx),
            Said::Same(seq) => {
                // What it left as it was goes back to what the tree says.
                self.seq = seq;
                self.forget_answered();
                self.sync_controls(window, cx);
                self.settle(window, cx);
            }
            Said::Asked(requests) => {
                for r in requests {
                    self.carry_out(r, window, cx);
                }
            }
            Said::Rows(rows) => {
                let list = rows.list.clone();
                if let Some(l) = self.lists.get_mut(&list) {
                    l.take(rows);
                }
                self.sync_controls(window, cx);
            }
            Said::Keys {
                list,
                ticket,
                start,
                keys,
            } => self.keys_came(list, ticket, start, keys, cx),
            Said::Layer {
                canvas,
                layer,
                rev,
                shapes,
            } => {
                if let Some(c) = self.canvases.get(&canvas) {
                    let cut = c.update(cx, |c, cx| c.set_layer(&layer, rev, shapes, cx));
                    if cut > 0 {
                        let role = self.spec.role;
                        log::warn!("the panel '{role}': {cut} shapes too many in the layer '{layer}'");
                    }
                }
            }
            Said::Blob { name, bytes } => {
                let image = crate::safe::picture(bytes);
                if image.is_none() {
                    log::warn!("the panel '{}' gave no picture for '{name}'", self.spec.role);
                }
                match image {
                    Some(i) => self.blobs.insert(name, Some(i)),
                    None => self.blobs.insert(name, None),
                };
                self.redraw_canvases(cx);
            }
            Said::Crashed(why) => {
                log::error!("the panel '{}' crashed: {why}", self.spec.role);
                // A packaged plugin's message says already what went wrong, and in which plugin.
                let why = match why.strip_prefix("the plugin '") {
                    Some(rest) => format!("The plugin '{rest}"),
                    None => format!("It crashed: {why}"),
                };
                self.fail(why, window, cx);
            }
        }
        cx.notify();
    }

    fn show(&mut self, tree: Tree, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = true;
        self.tree = tree.node;
        self.seq = tree.seq;
        self.status = tree.status;
        self.unsaved = tree.unsaved;
        self.forget_answered();
        self.sync_lists(tree.rows, cx);
        self.sync_controls(window, cx);
        self.sync_canvases(cx);
        self.sync_over(window, cx);
        self.blobs.retain(|_, b| b.is_some());
        if let Some(key) = self.controls.wants_focus.take() {
            self.put_focus(&key, window, cx);
        }
        self.settle(window, cx);
        if tree.seq > 0 {
            self.save_soon(cx);
        }
    }

    /// Canvases don't draw again with the rest; a picture of theirs may have come.
    pub(crate) fn redraw_canvases(&self, cx: &mut Context<Self>) {
        for c in self.canvases.values() {
            c.update(cx, |_, cx| cx.notify());
        }
    }

    /// The panel has answered up to `self.seq`: what was shown ahead of that has had its time.
    fn forget_answered(&mut self) {
        let seq = self.seq;
        self.controls.pending.retain(|_, (_, s)| *s > seq);
        self.over.answered(seq);
        for l in self.lists.values_mut() {
            l.settle(seq);
        }
    }

    /// Do what waited for the panel to answer.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let seq = self.seq;
        let due: Vec<After> = {
            let (due, later) = std::mem::take(&mut self.after)
                .into_iter()
                .partition(|(s, _)| *s <= seq);
            self.after = later;
            due.into_iter().map(|(_, a)| a).collect()
        };
        for a in due {
            match a {
                After::Press(button) => {
                    let ready = self.find(&button).is_some_and(|n| !n.props.flag("disabled"));
                    if ready {
                        self.press(button, cx);
                    }
                }
                After::Menu { list, on, at } => self.open_context_menu(list, &on, at, window, cx),
            }
        }
        for l in self.lists.values_mut() {
            l.grid.answered(seq);
        }
    }

    /// A widget by its key, in the tree or the rows on hand.
    pub(crate) fn find(&self, key: &str) -> Option<&Node> {
        let rows = self.lists.values().flat_map(|l| l.rows.values());
        let mut rows = rows.filter_map(|r| r.find(key));
        self.tree.find(key).or_else(|| rows.next())
    }

    fn sync_lists(&mut self, rows: Vec<crate::runner::Rows>, cx: &mut Context<Self>) {
        let tree = self.tree.clone();
        let lists: HashMap<&str, &Node> = (tree.walk().filter(|n| crate::runner::is_list(n)))
            .map(|n| (n.key.as_str(), n))
            .collect();
        self.lists.retain(|k, _| lists.contains_key(k.as_str()));
        for (key, node) in lists {
            let l = self
                .lists
                .entry(key.to_string())
                .or_insert_with(|| ListState::new(cx));
            l.set_node(node);
        }
        for r in rows {
            let list = r.list.clone();
            if let Some(l) = self.lists.get_mut(&list) {
                l.take(r);
            }
        }
    }

    fn sync_canvases(&mut self, cx: &mut Context<Self>) {
        let tree = self.tree.clone();
        let nodes: Vec<&Node> = tree.walk().filter(|n| n.kind == "canvas").collect();
        let gone: Vec<String> = (self.canvases.keys())
            .filter(|k| nodes.iter().all(|n| n.key != **k))
            .cloned()
            .collect();
        for k in gone {
            // Shown again, it is where it was.
            if let Some(camera) = self.canvases.remove(&k).and_then(|c| c.read(cx).camera()) {
                self.controls.cameras.insert(k, camera);
            }
        }
        for node in nodes {
            let canvas = match self.canvases.get(&node.key) {
                Some(c) => c.clone(),
                None => {
                    let (host, camera) = (
                        self.canvas_host.clone(),
                        self.controls.cameras.get(&node.key).copied(),
                    );
                    let c = cx.new(|cx| {
                        let mut c = Canvas::new(&node.key, host, cx);
                        if let Some(camera) = camera {
                            c.set_camera(camera, cx);
                        }
                        c
                    });
                    self.canvases.insert(node.key.clone(), c.clone());
                    c
                }
            };
            let wants = canvas.update(cx, |c, cx| {
                c.set_node(node, cx);
                c.wants()
            });
            for layer in wants {
                let rev = node.children.iter().find(|l| l.key == layer);
                let rev = rev.and_then(|l| l.props.text("rev")).map(str::to_string);
                self.ask(
                    Ask::Layer {
                        canvas: node.key.clone(),
                        layer,
                        rev,
                    },
                    cx,
                );
            }
        }
    }

    // ---- Slow, failed, saved ----

    /// Keep an eye on the panel until it has answered everything.
    fn watch(&mut self, cx: &mut Context<Self>) {
        if self.watching {
            return;
        }
        self.watching = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                if !this.update(cx, |v, cx| v.check(cx)).unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Whether to look again.
    fn check(&mut self, cx: &mut Context<Self>) -> bool {
        let idle = self.runner.as_ref().is_none_or(Runner::idle);
        let busy = self.runner.as_ref().and_then(Runner::busy_for);
        let slow = !idle && busy.is_some_and(|b| b > Duration::from_secs(1));
        if slow != self.slow {
            self.slow = slow;
            cx.notify();
        }
        if busy.is_some_and(|b| b > LIMIT) {
            log::error!("the panel '{}' took too long", self.spec.role);
            let secs = LIMIT.as_secs();
            self.stop(
                format!("It hadn't answered after {secs} seconds, so it was stopped."),
                cx,
            );
        }
        self.watching = !idle && self.runner.is_some();
        self.watching
    }

    fn fail(&mut self, why: String, window: &mut Window, cx: &mut Context<Self>) {
        self.over.close_all(window, cx);
        self.stop(why, cx);
    }

    fn stop(&mut self, why: String, cx: &mut Context<Self>) {
        if let Some(r) = self.runner.take() {
            r.give_up();
        }
        self.hearing = None;
        self.saving = None;
        self.slow = false;
        self.after.clear();
        self.over.menu = None;
        self.up = Up::Failed(why);
        cx.notify();
    }

    /// Keep how it is once it has been quiet for a moment.
    pub(crate) fn save_soon(&mut self, cx: &mut Context<Self>) {
        self.saving = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(800)).await;
            let _ = this.update(cx, |v, cx| v.save(cx));
        }));
    }

    fn save(&mut self, cx: &mut App) {
        let mut cameras: BTreeMap<_, _> = self.controls.cameras.clone();
        for (k, c) in &self.canvases {
            if let Some(camera) = c.read(cx).camera() {
                cameras.insert(k.clone(), camera);
            }
        }
        if let Some(r) = &mut self.runner {
            r.ask(Ask::Save(cameras));
        }
    }

    pub fn has_unsaved(&self) -> bool {
        self.unsaved
    }

    /// Why the panel isn't running, when it failed.
    pub fn failed(&self) -> Option<&str> {
        match &self.up {
            Up::Failed(why) => Some(why),
            _ => None,
        }
    }

    /// Nothing it was asked is still waiting for an answer.
    pub fn idle(&self) -> bool {
        self.runner.as_ref().is_none_or(Runner::idle)
    }

    pub fn tree(&self) -> &Arc<Node> {
        &self.tree
    }

    fn error_card(&self, why: &str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let title = format!("{} has stopped", self.spec.title);
        v_flex()
            .m_3()
            .p_3()
            .gap_2()
            .w(px(460.))
            .min_w_0()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.danger)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .text_sm()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Icon::default()
                            .path("icons/triangle-alert.svg")
                            .text_color(theme.danger),
                    )
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title)),
            )
            .child(div().text_color(theme.muted_foreground).child(why.to_string()))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("restart")
                            .debug_selector(|| "restart".into())
                            .small()
                            .primary()
                            .label("Restart")
                            .on_click(cx.listener(|v, _, window, cx| v.start(false, window, cx))),
                    )
                    // It never got as far as showing anything: what it kept may be why.
                    .when(!self.shown, |r| {
                        r.child(
                            Button::new("afresh")
                                .small()
                                .label("Start afresh")
                                .tooltip("Restart it without how it was left")
                                .on_click(cx.listener(|v, _, window, cx| v.start(true, window, cx))),
                        )
                    }),
            )
    }
}

/// What a click says to the panel.
pub(crate) fn click(key: &str, ev: &ClickEvent, cx: &App) -> Click {
    let mut click = Click::on(key).count(ev.click_count().min(2) as u8);
    click.middle = ev.is_middle_click();
    click.mods = mods(ev.modifiers(), cx);
    click
}

pub(crate) fn mods(m: Modifiers, cx: &App) -> Mods {
    Mods {
        shift: m.shift,
        ctrl: m.secondary(cx),
        alt: m.alt,
    }
}

impl EventEmitter<PanelEvent> for PanelView {}

impl Focusable for PanelView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BasePanel for PanelView {
    fn panel_name(&self) -> &'static str {
        self.env.seat
    }
}

impl Panel for PanelView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.spec.title
    }
}

impl Render for PanelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tree = self.tree.clone();
        let inline = self.env.inline.is_some();
        let failed = match &self.up {
            Up::Failed(why) => Some(why.clone()),
            _ => None,
        };
        let body = match &self.up {
            Up::Shut => div()
                .p_3()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("Open a vault first.")
                .into_any_element(),
            _ if !self.shown => Empty.into_any_element(),
            _ if inline => self.draw(&tree, Place::inside_note(), window, cx),
            _ => self.draw(&tree, Place::root(), window, cx),
        };
        let me = cx.entity().downgrade();
        let root = div()
            .id(self.spec.role)
            .key_context(crate::keys::context(self.spec.role).as_str())
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_command))
            .relative()
            .flex()
            .flex_col()
            .map(|d| match inline {
                // The note it is in reads its own clicks and keys, and these are the panel's.
                true => d
                    .w_full()
                    .cursor_default()
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    }),
                false => d.size_full().overflow_hidden().bg(cx.theme().background),
            })
            .child(canvas_of(move |b, cx| {
                let _ = me.update(cx, |v, cx| {
                    if v.bounds.size != b.size {
                        cx.notify();
                    }
                    v.bounds = b;
                });
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .when(failed.is_some(), |d| d.opacity(0.4))
                    .child(body),
            )
            .children(self.draw_menu());
        root.when(self.slow, |r| {
            r.child(div().absolute().top_1().right_1().child(Spinner::new().small()))
        })
        .when_some(failed, |r, why| {
            // Over the last view, which no longer answers.
            r.child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .flex()
                    .justify_center()
                    .items_start()
                    .pt_8()
                    .child(self.error_card(&why, cx)),
            )
        })
    }
}

/// An invisible child that says where its parent is.
pub(crate) fn canvas_of(f: impl FnOnce(Bounds<Pixels>, &mut App) + 'static) -> impl IntoElement {
    gpui_kit::canvas(move |b, _, cx| f(b, cx), |_, _, _, _| {})
        .absolute()
        .size_full()
}

/// What a canvas asks of its panel.
struct CanvasHost(WeakEntity<PanelView>);

impl canvas::Host for CanvasHost {
    fn send(&self, event: Event, _: &mut Window, cx: &mut App) {
        let _ = self.0.update(cx, |v, cx| {
            if matches!(event, Event::Camera { .. }) {
                v.save_soon(cx);
            }
            v.send(event, cx)
        });
    }

    fn colour(&self, name: &str, cx: &App) -> Hsla {
        let Some(v) = self.0.upgrade() else {
            return cx.theme().foreground;
        };
        let v = v.read(cx);
        crate::look::colour(name, &v.env.host, cx).unwrap_or(cx.theme().foreground)
    }

    fn widget(&self, node: &Node, window: &mut Window, cx: &mut App) -> AnyElement {
        self.0
            .update(cx, |v, cx| v.draw(node, Place::pinned(node), window, cx))
            .unwrap_or_else(|_| Empty.into_any_element())
    }

    fn picture(&self, name: &str, blob: bool, cx: &mut App) -> Option<ImageSource> {
        self.0.update(cx, |v, cx| v.picture(name, blob, cx)).ok()?
    }
}

/// Make the panel for the dock.
pub fn made(spec: PanelSpec, env: Env, window: &mut Window, cx: &mut App) -> MadeView {
    let view = cx.new(|cx| PanelView::new(spec, env, window, cx));
    MadeView::new(view.clone())
        .with_unsaved(&view, PanelView::has_unsaved)
        .with_status(&view, |v, _| {
            let s = v.status.as_ref()?;
            Some(StatusButton {
                label: s.text.clone().into(),
                icon: (!s.icon.is_empty()).then(|| crate::look::icon(&s.icon)),
                tooltip: s.tip.clone().into(),
                loud: s.loud,
            })
        })
}
