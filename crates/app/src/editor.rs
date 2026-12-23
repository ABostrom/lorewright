//! Centre panel: the note itself. Preview, Live, Split or Markdown, saving as you type.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{
    CorrectSpelling, Editor, EditorState, InputEvent, LearnSpelling, SpellChecker,
};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use crate::pictures::{self, Picture};
use crate::spelling::Spelling;
use crate::state::drafts::{self, Clash};
use crate::state::{Lore, LoreEvent, name_of};
use crate::wikilinks;
use lorewright_panel_view::callouts::{self, Folds};
use lorewright_panel_view::rtl;

mod embeds;
mod live;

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

/// A note's body with the plugins' renderers and hooks applied, and what it was made from.
struct Drawn {
    note: Option<usize>,
    body: String,
    plugins: Arc<lorewright_core::snapshot::Snapshot>,
    /// The vault its Dataview queries were answered from, by its stamp; 0 when it has none.
    vault: u64,
    text: String,
}

/// The Markdown with its queries answered. The blocks that have panels stay as written, for
/// [`NoteEditor::live_in`].
fn as_answered(md: &str, vault: &lorewright_core::Vault, note: Option<usize>) -> String {
    let reader = lorewright_dataview::Reader::new(vault, lorewright_core::visibility::Trust::Full);
    reader.leaves_live().draw(md, note)
}

/// How long a draw of the preview waits for the plugins before it goes ahead with what it has.
/// Most answer well within it, so nothing flickers; a slow package costs this once per change.
const DRAW_WAIT: Duration = Duration::from_millis(20);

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

    /// Check the text with the app's dictionary, whichever it is now.
    fn follow_spelling(&mut self, cx: &mut Context<Self>) {
        let words = cx.global::<Spelling>().words.clone();
        self.editor.update(cx, |e, cx| {
            e.set_spell_checker(words.map(|w| w as std::rc::Rc<dyn SpellChecker>), cx)
        });
        self.check_spelling(cx);
    }

    /// Find the misspelled words. The right-click menu asks the editor's own checker; underlining
    /// them is up to us, as an editor with Markdown colouring doesn't.
    fn check_spelling(&mut self, cx: &mut Context<Self>) {
        let words = cx.try_global::<Spelling>().and_then(|s| s.words.clone());
        let text = self.text(cx);
        self.misspelled = words.map_or_else(Vec::new, |w| w.misspelled_words(&text, cx));
        // The old underlines moved with the text, so these are drawn anew even if they look alike.
        self.underline(true, cx);
    }

    /// Underline the misspelled words, but not the one being typed: the cursor is at its end.
    fn underline(&mut self, anew: bool, cx: &mut Context<Self>) {
        use gpui_kit::component::input::TextDecoration;
        let at = self.editor.read(cx).selected_range();
        let show: Vec<Range<usize>> = self
            .misspelled
            .iter()
            .filter(|w| !(at.is_empty() && at.end == w.end))
            .cloned()
            .collect();
        if !anew && show == self.underlined {
            return;
        }
        let style = HighlightStyle {
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                color: Some(crate::look::colour("problem")),
                wavy: true,
            }),
            ..Default::default()
        };
        let marks = show
            .iter()
            .map(|w| TextDecoration::new(w.clone(), style))
            .collect();
        self.underlined = show;
        match &self.underlines {
            Some(d) => d.set(marks, cx),
            None => {
                self.underlines = Some(
                    self.editor
                        .update(cx, |e, cx| e.create_decorations_collection(marks, cx)),
                )
            }
        }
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

    /// The vault was read again. Stay on the same note with what is typed in it, unless a command
    /// went to another one.
    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = (self.rel.clone(), self.text(cx));
        self.hand_over(cx);
        let current = self.lore.read(cx).current_rel();
        if self.is_active(cx) && current.is_some() && current != self.own_path(cx) {
            self.load(current, window, cx);
        } else {
            self.find_own(window, cx);
        }
        // Say so only when what's shown changed: most reloads are other notes' writes.
        if self.rel == shown.0 && self.text(cx) != shown.1 {
            self.status = "Reloaded: changed on disk".into();
        }
    }

    /// Where this panel's note is in the vault as it is now, if it's still there.
    fn own_path(&self, cx: &App) -> Option<String> {
        let lore = self.lore.read(cx);
        let v = lore.vault.as_ref()?;
        Some(v.notes[lore.where_now(v, self.rel.as_ref()?)?].rel.clone())
    }

    /// Find this panel's note again in a vault just read: by path, or by name if it moved. Its
    /// index may be another now, and its text too.
    fn find_own(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.own_path(cx);
        let lore = self.lore.read(cx);
        let typed = self.rel.clone().filter(|r| lore.drafts().contains_key(r));
        match found.or(typed) {
            Some(rel) if self.rel.as_ref() == Some(&rel) => {
                self.note = lore.vault.as_ref().and_then(|v| v.index_of(&rel));
                self.follow(window, cx);
            }
            Some(rel) => {
                // Moved: the same text at another path. The timer saves by path, so set it again.
                self.note = lore.vault.as_ref().and_then(|v| v.index_of(&rel));
                self.rel = Some(rel);
                self.follow(window, cx);
                if self.dirty(cx) {
                    self.schedule_save(cx);
                }
            }
            None if self.rel.as_ref().is_some_and(|r| lore.on_its_way(r)) => {
                self.lore.update(cx, |l, _| l.read_again())
            }
            None => self.load(None, window, cx),
        }
    }

    fn refresh_names(&mut self, cx: &mut Context<Self>) {
        let lore = self.lore.read(cx);
        let list = lore
            .vault
            .as_ref()
            .map(|v| {
                v.notes
                    .iter()
                    .map(|n| {
                        let aliases = n
                            .field("aliases")
                            .map(lorewright_core::fm::list_items)
                            .unwrap_or_default();
                        (n.stem.clone(), n.traits.join(", "), aliases)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let heads: HashMap<String, Vec<String>> = lore
            .vault
            .as_ref()
            .map(|v| {
                let mut m = std::collections::HashMap::new();
                for n in &v.notes {
                    let h = crate::complete::headings_of(&n.body);
                    if h.is_empty() {
                        continue;
                    }
                    for a in n
                        .field("aliases")
                        .map(lorewright_core::fm::list_items)
                        .unwrap_or_default()
                    {
                        m.entry(a.to_lowercase()).or_insert_with(|| h.clone());
                    }
                    m.insert(n.stem.to_lowercase(), h);
                }
                m
            })
            .unwrap_or_default();
        *self.headings.borrow_mut() = heads;
        *self.fields.borrow_mut() = lore
            .schema
            .as_ref()
            .map(|s| {
                s.traits
                    .iter()
                    .map(|(name, t)| {
                        let fields = t
                            .fields
                            .iter()
                            .map(|(f, def)| crate::complete::FieldInfo {
                                name: f.clone(),
                                kind: def.kind.clone(),
                                to: def.to.clone(),
                                values: def.values.clone(),
                            })
                            .collect();
                        (name.clone(), fields)
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.targets.clear();
        for (name, traits, aliases) in &list as &Vec<(String, String, Vec<String>)> {
            let all: Vec<String> = traits
                .split(", ")
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .collect();
            for a in aliases {
                self.targets
                    .entry(a.to_lowercase())
                    .or_insert_with(|| all.clone());
            }
            self.targets.insert(name.to_lowercase(), all);
        }
        *self.names.borrow_mut() = list;
    }

    /// Colour the Markdown by what it means (see `highlight`): links by the kind of note they
    /// reach, missing notes, fields pointing at the wrong kind of note, values a field doesn't
    /// allow, keys no trait defines, callouts, tags and comments.
    fn decorate(&mut self, cx: &mut Context<Self>) {
        use crate::highlight::Mark;
        use crate::look::{colour, trait_colour};
        use gpui_kit::component::input::TextDecoration;
        use gpui_kit::{FontStyle, FontWeight, HighlightStyle, UnderlineStyle};
        let text = self.text(cx);
        // First, as the first collection made wins: marks go faint even on a coloured link.
        let emphasis = match self.mode {
            Mode::Live => live::emphasis(&text, false, cx),
            _ => Vec::new(),
        };
        match &self.emphasis {
            Some(d) => d.set(emphasis, cx),
            None => {
                let d = self
                    .editor
                    .update(cx, |e, cx| e.create_decorations_collection(emphasis, cx));
                self.emphasis = Some(d);
            }
        }
        let lore = self.lore.read(cx);
        let marks = crate::highlight::marks(&text, lore.schema.as_deref(), &self.targets);
        let wavy = |c: gpui_kit::Hsla| HighlightStyle {
            color: Some(c),
            underline: Some(UnderlineStyle {
                thickness: gpui_kit::px(1.),
                color: Some(c),
                wavy: true,
            }),
            ..Default::default()
        };
        let plain = |c: gpui_kit::Hsla| HighlightStyle {
            color: Some(c),
            ..Default::default()
        };
        let mut out: Vec<TextDecoration> = marks
            .into_iter()
            .map(|(range, mark)| {
                let style = match mark {
                    Mark::Link(t) if t.is_empty() => plain(cx.theme().link),
                    Mark::Link(t) => plain(trait_colour(&t)),
                    Mark::Missing => wavy(colour("missing")),
                    Mark::WrongKind | Mark::BadValue => wavy(colour("problem")),
                    Mark::Embed => HighlightStyle {
                        font_style: Some(FontStyle::Italic),
                        ..Default::default()
                    },
                    Mark::Key(t) => HighlightStyle {
                        color: Some(trait_colour(&t).opacity(0.85)),
                        font_weight: Some(FontWeight::MEDIUM),
                        ..Default::default()
                    },
                    Mark::UnknownKey => HighlightStyle {
                        color: Some(colour("problem")),
                        font_style: Some(FontStyle::Italic),
                        ..Default::default()
                    },
                    // A plugin's callout type (`[!truth]`) in its own colour; any other in the theme's.
                    Mark::Callout(name) => HighlightStyle {
                        color: Some(
                            lorewright_plugin_ui::callout(name.trim_end_matches(['-', '+']))
                                .and_then(|c| crate::look::parse_hex(c.colour))
                                .unwrap_or_else(|| colour("callout")),
                        ),
                        font_weight: Some(FontWeight::BOLD),
                        ..Default::default()
                    },
                    Mark::Tag => plain(colour("tag")),
                    Mark::Comment => HighlightStyle {
                        color: Some(colour("comment")),
                        font_style: Some(FontStyle::Italic),
                        ..Default::default()
                    },
                };
                TextDecoration::new(range, style)
            })
            .collect();
        if self.mode == Mode::Live {
            out.extend(live::emphasis(&text, true, cx));
        }
        match &self.decorations {
            Some(d) => d.set(out, cx),
            None => {
                let d = self
                    .editor
                    .update(cx, |e, cx| e.create_decorations_collection(out, cx));
                self.decorations = Some(d);
            }
        }
        self.check_spelling(cx);
    }

    /// Ctrl+Shift+O: pick one of the note's headings and put the cursor on it.
    /// The selected text becomes a link to a note, as other note
    /// apps do. A short selection on one line names the note: pick it or make it, and the text
    /// turns into `[[Name]]` (or `[[Name|text]]`). A longer selection moves into the new note,
    /// below its title, and leaves `[[Name]]` in its place. The editor stays on this note.
    pub fn note_from_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::WindowExt as _;
        if self.note.is_none() {
            return;
        }
        if self.mode == Mode::Preview {
            window.push_notification("Select the text in Split or Markdown first.", cx);
            return;
        }
        let (range, text) = {
            let e = self.editor.read(cx);
            (e.selected_range(), e.selected_text().to_string())
        };
        if text.trim().is_empty() {
            window.push_notification("Select some text first: it becomes the new note's name.", cx);
            return;
        }
        let (name, body) = selection_plan(&text);
        let me = cx.entity().downgrade();
        let shown = text.trim().to_string();
        let extract = body.is_some();
        let on_pick: crate::switcher::OnPick = std::rc::Rc::new(move |picked: &str, window, cx| {
            let link = if extract || picked.eq_ignore_ascii_case(&shown) {
                format!("[[{picked}]]")
            } else {
                format!("[[{picked}|{shown}]]")
            };
            let (range, text) = (range.clone(), text.clone());
            let _ = me.update(cx, |this, cx| {
                this.editor.update(cx, |e, cx| {
                    // Only where the selection still holds the same text: it may have moved.
                    e.set_selected_range(range.clone(), cx);
                    if e.selected_text() != text.as_str() {
                        return;
                    }
                    // Keep the spaces round a short selection outside the link.
                    let lead = &text[..text.len() - text.trim_start().len()];
                    let tail = &text[text.trim_end().len()..];
                    e.replace(format!("{lead}{link}{tail}"), window, cx);
                });
                this.editor.read(cx).focus_handle(cx).focus(window, cx);
                this.save_now(cx);
            });
        });
        crate::switcher::open_for_selection(self.lore.clone(), &name, body, on_pick, window, cx);
    }

    /// Bring pictures into the vault and put them in the note: where the cursor is, or at its end
    /// when there is no cursor to go by (in the preview, or among the note's fields). `apart` puts
    /// them below the cursor's line rather than in it: a mouse is no way to aim between two words.
    fn add_pictures(
        &mut self,
        pictures: Vec<Picture>,
        apart: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(rel), Some(vault)) = (self.rel.clone(), self.lore.read(cx).vault.clone()) else {
            return;
        };
        self.set_status("Adding the picture…", cx);
        // Where they go, in the text as it is now: typing may go on meanwhile.
        let text = self.text(cx);
        let body = text.len() - lorewright_core::note::split_frontmatter(&text).1.len();
        let cursor = self.editor.read(cx).selected_range();
        let place = (self.mode != Mode::Preview && cursor.start >= body).then(|| {
            let (spot, round) = match apart {
                true => below_line(&text, cursor.start),
                false => (cursor, ("", "")),
            };
            (text, spot, round)
        });
        let note = name_of(&rel).to_string();
        let job = cx.background_spawn(async move {
            let mut vault = vault;
            let mut done = Vec::new();
            for p in &pictures {
                let kept = pictures::keep(&vault, &note, p);
                if let Ok(k) = &kept {
                    // So the next one can't take the same name.
                    Arc::make_mut(&mut vault).add_file(&k.path);
                }
                done.push(kept);
            }
            done
        });
        cx.spawn_in(window, async move |this, cx| {
            let done = job.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.pictures_added(&rel, place, done, window, cx)
            });
        })
        .detach();
    }

    fn pictures_added(
        &mut self,
        rel: &str,
        place: Option<Place>,
        done: Vec<Result<pictures::Kept, String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gpui_kit::component::WindowExt as _;
        let mut embeds = Vec::new();
        for kept in done {
            match kept {
                Ok(k) => {
                    if k.new {
                        self.lore.update(cx, |l, _| l.file_added(&k.path));
                    }
                    embeds.push(k.embed());
                }
                Err(e) => window.push_notification(format!("Couldn't add a picture: {e}"), cx),
            }
        }
        if embeds.is_empty() {
            return self.set_status("", cx);
        }
        if self.rel.as_deref() != Some(rel) {
            // Another note was opened meanwhile: it isn't the one the picture was meant for.
            let what = format!("To show it in {}, add {}", name_of(rel), embeds.join(" "));
            return window.push_notification(format!("The picture is in the vault. {what}"), cx);
        }
        let text = self.text(cx);
        let mut new = embeds.join("\n");
        let at_end = place.is_none();
        let spot = match place {
            Some((was, spot, (before, after))) => {
                new = format!("{before}{new}{after}");
                let (cut, with) = drafts::difference(&was, &text);
                let now = |at| drafts::moved(at, &cut, with.len());
                now(spot.start)..now(spot.end)
            }
            None => {
                let body = lorewright_core::note::split_frontmatter(&text).1;
                let gap = match body {
                    b if b.trim().is_empty() && text.ends_with('\n') => "",
                    b if b.ends_with("\n\n") => "",
                    b if b.ends_with('\n') => "\n",
                    _ => "\n\n",
                };
                new = format!("{gap}{new}\n");
                text.len()..text.len()
            }
        };
        self.editor.update(cx, |e, cx| {
            let cursor = e.selected_range();
            let after = spot.start + new.len();
            e.set_selected_range(spot.clone(), cx);
            e.replace(new.clone(), window, cx);
            // On from the picture, or where the typing has got to since.
            let on = if cursor.end > spot.end {
                drafts::moved(cursor.end, &spot, new.len())
            } else {
                after
            };
            e.set_selected_range(on..on, cx);
        });
        if at_end {
            window.push_notification("Added at the end of the note.", cx);
        }
    }

    /// Files let go over the note. In Live mode and the Markdown they go where they were dropped.
    fn drop_files(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::WindowExt as _;
        let (found, others) = pictures::among(paths);
        if others > 0 {
            window.push_notification("Only pictures can be dropped into a note.", cx);
        }
        if found.is_empty() {
            return;
        }
        if self.mode != Mode::Preview {
            let mouse = window.mouse_position();
            // In Live mode most of the note is drawn over the text field.
            let drawn = (self.mode == Mode::Live)
                .then(|| self.live_place(mouse, cx))
                .flatten();
            self.editor.update(cx, |e, cx| {
                let at = drawn.unwrap_or_else(|| e.index_for_mouse_position(mouse).0);
                e.set_selected_range(at..at, cx);
                e.focus(window, cx);
            });
        }
        self.add_pictures(found, true, window, cx);
    }

    /// The plugins' actions offered on the current selection, and the selection.
    fn selection_actions(&self, cx: &App) -> (Vec<lorewright_core::Action>, std::ops::Range<usize>) {
        let range = self.editor.read(cx).selected_range();
        if range.is_empty() || self.mode == Mode::Preview {
            return (Vec::new(), range);
        }
        let l = self.lore.read(cx);
        let Some(v) = l.vault.as_ref() else {
            return (Vec::new(), range);
        };
        let mut acx = lorewright_core::ActionCx::new(v, l.schema.as_deref(), self.note, "");
        acx.selection = Some(range.clone());
        (lorewright_core::action::offered(&acx), range)
    }

    /// Run a plugin's action on the selected text. It is passed as offsets into the note's body.
    fn run_on_selection(
        &mut self,
        id: &str,
        range: std::ops::Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(a), Some(rel)) = (lorewright_core::action::get(id), self.rel.clone()) else {
            return;
        };
        self.save_now(cx);
        let text = self.text(cx);
        let start = text.len() - lorewright_core::note::split_frontmatter(&text).1.len();
        let Some(words) = text.get(range.clone()).filter(|_| range.start >= start) else {
            self.set_status("Select words in the note's text, not its fields.", cx);
            return;
        };
        let on = crate::run_action::On {
            rel: Some(rel),
            selection: Some((range.start - start, words.to_string())),
        };
        crate::run_action::run(self.lore.clone(), a, on, window, cx);
    }

    pub fn go_to_heading(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::WindowExt as _;
        use gpui_kit::component::command::{Command, CommandItem, CommandState};
        let heads = crate::complete::outline(&self.text(cx));
        if self.note.is_none() || heads.is_empty() {
            return;
        }
        let state = cx.new(|cx| CommandState::new(window, cx));
        let focus = state.clone();
        let me = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let heads = heads.clone();
            let state = state.clone();
            let me = me.clone();
            dialog
                .close_button(false)
                .p_0()
                .w(px(520.))
                .content(move |content, _, cx| {
                    let muted = cx.theme().muted_foreground;
                    let items: Vec<CommandItem> = heads
                        .iter()
                        .map(|h| {
                            let (text, level) = (h.text.clone(), h.level);
                            CommandItem::new().label(text.clone()).child(move |_, _| {
                                h_flex()
                                    .pl(px(14. * (level.saturating_sub(1)) as f32))
                                    .gap_2()
                                    .child(div().text_xs().text_color(muted).child("#".repeat(level)))
                                    .child(text.clone())
                            })
                        })
                        .collect();
                    let heads = heads.clone();
                    let me = me.clone();
                    content.child(
                        Command::new(&state)
                            .bordered(false)
                            .placeholder("Go to a heading…")
                            .items(items)
                            .max_h(px(420.))
                            .on_confirm(move |ix, window, cx| {
                                if let Some(h) = heads.get(ix.row) {
                                    let line = h.line;
                                    let _ =
                                        me.update(cx, |this, cx| this.put_cursor_on_line(line, window, cx));
                                }
                                window.close_dialog(cx);
                            }),
                    )
                })
        });
        focus.update(cx, |s, cx| s.focus(window, cx));
    }

    /// Show the Markdown (beside the preview, if that was all that showed) with the cursor on `line`.
    fn put_cursor_on_line(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::Preview {
            self.set_mode(Mode::Split, window, cx);
        }
        self.editor.update(cx, |e, cx| {
            e.set_cursor_position(
                lsp_types::Position {
                    line: line as u32,
                    character: 0,
                },
                window,
                cx,
            )
        });
    }

    /// Open the note named by the link under the cursor, if there is one.
    fn follow_at_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let at = self.editor.read(cx).cursor();
        if let Some((target, heading)) = link_at(&text, at) {
            self.save_now(cx);
            if target.is_empty() {
                if let Some(h) = heading {
                    self.jump_to_heading(&h, window, cx);
                }
                return;
            }
            self.jump = heading;
            self.lore.update(cx, |l, cx| l.follow(&target, cx));
        }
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

    fn text(&self, cx: &App) -> String {
        self.editor.read(cx).value().to_string()
    }

    #[cfg(test)]
    pub fn shown_text(&self, cx: &App) -> String {
        self.text(cx)
    }

    fn text_len(&self, cx: &App) -> usize {
        self.editor.read(cx).text().len()
    }

    /// Whether the note has typing that isn't in its file yet.
    fn dirty(&self, cx: &App) -> bool {
        let drafts = self.lore.read(cx).drafts();
        self.rel.as_ref().is_some_and(|r| drafts.contains_key(r))
    }

    /// Give [`Lore`] what was typed since last time. False if nothing was.
    fn hand_over(&mut self, cx: &mut Context<Self>) -> bool {
        let text = self.text(cx);
        let Some(rel) = self.rel.as_ref().filter(|_| text != self.agreed) else {
            return false;
        };
        self.lore
            .update(cx, |l, _| l.typed(rel, &self.base, text.clone()));
        self.agreed = text;
        true
    }

    /// Show the note's text as [`Lore`] has it: what is typed and not saved, else its file. The
    /// cursor keeps its place in the words round it. Typing not handed over yet always wins.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hand_over(cx);
        // Half a character is being composed, and a new text would drop it. What this rests on
        // stays the same too, so if the file changed, the next save finds out.
        if self.editor.read(cx).is_composing() {
            return;
        }
        let Some(rel) = &self.rel else { return };
        let lore = self.lore.read(cx);
        let text = match lore.drafts().get(rel) {
            Some(d) => {
                self.base = d.base.clone();
                d.text.clone()
            }
            None => {
                // As in `load`. With nothing left to save, what's shown is what the file last said.
                let Some(text) = read_note(lore, rel) else {
                    self.base = Some(self.agreed.clone());
                    return self.lore.update(cx, |l, _| l.read_again());
                };
                self.base = Some(text.clone());
                text
            }
        };
        if text == self.agreed {
            return;
        }
        let (cut, with) = drafts::difference(&self.agreed, &text);
        let with = with.to_string();
        self.editor.update(cx, |e, cx| {
            let was = e.selected_range();
            let at = |b| drafts::moved(b, &cut, with.len());
            e.set_selected_range(cut.clone(), cx);
            e.replace(with.clone(), window, cx);
            e.set_selected_range(at(was.start)..at(was.end), cx);
        });
        self.agreed = text;
        self.decorate(cx);
        cx.notify();
    }

    fn path_of(&self, i: usize, cx: &App) -> Option<String> {
        let v = self.lore.read(cx).vault.as_ref()?;
        v.notes.get(i).map(|n| n.rel.clone())
    }

    fn load_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.lore.read(cx).current_rel();
        self.load(current, window, cx)
    }

    /// Show the note at `rel`, with whatever is typed in it and not saved.
    fn load(&mut self, rel: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        // Leaving a note saves it first.
        self.save_now(cx);
        // Gone since the vault was read, by a rename perhaps. Shown empty, its next letter would make a new
        // note by the old name, so wait for the vault to be read again.
        let gone = rel.as_ref().is_some_and(|r| {
            let lore = self.lore.read(cx);
            !lore.drafts().contains_key(r) && read_note(lore, r).is_none()
        });
        if gone {
            return self.lore.update(cx, |l, _| l.read_again());
        }
        if rel != self.rel
            && let Some(m) = self.restore_mode.take()
        {
            self.mode = m;
        }
        let lore = self.lore.read(cx);
        self.note = rel
            .as_ref()
            .and_then(|r| lore.vault.as_ref().and_then(|v| v.index_of(r)));
        let draft = rel.as_ref().and_then(|r| lore.drafts().get(r));
        self.base = match draft {
            Some(d) => d.base.clone(),
            None => rel.as_ref().and_then(|r| read_note(lore, r)),
        };
        let text = draft.map(|d| d.text.clone()).or_else(|| self.base.clone());
        self.agreed = text.unwrap_or_default();
        if self.rel != rel {
            self.folds = Folds::default();
        }
        self.rel = rel;
        self.status = "".into();
        let text = self.agreed.clone();
        self.editor.update(cx, |e, cx| e.set_value(text, window, cx));
        if self.mode == Mode::Live {
            self.leave_fields(cx);
            self.live.scroll.set_offset(point(px(0.), px(0.)));
        }
        self.decorate(cx);
        self.preview_scroll.set_offset(point(px(0.), px(0.)));
        // Following a link in the preview drops the clicked text, and focus with it; keep the
        // keyboard (Ctrl K and the rest) working by giving it to the note.
        if window.focused(cx).is_none() {
            self.focus_handle.focus(window, cx);
        }
        if let Some(h) = self.jump.take() {
            self.jump_to_heading(&h, window, cx);
        }
        cx.notify();
    }

    /// Show a heading of the open note: the cursor on it in the Markdown, and the preview scrolled
    /// to about where it is (once the preview has been laid out).
    fn jump_to_heading(&mut self, heading: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let want = heading.trim().to_lowercase();
        let Some(h) = crate::complete::outline(&text)
            .into_iter()
            .find(|h| h.text.to_lowercase() == want || lorewright_core::mdlink::is_heading(&want, &h.text))
        else {
            return;
        };
        self.show_line(h.line, window, cx);
    }

    /// Show line `line` (0-based, frontmatter included) of the open note: the cursor on it in the
    /// Markdown, and the preview scrolled to about where it is. Used for headings and search hits.
    pub fn show_line(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        if self.mode != Mode::Preview {
            self.put_cursor_on_line(line, window, cx);
        }
        // The preview has no line positions, so go by how far through the body's text the line
        // is (long paragraphs take more room than short lines, so bytes beat line counts).
        let body = lorewright_core::note::split_frontmatter(&text).1;
        let body_start = text.len() - body.len();
        let at: usize = text.lines().take(line).map(|l| l.len() + 1).sum();
        let fraction = at.saturating_sub(body_start) as f32 / body.len().max(1) as f32;
        scroll_preview_when_laid_out(self.preview_scroll.clone(), fraction, 20, window);
    }

    pub fn set_status(&mut self, s: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.status = s.into();
        cx.notify();
    }

    fn schedule_save(&mut self, cx: &mut Context<Self>) {
        self.status = "Editing…".into();
        self.awaiting_check = false;
        self._autosave = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(800)).await;
            let _ = this.update(cx, |this, cx| this.save_now(cx));
        }));
    }

    /// Save what is typed here without waiting for a pause ([`Lore::save`]).
    pub fn save_now(&mut self, cx: &mut Context<Self>) {
        self._autosave = None;
        self.hand_over(cx);
        if let Some(rel) = self.rel.clone() {
            self.lore.update(cx, |l, cx| l.save(&rel, cx));
        }
    }

    /// The bar over a note whose file changed while it was being typed in: nothing is saved until
    /// one side is picked.
    fn clash_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let rel = self.rel.clone()?;
        let clash = self.lore.read(cx).drafts().get(&rel)?.clash?;
        let name = name_of(&rel);
        let (what, theirs, tip) = match clash {
            Clash::Changed => (
                format!("{name} was changed outside while you were typing. Your text isn't saved yet."),
                "Take the file's",
                "Show the file as it is now, and let your typing go",
            ),
            Clash::Gone => (
                format!("{name} was deleted while you were typing. Your text isn't saved yet."),
                "Let it go",
                "Leave the note deleted, and let your typing go",
            ),
        };
        let settle = |mine: bool| {
            let rel = rel.clone();
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.hand_over(cx);
                this.lore.update(cx, |l, cx| l.settle(&rel, mine, cx));
            })
        };
        let (mine, theirs_go) = (settle(true), settle(false));
        let theme = cx.theme();
        Some(
            h_flex()
                .px_2()
                .py_1()
                .gap_2()
                .border_b_1()
                .border_color(theme.border)
                .bg(theme.warning.opacity(0.15))
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .small()
                        .text_color(theme.warning),
                )
                .child(div().flex_1().text_sm().child(what))
                .child(
                    Button::new("keep-mine")
                        .primary()
                        .xsmall()
                        .label("Keep mine")
                        .tooltip("Save your text over the file. Undo last change brings the file's back")
                        .on_click(mine),
                )
                .child(
                    Button::new("take-theirs")
                        .outline()
                        .xsmall()
                        .label(theirs)
                        .tooltip(tip)
                        .on_click(theirs_go),
                ),
        )
    }

    /// `body` as the plugins want it shown. They are asked once per change, in the background: the
    /// preview draws many times a second, and a package's renderer may be slow. Until they
    /// answer, the note's last drawing stands in, or its plain Markdown.
    fn drawn_body(&mut self, body: &str, cx: &mut Context<Self>) -> String {
        use lorewright_core::{render, snapshot};
        // Its Dataview queries are answered from the vault, so a change to any note may change them.
        let vault = lorewright_dataview::draws(body)
            .then(|| self.lore.read(cx).vault.clone())
            .flatten();
        if vault.is_none() && !render::draws(body) {
            return body.to_string();
        }
        let stamp = vault.as_ref().map_or(0, |v| v.stamp());
        // Another snapshot (a plugin switched, a setting changed) may draw it another way.
        let plugins = snapshot::current();
        if let Some(d) = &self.drawn
            && d.body == body
            && d.vault == stamp
            // `this` in a query is the note it's in.
            && (vault.is_none() || d.note == self.note)
            && Arc::ptr_eq(&d.plugins, &plugins)
        {
            return d.text.clone();
        }
        // One at a time: when it ends the preview draws again, and asks for the newest text.
        if self.drawing.is_none() {
            let (note, source) = (self.note, body.to_string());
            let (tx, rx) = std::sync::mpsc::channel();
            let job = cx.background_spawn(async move {
                let asked = match &vault {
                    Some(v) => as_answered(&source, v, note),
                    None => source.clone(),
                };
                let text = snapshot::with(plugins.clone(), || render::prepare(&asked));
                let _ = tx.send(Drawn {
                    note,
                    body: source,
                    plugins,
                    vault: stamp,
                    text,
                });
            });
            if let Ok(d) = rx.recv_timeout(DRAW_WAIT) {
                return self.drawn.insert(d).text.clone();
            }
            self.drawing = Some(cx.spawn(async move |this, cx| {
                job.await;
                let _ = this.update(cx, |this, cx| {
                    this.drawn = rx.try_recv().ok();
                    this.drawing = None;
                    cx.notify();
                });
            }));
        }
        match &self.drawn {
            Some(d) if d.note == self.note => d.text.clone(),
            _ => body.to_string(),
        }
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
                            .menu("Add to this vault's words", Box::new(LearnSpelling))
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

    /// Make the smaller copy of a picture for the preview, away from the window.
    fn shrink(&mut self, picture: PathBuf, cx: &mut Context<Self>) {
        let from = picture.clone();
        let copy = cx.background_spawn(async move { lorewright_pictures::for_screen(&from) });
        cx.spawn(async move |this, cx| {
            let shown = copy.await.map(|(copy, _)| copy).unwrap_or_else(|why| {
                log::warn!("no smaller copy of a picture: {why}");
                picture.clone()
            });
            let _ = this.update(cx, |this, cx| {
                this.screen.insert(picture, Some(shown));
                cx.notify();
            });
        })
        .detach();
    }

    fn preview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.text(cx);
        let body = self.drawn_body(lorewright_core::note::split_frontmatter(&text).1, cx);
        let scroll = self.preview_scroll.clone();
        let shown = self.shown_in(&body, &scroll, window, cx);
        self.begin_embeds();
        let live = self.live_in(&shown.text, window, cx);
        let text: SharedString = shown.text.into();
        let view =
            TextView::markdown(("preview", self.note.unwrap_or(usize::MAX)), text.clone()).selectable(true);
        let view = self
            .dress(view, &shown.callouts, live, text, cx)
            // A footnote's number, or its way back, was clicked: bring its line into the upper part.
            .on_reveal(move |line, window, _| {
                let seen = scroll.bounds();
                let to = scroll.offset().y - (line.top() - seen.top()) + seen.size.height * 0.25;
                scroll.set_offset(point(px(0.), to.clamp(-scroll.max_offset().y, px(0.))));
                window.refresh();
            });
        let views = self.type_views(window, cx);
        self.end_embeds();
        div()
            .id("preview-scroll")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.preview_scroll)
            .child(div().px_6().py_4().max_w(px(860.)).child(view).children(views))
    }

    /// [`shown`](Self::shown) for the view that `scroll` scrolls: text that runs from right to left has
    /// its rows made to that view's width.
    fn shown_in(
        &mut self,
        body: &str,
        scroll: &ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> wikilinks::Shown {
        let mut shown = self.shown(body, cx);
        if !rtl::any(&shown.text) {
            return shown;
        }
        let wide = scroll.bounds().size.width;
        let measure = rtl::measure(window, cx);
        // Not laid out yet, it is given narrow rows for a moment.
        let room = f32::from(wide.min(px(860.)) - px(48.)).max(200.);
        shown.text = rtl::rows(&shown.text, room, &measure);
        // The width is of the last time it was drawn: look again once this time is over.
        let (scroll, me) = (scroll.clone(), cx.entity().downgrade());
        window.on_next_frame(move |_, cx| {
            if scroll.bounds().size.width != wide {
                let _ = me.update(cx, |_, cx| cx.notify());
            }
        });
        shown
    }

    /// Markdown as notes are written, made into Markdown a `TextView` can draw: links to notes,
    /// embeds, callouts.
    fn shown(&mut self, body: &str, cx: &mut Context<Self>) -> wikilinks::Shown {
        let screen = RefCell::new(std::mem::take(&mut self.screen));
        let large = RefCell::new(Vec::new());
        let (note, lore_r) = (self.note, self.lore.read(cx));
        let shown = wikilinks::shown(
            body,
            &self.folds,
            &|t| {
                lore_r.vault.as_ref()?.attachment(t).and_then(|p| {
                    let mut screen = screen.borrow_mut();
                    let shown = screen.entry(p.to_path_buf()).or_insert_with(|| {
                        let fits = !lorewright_pictures::too_large(p);
                        if !fits {
                            large.borrow_mut().push(p.to_path_buf());
                        }
                        fits.then(|| p.to_path_buf())
                    });
                    Some(shown.as_ref()?.to_string_lossy().into_owned())
                })
            },
            &|t| {
                let v = lore_r.vault.as_ref()?;
                match Lore::led_from(note, v, t)? {
                    lorewright_core::vault::Target::Note(i) => {
                        Some((v.notes[i].stem.clone(), v.notes[i].body.clone()))
                    }
                    _ => None,
                }
            },
            &|t| {
                lore_r
                    .vault
                    .as_ref()
                    .is_none_or(|v| Lore::led_from(note, v, t).is_some())
            },
        );
        self.screen = screen.into_inner();
        for picture in large.into_inner() {
            self.shrink(picture, cx);
        }
        shown
    }

    /// Pictures from the vault, links that open notes and show what they reach, and the boxes of
    /// `callouts`. `whole` has the words of the footnotes.
    fn dress(
        &self,
        view: TextView,
        callouts: &[callouts::Callout],
        live: Vec<callouts::Live>,
        whole: SharedString,
        cx: &mut Context<Self>,
    ) -> TextView {
        let lore = self.lore.clone();
        let me = cx.entity().downgrade();
        let turn = {
            let me = me.clone();
            move |key: &str, _: &mut Window, cx: &mut App| {
                let _ = me.update(cx, |e, cx| {
                    e.folds.turn(key);
                    cx.notify();
                });
            }
        };
        // Go where a link in the text leads, or a box in a drawing.
        let open: callouts::Open = {
            let (lore, me) = (lore.clone(), me.clone());
            Arc::new(move |url, tab, window, cx| {
                // Ctrl click (Cmd on a Mac): open the note in a new tab.
                if tab
                    && let Some(target) = wikilinks::target_of(url)
                    && !target.starts_with('#')
                    && lore.update(cx, |l, cx| l.follow_in_tab(&target, cx))
                {
                    return;
                }
                if let Some(target) = wikilinks::target_of(url) {
                    // The clicked text goes away with the note; keep the keyboard here.
                    let _ = me.update(cx, |e, cx| e.focus_handle.focus(window, cx));
                    if let Some((name, h)) = target.split_once('#') {
                        // `[[#Heading]]` is in this note; `[[Note#Heading]]` once it opens.
                        let here = name.trim().is_empty();
                        let _ = me.update(cx, |e, cx| {
                            if here {
                                e.jump_to_heading(h, window, cx)
                            } else {
                                e.jump = Some(h.to_string())
                            }
                        });
                    }
                    let found = lore.update(cx, |l, cx| l.follow(&target, cx));
                    // A note not written yet: offer to create it.
                    if !found && !target.starts_with('#') {
                        let name = target.split(['#', '^', '|']).next().unwrap_or("");
                        let name = name.rsplit('/').next().unwrap_or(name).trim();
                        crate::switcher::open_new_named(lore.clone(), name, window, cx);
                    }
                } else {
                    cx.open_url(url);
                }
            })
        };
        let (fold, follow) = (turn.clone(), open.clone());
        // The text's links and pictures, which a callout's title has too.
        let links = move |view: TextView| {
            let (lore, me, fold, whole) = (lore.clone(), me.clone(), fold.clone(), whole.clone());
            let follow = follow.clone();
            view.image_source(|uri| match wikilinks::image_path(uri.as_ref()) {
                Some(p) => ImageSource::from(p),
                None => ImageSource::from(uri.to_string()),
            })
            .link_tooltip({
                let lore = lore.clone();
                move |url, _, cx| {
                    let peek = crate::hover::Peek::in_note(&whole, url)
                        .or_else(|| {
                            wikilinks::target_of(url).and_then(|t| crate::hover::Peek::of(lore.read(cx), &t))
                        })
                        .unwrap_or_else(|| crate::hover::Peek {
                            title: url.to_string(),
                            about: "Opens in your browser".into(),
                            excerpt: String::new(),
                        });
                    crate::hover::PeekCard::view(peek, cx)
                }
            })
            .on_link_click(move |url, ev, window, cx| {
                // A link in a callout's title doesn't fold it as well.
                cx.stop_propagation();
                if let Some(key) = wikilinks::fold_of(url) {
                    return fold(&key, window, cx);
                }
                // Drawn whole, a note goes to its footnotes itself. A piece of it asks here.
                if let Some(n) = url.strip_prefix("#fn-").and_then(|n| n.parse().ok()) {
                    let _ = me.update(cx, |e, cx| e.live_footnote(n, window, cx));
                    return;
                }
                follow(url, ev.modifiers().secondary(cx), window, cx);
            })
        };
        let how = callouts::Dress {
            title: Arc::new(links.clone()),
            turn: Arc::new(turn),
            open,
            other: crate::look::colour("callout"),
            live: live.into(),
        };
        callouts::dress(links(view), callouts, how)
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

/// Where a picture goes: the note's text then, the place in it, and what goes before and after.
type Place = (String, Range<usize>, (&'static str, &'static str));

/// Below the line that `at` is in, as a paragraph of its own; in the line itself when it's empty.
fn below_line(text: &str, at: usize) -> (Range<usize>, (&'static str, &'static str)) {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    let blank = |l: Option<&str>| l.is_none_or(|l| l.trim().is_empty());
    let before = if blank(Some(&text[start..end])) {
        ""
    } else {
        "\n\n"
    };
    let after = if blank(text[end..].split('\n').nth(1)) {
        ""
    } else {
        "\n"
    };
    (end..end, (before, after))
}

/// The text of the note at `rel` as it is on disk, with `\n` line ends; None if it can't be read.
fn read_note(lore: &Lore, rel: &str) -> Option<String> {
    let path = lore.vault.as_ref()?.docs.join(rel);
    drafts::on_disk(&path).unwrap_or_else(|e| {
        log::warn!("{}: {e}", path.display());
        None
    })
}

/// Scroll the preview to `fraction` of its height once it has a height (waiting up to `tries`
/// frames for the new note's layout).
fn scroll_preview_when_laid_out(scroll: ScrollHandle, fraction: f32, tries: u8, window: &mut Window) {
    window.on_next_frame(move |window, _| {
        let max = scroll.max_offset().y;
        if max > px(0.) {
            // The whole height is what can be scrolled plus what shows.
            let content = max + scroll.bounds().size.height;
            scroll.set_offset(point(px(0.), -(content * fraction).min(max)));
            window.refresh();
        } else if tries > 0 {
            scroll_preview_when_laid_out(scroll, fraction, tries - 1, window);
            window.refresh();
        }
    });
}

/// The note (empty for this one) and heading of the `[[link]]` (or `[link](Note.md)`) that covers byte `at`, if any.
pub fn link_at(text: &str, at: usize) -> Option<(String, Option<String>)> {
    static LINK: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"!?\[\[([^\[\]]+)\]\]").unwrap());
    LINK.captures_iter(text)
        .find(|c| {
            let m = c.get(0).unwrap();
            m.start() <= at && at <= m.end()
        })
        .map(|c| {
            let inner = c[1].split('|').next().unwrap_or("");
            let (name, heading) = match inner.split_once('#') {
                Some((n, h)) => (n, Some(h.trim().to_string())),
                None => (inner, None),
            };
            (name.trim().to_string(), heading.filter(|h| !h.is_empty()))
        })
        .filter(|(n, h)| !n.is_empty() || h.is_some())
        .or_else(|| {
            let mut md = lorewright_core::mdlink::md_links(text).into_iter();
            let l = md.find(|l| l.range.start <= at && at <= l.range.end)?;
            Some((l.name, l.anchor))
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn link_under_cursor() {
        let t = "see [[Elder Peaks#Top|the peaks]] and more";
        assert_eq!(
            super::link_at(t, 8),
            Some(("Elder Peaks".into(), Some("Top".into())))
        );
        assert_eq!(
            super::link_at("[[#Here]]", 3),
            Some((String::new(), Some("Here".into())))
        );
        assert_eq!(super::link_at(t, 2), None);
        assert_eq!(super::link_at(t, 40), None);
    }
}

/// What a selection offers: the name to start the search with, and, for a selection that is more
/// than a name (several lines, or long), the text to move into the new note. A selection that
/// starts with a heading takes its name from it; the rest is what moves.
fn selection_plan(text: &str) -> (String, Option<String>) {
    let t = text.trim();
    if !t.contains('\n') && t.chars().count() <= 80 && !t.starts_with('#') {
        return (clean_name(t), None);
    }
    let first = t.lines().next().unwrap_or("");
    if let Some(head) = first.strip_prefix('#') {
        let rest = t[first.len()..].trim_start_matches('\n');
        return (clean_name(head.trim_start_matches('#')), Some(rest.to_string()));
    }
    (String::new(), Some(t.to_string()))
}

/// Text as a note name: no link brackets, emphasis marks, or characters a name can't hold.
/// A `:` would read as a kind in the switcher, so it goes too.
fn clean_name(t: &str) -> String {
    let t = t.replace("[[", "").replace("]]", "");
    let t = t.split('|').next_back().unwrap_or("");
    let kept: String = t
        .chars()
        .filter(|c| {
            !matches!(
                c,
                '*' | '_' | '`' | '#' | '^' | '[' | ']' | '|' | '/' | '\\' | ':' | '?' | '"' | '<' | '>'
            )
        })
        .collect();
    kept.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| matches!(c, '.' | ',' | ';' | '!' | '(' | ')'))
        .trim()
        .to_string()
}

#[cfg(test)]
mod selection_tests {
    // Not `super::*`: that brings gpui's own `test` attribute.
    use super::selection_plan;

    #[test]
    fn a_dropped_picture_is_a_paragraph_of_its_own() {
        let drop = |text: &str, at| {
            let (spot, (before, after)) = super::below_line(text, at);
            format!("{}{before}P{after}{}", &text[..spot.start], &text[spot.end..])
        };
        assert_eq!(drop("one two\nthree\n", 3), "one two\n\nP\n\nthree\n");
        assert_eq!(drop("one\n\ntwo", 4), "one\nP\n\ntwo");
        assert_eq!(drop("one", 1), "one\n\nP");
        assert_eq!(drop("", 0), "P");
    }

    #[test]
    fn short_selection_names_the_note() {
        assert_eq!(
            selection_plan("  the **Ashen Court**, "),
            ("the Ashen Court".into(), None)
        );
        assert_eq!(selection_plan("[[Old|Vellow]]").0, "Vellow");
        assert_eq!(selection_plan("Lark's Rest: south").0, "Lark's Rest south");
    }

    #[test]
    fn long_selection_moves_into_the_note() {
        let (name, body) = selection_plan("## The Pact\nSigned in ash.\n\nKept by none.");
        assert_eq!(name, "The Pact");
        assert_eq!(body.as_deref(), Some("Signed in ash.\n\nKept by none."));
        let (name, body) = selection_plan("one\ntwo");
        assert_eq!((name.as_str(), body.as_deref()), ("", Some("one\ntwo")));
    }
}

#[cfg(test)]
mod preview_tests {
    // Rust's own, not the one `gpui_kit::*` brings in.
    use core::prelude::v1::test;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use gpui_kit::{AppContext as _, TestAppContext};
    use lorewright_core::render::Renderer;
    use lorewright_core::snapshot::{self, Snapshot};

    static ASKED: AtomicUsize = AtomicUsize::new(0);

    fn shout(_: &str, code: &str) -> Result<String, String> {
        ASKED.fetch_add(1, Ordering::Relaxed);
        Ok(code.to_uppercase())
    }

    /// The preview draws many times a second; a plugin's renderer is asked once per change, away
    /// from the window, and what it last drew stands in meanwhile.
    #[gpui_kit::test]
    fn renderers_are_asked_once_per_change(cx: &mut TestAppContext) {
        cx.update(gpui_kit::component::init);
        let renderer = Renderer::new("previewtest", "", &shout);
        let installed = Snapshot {
            renderers: vec![("t", renderer)],
            ..Default::default()
        };
        let _pinned = snapshot::pin(installed.settled());
        let window = cx.add_empty_window();
        let editor = window.update(|window, cx| {
            let lore = cx.new(|_| crate::state::Lore::new());
            cx.new(|cx| super::NoteEditor::new(lore, window, cx))
        });
        let mut draw = |body: &str| {
            let now = editor.update(window, |e, cx| e.drawn_body(body, cx));
            window.run_until_parked();
            now
        };
        let (one, two) = ("```previewtest\nhi\n```", "```previewtest\nbye\n```");
        assert_eq!(draw("plain"), "plain");
        // The test's background runs only when the window is idle, like a slow plugin.
        assert_eq!(draw(one), one);
        assert_eq!(draw(one), "HI");
        assert_eq!(draw(one), "HI");
        assert_eq!(ASKED.load(Ordering::Relaxed), 1);
        assert_eq!(draw(two), "HI", "the last drawing stands in");
        assert_eq!(draw(two), "BYE");
        assert_eq!(ASKED.load(Ordering::Relaxed), 2);
        // A setting changed: ask again, though the text is the same.
        snapshot::update(|_| {});
        draw(two);
        assert_eq!(ASKED.load(Ordering::Relaxed), 3);
    }

    /// A Dataview query shows its answer, and another note's change shows without touching this one.
    #[gpui_kit::test]
    fn dataview_queries_follow_the_vault(cx: &mut TestAppContext) {
        use lorewright_core::{Note, Vault};
        use std::sync::Arc;
        cx.update(gpui_kit::component::init);
        let vault = |age: &str| {
            let text = format!("---\nage: {age}\n---\n");
            let notes = vec![Note::parse("Edda.md".into(), &text)];
            Some(Arc::new(Vault::assemble("/v".into(), "/v".into(), notes, vec![])))
        };
        let window = cx.add_empty_window();
        let (lore, editor) = window.update(|window, cx| {
            let lore = cx.new(|_| crate::state::Lore::new());
            lore.update(cx, |l, _| l.vault = vault("16"));
            let editor = cx.new(|cx| super::NoteEditor::new(lore.clone(), window, cx));
            (lore, editor)
        });
        let query = "```dataview\nLIST age\n```";
        for age in ["16", "17"] {
            lore.update(window, |l, _| l.vault = vault(age));
            editor.update(window, |e, cx| e.drawn_body(query, cx));
            window.run_until_parked();
            let now = editor.update(window, |e, cx| e.drawn_body(query, cx));
            assert_eq!(now.trim(), format!("- [[Edda]]: {age}"));
        }
    }
}
