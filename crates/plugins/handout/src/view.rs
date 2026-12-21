//! The Handout panel. On a handout note: a preview of what the players get, the GM's note on how
//! the prop looks, what the text names that `reveals:` leaves out, a style picker, and Export PDF,
//! Export image and Open in browser. On any other note: make a handout from it, for a campaign.

use gpui_kit::component::Disableable as _;
use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_plugin_ui::{HostRef, MadeView, tasks};

use crate::export::{self, Kind};
use crate::handout::{Handout, is_handout};
use crate::page;

/// Makes the panel for the app.
pub fn make(host: HostRef, _: &mut Window, cx: &mut App) -> MadeView {
    MadeView::new(cx.new(|cx| HandoutView::new(host, cx)))
}

pub struct HandoutView {
    focus_handle: FocusHandle,
    host: HostRef,
    /// The style picked by hand for the open note; `None` follows its `format:`.
    style: Option<(usize, String)>,
    /// Print the note's name at the top; `None` follows the style.
    title: Option<(usize, bool)>,
    /// What the last export or change did, and on which note.
    status: String,
    status_on: Option<usize>,
    busy: bool,
    _subs: Vec<Subscription>,
}

impl HandoutView {
    pub fn new(host: HostRef, cx: &mut Context<Self>) -> Self {
        let me = cx.weak_entity();
        let subs = vec![host.subscribe(
            cx,
            Box::new(move |_, cx| {
                let _ = me.update(cx, |_, cx| cx.notify());
            }),
        )];
        HandoutView {
            focus_handle: cx.focus_handle(),
            host,
            style: None,
            title: None,
            status: String::new(),
            status_on: None,
            busy: false,
            _subs: subs,
        }
    }

    fn style_of(&self, i: usize, h: &Handout) -> String {
        match &self.style {
            Some((n, s)) if *n == i => s.clone(),
            _ => page::style_for(&h.format).to_string(),
        }
    }

    fn title_of(&self, i: usize, style: &str) -> bool {
        match self.title {
            Some((n, t)) if n == i => t,
            _ => crate::titled(style),
        }
    }

    /// Write the open handout as `kind` to its default place, in the background; `open` shows it after.
    fn export(&mut self, kind: Kind, open: bool, cx: &mut Context<Self>) {
        let host = self.host.clone();
        let (Some(v), Some(i), Some(root)) = (host.vault(cx), host.current(cx), host.root(cx)) else {
            return;
        };
        let h = Handout::read(v, i);
        let style = self.style_of(i, &h);
        let paper = page::paper(&root);
        let html = page::html(v, &h, &style, self.title_of(i, &style), paper);
        let out = if open {
            std::env::temp_dir()
                .join("lorewright-handouts")
                .join(format!("{}.html", h.name.replace(['/', '\\', ':'], "_")))
        } else {
            export::keep_out_of_git(&root);
            export::default_out(&root, &h.name, kind)
        };
        self.busy = true;
        self.status_on = Some(i);
        self.status = format!("Writing {}…", kind.ext().to_uppercase());
        cx.notify();
        let task = tasks::start(
            format!("Writing a handout {}", kind.ext().to_uppercase()),
            h.name.clone(),
            cx,
        );
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move { export::write(&html, &out, kind, paper) })
                .await;
            cx.update(|cx| {
                let r = res
                    .as_ref()
                    .map(|p| format!("Wrote {}", p.display()))
                    .map_err(|e| e.clone());
                tasks::finish(task, r, cx)
            });
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.status = match &res {
                    Ok(p) if open => format!("Opened {} in the browser. Print from there.", p.display()),
                    Ok(p) => format!("Wrote {}", p.display()),
                    Err(e) => e.clone(),
                };
                if let Ok(p) = res
                    && open
                {
                    cx.open_url(&file_url(&p));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Write every handout the open note links to (a session's), each in its own style, as PDFs.
    fn export_linked(&mut self, cx: &mut Context<Self>) {
        let host = self.host.clone();
        let (Some(v), Some(i), Some(root)) = (host.vault(cx), host.current(cx), host.root(cx)) else {
            return;
        };
        let paper = page::paper(&root);
        let jobs: Vec<(String, PathBuf)> = crate::linked_handouts(v, i)
            .into_iter()
            .map(|k| {
                let h = Handout::read(v, k);
                let style = page::style_for(&h.format);
                (
                    page::html(v, &h, style, crate::titled(style), paper),
                    export::default_out(&root, &h.name, Kind::Pdf),
                )
            })
            .collect();
        export::keep_out_of_git(&root);
        let dir = root.join("exports").join("handouts");
        self.busy = true;
        self.status_on = Some(i);
        self.status = format!("Writing {} PDFs…", jobs.len());
        cx.notify();
        let task = tasks::start("Writing handout PDFs", format!("{} handouts", jobs.len()), cx);
        let dir2 = dir.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_spawn(async move {
                    let mut errors = Vec::new();
                    let n = jobs.len();
                    for (html, out) in jobs {
                        if let Err(e) = export::write(&html, &out, Kind::Pdf, paper) {
                            errors.push(e);
                        }
                    }
                    (n, errors)
                })
                .await;
            cx.update(|cx| {
                let r = match &res {
                    (n, e) if e.is_empty() => Ok(format!("Wrote {n} PDFs to {}", dir2.display())),
                    (n, e) => Err(format!("{} of {n} failed: {}", e.len(), e[0])),
                };
                tasks::finish(task, r, cx)
            });
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.status = match res {
                    (n, e) if e.is_empty() => format!("Wrote {n} PDFs to {}", dir.display()),
                    (n, e) => format!("{} of {n} failed: {}", e.len(), e[0]),
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// A new handout note from the open note, for `campaign`, and open it.
    fn make_from(&mut self, campaign: String, cx: &mut Context<Self>) {
        let host = self.host.clone();
        let (Some(v), Some(i)) = (host.vault(cx), host.current(cx)) else {
            return;
        };
        let source = v.notes[i].stem.clone();
        let mut name = format!("{source} handout");
        let mut k = 2;
        while v.resolve(&name).is_some() {
            name = format!("{source} handout {k}");
            k += 1;
        }
        let body = crate::draft_body(v, i, &name);
        let folder = format!("Story/{campaign}/Handouts");
        let n2 = name.clone();
        let res = host.run(
            &format!("Make a handout from {source}"),
            Box::new(move |ops| {
                ops.create(
                    &["handout".to_string()],
                    &n2,
                    &folder,
                    &[
                        ("campaign".to_string(), vec![campaign]),
                        ("reveals".to_string(), vec![format!("[[{source}]]")]),
                    ],
                )?;
                ops.set_body(&n2, &body)
            }),
            cx,
        );
        self.status_on = Some(i);
        self.status = match res {
            Ok(_) => format!("Made {name}. Trim its text to what the players should see."),
            Err(e) => e,
        };
        if let Some(Some(lorewright_core::vault::Target::Note(n))) = host.vault(cx).map(|v| v.resolve(&name))
        {
            self.status_on = Some(n);
            host.open_note(n, cx);
        }
        cx.notify();
    }
}

fn file_url(p: &std::path::Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    format!("file:///{}", s.trim_start_matches('/').replace(' ', "%20"))
}

impl EventEmitter<PanelEvent> for HandoutView {}

impl Focusable for HandoutView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for HandoutView {
    fn panel_name(&self) -> &'static str {
        "HandoutView"
    }
}

impl Panel for HandoutView {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Handout"
    }
}

/// Markdown marks dropped, links as their words: the preview is a sketch of the page, the export
/// is the page itself.
fn plain(line: &str) -> String {
    let mut s = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(a) = rest.find("[[") {
        s.push_str(&rest[..a]);
        let after = &rest[a + 2..];
        match after.find("]]") {
            Some(b) => {
                let inner = &after[..b];
                let shown = inner.rsplit('|').next().unwrap_or(inner);
                s.push_str(shown.split('#').next().unwrap_or(shown));
                rest = &after[b + 2..];
            }
            None => {
                s.push_str(&rest[a..]);
                rest = "";
            }
        }
    }
    s.push_str(rest);
    s.replace("**", "").replace("__", "").replace(['*', '`'], "")
}

impl Render for HandoutView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let host = self.host.clone();
        let muted = |text: String| {
            div()
                .size_full()
                .p_3()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(text)
                .into_any_element()
        };
        let (Some(v), Some(i), Some(root)) = (host.vault(cx), host.current(cx), host.root(cx)) else {
            return muted("Open a handout note to see it as the players will.".into());
        };
        let status = (!self.status.is_empty() && self.status_on == Some(i)).then(|| {
            div()
                .px_2()
                .py_1()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(self.status.clone())
        });

        // Not a handout: offer to make one.
        if !is_handout(&v.notes[i]) {
            let name = v.notes[i].stem.clone();
            let campaigns = crate::campaigns(v);
            let mut col = v_flex().size_full().p_3().gap_2().child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{name} isn't a handout. Make one from it: a new handout note whose text is what the website shows of {name}, for you to trim, with reveals set to {name}."
                    )),
            );
            let linked = crate::linked_handouts(v, i);
            if !linked.is_empty() {
                let names: Vec<String> = linked.iter().map(|&k| v.notes[k].stem.clone()).collect();
                col = col.child(
                    v_flex()
                        .gap_1()
                        .pb_2()
                        .child(div().text_sm().text_color(theme.muted_foreground).child(format!(
                            "{name} links to {} handout{}: {}.",
                            names.len(),
                            if names.len() == 1 { "" } else { "s" },
                            names.join(", ")
                        )))
                        .child(h_flex().child(
                            Button::new("ho-batch")
                                .small()
                                .primary()
                                .label(format!("Export them all as PDFs ({})", names.len()))
                                .disabled(self.busy)
                                .tooltip("Each in its own style, to exports/handouts/: ready to print for the session")
                                .on_click(cx.listener(|this, _, _, cx| this.export_linked(cx))),
                        )),
                );
            }
            if campaigns.is_empty() {
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Handouts belong to a campaign: make a campaign note under Story/ first."),
                );
            } else {
                col = col.child(h_flex().flex_wrap().gap_1().children(
                    campaigns.into_iter().enumerate().map(|(k, c)| {
                        Button::new(("ho-make", k))
                            .small()
                            .outline()
                            .label(format!("Make a handout for {c}"))
                            .on_click(cx.listener(move |this, _, _, cx| this.make_from(c.clone(), cx)))
                    }),
                ));
            }
            return col.children(status).into_any_element();
        }

        let h = Handout::read(v, i);
        let style = self.style_of(i, &h);
        let titled = self.title_of(i, &style);

        // Styles, title, export.
        let styles = page::styles(&root);
        let picker = h_flex()
            .flex_wrap()
            .gap_1()
            .children(styles.into_iter().enumerate().map(|(k, s)| {
                let on = s == style;
                let tip = page::STYLES
                    .iter()
                    .find(|(n, _)| *n == s)
                    .map(|(_, t)| *t)
                    .unwrap_or("This vault's own style");
                Button::new(("ho-style", k))
                    .xsmall()
                    .map(|b| if on { b.primary() } else { b.ghost() })
                    .label(s.clone())
                    .tooltip(tip)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.style = Some((i, s.clone()));
                        cx.notify();
                    }))
            }));
        let busy = self.busy;
        let toolbar = h_flex()
            .flex_wrap()
            .gap_1()
            .p_1()
            .border_b_1()
            .border_color(theme.border)
            .child(picker)
            .child(
                Button::new("ho-title")
                    .xsmall()
                    .map(|b| if titled { b.outline() } else { b.ghost() })
                    .label(if titled { "Title shown" } else { "No title" })
                    .tooltip("Print the note's name at the top of the page")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.title = Some((i, !titled));
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .child(
                Button::new("ho-pdf")
                    .xsmall()
                    .primary()
                    .label("Export PDF")
                    .disabled(busy)
                    .tooltip("exports/handouts/<note>.pdf, every page")
                    .on_click(cx.listener(|this, _, _, cx| this.export(Kind::Pdf, false, cx))),
            )
            .child(
                Button::new("ho-png")
                    .xsmall()
                    .outline()
                    .label("Export image")
                    .disabled(busy)
                    .tooltip("exports/handouts/<note>.png, the first page, for a screen or a VTT")
                    .on_click(cx.listener(|this, _, _, cx| this.export(Kind::Png, false, cx))),
            )
            .child(
                Button::new("ho-open")
                    .xsmall()
                    .ghost()
                    .label("Open in browser")
                    .disabled(busy)
                    .tooltip("See the page exactly, and print it from the browser")
                    .on_click(cx.listener(|this, _, _, cx| this.export(Kind::Html, true, cx))),
            );

        // For the GM: how the prop looks, and what the text gives away.
        let mut gm = v_flex().gap_0p5().px_2().py_1();
        if !h.from_callout {
            gm = gm.child(div().text_xs().text_color(theme.muted_foreground).child(
                "No \"For the players\" callout: the whole note prints, less its Behind the Screen parts.",
            ));
        }
        if !h.prop.is_empty() {
            gm = gm.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("The prop (not printed): {}", plain(&h.prop))),
            );
        }
        if !h.unrevealed.is_empty() {
            gm = gm.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("Names, not in reveals: {}", crate::some(&h.unrevealed))),
            );
        }
        if !h.hidden.is_empty() {
            gm = gm.child(div().text_xs().text_color(theme.warning).child(format!(
                "Names notes the public site hides: {}",
                crate::some(&h.hidden)
            )));
        }
        if !h.unkept.is_empty() {
            gm = gm.child(div().text_xs().text_color(theme.danger).child(format!(
                "{} is off, so part of this page the players shouldn't read will print. Switch it on in Plugins.",
                h.unkept.join(" and ")
            )));
        }
        if !h.missing.is_empty() {
            gm = gm.child(div().text_xs().text_color(theme.warning).child(format!(
                "Pictures not in the vault (left off the page): {}",
                crate::some(&h.missing)
            )));
        }

        // The sketch of the page.
        let parchment = style == "letter" || style == "notice";
        let paper: Hsla = if parchment {
            rgb(0xEEDDB6).into()
        } else {
            rgb(0xFFFDF8).into()
        };
        let ink: Hsla = rgb(0x2A2017).into();
        let heading = host.heading_font(cx);
        let centred = style == "notice";
        let mut sheet = v_flex()
            .w_full()
            .max_w(px(620.))
            .p_8()
            .gap_2()
            .bg(paper)
            .text_color(ink)
            .rounded_sm()
            .shadow_md()
            .when(centred, |d| d.items_center());
        if titled {
            sheet = sheet.child(
                div()
                    .font_family(heading.clone())
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .w_full()
                    .text_center()
                    .child(h.name.clone()),
            );
        }
        let paras: Vec<&str> = h
            .text
            .split("\n\n")
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        let last = paras.len().saturating_sub(1);
        for (k, para) in paras.into_iter().enumerate() {
            // A last paragraph all in italics is the signature: on the right in a letter.
            let sign = k == last
                && (style == "letter" || style == "aged")
                && para.lines().all(|l| {
                    let t = l.trim();
                    t.len() > 2 && t.starts_with('*') && t.ends_with('*')
                });
            let mut block = v_flex()
                .w_full()
                .text_sm()
                .when(centred, |d| d.items_center())
                .when(sign, |d| d.items_end());
            for l in para.lines() {
                let t = l.trim();
                if t.starts_with("|-") || t.starts_with("| -") || t.starts_with("|:") {
                    continue;
                }
                let el = if t.starts_with('#') {
                    div()
                        .font_family(heading.clone())
                        .font_weight(FontWeight::BOLD)
                        .text_base()
                        .child(plain(t.trim_start_matches('#').trim()))
                } else if let Some(img) = t.strip_prefix("![[") {
                    let name = img.trim_end_matches("]]");
                    let name = name.split('|').next().unwrap_or(name);
                    div()
                        .text_xs()
                        .italic()
                        .opacity(0.7)
                        .child(format!("[picture: {name}]"))
                } else if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
                    div().child(format!("•  {}", plain(b)))
                } else if t.starts_with('|') {
                    div().child(plain(
                        &t.trim_matches('|')
                            .split('|')
                            .map(str::trim)
                            .collect::<Vec<_>>()
                            .join("  ·  "),
                    ))
                } else {
                    div().when(sign, |d| d.italic()).child(plain(t))
                };
                block = block.child(el);
            }
            sheet = sheet.child(block);
        }

        v_flex()
            .size_full()
            .child(toolbar)
            .child(gm)
            .children(status)
            .child(
                div()
                    .id("ho-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .bg(theme.muted.opacity(0.4))
                    .p_4()
                    .child(h_flex().w_full().justify_center().child(sheet)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn plain_words() {
        assert_eq!(
            super::plain("**Bold** and [[A|the a]] and [[B#x]]"),
            "Bold and the a and B"
        );
    }
}
