//! Hover previews of links: a small card with the note's name, what it is and its opening lines,
//! shown when the pointer rests on a link (the preview's links and the Markdown's `[[links]]`).

use std::rc::Rc;
use std::sync::LazyLock;

use anyhow::Result;
use gpui_kit::component::input::{HoverProvider, Rope};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::*;
use lorewright_core::vault::Target;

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
        match vault.resolve(name) {
            Some(Target::Note(i)) => {
                let n = &vault.notes[i];
                let folder = n.rel.rsplit_once('/').map(|(f, _)| f).unwrap_or("");
                let about = [n.components.join(", "), folder.replace('/', " › ")]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("  ·  ");
                let title = match heading {
                    Some(h) => format!("{} › {h}", n.stem),
                    None => n.stem.clone(),
                };
                let mut excerpt = plain_links(&crate::wikilinks::excerpt(&n.body, heading));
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

    /// The card as Markdown, for the editor's hover popover.
    pub fn markdown(&self) -> String {
        format!("**{}**  \n*{}*\n\n{}", self.title, self.about, self.excerpt)
    }
}

/// `[[Note|shown]]` -> `shown`, `[[Note]]` -> `Note`: the card isn't clickable, so links are words.
pub fn plain_links(text: &str) -> String {
    static LINK: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"!?\[\[([^\[\]|]*)(?:\|([^\[\]]*))?\]\]").unwrap());
    LINK.replace_all(text, |c: &regex::Captures| {
        match c.get(2) {
            Some(shown) => shown.as_str().to_string(),
            None => c[1].split('#').next().unwrap_or("").to_string(),
        }
    })
    .into_owned()
}

/// The card, as a tooltip view.
pub struct PeekCard(Peek);

impl PeekCard {
    pub fn view(peek: Peek, cx: &mut App) -> AnyView {
        cx.new(|_| PeekCard(peek)).into()
    }
}

impl Render for PeekCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .child(div().font_semibold().child(self.0.title.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(self.0.about.clone()),
            )
            .child(
                div()
                    .pt_1()
                    .text_sm()
                    .child(TextView::markdown("peek", self.0.excerpt.clone())),
            )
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
            super::plain_links("the [[Ember Peaks|peaks]] by [[Vialux#Gates]] and ![[map.png]]"),
            "the peaks by Vialux and map.png"
        );
    }
}
