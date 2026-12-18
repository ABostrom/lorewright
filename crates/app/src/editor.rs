//! Centre panel: the note itself. Preview, Split or Markdown, saving as you type.

use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::input::{Editor, EditorState, InputEvent};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, IconName, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use crate::state::{Lore, LoreEvent};
use crate::wikilinks;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Preview,
    Split,
    Markdown,
}

pub struct NoteEditor {
    focus_handle: FocusHandle,
    lore: Entity<Lore>,
    editor: Entity<EditorState>,
    mode: Mode,
    /// The note shown, and the text as it was last loaded or saved.
    note: Option<usize>,
    saved_text: String,
    status: SharedString,
    loading: bool,
    names: crate::complete::Names,
    /// Lower-case note name (and alias) -> its first trait, for colouring links.
    targets: std::collections::HashMap<String, String>,
    decorations: Option<gpui_kit::component::input::TextDecorationCollection>,
    _autosave: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl NoteEditor {
    pub fn new(lore: Entity<Lore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("markdown")
                .line_number(false)
        });
        let names: crate::complete::Names = Default::default();
        let provider = std::rc::Rc::new(crate::complete::LinkCompletions { names: names.clone() });
        editor.update(cx, |e, _| e.lsp_mut().completion_provider = Some(provider));
        let subs = vec![
            cx.subscribe_in(
                &lore,
                window,
                |this: &mut Self, _, ev: &LoreEvent, window, cx| match ev {
                    LoreEvent::NoteOpened => this.load_current(window, cx),
                    LoreEvent::VaultOpened => {
                        this.refresh_names(cx);
                        this.load_current(window, cx)
                    }
                    LoreEvent::Reloaded => {
                        this.refresh_names(cx);
                        this.reload_current(window, cx)
                    }
                    _ => {}
                },
            ),
            cx.subscribe(&editor, |this: &mut Self, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) && !this.loading {
                    if let Some(i) = this.note {
                        let text = this.text(cx);
                        this.lore.update(cx, |l, _| l.pending = Some((i, text)));
                    }
                    this.decorate(cx);
                    this.schedule_save(cx);
                    cx.notify();
                }
            }),
        ];
        let mut this = NoteEditor {
            focus_handle: cx.focus_handle(),
            lore,
            editor,
            mode: Mode::Preview,
            note: None,
            saved_text: String::new(),
            names,
            targets: Default::default(),
            decorations: None,
            status: "".into(),
            loading: false,
            _autosave: None,
            _subs: subs,
        };
        this.refresh_names(cx);
        this.load_current(window, cx);
        this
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
                        (n.stem.clone(), n.components.join(", "), aliases)
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.targets.clear();
        for (name, traits, aliases) in &list as &Vec<(String, String, Vec<String>)> {
            let first = traits.as_str().split(", ").next().unwrap_or("").to_string();
            for a in aliases {
                self.targets
                    .entry(a.to_lowercase())
                    .or_insert_with(|| first.clone());
            }
            self.targets.insert(name.to_lowercase(), first);
        }
        *self.names.borrow_mut() = list;
    }

    /// Colour the Markdown: links by the kind of note they reach (red and wavy if it doesn't
    /// exist yet), and frontmatter keys that none of the note's traits define.
    fn decorate(&mut self, cx: &mut Context<Self>) {
        use gpui_kit::component::input::TextDecoration;
        use gpui_kit::{FontStyle, HighlightStyle, UnderlineStyle, hsla};
        static LINK: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"!?\[\[([^\[\]|#^]*)[^\[\]]*\]\]").unwrap());
        let text = self.text(cx);
        let mut out = Vec::new();
        for c in LINK.captures_iter(&text) {
            let m = c.get(0).unwrap();
            let target = c[1].trim();
            let base = target
                .rsplit('/')
                .next()
                .unwrap_or(target)
                .trim_end_matches(".md")
                .to_lowercase();
            let style = if base.contains('.') && !base.ends_with(".md") {
                continue; // an attachment
            } else if let Some(t) = self.targets.get(&base) {
                HighlightStyle {
                    color: Some(trait_colour(t)),
                    ..Default::default()
                }
            } else {
                let red = hsla(0.0, 0.75, 0.62, 1.0);
                HighlightStyle {
                    color: Some(red),
                    underline: Some(UnderlineStyle {
                        thickness: gpui_kit::px(1.),
                        color: Some(red),
                        wavy: true,
                    }),
                    ..Default::default()
                }
            };
            out.push(TextDecoration::new(m.range(), style));
        }
        // Frontmatter keys the note's traits don't define.
        let lore = self.lore.read(cx);
        if let (Some(schema), Some(fm)) = (lore.schema.as_ref(), text.strip_prefix("---\n")) {
            let comps = lorewright_core::note::Note::parse(String::new(), &text).components;
            let common = [
                "components",
                "status",
                "tags",
                "aliases",
                "created",
                "updated",
                "publish",
                "cssclasses",
            ];
            let end = fm.find("\n---").unwrap_or(fm.len());
            let mut pos = 4;
            for line in fm[..end].split_inclusive('\n') {
                if let Some((k, _)) = line.split_once(':')
                    && !k.starts_with([' ', '-', '#'])
                    && !k.is_empty()
                    && !common.contains(&k)
                    && !k.starts_with("aat-")
                    && !comps.is_empty()
                    && schema.field(&comps, k).is_none()
                {
                    out.push(TextDecoration::new(
                        pos..pos + k.len(),
                        HighlightStyle {
                            color: Some(hsla(0.11, 0.8, 0.6, 1.0)),
                            font_style: Some(FontStyle::Italic),
                            ..Default::default()
                        },
                    ));
                }
                pos += line.len();
            }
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
    }

    pub fn set_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = mode;
        if mode != Mode::Preview {
            self.editor.read(cx).focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    pub fn cycle_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = match self.mode {
            Mode::Preview => Mode::Split,
            Mode::Split => Mode::Markdown,
            Mode::Markdown => Mode::Preview,
        };
        self.set_mode(next, window, cx);
    }

    fn text(&self, cx: &App) -> String {
        self.editor.read(cx).value().to_string()
    }

    fn dirty(&self, cx: &App) -> bool {
        self.note.is_some() && self.text(cx) != self.saved_text
    }

    fn load_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Leaving a note saves it first.
        self.save_now(cx);
        let lore = self.lore.read(cx);
        let current = lore.current;
        let text = current
            .and_then(|i| lore.path_of(i))
            .and_then(|p| std::fs::read(p).ok())
            .map(|b| String::from_utf8_lossy(&b).replace("\r\n", "\n"))
            .unwrap_or_default();
        self.note = current;
        self.saved_text = text.clone();
        self.status = "".into();
        self.loading = true;
        self.editor.update(cx, |e, cx| e.set_value(text, window, cx));
        self.loading = false;
        self.decorate(cx);
        cx.notify();
    }

    /// The file changed underneath (undo): show the new text without saving the old one over it.
    fn reload_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._autosave = None;
        self.saved_text = self.text(cx);
        self.note = None;
        self.load_current(window, cx);
        self.status = "Reloaded".into();
    }

    pub fn set_status(&mut self, s: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.status = s.into();
        cx.notify();
    }

    fn schedule_save(&mut self, cx: &mut Context<Self>) {
        self.status = "Editing…".into();
        self._autosave = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(800)).await;
            let _ = this.update(cx, |this, cx| this.save_now(cx));
        }));
    }

    pub fn save_now(&mut self, cx: &mut Context<Self>) {
        self._autosave = None;
        let Some(i) = self.note else { return };
        if !self.dirty(cx) {
            return;
        }
        let text = self.text(cx);
        let result = self.lore.update(cx, |l, cx| l.save(i, &text, cx));
        match result {
            Ok(warning) => {
                self.saved_text = text;
                self.status = match warning {
                    Some(w) => format!("Saved, {w}").into(),
                    None => "Saved".into(),
                };
            }
            Err(e) => self.status = format!("Not saved: {e}").into(),
        }
        cx.notify();
    }

    fn preview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.text(cx);
        let body = lorewright_core::note::split_frontmatter(&text).1;
        let lore_r = self.lore.read(cx);
        let source = wikilinks::to_markdown(body, |t| {
            lore_r
                .vault
                .as_ref()?
                .attachment(t)
                .map(|p| p.to_string_lossy().into_owned())
        });
        let lore = self.lore.clone();
        div().id("preview-scroll").size_full().overflow_y_scroll().child(
            div().px_6().py_4().max_w(px(860.)).child(
                TextView::markdown(("preview", self.note.unwrap_or(usize::MAX)), source)
                    .selectable(true)
                    .image_source(|uri| match wikilinks::image_path(uri.as_ref()) {
                        Some(p) => ImageSource::from(p),
                        None => ImageSource::from(uri.to_string()),
                    })
                    .on_link_click(move |url, _, _, cx| {
                        if let Some(target) = wikilinks::target_of(url) {
                            lore.update(cx, |l, cx| {
                                l.follow(&target, cx);
                            });
                        } else {
                            cx.open_url(url);
                        }
                    }),
            ),
        )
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
        "NoteEditor"
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}

impl Panel for NoteEditor {
    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lore = self.lore.read(cx);
        match (lore.vault.as_ref(), self.note) {
            (Some(v), Some(i)) => {
                let dirty = if self.dirty(cx) { " •" } else { "" };
                format!("{}{dirty}", v.notes[i].stem)
            }
            _ => "Note".to_string(),
        }
    }
}

impl Render for NoteEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.mode;
        let lore = self.lore.read(cx);
        let path = match (lore.vault.as_ref(), self.note) {
            (Some(v), Some(i)) => v.notes[i].rel.trim_end_matches(".md").replace('/', "  ›  "),
            _ => String::new(),
        };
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
                ButtonGroup::new("mode")
                    .outline()
                    .xsmall()
                    .child(
                        Button::new("m-preview")
                            .label("Preview")
                            .selected(mode == Mode::Preview),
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
                            Some(1) => Mode::Split,
                            _ => Mode::Markdown,
                        };
                        this.set_mode(mode, window, cx);
                    })),
            );

        let source = || {
            div()
                .size_full()
                .child(Editor::new(&self.editor).bordered(false).h_full())
        };
        let content = match mode {
            Mode::Preview => div().size_full().child(self.preview(cx)).into_any_element(),
            Mode::Markdown => source().into_any_element(),
            Mode::Split => h_flex()
                .size_full()
                .child(div().flex_1().h_full().min_w_0().child(source()))
                .child(div().w(px(1.)).h_full().bg(cx.theme().border))
                .child(div().flex_1().h_full().min_w_0().child(self.preview(cx)))
                .into_any_element(),
        };

        v_flex()
            .size_full()
            .child(toolbar)
            .child(div().flex_1().min_h_0().child(content))
    }
}

/// A steady colour per trait, so places, people and groups read differently at a glance.
pub(crate) fn trait_colour(t: &str) -> gpui_kit::Hsla {
    let h = match t {
        "settlement" | "region" | "continent" | "landmark" => 0.33,
        "character" | "deity" => 0.58,
        "faction" | "house" | "organisation" => 0.78,
        "range" | "waterway" | "feature" => 0.45,
        "event" | "era" | "chronicle" => 0.08,
        _ => {
            let n = t
                .bytes()
                .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
            (n % 360) as f32 / 360.0
        }
    };
    gpui_kit::hsla(h, 0.55, 0.68, 1.0)
}
