//! Generate: run the vault's generators and pipelines (the generators plugin) into a draft, change
//! it (reroll a piece, give a name by hand, switch stages off, apply a conflict's fixer), and lock
//! it in as one change. Nothing is written before that.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::ops::Ops;
use lorewright_gen::Generators;
use lorewright_gen::pipeline::{self, Outcome, Request};
use lorewright_gen::service::Entry;

use crate::look;
use crate::state::{Lore, LoreEvent};

pub struct GenView {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    gens: Option<std::rc::Rc<Generators>>,
    catalog: Vec<Entry>,
    /// The run being drafted, and what it gave.
    req: Option<Request>,
    out: Option<Result<Outcome, String>>,
    /// New errors the vault check would report once written.
    new_errors: usize,
    /// The draft picked for renaming.
    picked: Option<String>,
    name: Entity<InputState>,
    note: String,
    /// Make the next run at the point last clicked on the map.
    at_point: bool,
    _subs: Vec<Subscription>,
}

impl GenView {
    pub fn new(lore: Entity<Lore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("A name of your own"));
        let subs = vec![
            cx.subscribe(&lore, |this: &mut Self, _, ev: &LoreEvent, cx| match ev {
                LoreEvent::VaultOpened => {
                    this.gens = None;
                    this.req = None;
                    this.out = None;
                    this.load(cx);
                }
                LoreEvent::Reloaded => this.refresh_catalog(cx),
                _ => {}
            }),
        ];
        let mut v = GenView {
            focus_handle: cx.focus_handle(),
            lore,
            gens: None,
            catalog: Vec::new(),
            req: None,
            out: None,
            new_errors: 0,
            picked: None,
            name,
            note: String::new(),
            at_point: false,
            _subs: subs,
        };
        v.load(cx);
        v
    }

    /// Read the vault's generator files.
    fn load(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.lore.read(cx).root() else {
            return;
        };
        let g = Generators::new(&root);
        match g.catalog() {
            Ok(cat) => {
                self.catalog = cat;
                self.note.clear();
            }
            Err(e) => self.note = e,
        }
        self.gens = Some(std::rc::Rc::new(g));
        cx.notify();
    }

    fn refresh_catalog(&mut self, cx: &mut Context<Self>) {
        if let Some(g) = &self.gens
            && let Ok(cat) = g.catalog()
        {
            self.catalog = cat;
            cx.notify();
        }
    }

    fn current_name(&self, cx: &App) -> Option<String> {
        let l = self.lore.read(cx);
        let v = l.vault.as_ref()?;
        l.current.map(|i| v.notes[i].stem.clone())
    }

    /// Start a new run of `id`, from the note that is open.
    fn start(&mut self, id: &str, cx: &mut Context<Self>) {
        let at = self.lore.read(cx).map_point.filter(|_| self.at_point);
        let req = Request {
            run: id.to_string(),
            // Made at a map point, it reads the land there instead of an open note.
            from: if at.is_some() { None } else { self.current_name(cx) },
            seed: lorewright_gen::Rng::from_time().next_u64(),
            at,
            ..Default::default()
        };
        self.picked = None;
        self.go(req, cx);
    }

    /// Run a request into a throwaway transaction and show what it made.
    fn go(&mut self, req: Request, cx: &mut Context<Self>) {
        let Some(g) = self.gens.clone() else { return };
        let lore = self.lore.read(cx);
        let Some(vault) = lore.vault.as_ref() else { return };
        let mut ops = Ops::new(vault, lore.schema.as_ref(), "generate (preview)");
        let out = g.run(&mut ops, &req);
        let plan = ops.plan();
        self.new_errors = plan.errors_after.saturating_sub(plan.errors_before);
        self.out = Some(out);
        self.req = Some(req);
        self.note.clear();
        cx.notify();
    }

    fn change(
        &mut self,
        f: impl FnOnce(&Generators, &Request) -> Result<Request, String>,
        cx: &mut Context<Self>,
    ) {
        let (Some(g), Some(req)) = (self.gens.clone(), self.req.clone()) else {
            return;
        };
        match f(&g, &req) {
            Ok(r) => self.go(r, cx),
            Err(e) => {
                self.note = e;
                cx.notify();
            }
        }
    }

    fn pin_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.picked.clone() else { return };
        let name = self.name.read(cx).value().trim().to_string();
        if name.is_empty() {
            return;
        }
        self.name.update(cx, |s, cx| s.set_value("", window, cx));
        self.change(move |_, r| Ok(pipeline::pin(r, &key, "name", vec![name])), cx);
    }

    fn lock(&mut self, cx: &mut Context<Self>) {
        let (Some(g), Some(req)) = (self.gens.clone(), self.req.clone()) else {
            return;
        };
        let label = format!("Generate {}", req.run);
        // Places made inside a town (a building, a district) and the places they sit in, to pin
        // them on that town's own map once written.
        let mut to_place: Vec<(String, Vec<String>)> = Vec::new();
        let r = self.lore.update(cx, |l, cx| {
            l.run(
                &label,
                |ops| {
                    let out = g.run(ops, &req)?;
                    for m in &out.drafts {
                        let d = &m.draft;
                        if d.name.is_empty()
                            || !d
                                .traits
                                .iter()
                                .any(|t| lorewright_build::PLACES.contains(&t.as_str()))
                        {
                            continue;
                        }
                        let parents: Vec<String> = ["inside", "settlement", "location", "province"]
                            .iter()
                            .filter_map(|f| d.get(f))
                            .flatten()
                            .flat_map(|v| lorewright_core::note::links(v))
                            .collect();
                        to_place.push((d.name.clone(), parents));
                    }
                    if let Some(c) = out.conflicts.iter().find(|c| c.rule == "unnamed") {
                        return Err(format!("{}: give it a name or reroll it first", c.message));
                    }
                    ops.log.insert(
                        0,
                        format!(
                            "Made {}",
                            out.drafts
                                .iter()
                                .map(|m| m.draft.name.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    );
                    if let Some(placed) = g.place(&req, &out)? {
                        ops.log.push(format!("Placed {placed} on the map"));
                    }
                    Ok(())
                },
                cx,
            )
        });
        let placed = match (&r, self.lore.read(cx).root()) {
            (Ok(_), Some(root)) => crate::map_view::place_on_own_maps(&root, &to_place),
            _ => Vec::new(),
        };
        if !placed.is_empty() {
            self.lore.update(cx, |l, cx| {
                let keep = l
                    .current
                    .and_then(|i| l.vault.as_ref().map(|v| v.notes[i].rel.clone()));
                l.reload_from_disk(keep, cx)
            });
        }
        match r {
            Ok(msg) => {
                let msg = if placed.is_empty() {
                    msg
                } else {
                    format!("{msg}. On the map: {}", placed.join(", "))
                };
                self.note = msg;
                self.req = None;
                self.out = None;
                self.picked = None;
            }
            Err(e) => self.note = e,
        }
        cx.notify();
    }
}

impl EventEmitter<PanelEvent> for GenView {}

impl Focusable for GenView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for GenView {
    fn panel_name(&self) -> &'static str {
        "GenView"
    }
}

impl Panel for GenView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Generate"
    }
}

impl Render for GenView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let heading = look::heading_font(cx);
        let muted = |s: String| div().text_xs().text_color(theme.muted_foreground).child(s);
        let mut page = v_flex()
            .id("generate")
            .size_full()
            .overflow_y_scroll()
            .track_focus(&self.focus_handle)
            .p_4()
            .gap_3()
            .child(div().font_family(heading).text_2xl().child("Generate"));

        if self.gens.is_none() {
            let msg = if !self.note.is_empty() {
                self.note.clone()
            } else {
                "Open a vault to generate.".to_string()
            };
            return page.child(muted(msg));
        }

        let from = self.current_name(cx);
        let point = self.lore.read(cx).map_point;
        if let Some([x, y]) = point {
            let on = self.at_point;
            page = page.child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("at-point")
                            .small()
                            .when(on, |b| b.primary())
                            .when(!on, |b| b.outline())
                            .label(if on {
                                "Making it at the map point"
                            } else {
                                "Make it at the map point"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.at_point = !this.at_point;
                                cx.notify();
                            })),
                    )
                    .child(muted(format!("Last clicked on the map: {x:.3}, {y:.3}"))),
            );
        }
        page = page.child(muted(match &from {
            Some(n) => format!("Starts from the open note: {n}. Nothing is written until you lock it in."),
            None => {
                "Open a note to start from it (a city, a house…). Nothing is written until you lock it in."
                    .to_string()
            }
        }));
        if self.catalog.is_empty() {
            page = page.child(muted(
                "This vault has no generators yet: add pipelines and generators under .lorewright/ (see docs/Generators.md)."
                    .into(),
            ));
        }
        let running = self.req.as_ref().map(|r| r.run.clone());
        page = page.child(
            h_flex()
                .flex_wrap()
                .gap_1()
                .children(self.catalog.iter().enumerate().map(|(k, e)| {
                    let id = if e.kind == "pipeline" {
                        e.id.clone()
                    } else {
                        format!("gen:{}", e.id)
                    };
                    let on = running.as_deref() == Some(id.as_str());
                    Button::new(("gen", k))
                        .small()
                        .map(|b| if on { b.primary() } else { b.outline() })
                        .label(if e.kind == "pipeline" {
                            format!("{} (pipeline)", e.id)
                        } else {
                            e.id.clone()
                        })
                        .tooltip(e.description.clone())
                        .on_click(cx.listener(move |this, _, _, cx| this.start(&id, cx)))
                })),
        );

        let Some(req) = self.req.clone() else {
            if !self.note.is_empty() {
                page = page.child(div().text_sm().text_color(theme.primary).child(self.note.clone()));
            }
            return page;
        };

        // Optional stages.
        if let Some(entry) = self
            .catalog
            .iter()
            .find(|e| e.kind == "pipeline" && e.id == req.run)
        {
            let opts: Vec<String> = entry.stages.iter().filter(|s| s.1).map(|s| s.0.clone()).collect();
            if !opts.is_empty() {
                page = page.child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(muted("Stages:".into()))
                        .children(opts.into_iter().enumerate().map(|(k, st)| {
                            let off = req.off.contains(&st);
                            let id = st.clone();
                            Button::new(("stage", k))
                                .xsmall()
                                .map(|b| if off { b.ghost() } else { b.outline() })
                                .label(if off { format!("{st} (off)") } else { st.clone() })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let id = id.clone();
                                    this.change(
                                        move |_, r| {
                                            let mut r = r.clone();
                                            if let Some(i) = r.off.iter().position(|o| *o == id) {
                                                r.off.remove(i);
                                            } else {
                                                r.off.push(id);
                                            }
                                            Ok(r)
                                        },
                                        cx,
                                    )
                                }))
                        })),
                );
            }
        }

        page = page.child(
            h_flex()
                .gap_2()
                .child(
                    Button::new("reroll-all")
                        .small()
                        .outline()
                        .label("Reroll everything")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.change(
                                |_, r| {
                                    let mut r = r.clone();
                                    r.seed = lorewright_gen::Rng::from_time().next_u64();
                                    r.seeds.clear();
                                    Ok(r)
                                },
                                cx,
                            )
                        })),
                )
                .child(
                    Button::new("lock")
                        .small()
                        .primary()
                        .label("Lock it in")
                        .disabled(!matches!(self.out, Some(Ok(_))))
                        .on_click(cx.listener(|this, _, _, cx| this.lock(cx))),
                )
                .child(
                    Button::new("drop")
                        .small()
                        .ghost()
                        .label("Discard")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.req = None;
                            this.out = None;
                            cx.notify();
                        })),
                ),
        );
        if !self.note.is_empty() {
            page = page.child(div().text_sm().text_color(theme.danger).child(self.note.clone()));
        }

        let out = match &self.out {
            Some(Ok(o)) => o.clone(),
            Some(Err(e)) => return page.child(div().text_sm().text_color(theme.danger).child(e.clone())),
            None => return page,
        };

        // Conflicts, each with its fixers.
        if !out.conflicts.is_empty() || self.new_errors > 0 {
            let mut list = v_flex().gap_1().child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Conflicts"),
            );
            for (k, c) in out.conflicts.iter().enumerate() {
                let row = h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_sm().text_color(theme.warning).child(c.message.clone()));
                let row = row.children(c.fixers.iter().enumerate().map(|(j, f)| {
                    let (id, f2) = (c.id.clone(), f.clone());
                    Button::new(("fix", k * 16 + j))
                        .xsmall()
                        .outline()
                        .label(f.clone())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let (id, f2) = (id.clone(), f2.clone());
                            this.change(move |g, r| g.fix(r, &id, &f2), cx)
                        }))
                }));
                list = list.child(row);
            }
            if self.new_errors > 0 {
                list = list.child(div().text_sm().text_color(theme.danger).child(format!(
                    "The vault check would find {} new error(s) once this is written.",
                    self.new_errors
                )));
            }
            page = page.child(list);
        }

        // What the world didn't say, that the run had to guess around: lore to write.
        let mut gaps: Vec<String> = out.drafts.iter().flat_map(|m| m.draft.gaps.clone()).collect();
        gaps.sort();
        gaps.dedup();
        if !gaps.is_empty() {
            let mut list = v_flex().gap_1().child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Gaps in the lore"),
            );
            for g in gaps {
                list = list.child(muted(g));
            }
            page = page.child(list);
        }
        // What the map shows where it's being made.
        if let Some(here) = out
            .drafts
            .first()
            .map(|m| &m.draft.here)
            .filter(|h| !h.is_empty())
        {
            let line = here
                .iter()
                .filter(|(k, _)| {
                    !matches!(
                        k.as_str(),
                        "here.x" | "here.y" | "here.settlements" | "here.rivers"
                    )
                })
                .map(|(k, v)| format!("{}: {}", k.trim_start_matches("here."), v.join(", ")))
                .collect::<Vec<_>>()
                .join(" · ");
            page = page.child(muted(format!("On the map: {line}")));
        }

        // The drafts.
        let picked = self.picked.clone();
        for (k, m) in out.drafts.iter().enumerate() {
            let d = &m.draft;
            let key = m.key.clone();
            let is_picked = picked.as_deref() == Some(m.key.as_str());
            let pinned = req.pins.get(&m.key).is_some_and(|p| p.contains_key("name"));
            let title = if d.name.is_empty() {
                "(no name yet)".to_string()
            } else {
                d.name.clone()
            };
            let mut card = v_flex()
                .gap_1()
                .p_2()
                .rounded(theme.radius)
                .border_1()
                .border_color(if is_picked { theme.primary } else { theme.border })
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                        .when(pinned, |r| r.child(muted("named by hand".into())))
                        .child(muted(format!(
                            "{} · {} · {}",
                            m.key,
                            d.traits.join(" + "),
                            d.folder
                        )))
                        .child(div().flex_1())
                        .child({
                            let key = key.clone();
                            Button::new(("rename", k))
                                .xsmall()
                                .ghost()
                                .label("Name it")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.picked = Some(key.clone());
                                    cx.notify();
                                }))
                        })
                        .child({
                            let key = key.clone();
                            Button::new(("reroll", k))
                                .xsmall()
                                .outline()
                                .label("Reroll")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let key = key.clone();
                                    this.change(move |g, r| Ok(g.reroll(r, &key)), cx)
                                }))
                        }),
                );
            for (f, v) in &d.fields {
                if f == "status" || v.is_empty() {
                    continue;
                }
                card = card.child(
                    h_flex()
                        .gap_2()
                        .text_sm()
                        .child(
                            div()
                                .w(px(120.))
                                .flex_shrink_0()
                                .text_color(theme.muted_foreground)
                                .child(f.clone()),
                        )
                        .child(div().child(v.join(", "))),
                );
            }
            if !d.ask.is_empty() {
                card = card.child(muted(format!("Left for you: {}", d.ask.join(", "))));
            }
            if is_picked {
                card = card.child(
                    h_flex()
                        .gap_2()
                        .child(div().w(px(260.)).child(Input::new(&self.name).small()))
                        .child(
                            Button::new("pin-name")
                                .small()
                                .outline()
                                .label("Use this name")
                                .on_click(cx.listener(|this, _, window, cx| this.pin_name(window, cx))),
                        ),
                );
            }
            page = page.child(card);
        }
        page.child(muted(format!(
            "Seed {}. Reroll changes one piece and leaves the rest; names you give by hand stay put.",
            req.seed
        )))
    }
}
