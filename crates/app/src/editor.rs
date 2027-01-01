//! Centre panel: the note itself. Preview, Live, Split or Markdown, saving as you type.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{CorrectSpelling, Editor, EditorState, InputEvent, LearnSpelling};
use gpui_kit::component::{ActiveTheme as _, IconName, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use crate::pictures;
use crate::spelling::Spelling;
use crate::state::{Lore, LoreEvent, name_of};
use lorewright_panel_view::callouts::Folds;

mod dropped;
mod embeds;
mod files;
mod live;
mod marks;
mod places;
mod preview;
mod selection;

pub use places::link_at;
use preview::Drawn;

actions!(note_editor, [GoToHeading, NoteFromSelection]);

/// Run a plugin's action on the selected text: what the right-click menu's plugin entries send.
#[derive(Clone, PartialEq, serde::Deserialize, Action)]
#[action(namespace = note_editor, no_json)]
pub struct RunOnSelection {
    pub id: String,
    /// The selection when the menu opened (byte offsets into the editor's text): picking the entry
    /// can move the cursor before the action runs.
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Preview,
    /// The preview, typed in: see [`live`].
    Live,
    Split,
    Markdown,
}

pub struct NoteEditor {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    editor: Entity<EditorState>,
    mode: Mode,
    /// The mode to go back to on leaving a note that was opened to type in (a new note).
    restore_mode: Option<Mode>,
    /// The note shown. None with a path in `rel` is one whose file is gone, but not its typing.
    note: Option<usize>,
    /// Its file's text as this panel last read it, which typing goes over; None with no file.
    base: Option<String>,
    /// The text [`Lore`] and this panel last agreed on. Anything else in the editor was typed.
    agreed: String,
    status: SharedString,
    names: crate::complete::Names,
    headings: crate::complete::Headings,
    fields: crate::complete::Fields,
    /// Lower-case note name (and alias) -> its traits, for colouring and checking links.
    targets: HashMap<String, Vec<String>>,
    decorations: Option<gpui_kit::component::input::TextDecorationCollection>,
    /// Bold, italic and the rest shown as such where they're typed, in Live mode.
    emphasis: Option<gpui_kit::component::input::TextDecorationCollection>,
    live: live::Live,
    /// The misspelled words of the text, those of them underlined, and their underlines.
    misspelled: Vec<Range<usize>>,
    underlined: Vec<Range<usize>>,
    underlines: Option<gpui_kit::component::input::TextDecorationCollection>,
    /// A heading to show once the next note loads (from a `[[Note#Heading]]` link).
    jump: Option<String>,
    preview_scroll: ScrollHandle,
    /// An extra tab (Ctrl click a link, "Open in new tab"), not the main note panel. Every note
    /// panel keeps its own note; the one last used follows the Outliner, links and Back.
    tab: bool,
    id: EntityId,
    /// The shown note's path in the vault, so it can be found again after notes come and go.
    rel: Option<String>,
    /// Whether the panel is its tab group's showing tab. The dock tells the showing tab, not the
    /// ones behind it, so this starts false and the first `set_active` puts it right.
    shown: bool,
    /// A note was opened here while the panel was behind another tab (a click on the map, say):
    /// its tab is marked until it's looked at, so the click visibly went somewhere.
    unseen: bool,
    /// The file the preview shows for each picture: a smaller copy of one too large for the
    /// graphics card, which is None until it is made.
    screen: HashMap<PathBuf, Option<PathBuf>>,
    /// The preview's Markdown as the plugins last drew it.
    drawn: Option<Drawn>,
    /// The plugins drawing newer text in the background; until they end the preview shows `drawn`.
    drawing: Option<Task<()>>,
    /// The note was saved and the check after it isn't back yet, so its answer goes in the status.
    awaiting_check: bool,
    /// The callouts of this note folded or opened by hand in the preview.
    folds: Folds,
    embeds: embeds::Embeds,
    _autosave: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl NoteEditor {
    pub fn new(lore: Entity<Lore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::make(lore, None, false, window, cx)
    }

    /// Another note panel, showing note `note` (the main one shows whatever is current).
    pub fn new_tab(
        lore: Entity<Lore>,
        note: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::make(lore, note, true, window, cx)
    }

    /// A tab from a saved layout, on the note at `rel`: found now, or once the vault opens.
    pub fn restored_tab(
        lore: Entity<Lore>,
        rel: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let note = rel
            .as_ref()
            .and_then(|r| lore.read(cx).vault.as_ref()?.index_of(r));
        let mut this = Self::make(lore, note, true, window, cx);
        if note.is_none() {
            this.rel = rel;
        }
        this
    }

    fn make(
        lore: Entity<Lore>,
        open: Option<usize>,
        tab: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("markdown")
                .line_number(false)
        });
        let names: crate::complete::Names = Default::default();
        let headings: crate::complete::Headings = Default::default();
        let fields: crate::complete::Fields = Default::default();
        let provider = std::rc::Rc::new(crate::complete::LinkCompletions {
            names: names.clone(),
            headings: headings.clone(),
            fields: fields.clone(),
            lore: lore.clone(),
            asking: Default::default(),
        });
        let hover = crate::hover::provider(lore.clone());
        editor.update(cx, |e, _| {
            e.lsp_mut().completion_provider = Some(provider);
            e.lsp_mut().hover_provider = Some(hover);
        });
        let subs = vec![
            cx.subscribe_in(
                &lore,
                window,
                |this: &mut Self, _, ev: &LoreEvent, window, cx| match ev {
                    LoreEvent::NoteOpened => {
                        if this.is_active(cx) && this.lore.read(cx).current != this.note {
                            this.load_current(window, cx);
                            if !this.shown {
                                this.unseen = true;
                            }
                        }
                    }
                    LoreEvent::VaultOpened => {
                        this.refresh_names(cx);
                        // Another vault: the old one's typing went into it as it closed.
                        this.agreed = this.text(cx);
                        if this.is_active(cx) {
                            this.load_current(window, cx)
                        } else {
                            this.find_own(window, cx)
                        }
                    }
                    LoreEvent::Reloaded => {
                        // A picture may be another one now.
                        this.screen.clear();
                        this.refresh_names(cx);
                        this.reload(window, cx)
                    }
                    LoreEvent::NoteSaved { rel, late } if this.rel.as_ref() == Some(rel) => {
                        this.follow(window, cx);
                        // Not over "Editing…", when there is more typing already.
                        if !this.dirty(cx) {
                            this.status = if *late {
                                "Saved as typed: a plugin took too long".into()
                            } else {
                                "Saved".into()
                            };
                            this.awaiting_check = !*late;
                        }
                        cx.notify();
                    }
                    LoreEvent::NotSaved(rel) if this.rel.as_ref() == Some(rel) => {
                        let lore = this.lore.read(cx);
                        if let Some(why) = lore.drafts().get(rel).and_then(|d| d.refused.clone()) {
                            this.status = format!("Not saved: {why}").into();
                        }
                        cx.notify();
                    }
                    LoreEvent::ShowDraft(rel) if this.is_active(cx) => {
                        this.load(Some(rel.clone()), window, cx)
                    }
                    LoreEvent::Said(what) if this.is_active(cx) => this.set_status(what.clone(), cx),
                    LoreEvent::Checked { new_problems } => {
                        if std::mem::take(&mut this.awaiting_check) && *new_problems > 0 {
                            this.status = format!("Saved, {new_problems} new problem(s)").into();
                            cx.notify();
                        }
                    }
                    // The note panel in use went away: the main one takes over, showing its own note.
                    LoreEvent::TabClosed if !this.tab && this.lore.read(cx).active_editor.is_none() => {
                        this.activate(cx)
                    }
                    _ => {}
                },
            ),
            cx.subscribe(&editor, |this: &mut Self, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) && this.hand_over(cx) {
                    this.decorate(cx);
                    this.schedule_save(cx);
                    cx.notify();
                }
            }),
            // The cursor moved away from a word: it isn't being typed any more.
            cx.observe(&editor, |this: &mut Self, _, cx| {
                if this.text_len(cx) == this.agreed.len() {
                    this.underline(false, cx)
                }
            }),
        ];
        let mut this = NoteEditor {
            focus_handle: cx.focus_handle(),
            lore,
            editor,
            mode: Mode::Preview,
            restore_mode: None,
            note: None,
            base: None,
            agreed: String::new(),
            names,
            headings,
            fields,
            targets: Default::default(),
            decorations: None,
            emphasis: None,
            live: Default::default(),
            misspelled: Vec::new(),
            underlined: Vec::new(),
            underlines: None,
            jump: None,
            preview_scroll: ScrollHandle::new(),
            tab,
            id: cx.entity_id(),
            rel: None,
            shown: false,
            unseen: false,
            status: "".into(),
            screen: HashMap::new(),
            drawn: None,
            drawing: None,
            awaiting_check: false,
            folds: Folds::default(),
            embeds: Default::default(),
            _autosave: None,
            _subs: subs,
        };
        if cx.has_global::<Spelling>() {
            this.follow_spelling(cx);
            this._subs
                .push(cx.observe_global::<Spelling>(|this, cx| this.follow_spelling(cx)));
        }
        this.refresh_names(cx);
        // Tests must not depend on how the app was left on this machine.
        if !cfg!(test) && crate::config::live() {
            this.show_mode(Mode::Live, window, cx);
        }
        match open {
            Some(i) => {
                let rel = this.path_of(i, cx);
                this.load(rel, window, cx)
            }
            None => this.load_current(window, cx),
        }
        let focus = this.focus_handle.clone();
        this._subs
            .push(cx.on_focus_in(&focus, window, |this, window, cx| {
                this.activate(cx);
                // Another panel may have typed in the same note since.
                this.follow(window, cx);
            }));
        this
    }

    /// Arriving from the keyboard (F6): straight into the text, when there is text to type in.
    pub fn focus_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Preview {
            self.focus_handle.focus(window, cx);
        } else {
            self.editor.update(cx, |e, cx| e.focus(window, cx));
        }
    }

    /// The path of the note shown here.
    pub fn shows(&self) -> Option<&String> {
        self.rel.as_ref()
    }

    /// Whether this panel is the one that follows the current note: the one used last, or the
    /// main one when no other has been.
    pub fn is_active(&self, cx: &App) -> bool {
        match &self.lore.read(cx).active_editor {
            Some(e) => e.entity_id() == self.id,
            None => !self.tab,
        }
    }

    /// Make this the note panel in use: its note becomes the current one (Details, Outliner and
    /// Back follow it), and the next note opened goes here.
    pub fn activate(&mut self, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        // Just after another vault opens, the note here is still the old one's.
        let here = |l: &Lore, i: usize| {
            let v = l.vault.as_ref();
            v.and_then(|v| v.notes.get(i)).map(|n| &n.rel) == self.rel.as_ref()
        };
        let note = self.note.filter(|&i| here(self.lore.read(cx), i));
        self.lore.update(cx, |l, cx| {
            l.active_editor = Some(me);
            if let Some(i) = note
                && l.current != Some(i)
            {
                l.open_note(i, cx);
            }
        });
    }

    pub fn set_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        self.show_mode(mode, window, cx);
        if mode != Mode::Preview {
            self.editor.read(cx).focus_handle(cx).focus(window, cx);
        }
    }

    fn show_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        let was = std::mem::replace(&mut self.mode, mode);
        if (was == Mode::Live) != (mode == Mode::Live) {
            self.fit_editor(mode == Mode::Live, window, cx);
            self.decorate(cx);
        }
        cx.notify();
    }

    /// The mode was picked by the user, so it is how notes open from now on (Live or not).
    fn pick_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        self.restore_mode = None;
        self.set_mode(mode, window, cx);
        if !cfg!(test) {
            crate::config::set_live(mode == Mode::Live);
        }
    }

    /// A note just made: show its text (Split, unless already editing) with the cursor on the line
    /// under its title, past the frontmatter, so typing goes into the body.
    pub fn ready_to_type(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Preview {
            self.set_mode(Mode::Split, window, cx);
            self.restore_mode = Some(Mode::Preview);
        }
        let text = self.text(cx);
        let lines: Vec<&str> = text.lines().collect();
        let body = match lines.first() {
            Some(l) if l.trim() == "---" => lines
                .iter()
                .skip(1)
                .position(|l| l.trim() == "---")
                .map_or(0, |k| k + 2),
            _ => 0,
        };
        let line = lines
            .iter()
            .enumerate()
            .skip(body)
            .find(|(_, l)| l.starts_with("# "))
            .map_or(lines.len(), |(k, _)| k + 1)
            .min(lines.len().saturating_sub(1));
        let at = gpui_kit::component::input::Position::new(line as u32, 0);
        self.editor
            .update(cx, |e, cx| e.set_cursor_position(at, window, cx));
    }

    pub fn cycle_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = match self.mode {
            Mode::Preview => Mode::Live,
            Mode::Live => Mode::Split,
            Mode::Split => Mode::Markdown,
            Mode::Markdown => Mode::Preview,
        };
        self.pick_mode(next, window, cx);
    }

    pub fn set_status(&mut self, s: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.status = s.into();
        cx.notify();
    }

    /// The note's Markdown, filling the panel.
    fn source(&self, cx: &mut Context<Self>) -> Div {
        let input = self.markdown_editor(cx).bordered(false).h_full();
        self.follows_links(input, cx).size_full()
    }

    /// `input` so that Ctrl+click (Cmd+click on a Mac) on a link opens the note it names.
    fn follows_links(&self, input: Editor, cx: &mut Context<Self>) -> Div {
        div()
            .size_full()
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseUpEvent, window, cx| {
                    if ev.modifiers.secondary(cx) {
                        this.follow_at_cursor(window, cx);
                    }
                }),
            )
            .child(input)
    }

    /// The text field the note is typed in, in every mode that has one.
    fn markdown_editor(&self, cx: &mut Context<Self>) -> Editor {
        let me = cx.entity().downgrade();
        let paste_me = me.clone();
        Editor::new(&self.editor)
            .on_paste(move |item, window, cx| {
                let found = pictures::pasted(item);
                let any = !found.is_empty();
                if any {
                    let _ = paste_me.update(cx, |this, cx| this.add_pictures(found, false, window, cx));
                }
                any
            })
            .context_menu({
                // What a marked word may be meant to be, the plugins' actions offered on the
                // selection (make it a claim...), then the usual Cut, Copy, Paste.
                let me = me.clone();
                move |mut menu, _window, cx| {
                    let (offered, range) = me
                        .upgrade()
                        .map(|e| e.read(cx).selection_actions(cx))
                        .unwrap_or_default();
                    let selected = !range.is_empty();
                    let marked = me
                        .upgrade()
                        .and_then(|e| e.read(cx).editor.read(cx).context_menu_misspelling(cx));
                    if let Some(marked) = marked {
                        for guess in marked.guesses {
                            let fix = CorrectSpelling {
                                replacement: guess.clone(),
                            };
                            menu = menu.menu(guess, Box::new(fix));
                        }
                        menu = menu
                            .separator()
                            .menu("Add to dictionary", Box::new(LearnSpelling))
                            .separator();
                    }
                    for a in &offered {
                        menu = menu.menu(
                            a.label.clone(),
                            Box::new(RunOnSelection {
                                id: a.id.to_string(),
                                start: range.start,
                                end: range.end,
                            }),
                        );
                    }
                    if !offered.is_empty() {
                        menu = menu.separator();
                    }
                    gpui_kit::component::input::default_context_menu(
                        menu,
                        gpui_kit::base::input::InputContextMenuCapabilities::new().selection(selected),
                    )
                }
            })
    }
}

impl EventEmitter<PanelEvent> for NoteEditor {}

impl Focusable for NoteEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for NoteEditor {
    fn panel_name(&self) -> &'static str {
        if self.tab { TAB_PANEL } else { "NoteEditor" }
    }

    fn set_active(&mut self, active: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.shown = active;
        if active {
            self.unseen = false;
            self.activate(cx);
        }
        cx.notify();
    }

    fn on_removed(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.save_now(cx);
        if self.is_active(cx) {
            self.lore.update(cx, |l, cx| {
                l.active_editor = None;
                cx.emit(LoreEvent::TabClosed);
            });
        }
    }

    /// A tab remembers its note in the saved layout, so it opens again on the same one.
    fn dump(&self, _: &App) -> gpui_kit::component::dock::PanelState {
        use gpui_kit::component::dock::{PanelInfo, PanelState};
        let mut state = PanelState::new(self.panel_name());
        if self.tab {
            state.info = PanelInfo::panel(serde_json::json!({ "note": self.rel }));
        }
        state
    }
}

/// The saved-layout name of extra note tabs.
pub const TAB_PANEL: &str = "NoteTab";

/// The note a saved tab showed, from its layout entry.
pub fn tab_note(info: &gpui_kit::component::dock::PanelInfo) -> Option<String> {
    match info {
        gpui_kit::component::dock::PanelInfo::Panel(v) => v.get("note")?.as_str().map(str::to_string),
        _ => None,
    }
}

impl Panel for NoteEditor {
    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.rel {
            Some(rel) => {
                let dirty = if self.dirty(cx) { " •" } else { "" };
                let title = format!("{}{dirty}", name_of(rel));
                if self.unseen {
                    // Opened from elsewhere while behind another tab: the tab lights up.
                    let accent = cx.theme().primary;
                    h_flex()
                        .gap_1()
                        .items_center()
                        .text_color(accent)
                        .child(div().size(px(6.)).rounded(px(6.)).bg(accent))
                        .child(title)
                        .into_any_element()
                } else {
                    title.into_any_element()
                }
            }
            _ => "Note".into_any_element(),
        }
    }
}

impl Render for NoteEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let clash_bar = self.clash_bar(cx);
        let path = self.rel.as_deref().unwrap_or("");
        let path = path.trim_end_matches(".md").replace('/', "  ›  ");
        let theme = cx.theme();
        let toolbar = h_flex()
            .px_2()
            .py_1()
            .gap_2()
            .border_b_1()
            .border_color(theme.border)
            .child(
                Button::new("back")
                    .ghost()
                    .xsmall()
                    .icon(IconName::ArrowLeft)
                    .tooltip("Back (Alt+Left)")
                    .on_click(cx.listener(|this, _, _, cx| this.lore.update(cx, |l, cx| l.back(cx)))),
            )
            .child(
                Button::new("forward")
                    .ghost()
                    .xsmall()
                    .icon(IconName::ArrowRight)
                    .tooltip("Forward (Alt+Right)")
                    .on_click(cx.listener(|this, _, _, cx| this.lore.update(cx, |l, cx| l.forward(cx)))),
            )
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .truncate()
                    .child(path),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(self.status.clone()),
            )
            .child(
                Button::new("headings")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Menu)
                    .tooltip(format!(
                        "Go to a heading ({})",
                        crate::commands::usual("note.heading")
                    ))
                    .on_click(cx.listener(|this, _, window, cx| this.go_to_heading(window, cx))),
            )
            .child(
                ButtonGroup::new("mode")
                    .outline()
                    .xsmall()
                    .child(
                        Button::new("m-preview")
                            .label("Preview")
                            .selected(mode == Mode::Preview),
                    )
                    .child(
                        Button::new("m-live")
                            .label("Live")
                            .tooltip("The preview, but you can type in it")
                            .selected(mode == Mode::Live),
                    )
                    .child(
                        Button::new("m-split")
                            .label("Split")
                            .selected(mode == Mode::Split),
                    )
                    .child(
                        Button::new("m-markdown")
                            .label("Markdown")
                            .selected(mode == Mode::Markdown),
                    )
                    .on_click(cx.listener(|this, clicked: &Vec<usize>, window, cx| {
                        let mode = match clicked.first() {
                            Some(0) => Mode::Preview,
                            Some(1) => Mode::Live,
                            Some(2) => Mode::Split,
                            _ => Mode::Markdown,
                        };
                        this.pick_mode(mode, window, cx);
                    })),
            );

        let content = match mode {
            Mode::Preview => div()
                .size_full()
                .child(self.preview(window, cx))
                .into_any_element(),
            Mode::Live => self.live_view(window, cx),
            Mode::Markdown => self.source(cx).into_any_element(),
            Mode::Split => h_flex()
                .size_full()
                .child(div().flex_1().h_full().min_w_0().child(self.source(cx)))
                .child(div().w(px(1.)).h_full().bg(cx.theme().border))
                .child(div().flex_1().h_full().min_w_0().child(self.preview(window, cx)))
                .into_any_element(),
        };

        v_flex()
            .size_full()
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &GoToHeading, window, cx| this.go_to_heading(window, cx)))
            .on_action(
                cx.listener(|this, _: &NoteFromSelection, window, cx| this.note_from_selection(window, cx)),
            )
            .on_action(cx.listener(|this, a: &RunOnSelection, window, cx| {
                this.run_on_selection(&a.id, a.start..a.end, window, cx)
            }))
            .child(toolbar)
            .children(clash_bar)
            .child({
                let over = cx.theme().drop_target;
                div()
                    .flex_1()
                    .min_h_0()
                    // After typing, nothing counts as under the mouse until it moves, and a drag from
                    // another program isn't a move: without this the drop would be ignored.
                    .on_drag_move(|e: &DragMoveEvent<ExternalPaths>, window, cx| {
                        if window.last_input_was_keyboard() {
                            let moved = e.event.clone();
                            window.defer(cx, |window, cx| {
                                window.dispatch_event(PlatformInput::MouseMove(moved), cx);
                            });
                        }
                    })
                    .relative()
                    .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                        this.drop_files(paths.paths(), window, cx)
                    }))
                    .child(content)
                    // Over the text and the preview alike, which paint their own background.
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(over)),
                    )
            })
    }
}
