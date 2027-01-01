//! What is marked in the Markdown: links and tags in their colours, and misspelled words.

use std::collections::HashMap;
use std::ops::Range;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::SpellChecker;
use gpui_kit::*;

use crate::spelling::Spelling;

use super::{Mode, NoteEditor, live};

impl NoteEditor {
    /// Check the text with the app's dictionary, whichever it is now.
    pub(super) fn follow_spelling(&mut self, cx: &mut Context<Self>) {
        let words = cx.global::<Spelling>().words.clone();
        self.editor.update(cx, |e, cx| {
            e.set_spell_checker(words.map(|w| w as std::rc::Rc<dyn SpellChecker>), cx)
        });
        self.check_spelling(cx);
    }

    /// Find the misspelled words. The right-click menu asks the editor's own checker; underlining
    /// them is up to us, as an editor with Markdown colouring doesn't.
    pub(super) fn check_spelling(&mut self, cx: &mut Context<Self>) {
        let words = cx.try_global::<Spelling>().and_then(|s| s.words.clone());
        let text = self.text(cx);
        self.misspelled = words.map_or_else(Vec::new, |w| w.misspelled_words(&text, cx));
        // The old underlines moved with the text, so these are drawn anew even if they look alike.
        self.underline(true, cx);
    }

    /// Underline the misspelled words, but not the one being typed: the cursor is at its end.
    pub(super) fn underline(&mut self, anew: bool, cx: &mut Context<Self>) {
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

    pub(super) fn refresh_names(&mut self, cx: &mut Context<Self>) {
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
    pub(super) fn decorate(&mut self, cx: &mut Context<Self>) {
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
}
