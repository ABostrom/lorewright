//! Hover previews of links: a small card with the note's name, what it is and its opening lines,
//! shown when the pointer rests on a link (the preview's links and the Markdown's `[[links]]`).

use std::rc::Rc;

use anyhow::Result;
use gpui_kit::component::input::{HoverProvider, Rope};
use gpui_kit::component::text::{MarkdownExtensions, TextView};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::vault::Target;
use lorewright_panel_view::maths::with_maths;

use crate::state::Lore;

/// What a link points at, ready to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Peek {
    pub title: String,
    /// The note's traits and folder, or why there is no note.
    pub about: String,
    pub excerpt: String,
}

impl Peek {
    /// The card for link target `target` (`Name`, `Name#Heading`, `Folder/Name`).
    pub fn of(lore: &Lore, target: &str) -> Option<Peek> {
        let (name, heading) = match target.split_once('#') {
            Some((n, h)) => (n.trim(), Some(h.trim()).filter(|h| !h.is_empty())),
            None => (target.trim(), None),
        };
        let name = name.split(['^', '|']).next().unwrap_or(name).trim();
        let vault = lore.vault.as_ref()?;
        if name.is_empty() {
            return None;
        }
        match lore.led_to(vault, name) {
            Some(Target::Note(i)) => {
                let n = &vault.notes[i];
                let folder = n.rel.rsplit_once('/').map(|(f, _)| f).unwrap_or("");
                let about = [n.traits.join(", "), folder.replace('/', " › ")]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("  ·  ");
                let title = match heading {
                    Some(h) => format!("{} › {h}", n.stem),
                    None => n.stem.clone(),
                };
                // Its footnotes are further down the note, so their numbers would lead nowhere.
                let opening = crate::wikilinks::excerpt(&n.body, heading);
                let opening = lorewright_core::footnotes::without(&opening);
                let mut excerpt = crate::wikilinks::words(&plain_links(&opening));
                if excerpt.trim().is_empty() {
                    excerpt = "*Nothing written yet.*".into();
                }
                Some(Peek {
                    title,
                    about,
                    excerpt,
                })
            }
            Some(_) => None,
            None => Some(Peek {
                title: name.to_string(),
                about: "No note yet".into(),
                excerpt: "*Click the link to make it.*".into(),
            }),
        }
    }

    /// The card for a link that stays in the note shown as `text`: a footnote's words, the way back
    /// from one, or the arrow that folds a callout.
    pub fn in_note(text: &str, url: &str) -> Option<Peek> {
        let card = |title: String, excerpt: &str| Peek {
            title,
            about: String::new(),
            excerpt: excerpt.to_string(),
        };
        if crate::wikilinks::fold_of(url).is_some() {
            return Some(card("Fold or open".into(), ""));
        }
        if url.starts_with("#fnref-") {
            return Some(card("Back to the text".into(), ""));
        }
        let notes = lorewright_core::footnotes::Footnotes::of(text);
        let (n, words) = notes.of_link(url)?;
        Some(card(format!("Footnote {n}"), words))
    }

    /// The card as Markdown, for the editor's hover popover.
    pub fn markdown(&self) -> String {
        format!("**{}**  \n*{}*\n\n{}", self.title, self.about, self.excerpt)
    }
}

/// `[[Note|shown]]` -> `shown`, `[[Note]]` -> `Note`: the card isn't clickable, so links are words.
pub fn plain_links(text: &str) -> String {
    lorewright_core::note::plain_links(text)
}

/// The card, as a tooltip view.
///
/// A window tooltip is drawn at the pointer and moves with it, so the card would slide about (and
/// jump above the line near the window's foot) while the pointer crossed a link. The card instead
/// stays where the pointer first touched the link, just below that line: the tooltip itself is
/// empty, and the card is anchored to the window there.
pub struct PeekCard {
    peek: Peek,
    at: Option<Point<Pixels>>,
}

/// How far below the pointer the card starts: clear of the line the link is on.
const BELOW: f32 = 16.;

impl PeekCard {
    pub fn view(peek: Peek, cx: &mut App) -> AnyView {
        cx.new(|_| PeekCard { peek, at: None }).into()
    }
}

impl Render for PeekCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let at = *self.at.get_or_insert_with(|| window.mouse_position());
        // Tooltips are drawn last, over everything, so the card needs no `deferred`.
        div().size_0().child(
            anchored()
                .position_mode(AnchoredPositionMode::Window)
                .position(point(at.x - px(8.), at.y + px(BELOW)))
                .snap_to_window_with_margin(px(8.))
                .child(self.card(cx)),
        )
    }
}

impl PeekCard {
    fn card(&self, cx: &App) -> Div {
        let theme = cx.theme();
        v_flex()
            .w(px(380.))
            .p_3()
            .gap_1()
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius)
            .shadow_lg()
            .child(div().font_semibold().child(self.peek.title.clone()))
            .when(!self.peek.about.is_empty(), |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(self.peek.about.clone()),
                )
            })
            .when(!self.peek.excerpt.is_empty(), |d| {
                d.child(
                    div().pt_1().text_sm().child(
                        TextView::markdown("peek", self.peek.excerpt.clone())
                            .markdown_extensions(with_maths(MarkdownExtensions::default())),
                    ),
                )
            })
    }
}

/// Hover over a `[[link]]` in the Markdown: the same card, as the editor's popover.
pub struct LinkHover {
    pub lore: Entity<Lore>,
}

impl HoverProvider for LinkHover {
    fn hover(
        &self,
        text: &Rope,
        offset: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<Result<Option<lsp_types::Hover>>> {
        let text = text.to_string();
        let peek = crate::editor::link_at(&text, offset).and_then(|(name, heading)| {
            let target = match heading {
                Some(h) => format!("{name}#{h}"),
                None => name,
            };
            Peek::of(self.lore.read(cx), &target)
        });
        Task::ready(Ok(peek.map(|p| lsp_types::Hover {
            contents: lsp_types::HoverContents::Markup(lsp_types::MarkupContent {
                kind: lsp_types::MarkupKind::Markdown,
                value: p.markdown(),
            }),
            range: None,
        })))
    }
}

/// The provider, for `EditorState::lsp_mut().hover_provider`.
pub fn provider(lore: Entity<Lore>) -> Rc<dyn HoverProvider> {
    Rc::new(LinkHover { lore })
}

#[cfg(test)]
mod tests {
    #[test]
    fn links_become_words() {
        assert_eq!(
            super::plain_links("the [[Elder Peaks|peaks]] by [[Vellow#Gates]] and ![[map.png]]"),
            "the peaks by Vellow and map.png"
        );
    }
}
