//! The Import window: pick the program the notes come from and its file, look over what will come
//! in, then bring it in as one change that Undo takes back. The reading is the importers' (the same
//! ones `lorewright import` has) and happens away from the window; nothing is written before Import
//! is pressed.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lorewright_core::ops::Ops;
use lorewright_core::{Gate, Schema, Vault};
use lorewright_plugin::{Importer, importers};
use lorewright_plugin_ui::tasks;
use lorewright_registry::import::{ALREADY_HERE, Ask, Incoming, trait_of};

use crate::background::away;
use crate::state::{Change, Lore};

/// What is known about an importer beyond its own line: how its program is written, and how to get
/// the file out of it.
struct Program {
    importer: &'static str,
    name: &'static str,
    how: &'static str,
}

const PROGRAMS: &[Program] = &[
    Program {
        importer: "worldanvil",
        name: "World Anvil",
        how: "On World Anvil, export the world as JSON. Choose the zip, or the folder it unpacks to.",
    },
    Program {
        importer: "kanka",
        name: "Kanka",
        how: "On Kanka, open the campaign's Export page and choose JSON. Choose the zip it gives you.",
    },
    Program {
        importer: "legendkeeper",
        name: "LegendKeeper",
        how: "In LegendKeeper, open Project Settings, Export, and download the .lk file.",
    },
    Program {
        importer: "notion",
        name: "Notion",
        how: "In Notion, choose Export, then Markdown & CSV, with subpages. Choose the zip it gives you.",
    },
    Program {
        importer: "word",
        name: "Word",
        how: "Choose a Word document (.docx), or a folder of them.",
    },
    Program {
        importer: "markdown",
        name: "Markdown files",
        how: "Choose a folder of .md files, such as a vault from another Markdown app.",
    },
    Program {
        importer: "json",
        name: "Lorewright (JSON)",
        how: "Choose the lore.json that Lorewright's own JSON export writes, or its folder.",
    },
];

/// The plugin with traits for a game's world: what Kanka and World Anvil have kinds of entry for.
const PACK: &str = "rpg";

fn program(importer: &str) -> Option<&'static Program> {
    PROGRAMS.iter().find(|p| p.importer == importer)
}

/// What `name` is called here.
fn title(importer: &Importer) -> &'static str {
    program(importer.name).map_or(importer.name, |p| p.name)
}

/// One note, or `n` notes.
fn count(n: usize, what: &str) -> String {
    match n {
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    }
}

/// A source as it would come in: the notes as read, with the traits chosen for them.
struct Preview {
    /// As the importer read it, so another trait can be chosen without reading it again.
    read: Arc<Incoming>,
    incoming: Arc<Incoming>,
    /// Folders of notes the source gives no trait, and how many each has.
    untyped: Vec<(String, usize)>,
    /// Every note that comes in: its name, and what and where it is.
    notes: Vec<(SharedString, SharedString)>,
    created: usize,
    updated: usize,
    /// Notes the vault has already, which stay as they are.
    here: usize,
    /// What else doesn't come, each with why.
    left_out: Vec<(String, String)>,
    /// Notes the checker would list for having no trait.
    plain: usize,
    /// The other new errors it would list, and the first few.
    problems: usize,
    such_as: Vec<String>,
}

impl Preview {
    /// Work out what bringing `read` in would do. Nothing is written.
    fn new(
        read: Arc<Incoming>,
        chosen: &BTreeMap<String, String>,
        vault: &Vault,
        schema: Option<&Schema>,
    ) -> Preview {
        let mut incoming = (*read).clone();
        incoming.give_traits(chosen);
        let mut ops = Ops::new(vault, schema, "import");
        let report = incoming.stage(&mut ops);
        let plan = ops.plan();
        let coming: std::collections::HashSet<String> = (report.created.iter().chain(&report.updated))
            .map(|n| n.to_lowercase())
            .collect();
        let (plain, others): (Vec<_>, Vec<_>) =
            (plan.added.into_iter()).partition(|line| line.starts_with("no components"));
        let mut listed = std::collections::HashSet::new();
        let notes = (incoming.items.iter())
            .filter(|i| {
                let name = i.name.trim().to_lowercase();
                coming.contains(&name) && listed.insert(name)
            })
            .map(|i| {
                let traits = i.traits.join(", ");
                let detail = match (traits.is_empty(), i.folder.is_empty()) {
                    (false, false) => format!("{traits} · {}", i.folder),
                    (true, true) => String::new(),
                    _ => format!("{traits}{}", i.folder),
                };
                (i.name.trim().to_string().into(), detail.into())
            })
            .collect();
        let (here, mut left_out): (Vec<_>, Vec<_>) =
            (report.skipped.into_iter()).partition(|(_, why)| why == ALREADY_HERE);
        left_out.extend(incoming.left_out.iter().cloned());
        Preview {
            untyped: read.untyped().into_iter().collect(),
            notes,
            created: report.created.len(),
            updated: report.updated.len(),
            here: here.len(),
            left_out,
            plain: plain.len(),
            problems: others.len(),
            such_as: others.into_iter().take(3).collect(),
            read,
            incoming: Arc::new(incoming),
        }
    }

    fn coming(&self) -> usize {
        self.created + self.updated
    }

    /// The folders to offer a trait for: all of them at once first, when there are several.
    fn folders(&self) -> Vec<(String, usize)> {
        let all = self.untyped.iter().map(|(_, n)| n).sum();
        let several = self.untyped.len() > 1;
        let whole = several.then(|| (String::new(), all));
        let rest = (self.untyped.iter()).filter(|(f, _)| !(several && f.is_empty()));
        whole.into_iter().chain(rest.cloned()).collect()
    }
}

pub struct Import {
    lore: Entity<Lore>,
    formats: Vec<Importer>,
    format: Option<usize>,
    path: Entity<InputState>,
    /// Word: make each heading down to this level a note; 0 for a note a document.
    split: usize,
    /// Set over the notes the vault has.
    update: bool,
    /// The trait for the notes of each folder that have none; the empty name is every folder.
    chosen: BTreeMap<String, String>,
    /// The vault has no traits to give the notes: none of its own, and not the world pack's.
    bare: bool,
    /// It could have the world pack's traits, which is off.
    pack: bool,
    preview: Option<Preview>,
    error: Option<String>,
    /// Which reading is the latest: an older one's answer is dropped.
    turn: usize,
    /// It is being read, or worked out again.
    reading: bool,
    /// It is being written.
    writing: bool,
    _subs: Vec<Subscription>,
}

impl Import {
    fn new(lore: Entity<Lore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let path = cx.new(|cx| InputState::new(window, cx).placeholder("The file or folder it exported"));
        let subs = vec![
            cx.subscribe_in(&path, window, |this, _, ev: &InputEvent, _, cx| match ev {
                InputEvent::PressEnter { .. } => this.read(cx),
                InputEvent::Change => this.forget(cx),
                _ => {}
            }),
        ];
        let mut formats = importers();
        // The programs known here first, in their order; then whatever else plugins bring.
        formats
            .sort_by_key(|i| (PROGRAMS.iter().position(|p| p.importer == i.name)).unwrap_or(PROGRAMS.len()));
        let root = lore.read(cx).root();
        let packed = root.as_deref().is_some_and(|r| {
            let (all, settings) = (crate::plugins::all(), crate::plugins::settings(r));
            all.get(PACK).is_none_or(|p| settings.is_on(&p.info()))
        });
        Import {
            bare: !packed && root.is_some_and(|r| !lorewright_starter::has_traits(&r)),
            pack: !packed,
            lore,
            formats,
            format: None,
            path,
            split: 0,
            update: false,
            chosen: BTreeMap::new(),
            preview: None,
            error: None,
            turn: 0,
            reading: false,
            writing: false,
            _subs: subs,
        }
    }

    /// The source or what it is read as has changed: what was read no longer stands.
    fn forget(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        self.reading = false;
        self.preview = None;
        self.error = None;
        self.chosen.clear();
        cx.notify();
    }

    fn choose_format(&mut self, k: usize, cx: &mut Context<Self>) {
        if self.writing || self.format == Some(k) {
            return;
        }
        self.format = Some(k);
        self.split = 0;
        self.forget(cx);
        // Picked the wrong one, with the file already chosen.
        self.read(cx);
    }

    /// Ask for a file (or a folder), then read it.
    fn choose_source(&mut self, files: bool, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files,
            directories: !files,
            multiple: false,
            prompt: Some("Import this".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| {
                    let path = path.display().to_string();
                    this.path.update(cx, |s, cx| s.set_value(path, window, cx));
                    this.forget(cx);
                    this.read(cx);
                });
            }
        })
        .detach();
    }

    /// What the choices so far ask for, if they name a source.
    fn ask(&self, cx: &App) -> Option<Ask> {
        let path = self.path.read(cx).value().trim().trim_matches('"').to_string();
        let importer = *self.formats.get(self.format?)?;
        let mut options = BTreeMap::new();
        if importer.name == "word" && self.split > 0 {
            options.insert("split".into(), self.split.to_string());
        }
        (!path.is_empty()).then(|| Ask {
            importer,
            source: PathBuf::from(path),
            options,
            update: self.update,
        })
    }

    /// Read the source and show what would come in.
    fn read(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = self.ask(cx) else {
            return;
        };
        self.work_out(
            move |vault, schema| Incoming::read(&ask, vault, schema).map(Arc::new),
            cx,
        );
    }

    /// Show what would come in with the traits chosen now.
    fn again(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = &self.preview {
            let read = p.read.clone();
            self.work_out(move |_, _| Ok(read), cx);
        }
    }

    fn work_out(
        &mut self,
        read: impl FnOnce(&Vault, Option<&Schema>) -> Result<Arc<Incoming>, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let l = self.lore.read(cx);
        let (Some(vault), schema) = (l.vault.clone(), l.schema.clone()) else {
            return;
        };
        if self.writing {
            return;
        }
        self.turn += 1;
        self.reading = true;
        self.error = None;
        let (turn, chosen) = (self.turn, self.chosen.clone());
        let job = away(move || {
            let schema = schema.as_deref();
            read(&vault, schema).map(|r| Preview::new(r, &chosen, &vault, schema))
        });
        cx.spawn(async move |this, cx| {
            let done = job.await.unwrap_or_else(|| Err("the importer crashed".into()));
            let _ = this.update(cx, |this, cx| {
                if this.turn != turn {
                    return;
                }
                this.reading = false;
                match done {
                    Ok(p) => this.preview = Some(p),
                    Err(why) => {
                        this.preview = None;
                        this.error = Some(why);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn choose_trait(&mut self, folder: &str, chosen: Option<String>, cx: &mut Context<Self>) {
        match chosen {
            Some(t) => self.chosen.insert(folder.to_string(), t),
            None => self.chosen.remove(folder),
        };
        self.again(cx);
    }

    /// Switch on the world pack's traits, and read again: an importer uses the traits there are.
    fn add_pack(&mut self, cx: &mut Context<Self>) {
        match self.lore.update(cx, |l, cx| l.set_plugin(PACK, true, cx)) {
            Ok(()) => {
                self.pack = false;
                self.read(cx);
            }
            Err(e) => {
                self.error = Some(e);
                cx.notify();
            }
        }
    }

    /// Bring in what is shown.
    fn go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(p), Some(k)) = (&self.preview, self.format) else {
            return;
        };
        if self.reading || self.writing || p.coming() == 0 {
            return;
        }
        let Some(root) = self.lore.read(cx).root() else {
            return;
        };
        let incoming = p.incoming.clone();
        let from = title(&self.formats[k]);
        self.writing = true;
        self.error = None;
        cx.notify();
        let task = tasks::start(format!("Importing from {from}"), count(p.coming(), "note"), cx);
        let change = Change {
            // The new problems were shown; they are for the problems list.
            gate: Gate::Warn,
            go_to_new: false,
            ..Change::new(format!("import from {from}"))
        };
        let me = cx.weak_entity();
        let staged = incoming.clone();
        crate::note_actions::make(
            &self.lore,
            change,
            move |ops| Ok(staged.stage(ops)),
            window,
            cx,
            move |result, window, cx| {
                let report = match result {
                    Ok(made) => made.said,
                    Err(e) => {
                        tasks::failed(task, e.to_string(), cx);
                        let _ = me.update(cx, |this, cx| {
                            this.writing = false;
                            this.error = Some(e.to_string());
                            cx.notify();
                        });
                        return;
                    }
                };
                // Unless it was closed meanwhile.
                if me.upgrade().is_some() {
                    window.close_dialog(cx);
                }
                let notes = count(report.created.len() + report.updated.len(), "note");
                let pictures = incoming.pictures();
                let copying = away(move || incoming.copy_pictures(&root));
                window
                    .spawn(cx, async move |cx| {
                        let failed = copying
                            .await
                            .unwrap_or_else(|| vec![("pictures".into(), "copying them crashed".into())]);
                        let _ = cx.update(|window, cx| {
                            tasks::done(task, format!("{notes} from {from}"), cx);
                            window.push_notification(said(&notes, from, pictures, &failed), cx);
                        });
                    })
                    .detach();
            },
        );
    }
}

/// How it went, in a sentence or two.
fn said(notes: &str, from: &str, pictures: usize, failed: &[(String, String)]) -> String {
    let undo = "Undo last change takes the notes back";
    let mut out = match pictures {
        0 => format!("{notes} came in from {from}. {undo}."),
        _ => format!("{notes} came in from {from}. {undo}; the pictures stay in the images folder."),
    };
    if let Some((name, why)) = failed.first() {
        let n = failed.len();
        out.push_str(&format!(
            " {} couldn't be copied ({name}: {why}).",
            count(n, "picture")
        ));
    }
    out
}

impl Import {
    fn draw_preview(&self, p: &Preview, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let quiet = |s: String| div().text_sm().text_color(theme.muted_foreground).child(s);
        let pictures = match p.incoming.pictures() {
            0 => String::new(),
            n => format!(", with {}", count(n, "picture")),
        };
        let head = match p.coming() {
            0 => "Nothing new to bring in".to_string(),
            n => format!("{} will come in{pictures}", count(n, "note")),
        };
        let update = self.update;
        let there = if update { p.updated } else { p.here };
        let plain = (p.plain > 0).then(|| {
            format!(
                "This vault's checker lists notes with no trait as problems: {} here.",
                count(p.plain, "note")
            )
        });
        let problems = (p.problems > 0).then(|| {
            let such_as = p.such_as.join("; ");
            format!(
                "{} to look at afterwards, such as: {such_as}",
                count(p.problems, "problem")
            )
        });
        v_flex()
            .gap_2()
            .child(div().font_semibold().child(head))
            .when(!p.untyped.is_empty(), |d| d.child(self.draw_folders(p, cx)))
            .when(p.coming() > 0, |d| {
                let rows = p.notes.len();
                d.child(
                    div()
                        .h(px((rows as f32 * 24.).clamp(24., 190.)))
                        .border_1()
                        .border_color(theme.border)
                        .rounded(theme.radius)
                        .child(
                            uniform_list(
                                "import-notes",
                                rows,
                                cx.processor(|this: &mut Self, range: std::ops::Range<usize>, _, cx| {
                                    let muted = cx.theme().muted_foreground;
                                    let notes = this.preview.as_ref().map_or(&[][..], |p| &p.notes);
                                    (notes.get(range).unwrap_or_default().iter())
                                        .map(|(name, detail)| {
                                            h_flex()
                                                .h(px(24.))
                                                .px_2()
                                                .gap_2()
                                                .text_sm()
                                                .child(div().flex_shrink_0().child(name.clone()))
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .truncate()
                                                        .text_color(muted)
                                                        .child(detail.clone()),
                                                )
                                        })
                                        .collect::<Vec<_>>()
                                }),
                            )
                            .size_full(),
                        ),
                )
            })
            .when(there > 0, |d| {
                d.child(
                    Checkbox::new("import-update")
                        .label(match there {
                            1 => "Replace the note that is already in the vault".to_string(),
                            n => format!("Replace the {n} notes that are already in the vault"),
                        })
                        .checked(update)
                        .on_click(cx.listener(|this, on: &bool, _, cx| {
                            this.update = *on;
                            this.read(cx);
                        })),
                )
            })
            .when(!p.left_out.is_empty(), |d| {
                let rows = p
                    .left_out
                    .iter()
                    .map(|(name, why)| quiet(format!("{name}: {why}")));
                d.child(div().text_sm().child("Left out:")).child(
                    v_flex()
                        .id("import-left-out")
                        .max_h(px(90.))
                        .overflow_y_scroll()
                        .children(rows),
                )
            })
            .children(plain.map(quiet))
            .children(problems.map(quiet))
    }

    /// A trait to choose for each folder of notes that have none.
    fn draw_folders(&self, p: &Preview, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let traits: Vec<String> = (self.lore.read(cx).schema.as_ref())
            .map(|s| s.traits.keys().cloned().collect())
            .unwrap_or_default();
        let quiet = |s: &str| {
            div()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(s.to_string())
        };
        if self.bare {
            return h_flex()
                .gap_2()
                .child(quiet(
                    "The notes come in plain. Set the vault up first to say what they are: people, places.",
                ))
                .child(
                    Button::new("import-setup")
                        .outline()
                        .xsmall()
                        .label("Set up…")
                        .on_click(cx.listener(|this, _, window, cx| {
                            let lore = this.lore.clone();
                            window.close_dialog(cx);
                            // The dialog on its way out takes the focus with it.
                            window.defer(cx, move |window, cx| {
                                crate::setup::open(lore, crate::setup::Next::Import, window, cx)
                            });
                        })),
                )
                .into_any_element();
        }
        let rows = p.folders().into_iter().enumerate().map(|(k, (folder, n))| {
            let own = self.chosen.get(&folder).cloned();
            let label = match (&own, trait_of(&self.chosen, &folder)) {
                (Some(t), _) => t.clone(),
                (None, Some(t)) => format!("{t}, as above"),
                (None, None) => "No trait".into(),
            };
            let name = match folder.is_empty() {
                true => "All of these".to_string(),
                false => folder.clone(),
            };
            let (me, traits) = (cx.entity().downgrade(), traits.clone());
            h_flex()
                .gap_2()
                .child(
                    Button::new(("import-trait", k))
                        .outline()
                        .xsmall()
                        .w(px(150.))
                        .label(label)
                        .dropdown_caret(true)
                        .dropdown_menu(move |menu, _, _| {
                            let item = |label: String, t: Option<String>| {
                                let (me, folder) = (me.clone(), folder.clone());
                                let on = own == t;
                                PopupMenuItem::new(label).checked(on).on_click(move |_, _, cx| {
                                    let _ =
                                        me.update(cx, |this, cx| this.choose_trait(&folder, t.clone(), cx));
                                })
                            };
                            let menu = menu.scrollable(true).max_h(px(320.));
                            let menu = menu.item(item("No trait".into(), None)).separator();
                            (traits.iter()).fold(menu, |m, t| m.item(item(t.clone(), Some(t.clone()))))
                        }),
                )
                .child(div().text_sm().child(name))
                .child(quiet(&count(n, "note")))
        });
        v_flex()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .child("What are the notes in these folders? They come in plain if you don't say."),
            )
            .child(
                v_flex()
                    .id("import-folders")
                    .gap_1()
                    .max_h(px(150.))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .when(self.pack, |d| {
                d.child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("import-pack")
                                .outline()
                                .xsmall()
                                .label("Add the RPG world pack")
                                .on_click(cx.listener(|this, _, _, cx| this.add_pack(cx))),
                        )
                        .child(quiet(
                            "for more kinds: items, deities, races, landmarks and the like",
                        )),
                )
            })
            .into_any_element()
    }
}

impl Render for Import {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let quiet = |s: String| div().text_sm().text_color(theme.muted_foreground).child(s);
        let formats = h_flex()
            .flex_wrap()
            .gap_2()
            .children(self.formats.iter().enumerate().map(|(k, i)| {
                Button::new(("import-format", k))
                    .small()
                    .map(|b| match self.format == Some(k) {
                        true => b.primary(),
                        false => b.outline(),
                    })
                    .label(title(i))
                    .on_click(cx.listener(move |this, _, _, cx| this.choose_format(k, cx)))
            }));
        let format = self.format.map(|k| &self.formats[k]);
        let source = format.map(|i| {
            let how = program(i.name).map_or(i.about, |p| p.how);
            let word = i.name == "word";
            v_flex()
                .gap_2()
                .child(quiet(how.to_string()))
                .child(
                    h_flex()
                        .gap_2()
                        .child(div().flex_1().child(Input::new(&self.path)))
                        .child(
                            Button::new("import-file")
                                .outline()
                                .icon(IconName::File)
                                .label("Choose a file…")
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.choose_source(true, window, cx)),
                                ),
                        )
                        .child(
                            Button::new("import-folder")
                                .outline()
                                .icon(IconName::FolderOpen)
                                .label("Choose a folder…")
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.choose_source(false, window, cx)),
                                ),
                        ),
                )
                .when(word, |d| {
                    let levels = [
                        (0, "each document"),
                        (1, "each Heading 1"),
                        (2, "Headings 1 and 2"),
                        (3, "Headings 1 to 3"),
                    ];
                    d.child(
                        h_flex()
                            .gap_2()
                            .child(div().text_sm().child("Make a note of"))
                            .children(levels.map(|(level, label)| {
                                Button::new(("import-split", level))
                                    .xsmall()
                                    .map(|b| match self.split == level {
                                        true => b.primary(),
                                        false => b.outline(),
                                    })
                                    .label(label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.split = level;
                                        this.forget(cx);
                                        this.read(cx);
                                    }))
                            })),
                    )
                })
        });
        let preview = self
            .preview
            .as_ref()
            .map(|p| self.draw_preview(p, cx).into_any_element());
        let coming = self.preview.as_ref().map_or(0, Preview::coming);
        let named = !self.path.read(cx).value().trim().is_empty();
        let busy = match (self.reading, self.writing) {
            (_, true) => Some("Bringing them in…"),
            (true, _) => Some("Reading…"),
            _ => None,
        };
        v_flex()
            .gap_3()
            .child(match self.formats.is_empty() {
                true => quiet("No import format is switched on. Switch on “Import formats” on the Plugins page.".into())
                    .into_any_element(),
                false => formats.into_any_element(),
            })
            .when(self.format.is_none() && !self.formats.is_empty(), |d| {
                d.child(quiet(
                    "Where are your notes now? You see what will come in before anything is added to the vault."
                        .into(),
                ))
            })
            .children(source)
            .children(preview)
            .when_some(self.error.clone(), |d, e| {
                d.child(div().text_sm().text_color(theme.danger).child(e))
            })
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .when_some(busy, |d, busy| {
                        d.child(Spinner::new().small()).child(quiet(busy.into()))
                    })
                    .child(
                        Button::new("import-cancel")
                            .ghost()
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(match self.preview.is_some() {
                        true => Button::new("import-go")
                            .primary()
                            .label(format!("Import {}", count(coming, "note")))
                            .disabled(coming == 0 || busy.is_some())
                            .on_click(cx.listener(|this, _, window, cx| this.go(window, cx))),
                        false => Button::new("import-look")
                            .primary()
                            .label("See what comes in")
                            .disabled(!named || format.is_none() || busy.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.read(cx))),
                    }),
            )
    }
}

/// Open the window on the open vault.
pub fn open(lore: Entity<Lore>, window: &mut Window, cx: &mut App) {
    if lore.read(cx).vault.is_none() {
        return;
    }
    let view = cx.new(|cx| Import::new(lore, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        let view = view.clone();
        dialog
            .title("Import from another program")
            .w(px(680.))
            // A click beside it would lose the choices.
            .overlay_closable(false)
            .on_ok(|_, _, _| false)
            .content(move |content, _, _| content.child(view.clone()))
    });
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
