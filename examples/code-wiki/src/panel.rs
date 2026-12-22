//! The Code wiki panel: pages whose code has changed since they were checked, and source files no page
//! covers. Reading the repository is a job, begun when the panel opens and when notes change.

use lorewright_plugin_kit::panel::{
    Answer, Cx, Dock, Event, Node, Panel, PanelSpec, Saved, Value, button, card, column, icon_button, item,
    list, note, nothing, row, scroll, space, tab, tabs, text,
};
use lorewright_plugin_kit::plugin::{Job, JobCx};
use serde::{Deserialize, Serialize};

use crate::wiki::{self, Behind, Code};
use crate::{count, folders, short};

pub fn spec() -> PanelSpec {
    PanelSpec::new("code-wiki.pages", "Code wiki", Dock::Right, &|_, saved| {
        Box::new(CodePanel {
            tab: if saved.own.is_empty() {
                "behind".into()
            } else {
                saved.own
            },
            read: None,
            reading: false,
            again: false,
            said: String::new(),
        })
    })
    .tip("Pages behind their code, and code no page covers")
    .icon("book-open")
}

pub fn job() -> Job {
    Job::new("look", "Reading the code repository", &look)
}

/// How the wiki stands against its code.
#[derive(Serialize, Deserialize)]
struct Standing {
    /// The commit checked out.
    commit: String,
    behind: Vec<Behind>,
    uncovered: Vec<String>,
}

fn look(cx: &JobCx, _: &str) -> Result<Answer, String> {
    let code = Code::of(cx.seat())?;
    let pages = wiki::pages(cx.vault);
    let mut uncovered = Vec::new();
    for folder in folders() {
        uncovered.extend(code.uncovered(&pages, &folder)?);
    }
    uncovered.sort();
    uncovered.dedup();
    let standing = Standing {
        behind: code.behind(&pages)?,
        uncovered,
        commit: code.repository.commit,
    };
    let json = serde_json::to_string(&standing).map_err(|e| e.to_string())?;
    Ok(Answer::new("").json(json))
}

struct CodePanel {
    tab: String,
    /// None until the repository has been read once.
    read: Option<Result<Standing, String>>,
    /// It is being read, and must be once more after.
    reading: bool,
    again: bool,
    /// Why a page couldn't be stamped.
    said: String,
}

impl CodePanel {
    fn look(&mut self, cx: &mut Cx) {
        if self.reading {
            self.again = true;
        } else {
            self.reading = true;
            cx.start_quietly("look", "look", &());
        }
    }

    fn clicked(&mut self, key: &str, cx: &mut Cx) {
        match (key.split_once(':').unwrap_or((key, "")), &self.read) {
            (("look", _), _) => self.look(cx),
            (("checked", note), Some(Ok(now))) => {
                let Some(b) = now.behind.iter().find(|b| b.page.note == note) else {
                    return;
                };
                let label = format!("code wiki: {} checked", b.page.name);
                let stamp = short(&now.commit);
                let changed = cx.change("checked", &label, |ops| ops.set(note, "verified_at", &[stamp]));
                self.said = changed.err().unwrap_or_default();
            }
            _ => cx.same(),
        }
    }

    fn page(&self, b: &Behind) -> Node {
        let small = |t: &str| text(t).style("small").muted();
        let about = format!(
            "{} changed since {}",
            count(b.changed.len(), "file"),
            short(&b.page.verified_at)
        );
        let open = note(&b.page.note).prop("text", b.page.name.as_str());
        let checked = button(format!("checked:{}", b.page.note), "Mark as checked")
            .small()
            .tip("The page is right for the code as it is now: write today's commit in verified_at. Undo takes it back.");
        card([
            row([open, space().grow(), checked]),
            small(&about),
            column(b.changed.iter().take(MOST).map(|f| small(f))).gap(0.),
        ])
        .pad(8.)
        .gap(4.)
        .when(b.changed.len() > MOST, |c| {
            c.child(small(&format!("and {} more", b.changed.len() - MOST)))
        })
    }
}

/// How many changed files a page lists.
const MOST: usize = 20;

impl Panel for CodePanel {
    fn view(&mut self, _: &Cx) -> Node {
        let now = match &self.read {
            None => return nothing("Reading the code repository…"),
            Some(Err(why)) => {
                return column([
                    nothing(why).grow(),
                    row([button("look", "Look again").small()]).pad(8.),
                ])
                .grow();
            }
            Some(Ok(now)) => now,
        };
        let behind = if now.behind.is_empty() {
            nothing("Every page is up to date with its code.")
        } else {
            scroll("pages", now.behind.iter().map(|b| self.page(b)))
                .grow()
                .pad(8.)
                .gap(8.)
        };
        let uncovered = if now.uncovered.is_empty() {
            nothing("Every source file is covered by a page.")
        } else {
            list("files", now.uncovered.len(), 24.).grow()
        };
        let named = |what: &str, n: usize| format!("{what} ({n})");
        let all = tabs(
            "tab",
            &self.tab,
            [
                tab("behind", named("Behind", now.behind.len()), [behind]),
                tab(
                    "uncovered",
                    named("Not covered", now.uncovered.len()),
                    [uncovered],
                ),
            ],
        );
        let foot = row([
            text(format!("Code at {}", short(&now.commit)))
                .style("small")
                .muted(),
            space().grow(),
            icon_button("look", "refresh-cw", "Look at the code again").disabled(self.reading),
        ]);
        let said = (!self.said.is_empty()).then(|| text(&self.said).style("small").pad(8.));
        column([all.grow()].into_iter().chain(said).chain([foot.pad(8.)])).grow()
    }

    fn rows(&mut self, _: &str, range: std::ops::Range<usize>, _: &Cx) -> Vec<Node> {
        let Some(Ok(now)) = &self.read else {
            return Vec::new();
        };
        let some = now.uncovered.iter().skip(range.start).take(range.len());
        some.map(|f| item(format!("file:{f}"), [text(f).prop("lines", 1)]).prop("pad-x", 8))
            .collect()
    }

    fn event(&mut self, event: Event, cx: &mut Cx) {
        match event {
            Event::Started | Event::VaultChanged => self.look(cx),
            Event::Clicked(click) => self.clicked(&click.key, cx),
            Event::Changed {
                key,
                value: Value::Text(to),
                ..
            } if key == "tab" => self.tab = to,
            Event::Done { key, result, .. } if key == "look" => {
                self.reading = false;
                if std::mem::take(&mut self.again) {
                    return self.look(cx);
                }
                let json = result.map(|a| a.json.unwrap_or_default());
                self.read = Some(json.and_then(|j| serde_json::from_str(&j).map_err(|e| e.to_string())));
            }
            Event::Done { key, result, .. } if key == "checked" => {
                self.said = result.err().unwrap_or_default();
            }
            _ => cx.same(),
        }
    }

    fn save(&self) -> Saved {
        Saved::own(&self.tab)
    }
}
