//! The Extensions panel: a tab per extension panel, each drawn from the lines the extension
//! answers for the open note. Note lines open the note; action lines run the extension's action
//! on the open note as one undoable change.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_extension_host::{UiKind, UiNode};
use lorewright_plugin_ui::{HostEvent, HostRef, MadeView};

use crate::{PanelRef, note_target, panels};

/// Makes the panel for the app.
pub fn make(host: HostRef, _window: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| ExtPanelsView::new(host, cx)))
}

pub struct ExtPanelsView {
    focus_handle: FocusHandle,
    host: HostRef,
    panels: Vec<PanelRef>,
    /// The tab shown, by `extension:panel`.
    tab: Option<String>,
    lines: Option<Result<Vec<UiNode>, String>>,
    /// The tab and note `lines` are about.
    about: (Option<String>, Option<usize>),
    /// The extension being asked, in the background; until it answers the last lines stay up.
    asking: Option<Task<()>>,
    /// Something changed since it was asked, so it is asked once more when it answers.
    ask_again: bool,
    /// How the last action went.
    said: String,
    _subs: Vec<Subscription>,
}

impl ExtPanelsView {
    fn new(host: HostRef, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |ev, cx| {
                let _ = me.update(cx, |this, cx| this.changed(ev, cx));
            }),
        )];
        let mut v = ExtPanelsView {
            focus_handle: cx.focus_handle(),
            host,
            panels: Vec::new(),
            tab: None,
            lines: None,
            about: (None, None),
            asking: None,
            ask_again: false,
            said: String::new(),
            _subs: subs,
        };
        v.refresh(cx);
        v
    }

    fn changed(&mut self, ev: HostEvent, cx: &mut Context<Self>) {
        match ev {
            HostEvent::NoteOpened => {
                self.said.clear();
                self.refresh(cx);
            }
            e if e.vault_changed() => self.refresh(cx),
            _ => {}
        }
    }

    /// Look for panels again (an extension may have been switched on or off) and ask the shown
    /// one for its lines.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.panels = self.host.root(cx).map(|r| panels(&r)).unwrap_or_default();
        if !self
            .tab
            .as_ref()
            .is_some_and(|t| self.panels.iter().any(|p| p.key() == *t))
        {
            self.tab = self.panels.first().map(PanelRef::key);
        }
        self.ask(cx);
        cx.notify();
    }

    /// Ask the shown panel's extension for its lines, off the window's thread: it may be slow.
    fn ask(&mut self, cx: &mut Context<Self>) {
        let about = (self.tab.clone(), self.host.current(cx));
        if self.about.0 != about.0 {
            // Another panel's lines, and another panel's question.
            self.lines = None;
            self.asking = None;
        }
        if self.asking.is_some() {
            self.ask_again = true;
            return;
        }
        self.ask_again = false;
        let Some(p) = self.shown() else {
            self.about = about;
            self.lines = None;
            return;
        };
        let Some((vault, schema)) = self.host.shared_vault(cx) else {
            self.about = about;
            self.lines = Some(Err("no vault is open".into()));
            return;
        };
        let note = about.1;
        // Set now for the tab, with the answer for the note: until then the lines are the old one's.
        self.about.0 = about.0.clone();
        self.asking = Some(cx.spawn(async move |this, cx| {
            let lines = cx
                .background_spawn(async move { p.lines(&vault, schema.as_deref(), note) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.lines = Some(lines);
                this.about = about;
                this.asking = None;
                if this.ask_again {
                    this.ask(cx);
                }
                cx.notify();
            });
        }));
    }

    fn shown(&self) -> Option<PanelRef> {
        let t = self.tab.as_ref()?;
        self.panels.iter().find(|p| p.key() == *t).cloned()
    }

    fn open(&mut self, name: &str, cx: &mut Context<Self>) {
        let i = self.host.vault(cx).and_then(|v| match v.resolve(name) {
            Some(lorewright_core::vault::Target::Note(i)) => Some(i),
            _ => None,
        });
        match i {
            Some(i) => self.host.open_note(i, cx),
            None => {
                self.said = format!("No note called {name}");
                cx.notify();
            }
        }
    }

    /// Run the extension's action `id` on the open note.
    fn act(&mut self, id: String, label: String, cx: &mut Context<Self>) {
        let Some(a) = lorewright_core::action::all().into_iter().find(|a| a.id == id) else {
            self.said = format!("{label}: no action '{id}' is switched on");
            cx.notify();
            return;
        };
        let note = self.host.current(cx);
        let mut said = String::new();
        let result = self.host.run(
            &a.label,
            Box::new(|ops| {
                let vault = ops.vault();
                let acx = lorewright_core::ActionCx::new(vault, ops.schema(), note, a.id);
                said = lorewright_core::action::run(&a, &acx, ops)?;
                Ok(())
            }),
            cx,
        );
        self.said = match result {
            Ok(_) if !said.is_empty() => said,
            Ok(done) => done,
            Err(e) => format!("{label}: {e}"),
        };
        self.refresh(cx);
    }

    fn muted(text: impl Into<SharedString>, cx: &App) -> AnyElement {
        div()
            .p_3()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(text.into())
            .into_any_element()
    }

    fn body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        if self.panels.is_empty() {
            return Self::muted(
                "No switched-on extension brings a panel. Extensions declare them as [panels.<id>] in extension.toml.",
                cx,
            );
        }
        let lines = match &self.lines {
            None if self.asking.is_some() => return Self::muted("Asking the extension…", cx),
            None => return Self::muted("Pick a panel.", cx),
            Some(Err(e)) => return Self::muted(format!("The extension couldn't draw this panel: {e}"), cx),
            Some(Ok(l)) if l.is_empty() => return Self::muted("Nothing to show here.", cx),
            Some(Ok(l)) => l.clone(),
        };
        let old_note = self.about.1 != self.host.current(cx);
        let mut col = v_flex().gap_1().p_2();
        for (k, n) in lines.into_iter().enumerate() {
            let indent = px(12.0 * n.depth as f32);
            let line: AnyElement = match n.kind {
                UiKind::Heading => div()
                    .pt_2()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .font_family(self.host.heading_font(cx))
                    .child(n.text)
                    .into_any_element(),
                UiKind::Text => div().text_sm().child(n.text).into_any_element(),
                UiKind::Muted => div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(n.text)
                    .into_any_element(),
                UiKind::Note => {
                    let target = note_target(&n).to_string();
                    div()
                        .id(("ext-panel-note", k))
                        .text_sm()
                        .text_color(theme.link)
                        .cursor_pointer()
                        .hover(|d| d.underline())
                        .child(n.text)
                        .on_click(cx.listener(move |this, _, _, cx| this.open(&target, cx)))
                        .into_any_element()
                }
                UiKind::Action => {
                    let (id, label) = (n.target.clone(), n.text.clone());
                    Button::new(("ext-panel-action", k))
                        .small()
                        .outline()
                        .label(n.text)
                        // Last note's lines: its buttons would act on the note open now.
                        .disabled(old_note)
                        .on_click(cx.listener(move |this, _, _, cx| this.act(id.clone(), label.clone(), cx)))
                        .into_any_element()
                }
                UiKind::Field => h_flex()
                    .gap_2()
                    .text_sm()
                    .child(div().text_color(theme.muted_foreground).child(n.text))
                    .child(n.target)
                    .into_any_element(),
                UiKind::Divider => div().my_1().h(px(1.0)).bg(theme.border).into_any_element(),
            };
            col = col.child(div().pl(indent).child(line));
        }
        col.into_any_element()
    }
}

impl EventEmitter<PanelEvent> for ExtPanelsView {}

impl Focusable for ExtPanelsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for ExtPanelsView {
    fn panel_name(&self) -> &'static str {
        "ExtensionPanels"
    }
}

impl Panel for ExtPanelsView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Extensions"
    }
}

impl Render for ExtPanelsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let mut tabs = h_flex().gap_1().px_2().pt_2().flex_wrap();
        for (k, p) in self.panels.iter().enumerate() {
            let key = p.key();
            let on = self.tab.as_deref() == Some(key.as_str());
            tabs = tabs.child(
                div()
                    .id(("ext-panel-tab", k))
                    .px_2()
                    .rounded_md()
                    .text_xs()
                    .cursor_pointer()
                    .when(on, |d| d.bg(theme.primary).text_color(theme.primary_foreground))
                    .when(!on, |d| d.hover(|d| d.bg(theme.secondary_hover)))
                    .child(p.title.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = Some(key.clone());
                        this.said.clear();
                        this.refresh(cx);
                    })),
            );
        }
        tabs = tabs.child(div().flex_1()).child(
            Button::new("ext-panel-refresh")
                .xsmall()
                .ghost()
                .label("Refresh")
                .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
        );
        let said = (!self.said.is_empty()).then(|| {
            div()
                .px_2()
                .pt_2()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(self.said.clone())
        });
        let body = self.body(cx);
        v_flex().size_full().child(tabs).children(said).child(
            div()
                .id("ext-panel-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(body),
        )
    }
}
