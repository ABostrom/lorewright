//! Live mode: the note drawn as in the preview, with the piece being typed in shown as Markdown.
//!
//! There is one editor, the same as in the other modes, holding the whole note. Live mode draws
//! every block of the note as the preview would, except the ones the cursor or selection is in:
//! there a window onto that editor shows just those lines. So moving, selecting, undoing and
//! completing all work across blocks as they do in Markdown mode, because it is Markdown mode,
//! seen through a gap.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::input::TextDecoration;
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{ActiveTheme as _, ElementExt as _, Sizable as _, Size, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::footnotes::{self, Footnotes};
use lorewright_core::note;

use super::NoteEditor;
use crate::blocks::{self, Block, Kind};

/// The space the editor keeps to the left of its text, and to the right of it where it wraps.
const LEFT: Pixels = px(4.);
const RIGHT: Pixels = px(14.);
/// How far a nested list item is pushed in, by level.
const NEST: Pixels = px(24.);

/// What Live mode keeps between draws.
#[derive(Default)]
pub(super) struct Live {
    text: String,
    blocks: Vec<Block>,
    footnotes: Footnotes,
    /// The note's body with its links as plain words, for the cards of footnotes.
    words: SharedString,
    /// The drawn blocks, by their Markdown, and by which of several alike.
    views: HashMap<(String, usize), Entity<TextViewState>>,
    /// Blocks as the plugins draw them, for the plugins of `plugins`, and what each was drawn from.
    drawn: HashMap<String, (From, String)>,
    plugins: Option<Arc<lorewright_core::snapshot::Snapshot>>,
    drawing: Option<Task<()>>,
    pub(super) scroll: ScrollHandle,
    /// Where each piece showed last.
    places: Places,
    /// The editor's rows the gap was made for.
    rows: Range<usize>,
    /// The cursor when it was last scrolled to.
    seen: Option<usize>,
    /// Where the top of a clicked block was, to keep it there while the text round it changes.
    hold: Option<Pixels>,
    /// Where a drag that began on a drawn block started, in the note's text.
    drag: Option<usize>,
}

/// One thing in the column.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    /// A drawn block, with the Markdown it was drawn from.
    Drawn(usize, Option<View>),
    /// The gap the editor shows through.
    Typing,
    /// The block being typed, drawn under the gap.
    Beside,
}

/// Where each piece was last drawn, for finding the one under the pointer.
type Places = Rc<RefCell<Vec<(Piece, Bounds<Pixels>)>>>;
/// What besides its text a block was drawn from: for one with a Dataview query, the vault's stamp and
/// the note it is in.
type From = Option<(u64, Option<usize>)>;
type View = (String, Entity<TextViewState>);

/// What one draw of the column gathers.
#[derive(Default)]
struct Drawing {
    views: HashMap<(String, usize), Entity<TextViewState>>,
    alike: HashMap<String, usize>,
    /// Blocks the plugins haven't drawn yet.
    missing: Vec<String>,
}

impl Live {
    fn cut(&mut self, text: &str) {
        if self.text != text {
            self.text = text.to_string();
            self.blocks = blocks::split(text);
            let body = note::split_frontmatter(text).1;
            self.footnotes = Footnotes::of(body);
            self.words = match self.footnotes.is_empty() {
                true => SharedString::default(),
                false => note::plain_links(body).into(),
            };
        }
    }

    fn source(&self, i: usize) -> &str {
        &self.text[self.blocks[i].bytes.clone()]
    }
}

/// The lines (numbered from 0) that show as Markdown for a selection: every block it touches, or
/// just the blank lines it is on.
fn typing_lines(text: &str, blocks: &[Block], selected: Range<usize>) -> Range<usize> {
    let line = |at: usize| text[..at.min(text.len())].matches('\n').count();
    let (mut start, mut end) = (line(selected.start), line(selected.end) + 1);
    for b in blocks {
        if b.lines.start < end && start < b.lines.end {
            start = start.min(b.lines.start);
            end = end.max(b.lines.end);
        }
    }
    start..end
}

/// Where the text under the frontmatter starts.
pub(super) fn body_start(text: &str) -> usize {
    let body = lorewright_core::note::split_frontmatter(text).1;
    text.len() - body.trim_start_matches(['\r', '\n']).len()
}

/// A block's text size against the body's, its line height against its own size, and the space
/// above and below it. These follow the preview's.
fn measures(kind: Kind) -> (f32, f32, f32, f32) {
    match kind {
        Kind::Heading(1) => (1.8, 1.25, 1.1, 0.35),
        Kind::Heading(2) => (4. / 3., 1.35, 1.6, 0.35),
        Kind::Heading(3) => (17. / 15., 1.35, 1.4, 0.35),
        Kind::Heading(4) => (1., 1.35, 1.4, 0.35),
        Kind::Heading(5) => (14. / 15., 1.35, 1.4, 0.35),
        Kind::Heading(_) => (13. / 15., 1.35, 1.4, 0.35),
        Kind::Fields => (1., LINE, 0., 0.35),
        Kind::Item(_) => (1., LINE, 0.2, 0.),
        _ => (1., LINE, 0., 0.75),
    }
}

/// About how wide a space is, against the text's size.
const SPACE: f32 = 0.28;

/// Body text's line height, against its size.
const LINE: f32 = 1.6;

/// How bold, italic and the rest look in the text being typed; or, with `titles`, only the words
/// of its headings, which the marks in them are drawn over.
pub(super) fn emphasis(text: &str, titles: bool, cx: &App) -> Vec<TextDecoration> {
    let theme = cx.theme();
    let look = |s: blocks::Style| match s {
        blocks::Style::Bold => HighlightStyle {
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        },
        blocks::Style::Italic => HighlightStyle {
            font_style: Some(FontStyle::Italic),
            ..Default::default()
        },
        blocks::Style::Struck => HighlightStyle {
            strikethrough: Some(StrikethroughStyle {
                thickness: px(1.),
                color: None,
            }),
            ..Default::default()
        },
        blocks::Style::Highlighted => HighlightStyle {
            background_color: Some(theme.warning.opacity(0.3)),
            ..Default::default()
        },
        blocks::Style::Code => HighlightStyle {
            background_color: Some(theme.accent),
            ..Default::default()
        },
        blocks::Style::Title => HighlightStyle {
            color: Some(theme.foreground),
            ..Default::default()
        },
        blocks::Style::Mark => HighlightStyle {
            color: Some(theme.muted_foreground.opacity(0.6)),
            ..Default::default()
        },
    };
    let blocks = blocks::split(text);
    let written = blocks.iter().filter(|b| b.kind != Kind::Fields);
    written
        .flat_map(|b| {
            blocks::styles(&text[b.bytes.clone()])
                .into_iter()
                .map(move |(r, s)| (b.bytes.start + r.start..b.bytes.start + r.end, s))
        })
        .filter(|(_, s)| (*s == blocks::Style::Title) == titles)
        .map(|(r, s)| TextDecoration::new(r, look(s)))
        .collect()
}

impl NoteEditor {
    /// Set the editor up for Live mode, or back. In Live mode it is as tall as its text, and what
    /// is round it scrolls.
    pub(super) fn fit_editor(&mut self, live: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.update(cx, |e, cx| {
            e.set_scroll_beyond_last_line(live.then_some(0), window, cx);
            e.set_folding(!live, window, cx);
            e.set_indent_guides(!live, window, cx);
        });
        if live {
            self.leave_fields(cx);
        }
    }

    /// Put a cursor that hasn't been moved yet at the start of the text, not in the fields.
    pub(super) fn leave_fields(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let start = body_start(&text);
        self.editor.update(cx, |e, cx| {
            if e.selected_range() == (0..0) && start > 0 {
                e.set_selected_range(start..start, cx);
            }
        });
        self.live.seen = Some(self.editor.read(cx).cursor());
    }

    /// Whether the keyboard is in the text, so the part it's in shows as Markdown.
    fn typing(&self, window: &Window, cx: &App) -> bool {
        self.editor.read(cx).focus_handle(cx).is_focused(window)
    }

    pub(super) fn live_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // Matches can be anywhere, so a search shows the whole text.
        if self.editor.read(cx).search_session().is_active() {
            return self.source(cx).into_any_element();
        }
        let text = self.text(cx);
        self.live.cut(&text);
        let typing = self
            .typing(window, cx)
            .then(|| typing_lines(&text, &self.live.blocks, self.editor.read(cx).selected_range()));

        let mut column = v_flex().w_full().px_6().py_4().max_w(px(860.));
        self.begin_embeds();
        let mut drawing = Drawing::default();
        let mut before: Option<Block> = None;
        let mut placed = typing.is_none();
        self.live.places.borrow_mut().clear();
        for i in 0..self.live.blocks.len() {
            let block = self.live.blocks[i].clone();
            if let Some(lines) = typing.as_ref().filter(|l| block.lines.end > l.start) {
                if !placed {
                    placed = true;
                    column = column.child(self.gap(lines.clone(), before.as_ref(), cx));
                }
                if block.lines.start < lines.end {
                    // A picture or an embedded note stays in sight under its Markdown.
                    if block.lines == *lines
                        && self.live.source(i).trim_start().starts_with("![")
                        && let Some((_, _, inside)) = self.drawn_view(i, &mut drawing, window, cx)
                    {
                        let kinds = (block.kind, block.kind);
                        column = column.child(self.piece(Piece::Beside, kinds, None, inside, cx));
                    }
                    before = Some(block);
                    continue;
                }
            }
            let (view, inside) = match self.drawn_view(i, &mut drawing, window, cx) {
                Some((md, state, inside)) => (Some((md, state)), inside),
                None => (None, self.quiet(i, cx)),
            };
            let place = Piece::Drawn(i, view);
            column = column.child(self.piece(place, (block.kind, block.kind), before.as_ref(), inside, cx));
            before = Some(block);
        }
        if let Some(lines) = typing.filter(|_| !placed) {
            column = column.child(self.gap(lines, before.as_ref(), cx));
        } else if self.live.blocks.iter().all(|b| b.kind == Kind::Fields) && placed && self.rel.is_some() {
            column = column.child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child("Click here to write."),
            );
        }
        column = column.children(self.type_views(window, cx));
        self.end_embeds();
        self.live.views = drawing.views;
        self.ask_plugins(drawing.missing, cx);

        let me = cx.entity().downgrade();
        div()
            .id("live-scroll")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.live.scroll)
            .cursor_text()
            .text_size(cx.theme().font_size)
            .line_height(relative(LINE))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::live_press))
            .on_mouse_move(cx.listener(Self::live_drag))
            .capture_any_mouse_up(cx.listener(|this, _, _, _| this.live.drag = None))
            .child(column.on_prepaint(move |_, window, cx| {
                let _ = me.update(cx, |this, cx| this.live_settle(window, cx));
            }))
            .into_any_element()
    }

    /// Block `i` as the preview would draw it, with the Markdown that was drawn. None if it draws
    /// nothing.
    fn drawn_view(
        &mut self,
        i: usize,
        to: &mut Drawing,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(String, Entity<TextViewState>, AnyElement)> {
        if matches!(self.live.blocks[i].kind, Kind::Fields | Kind::Comment) {
            return None;
        }
        let source = blocks::dedent(self.live.source(i));
        let drawn = self.drawn_block(&source, &mut to.missing, cx);
        let scroll = self.live.scroll.clone();
        let shown = self.shown_in(&self.live.footnotes.raise(&drawn), &scroll, window, cx);
        let md = shown.text;
        // The words of a footnote nothing refers to aren't drawn.
        if md.trim().is_empty() || footnotes::is_written(&md) {
            return None;
        }
        let n = to.alike.entry(md.clone()).or_default();
        let key = (md.clone(), *n);
        *n += 1;
        // The same text keeps its view, so nothing is parsed twice and pictures don't flicker.
        let state = self
            .live
            .views
            .remove(&key)
            .unwrap_or_else(|| cx.new(|cx| TextViewState::markdown(&md, cx).hit_testable(true)));
        to.views.insert(key, state.clone());
        let live = self.live_in(&md, window, cx);
        let view = self.dress(
            TextView::new(&state),
            &shown.callouts,
            live,
            self.live.words.clone(),
            cx,
        );
        Some((md, state, view.into_any_element()))
    }

    /// A piece of the column with the space round it, noting where it ends up. `kind` and `last` are
    /// its first and last blocks'.
    fn piece(
        &self,
        place: Piece,
        (kind, last): (Kind, Kind),
        before: Option<&Block>,
        inside: AnyElement,
        cx: &App,
    ) -> Div {
        let body = cx.theme().font_size;
        let (scale, _, above, _) = measures(kind);
        let size = body * scale;
        let (last_scale, _, _, below) = measures(last);
        // The larger of the two spaces between blocks, not both.
        let room = match before.map(|b| b.kind) {
            None | Some(Kind::Fields) => px(0.),
            Some(Kind::Item(_)) if !matches!(kind, Kind::Item(_)) => (size * above).max(body * 0.75),
            Some(other) => {
                let (scale, _, _, left) = measures(other);
                (size * above - body * (scale * left)).max(px(0.))
            }
        };
        let push = match (&place, kind) {
            (Piece::Drawn(..), Kind::Item(depth)) => NEST * depth as f32,
            _ => px(0.),
        };
        let places = self.live.places.clone();
        div().w_full().pt(room).pb(body * (last_scale * below)).child(
            div()
                .w_full()
                .pl(push)
                .child(inside)
                .on_prepaint(move |bounds, _, _| places.borrow_mut().push((place, bounds))),
        )
    }

    /// What stands in for the frontmatter, or for text that draws nothing (a comment).
    fn quiet(&self, i: usize, cx: &App) -> AnyElement {
        let source = self.live.source(i);
        let words = if self.live.blocks[i].kind == Kind::Fields {
            let n = source
                .lines()
                .filter(|l| l.contains(':') && !l.starts_with([' ', '-', '#', '\t']))
                .count();
            format!("{n} field{}", if n == 1 { "" } else { "s" })
        } else {
            source.trim().to_string()
        };
        div()
            .text_xs()
            .truncate()
            .text_color(cx.theme().muted_foreground.opacity(0.7))
            .child(words)
            .into_any_element()
    }

    /// The gap in the column: the editor, moved up so that `lines` show and the rest is cut off.
    fn gap(&mut self, lines: Range<usize>, before: Option<&Block>, cx: &mut Context<Self>) -> Div {
        let inside = |b: &&Block| lines.contains(&b.lines.start);
        let first = self.live.blocks.iter().find(inside);
        let last = self.live.blocks.iter().rfind(inside);
        let last = last.map_or(Kind::Text, |b| b.kind);
        let one = first.is_some_and(|b| b.lines == lines);
        let kind = first.map(|b| b.kind);
        // A heading is typed at a heading's size; several blocks at once are typed as body text.
        let (scale, line, ..) = measures(kind.filter(|_| one).unwrap_or(Kind::Text));
        let size = cx.theme().font_size * scale;
        let height = (size * line).round();
        let editor = self.editor.read(cx);
        self.live.rows = rows_of(editor, &lines);
        let rows = self.live.rows.clone();
        let all = editor.display_map().display_row_count().max(rows.end);
        // A nested item is pushed in as when drawn, less what its own spaces push it.
        let push = match kind {
            Some(Kind::Item(depth)) if one => {
                let line = self.live.text.split('\n').nth(lines.start).unwrap_or("");
                let spaces = blocks::indent_of(line) as f32;
                (NEST * depth as f32 - size * (spaces * SPACE)).max(px(0.))
            }
            _ => px(0.),
        };
        let origin = editor.text_origin_offset().unwrap_or(px(0.));
        let heading = one && matches!(kind, Some(Kind::Heading(_)));
        // Columns line up in a table or code only if every letter is as wide.
        let even = one
            && first.is_some_and(|b| {
                let t = self.live.text[b.bytes.clone()].trim_start();
                t.starts_with('|') || t.starts_with("```") || t.starts_with("~~~")
            });
        let font = if even {
            cx.theme().mono_font_family.clone()
        } else {
            cx.theme().font_family.clone()
        };
        let input = self
            .markdown_editor(cx)
            .appearance(false)
            .with_size(Size::XSmall)
            .font_family(font)
            .text_size(size)
            .line_height(height)
            .when(heading, |e| e.font_weight(FontWeight::SEMIBOLD))
            .h_full();
        // A little room at the sides, for a cursor at the very edge.
        let gap = div()
            .relative()
            .mx(-LEFT)
            .h(height * rows.len() as f32)
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top(-height * rows.start as f32)
                    .left(push - origin)
                    .right(LEFT - RIGHT)
                    .h(height * all as f32)
                    .child(self.follows_links(input, cx)),
            );
        match kind {
            Some(kind) => self.piece(Piece::Typing, (kind, last), before, gap.into_any_element(), cx),
            None => {
                let places = self.live.places.clone();
                div().w_full().child(
                    gap.on_prepaint(move |bounds, _, _| places.borrow_mut().push((Piece::Typing, bounds))),
                )
            }
        }
    }

    /// What `source` is drawn from now.
    fn drawn_from(&self, source: &str, cx: &App) -> From {
        let vault = lorewright_dataview::draws(source).then(|| self.lore.read(cx).vault.as_ref());
        vault.flatten().map(|v| (v.stamp(), self.note))
    }

    /// `source` as Dataview and the plugins draw it, if they have; what they haven't goes in
    /// `missing`.
    fn drawn_block(&self, source: &str, missing: &mut Vec<String>, cx: &App) -> String {
        use lorewright_core::{render, snapshot};
        let from = self.drawn_from(source, cx);
        if from.is_none() && !render::draws(source) {
            return source.to_string();
        }
        let current = self
            .live
            .plugins
            .as_ref()
            .is_some_and(|p| Arc::ptr_eq(p, &snapshot::current()));
        match self.live.drawn.get(source) {
            Some((f, d)) if current && *f == from => d.clone(),
            old => {
                missing.push(source.to_string());
                // The last answer stands in, unless it was another note's.
                old.filter(|(f, _)| f.map(|f| f.1) == from.map(|f| f.1))
                    .map_or_else(|| source.to_string(), |(_, d)| d.clone())
            }
        }
    }

    /// Have these blocks drawn in the background: a query may read the whole vault, and a package
    /// may be slow.
    fn ask_plugins(&mut self, blocks: Vec<String>, cx: &mut Context<Self>) {
        use lorewright_core::{render, snapshot};
        if blocks.is_empty() || self.live.drawing.is_some() {
            return;
        }
        let vault = self.lore.read(cx).vault.clone();
        let blocks: Vec<_> = blocks.into_iter().map(|b| (self.drawn_from(&b, cx), b)).collect();
        let plugins = snapshot::current();
        let with = plugins.clone();
        let job = cx.background_spawn(async move {
            snapshot::with(with, || {
                blocks
                    .into_iter()
                    .map(|(from, b)| {
                        let drawn = match (from, &vault) {
                            (Some((_, note)), Some(v)) => {
                                render::prepare(&super::preview::as_answered(&b, v, note))
                            }
                            _ => render::prepare(&b),
                        };
                        (b, (from, drawn))
                    })
                    .collect::<Vec<_>>()
            })
        });
        self.live.drawing = Some(cx.spawn(async move |this, cx| {
            let done = job.await;
            let _ = this.update(cx, |this, cx| {
                let live = &mut this.live;
                if !live.plugins.as_ref().is_some_and(|p| Arc::ptr_eq(p, &plugins)) {
                    live.drawn.clear();
                    live.plugins = Some(plugins);
                }
                live.drawn.extend(done);
                live.drawing = None;
                cx.notify();
            });
        }));
    }

    /// After a layout: keep a clicked block where it was, and the cursor in sight.
    fn live_settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(top) = self
            .live
            .places
            .borrow()
            .iter()
            .find(|(p, _)| *p == Piece::Typing)
            .map(|(_, b)| b.top())
        else {
            return;
        };
        let e = self.editor.read(cx);
        let lines = typing_lines(&self.live.text, &self.live.blocks, e.selected_range());
        let mut again = false;
        if rows_of(e, &lines) != self.live.rows {
            // It wrapped to another width or size than the gap was made for: draw once more.
            again = true;
        } else {
            let mut offset = self.live.scroll.offset();
            let cursor = e.cursor();
            if let Some(was) = self.live.hold.take() {
                offset.y += was - top;
                self.live.seen = Some(cursor);
            } else if self.live.seen != Some(cursor)
                && self.live.drag.is_none()
                && let Some(caret) = e.range_to_bounds(&(cursor..cursor))
            {
                self.live.seen = Some(cursor);
                let view = self.live.scroll.bounds();
                let margin = caret.size.height;
                if caret.top() - margin < view.top() {
                    offset.y += view.top() - (caret.top() - margin);
                } else if caret.bottom() + margin > view.bottom() {
                    offset.y -= caret.bottom() + margin - view.bottom();
                }
            }
            offset.y = offset.y.min(px(0.));
            if offset != self.live.scroll.offset() {
                self.live.scroll.set_offset(offset);
                again = true;
            }
        }
        if again {
            let me = cx.entity().downgrade();
            window.on_next_frame(move |_, cx| {
                let _ = me.update(cx, |_, cx| cx.notify());
            });
        }
    }

    /// The mouse went down: on a drawn block, start typing there. Links in it are followed on
    /// release instead, and in the gap the editor sees to it.
    fn live_press(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.rel.is_none() {
            return;
        }
        let Some(spot) = self.spot(ev.position, cx) else {
            return;
        };
        if spot.link {
            return;
        }
        let from = self.editor.read(cx).selected_range().start;
        let extend = ev.modifiers.shift && self.typing(window, cx);
        self.live.hold = spot.top;
        self.live.drag = Some(if extend { from } else { spot.at });
        self.select(spot.at, cx);
        self.editor.update(cx, |e, cx| e.focus(window, cx));
        // The press is spent: the note panel must not take the keyboard back.
        window.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }

    /// The number of footnote `n` was clicked: bring where it is written into sight. One written in
    /// the sentence itself has no other place, and its words show on hover.
    pub(super) fn live_footnote(&mut self, n: usize, _: &mut Window, cx: &mut Context<Self>) {
        let live = &self.live;
        let number = format!("<sup>{n}</sup> ");
        let written = |i: &usize| live.footnotes.raise(live.source(*i)).starts_with(&number);
        let top = live.places.borrow().iter().find_map(|(p, b)| match p {
            Piece::Drawn(i, _) if written(i) => Some(b.top()),
            _ => None,
        });
        if let Some(top) = top {
            let view = live.scroll.bounds();
            let to = live.scroll.offset().y - (top - view.top()) + view.size.height * 0.25;
            let to = to.clamp(-live.scroll.max_offset().y, px(0.));
            live.scroll.set_offset(point(px(0.), to));
            cx.notify();
        }
    }

    /// A drag that began on a drawn block selects from there. One that began in the gap is the
    /// editor's own.
    fn live_drag(&mut self, ev: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if ev.pressed_button != Some(MouseButton::Left) {
            self.live.drag = None;
        }
        if self.live.drag.is_none() {
            return;
        }
        let at = match self.spot(ev.position, cx) {
            Some(spot) => spot.at,
            None => self.editor.read(cx).index_for_mouse_position(ev.position).0,
        };
        self.select(at, cx);
    }

    /// The middle of the drawn block whose Markdown holds `words`, on screen.
    #[cfg(test)]
    pub fn live_spot_of(&self, words: &str) -> Option<Point<Pixels>> {
        let places = self.live.places.borrow();
        places.iter().find_map(|(p, b)| match p {
            Piece::Drawn(i, _) if self.live.source(*i).contains(words) => Some(b.center()),
            _ => None,
        })
    }

    /// Select from where the drag began to `at`, which has the cursor.
    fn select(&mut self, at: usize, cx: &mut Context<Self>) {
        let from = self.live.drag.unwrap_or(at);
        self.editor.update(cx, |e, cx| {
            e.set_selected_range_with_direction(from.min(at)..from.max(at), at < from, cx)
        });
    }

    /// The place in the note's text that is drawn at a point. None where the text field is.
    pub(super) fn live_place(&self, at: Point<Pixels>, cx: &App) -> Option<usize> {
        self.spot(at, cx).map(|s| s.at)
    }

    /// What of the note is at a point of the column. None in the gap.
    fn spot(&self, at: Point<Pixels>, cx: &App) -> Option<Spot> {
        let places = self.live.places.borrow();
        let end = Spot {
            at: self.live.text.len(),
            top: None,
            link: false,
        };
        if places.last().is_none_or(|(_, b)| at.y > b.bottom()) {
            return Some(end);
        }
        // The last piece that starts above the point, or the first of all.
        let above = places.iter().rev().find(|(_, b)| b.top() <= at.y);
        let (piece, bounds) = above.or(places.first())?;
        let Piece::Drawn(i, view) = piece else {
            return None;
        };
        let block = &self.live.blocks[*i];
        let source = self.live.source(*i);
        let mut link = false;
        let within = match view {
            _ if block.kind == Kind::Fields => source.find('\n').map_or(0, |n| n + 1),
            Some((md, state)) => {
                let state = state.read(cx);
                let y = at.y.clamp(bounds.top() + px(1.), bounds.bottom() - px(1.));
                let hit = state.source_offset_for_point(point(at.x.max(bounds.left()), y));
                let shown = hit.as_ref().map(|h| h.offset());
                // Beside the end of a line that ends in a link isn't on the link.
                let near = hit
                    .and_then(|h| state.bounds_for_source_offset(h.offset(), h.affinity()))
                    .is_some_and(|c| (c.left() - at.x).abs() < cx.theme().font_size);
                // The title of a callout that folds is a button, as a link is.
                let title = cx.theme().font_size * LINE + px(8.);
                link = near && shown.is_some_and(|h| on_link(md, h))
                    || folds(source) && at.y - bounds.top() < title;
                let shown = shown.unwrap_or(if at.y > bounds.center().y { md.len() } else { 0 });
                let own = blocks::dedent(source);
                blocks::indented(source, blocks::place_in(&own, md, shown))
            }
            None => source.len(),
        };
        Some(Spot {
            at: block.bytes.start + within,
            top: Some(bounds.top()),
            link,
        })
    }
}

/// What is under the mouse on a drawn block.
struct Spot {
    /// The place in the note's text.
    at: usize,
    /// The top of the block, on screen.
    top: Option<Pixels>,
    link: bool,
}

/// Whether a block is a callout that folds: `> [!note]-` or `> [!note]+`.
fn folds(source: &str) -> bool {
    let marker = source.strip_prefix('>').map(|l| l.trim_start_matches(' '));
    let after = marker.and_then(|l| l.strip_prefix("[!")?.split_once(']'));
    after.is_some_and(|(_, l)| l.starts_with(['-', '+']))
}

/// Whether byte `at` of some Markdown is in the words of a link.
fn on_link(md: &str, at: usize) -> bool {
    static LINK: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\[((?:\\.|[^\[\]\\])*)\]\([^)\s]*\)").unwrap());
    LINK.captures_iter(md).any(|c| {
        let words = c.get(1).unwrap();
        let picture = md[..c.get(0).unwrap().start()].ends_with('!');
        !picture && words.start() <= at && at <= words.end()
    })
}

/// The editor's rows that hold `lines`. Before its first layout, one row to a line.
fn rows_of(e: &gpui_kit::component::input::EditorState, lines: &Range<usize>) -> Range<usize> {
    let map = e.display_map();
    let last = map.buffer_line_count().saturating_sub(1);
    let row = |l: usize| map.buffer_line_to_display_row_range(l.min(last));
    if map.display_row_count() == 0 {
        return lines.clone();
    }
    match (row(lines.start), row(lines.end - 1)) {
        (Some(a), Some(b)) => a.start..b.end,
        _ => lines.clone(),
    }
}

#[cfg(test)]
mod tests {
    // Rust's own, not the one `gpui_kit::*` brings in.
    use core::prelude::v1::test;

    use super::{folds, on_link, typing_lines};
    use crate::blocks::split;

    #[test]
    fn what_shows_as_markdown() {
        let text = "# One\ntwo\ntwo\n\n\nthree";
        let blocks = split(text);
        let at = |s: usize, e: usize| typing_lines(text, &blocks, s..e);
        assert_eq!(at(0, 0), 0..1);
        assert_eq!(at(7, 7), 1..3, "the whole paragraph");
        assert_eq!(at(14, 14), 3..4, "a blank line alone");
        assert_eq!(at(2, 7), 0..3, "both blocks of a selection");
        assert_eq!(at(0, text.len()), 0..6);
        assert_eq!(typing_lines("", &[], 0..0), 0..1);
    }

    #[test]
    fn callouts_that_fold() {
        assert!(folds("> [!note]- Title\n> words") && folds(">[!tip|wide]+"));
        assert!(!folds("> [!note] Title - x") && !folds("> [link]- x") && !folds("[!note]-"));
    }

    #[test]
    fn links_are_followed_and_pictures_are_not() {
        let md = "See [Ash \\[old\\]](lorewright:Ash) ![map](a.png)";
        assert!(on_link(md, md.find("old").unwrap()));
        assert!(!on_link(md, 1));
        assert!(!on_link(md, md.find("map").unwrap()));
        assert!(!on_link(md, md.find("lorewright").unwrap() + 3));
    }
}
