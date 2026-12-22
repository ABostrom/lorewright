//! The `legendkeeper` importer: the `.lk` file LegendKeeper's project settings export. It is JSON
//! (packed with gzip): pages in a tree, each with tabs of rich text, maps, boards or timelines, and
//! the properties beside them. LegendKeeper doesn't document it; what is read here is what other
//! open tools that read real exports agree on, and anything unknown keeps its words.

use std::collections::HashMap;
use std::io::Read;

use lorewright_plugin::{ImportCx, Imported};
use serde_json::Value;

use crate::common::{
    Names, add_field, behind_the_screen, callout, deeper, escape, escape_starts, folder, is_list, key, known,
    mark, table, tag, traits, wikilink,
};

pub fn import_legendkeeper(cx: &ImportCx) -> Result<Vec<Imported>, String> {
    known(cx.options, &["trait"])?;
    let shown = cx.source.display();
    if cx.source.is_dir() {
        return Err(format!(
            "{shown} is a folder: give the .lk file LegendKeeper made"
        ));
    }
    let bytes = std::fs::read(cx.source).map_err(|e| format!("{shown}: {e}"))?;
    let world = unpack(&bytes).map_err(|why| {
        format!("{shown}: {why} (in LegendKeeper: Project Settings, Export, Download .lk file)")
    })?;
    Ok(read_world(cx, &world))
}

/// The JSON in a `.lk` file, or in one already unpacked.
fn unpack(bytes: &[u8]) -> Result<Value, String> {
    let mut plain = Vec::new();
    let json = if bytes.starts_with(&[0x1f, 0x8b]) {
        flate2::read::MultiGzDecoder::new(bytes)
            .read_to_end(&mut plain)
            .map_err(|e| format!("it can't be unpacked: {e}"))?;
        &plain
    } else {
        bytes
    };
    let world: Value =
        serde_json::from_slice(json).map_err(|_| "it isn't a LegendKeeper .lk export".to_string())?;
    if !world["resources"].is_array() {
        return Err("it isn't a LegendKeeper .lk export".into());
    }
    Ok(world)
}

fn text<'v>(v: &'v Value, field: &str) -> &'v str {
    v[field].as_str().unwrap_or_default()
}

fn items<'v>(v: &'v Value, field: &str) -> &'v [Value] {
    v[field].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn is(v: &Value, field: &str) -> bool {
    v[field].as_bool().unwrap_or(false)
}

/// In the order LegendKeeper shows them: `pos` sorts as plain text.
fn ordered(all: &[Value]) -> Vec<&Value> {
    let mut all: Vec<&Value> = all.iter().collect();
    all.sort_by_key(|v| text(v, "pos"));
    all
}

fn read_world(cx: &ImportCx, world: &Value) -> Vec<Imported> {
    let pages = items(world, "resources");
    let by_id: HashMap<&str, &Value> = pages.iter().map(|p| (text(p, "id"), p)).collect();
    // The pages above each, outermost first. LegendKeeper's one page above all is the project.
    let above = |page: &Value| -> Vec<&Value> {
        let mut up = Vec::new();
        let mut at = by_id.get(text(page, "parentId"));
        while let Some(p) = at {
            if up.len() > pages.len() {
                break;
            }
            up.push(*p);
            at = by_id.get(text(p, "parentId"));
        }
        up.reverse();
        up
    };
    let tops: Vec<&Value> = (pages.iter())
        .filter(|p| !by_id.contains_key(text(p, "parentId")))
        .collect();
    let project = match tops.as_slice() {
        [one] => Some(text(one, "id")),
        _ => None,
    };
    let is_project = |p: &Value| project == Some(text(p, "id"));

    // Pages near the top get the plain names; a second of the same name is told apart.
    let mut order: Vec<(Vec<&Value>, &Value)> = pages.iter().map(|p| (above(p), p)).collect();
    order.sort_by_key(|(up, p)| (up.len(), text(p, "pos")));
    let mut names = Names::default();
    let mut links = Links::default();
    for (up, page) in &order {
        if is_project(page) && nothing_written(page) {
            continue;
        }
        let under = up.last().filter(|p| !is_project(p)).map(|p| text(p, "name"));
        let name = names.take(text(page, "name"), under);
        links.0.insert(text(page, "id"), name);
    }

    let mut out = Vec::new();
    for (up, page) in &order {
        let Some(name) = links.0.get(text(page, "id")) else {
            continue;
        };
        let hidden = is(page, "isHidden") || up.iter().any(|p| is(p, "isHidden"));
        let up: Vec<String> = up
            .iter()
            .filter(|p| !is_project(p))
            .map(|p| text(p, "name").to_string())
            .collect();
        let mut note = Imported::new(name.clone());
        note.traits = traits(cx, &up);
        note.folder = folder(&up);
        if hidden {
            note.fields.push(("publish".into(), vec!["false".into()]));
        }
        for list in ["aliases", "tags"] {
            let values = items(page, list).iter().filter_map(Value::as_str);
            let values = values.map(|v| if list == "tags" { tag(v) } else { v.to_string() });
            add_field(&mut note.fields, list.into(), values.collect());
        }
        note.body = body(cx, page, &links, &mut note);
        out.push(note);
    }
    out
}

/// Whether the project's own page is still the welcome LegendKeeper starts it with, or empty.
fn nothing_written(page: &Value) -> bool {
    let words: String = items(page, "documents")
        .iter()
        .map(|d| links_free(&d["content"]))
        .collect();
    words.trim().is_empty() || words.contains("Welcome to LegendKeeper")
}

fn links_free(content: &Value) -> String {
    Links::default().blocks(items(content, "content"))
}

/// A page's text: its pictures, tabs and what its properties hold that no field can.
fn body(cx: &ImportCx, page: &Value, links: &Links, note: &mut Imported) -> String {
    let mut parts: Vec<String> = Vec::new();
    let banner = &page["banner"];
    if is(banner, "enabled") && !text(banner, "url").is_empty() {
        parts.push(format!("![]({})", text(banner, "url")));
    }
    let mut after = Vec::new();
    let mut secret = Vec::new();
    for p in ordered(items(page, "properties")) {
        let (title, data) = (text(p, "title").trim(), &p["data"]);
        let url = text(data, "url");
        let hidden = is(p, "isHidden");
        match text(p, "type") {
            "IMAGE" if !url.is_empty() => {
                let to = if hidden { &mut secret } else { &mut parts };
                to.push(format!("![]({url})"));
            }
            "RESOURCE_LINK" => {
                let to: Vec<String> = items(data, "items")
                    .iter()
                    .filter_map(|i| links.0.get(text(i, "resourceId")))
                    .map(|n| format!("[[{n}]]"))
                    .collect();
                if hidden && !to.is_empty() {
                    secret.push(format!("**{}:** {}", escape(title), to.join(", ")));
                } else {
                    add_field(&mut note.fields, key(title), to);
                }
            }
            "TEXT_FIELD" => {
                let words = links.blocks(items(&data["fragment"], "content"));
                if words.trim().is_empty() {
                    continue;
                }
                if hidden {
                    secret.push(format!("**{}:** {words}", escape(title)));
                } else if words.contains('\n') || key(title).is_empty() {
                    after.push(format!("# {}\n\n{}", escape(title), deeper(&words, 1)));
                } else {
                    let name = key(title);
                    let values = if is_list(cx, &note.traits, &name) {
                        words.split(", ").map(str::to_string).collect()
                    } else {
                        // Frontmatter isn't Markdown: no marks kept from reading as such.
                        vec![words.replace('\\', "")]
                    };
                    add_field(&mut note.fields, name, values);
                }
            }
            _ if !url.is_empty() => {
                let shown = if title.is_empty() { url } else { title };
                let to = if hidden { &mut secret } else { &mut after };
                to.push(format!("[{}]({url})", escape(shown)));
            }
            _ => {}
        }
    }
    let tabs: Vec<(&str, bool, String)> = ordered(items(page, "documents"))
        .into_iter()
        .map(|d| (text(d, "name").trim(), is(d, "isHidden"), links.tab(d)))
        .filter(|(_, _, words)| !words.trim().is_empty())
        .collect();
    // One tab is the page; several each get a heading.
    let alone = tabs.len() == 1;
    for (name, hidden, words) in tabs {
        if hidden {
            let title = if name.is_empty() {
                String::new()
            } else {
                format!("**{}**\n\n", escape(name))
            };
            secret.push(format!("{title}{words}"));
        } else if alone || name.is_empty() {
            parts.push(words);
        } else {
            parts.push(format!("# {}\n\n{}", escape(name), deeper(&words, 1)));
        }
    }
    parts.extend(after);
    parts.extend(secret.iter().map(|s| behind_the_screen(s)));
    parts.join("\n\n")
}

/// What each page is called, by LegendKeeper's id for it.
#[derive(Default)]
struct Links<'v>(HashMap<&'v str, String>);

impl Links<'_> {
    /// The page an address inside LegendKeeper leads to.
    fn page(&self, address: &str) -> Option<&String> {
        if address.contains("://") && !address.contains("legendkeeper.com/") {
            return None;
        }
        address
            .split(|c: char| !c.is_ascii_alphanumeric())
            .rev()
            .find_map(|part| self.0.get(part))
    }

    /// One tab as Markdown. What a note can't hold is named in a comment, which no reader sees.
    fn tab(&self, d: &Value) -> String {
        let content = &d["content"];
        let name = text(d, "name").replace("%%", "");
        match text(d, "type") {
            "map" => {
                let pins = items(content, "pins").iter().filter_map(|p| self.pin(p));
                let pins: Vec<String> = pins.collect();
                let left = format!(
                    "%% LegendKeeper's map \"{name}\" was not brought in: only its names are here. %%"
                );
                format!("{left}\n\n{}", pins.join("\n")).trim_end().to_string()
            }
            "time" | "timeline" => {
                let mut events: Vec<&Value> = items(content, "events").iter().collect();
                events.sort_by_key(|e| e["start"].as_i64().unwrap_or(0));
                let events: Vec<String> = events.into_iter().filter_map(|e| self.event(e)).collect();
                let left = format!(
                    "%% LegendKeeper's timeline \"{name}\": its events are here in order, without their dates. %%"
                );
                format!("{left}\n\n{}", events.join("\n")).trim_end().to_string()
            }
            "board" => format!("%% LegendKeeper's board \"{name}\" was not brought in. %%"),
            _ => self.blocks(items(content, "content")),
        }
    }

    fn pin(&self, pin: &Value) -> Option<String> {
        let name = text(pin, "name").trim();
        let page = Some(text(pin, "uri"))
            .filter(|u| !u.is_empty())
            .and_then(|u| self.page(u));
        match page {
            Some(p) => Some(format!("- {}", wikilink(p, name))),
            None if name.is_empty() => None,
            None => Some(format!("- {}", escape(name))),
        }
    }

    fn event(&self, e: &Value) -> Option<String> {
        let name = text(e, "name").trim();
        let detail = match &e["detail"] {
            Value::String(s) => escape(s),
            rich => self.blocks(items(rich, "content")),
        };
        let detail = detail.trim().replace('\n', "\n    ");
        match (name.is_empty(), detail.is_empty()) {
            (true, true) => None,
            (true, false) => Some(format!("- {detail}")),
            (false, true) => Some(format!("- {}", escape(name))),
            (false, false) => Some(format!("- **{}**: {detail}", escape(name))),
        }
    }

    fn blocks(&self, nodes: &[Value]) -> String {
        let mut out: Vec<String> = Vec::new();
        let mut at = 0;
        while at < nodes.len() {
            // Words with no paragraph around them are one.
            let words = nodes[at..].iter().take_while(|n| is_inline(n)).count();
            if words > 0 {
                out.push(escape_starts(self.inline(&nodes[at..at + words]).trim()));
                at += words;
            } else {
                out.push(self.block(&nodes[at]));
                at += 1;
            }
        }
        out.retain(|b| !b.trim().is_empty());
        out.join("\n\n")
    }

    fn block(&self, n: &Value) -> String {
        let inside = items(n, "content");
        let attrs = &n["attrs"];
        match text(n, "type") {
            "paragraph" => escape_starts(self.inline(inside).trim()),
            "heading" => {
                let words = self.inline(inside).replace('\n', " ");
                let level = attrs["level"].as_u64().unwrap_or(1).clamp(1, 6) as usize;
                match words.trim() {
                    "" => String::new(),
                    words => format!("{} {words}", "#".repeat(level)),
                }
            }
            "rule" => "---".into(),
            "bulletList" => self.list(inside, |_| "- ".into()),
            "orderedList" => {
                let first = attrs["order"].as_u64().unwrap_or(1) as usize;
                self.list(inside, |i| format!("{}. ", first + i))
            }
            "taskList" => self.list(inside, |i| {
                let done = text(&inside[i]["attrs"], "state") == "DONE";
                if done { "- [x] ".into() } else { "- [ ] ".into() }
            }),
            "blockquote" => self
                .blocks(inside)
                .lines()
                .map(|l| format!("> {l}").trim_end().to_string())
                .collect::<Vec<_>>()
                .join("\n"),
            "codeBlock" => {
                let code: String = inside.iter().map(|t| text(t, "text")).collect();
                format!("```{}\n{code}\n```", text(attrs, "language"))
            }
            "panel" => {
                let kind = match text(attrs, "panelType") {
                    "" => "info",
                    "error" => "danger",
                    other => other,
                };
                callout(&key(kind), "", false, &self.blocks(inside))
            }
            "expand" | "nestedExpand" => {
                let title = escape(text(attrs, "title").trim());
                let title = if title.is_empty() { "More".into() } else { title };
                callout("note", &title, true, &self.blocks(inside))
            }
            // LegendKeeper's Secret block.
            "bodiedExtension" if text(attrs, "extensionKey").contains("secret") => {
                match self.blocks(inside) {
                    words if words.trim().is_empty() => String::new(),
                    words => behind_the_screen(&words),
                }
            }
            "extension" => {
                let given = &attrs["parameters"];
                let url = [text(given, "embedUrl"), text(given, "url")]
                    .into_iter()
                    .find(|u| !u.is_empty());
                url.map(|u| format!("<{u}>")).unwrap_or_default()
            }
            "media" => match text(attrs, "url") {
                "" => String::new(),
                url => {
                    let alt = text(attrs, "alt").replace(['[', ']'], "");
                    format!("![{alt}]({url})")
                }
            },
            "table" => {
                let rows: Vec<Vec<String>> = inside.iter().map(|r| self.row(r)).collect();
                table(&rows)
            }
            // Columns, and whatever else holds blocks: what is in it, in order.
            _ => self.blocks(inside),
        }
    }

    fn row(&self, row: &Value) -> Vec<String> {
        let mut out = Vec::new();
        for cell in items(row, "content") {
            out.push(self.blocks(items(cell, "content")).replace("\n\n", "\n"));
            let wide = cell["attrs"]["colspan"].as_u64().unwrap_or(1).clamp(1, 64);
            out.extend(vec![String::new(); wide as usize - 1]);
        }
        out
    }

    fn list(&self, rows: &[Value], marker: impl Fn(usize) -> String) -> String {
        let mut out = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let inside = items(row, "content");
            // A list of tasks may hold another beside its items.
            if text(row, "type").ends_with("List") {
                out.push(format!("    {}", self.block(row).replace('\n', "\n    ")));
                continue;
            }
            let words = self.blocks(inside);
            // A list inside an item stays close to it.
            let words = words.replace("\n\n- ", "\n- ").replace("\n\n1. ", "\n1. ");
            let words = words.replace('\n', "\n    ").replace("\n    \n", "\n\n");
            out.push(format!("{}{words}", marker(i)));
        }
        out.join("\n")
    }

    fn inline(&self, nodes: &[Value]) -> String {
        let mut out = String::new();
        for n in nodes {
            let attrs = &n["attrs"];
            match text(n, "type") {
                "text" => out.push_str(&self.words(n)),
                "hardBreak" => out.push('\n'),
                "mention" => {
                    let shown = text(attrs, "text");
                    match self.0.get(text(attrs, "id")) {
                        Some(page) => out.push_str(&wikilink(page, shown.trim_start_matches('@'))),
                        None => out.push_str(&escape(shown)),
                    }
                }
                // A decorative icon.
                "inlineExtension" => {}
                _ if n["content"].is_array() => out.push_str(&self.inline(items(n, "content"))),
                _ => out.push_str(&escape(text(attrs, "text"))),
            }
        }
        out
    }

    fn words(&self, n: &Value) -> String {
        let raw = text(n, "text");
        let marks: Vec<&str> = items(n, "marks").iter().map(|m| text(m, "type")).collect();
        let has = |names: &[&str]| marks.iter().any(|m| names.contains(m));
        let mut out = if has(&["code"]) {
            mark(raw, "`", "`")
        } else {
            escape(raw)
        };
        for (names, sign) in [
            (&["strike", "strikethrough"][..], "~~"),
            (&["em", "italic"], "*"),
            (&["strong", "bold"], "**"),
        ] {
            if has(names) {
                out = mark(&out, sign, sign);
            }
        }
        let link = items(n, "marks").iter().find(|m| text(m, "type") == "link");
        let Some(href) = link.map(|l| text(&l["attrs"], "href")).filter(|h| !h.is_empty()) else {
            return out;
        };
        match self.page(href) {
            Some(page) => wikilink(page, raw),
            None if raw == href => mark(raw, "<", ">"),
            None => {
                let to = href.replace(' ', "%20").replace('(', "%28").replace(')', "%29");
                mark(&out, "[", &format!("]({to})"))
            }
        }
    }
}

fn is_inline(n: &Value) -> bool {
    matches!(
        text(n, "type"),
        "text" | "hardBreak" | "mention" | "inlineExtension" | "emoji" | "date" | "status"
    )
}
