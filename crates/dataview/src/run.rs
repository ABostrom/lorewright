//! Running a query, and writing what it found as Markdown.

use std::collections::HashSet;
use std::rc::Rc;

use crate::eval::Env;
use crate::lang::{Expr, Named, Query, Shape, Source, Step};
use crate::pages::{Task, World};
use crate::value::{Link, Row, Value};

/// The most results one block shows. The preview lays a note out whole, so a query over a vast
/// vault with no `LIMIT` would hold it up.
pub const MOST: usize = 1000;
/// What a query that finds nothing is answered with.
pub const NOTHING: &str = "*No results for this query.*";

type Res<T> = Result<T, String>;

impl World<'_> {
    fn in_source(&self, s: &Source, i: usize) -> bool {
        let rel = self.vault.notes[i].rel.to_lowercase();
        match s {
            Source::Tag(want) => {
                let want = want.trim_end_matches('/').to_lowercase();
                self.tags(i).iter().any(|t| {
                    let t = t.to_lowercase();
                    t == want || t.strip_prefix(&want).is_some_and(|r| r.starts_with('/'))
                })
            }
            Source::Path(p) => {
                let p = p.trim_matches('/').to_lowercase();
                // Another app may have the folder above open, and then says `docs/People`.
                let top = self
                    .vault
                    .docs
                    .file_name()
                    .filter(|_| self.vault.docs != self.vault.root);
                let top = top
                    .map(|t| t.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let inner = match p.strip_prefix(&top) {
                    Some(r) if !top.is_empty() && (r.is_empty() || r.starts_with('/')) => r.trim_matches('/'),
                    _ => p.as_str(),
                };
                [p.as_str(), inner].iter().any(|p| {
                    p.is_empty()
                        || rel == *p
                        || rel.strip_suffix(".md") == Some(p)
                        || rel.strip_prefix(p).is_some_and(|r| r.starts_with('/'))
                })
            }
            Source::To(l) => Link::read(l, false, self)
                .note
                .is_some_and(|to| self.inlinks(to).contains(&i)),
            Source::From(l) => Link::read(l, false, self)
                .note
                .is_some_and(|from| from != i && self.inlinks(i).contains(&from)),
            Source::Not(s) => !self.in_source(s, i),
            Source::And(a, b) => self.in_source(a, i) && self.in_source(b, i),
            Source::Or(a, b) => self.in_source(a, i) || self.in_source(b, i),
        }
    }
}

/// An expression for every row. One row it fails for counts as nothing; failing for all of them is
/// the query's own fault, and is said.
fn for_all(world: &World, rows: &[Row], e: &Expr) -> Res<Vec<Value>> {
    let mut failed = None;
    let mut ok = rows.is_empty();
    let out = rows
        .iter()
        .map(|r| match Env::new(world, r).eval(e) {
            Ok(v) => {
                ok = true;
                v
            }
            Err(why) => {
                failed.get_or_insert(why);
                Value::Null
            }
        })
        .collect();
    match failed {
        Some(why) if !ok => Err(why),
        _ => Ok(out),
    }
}

pub fn run(q: &Query, world: &World) -> Res<String> {
    let mut rows: Vec<Row> = Vec::new();
    for &i in world.by_path() {
        if !q.source.as_ref().is_none_or(|s| world.in_source(s, i)) {
            continue;
        }
        let page = Row {
            page: Some(i),
            ..Default::default()
        };
        if matches!(q.shape, Shape::Task) {
            let tasks = world.items(i).into_iter().filter(|t| t.status.is_some());
            rows.extend(tasks.map(|t| Row {
                task: Some(t),
                ..page.clone()
            }));
        } else {
            rows.push(page);
        }
    }
    let mut grouped: Option<String> = None;
    for step in &q.steps {
        match step {
            Step::Where(e) => {
                let keep = for_all(world, &rows, e)?;
                let mut keep = keep.iter().map(Value::truthy);
                rows.retain(|_| keep.next().unwrap_or(false));
            }
            Step::Sort(by) => {
                let mut keys = Vec::new();
                for (e, down) in by {
                    keys.push((for_all(world, &rows, e)?, *down));
                }
                let mut order: Vec<usize> = (0..rows.len()).collect();
                order.sort_by(|&a, &b| {
                    keys.iter()
                        .map(|(k, down)| {
                            let o = k[a].order(&k[b], world);
                            if *down { o.reverse() } else { o }
                        })
                        .find(|o| o.is_ne())
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                rows = order.into_iter().map(|i| rows[i].clone()).collect();
            }
            Step::Group(by) => {
                let keys = for_all(world, &rows, &by.expr)?;
                let mut pairs: Vec<(Value, Row)> = keys.into_iter().zip(rows).collect();
                pairs.sort_by(|a, b| a.0.order(&b.0, world));
                let mut groups: Vec<(Value, Vec<Value>)> = Vec::new();
                for (k, r) in pairs {
                    let r = Value::Row(Rc::new(r));
                    match groups.last_mut().filter(|(g, _)| g.same(&k, world)) {
                        Some((_, list)) => list.push(r),
                        None => groups.push((k, vec![r])),
                    }
                }
                rows = groups
                    .into_iter()
                    .map(|(k, list)| Row {
                        extra: vec![
                            ("key".into(), k.clone()),
                            ("rows".into(), Value::List(list)),
                            (by.name.clone(), k),
                        ],
                        ..Default::default()
                    })
                    .collect();
                grouped = Some(by.name.clone());
            }
            Step::Flatten(by) => {
                let each = for_all(world, &rows, &by.expr)?;
                let mut out = Vec::new();
                for (r, v) in rows.iter().zip(each) {
                    let one = match v {
                        Value::List(l) => l,
                        v => vec![v],
                    };
                    for v in one {
                        let mut r = r.clone();
                        r.extra.retain(|(n, _)| *n != by.name);
                        r.extra.push((by.name.clone(), v));
                        out.push(r);
                    }
                }
                rows = out;
            }
            Step::Limit(e) => match Env::new(world, &Row::default()).eval(e)? {
                Value::Num(n) if n >= 0.0 => rows.truncate(n as usize),
                _ => return Err("LIMIT needs a number".into()),
            },
        }
    }
    if rows.is_empty() {
        return Ok(NOTHING.into());
    }
    let total = rows.len();
    rows.truncate(MOST);
    let mut out = match &q.shape {
        Shape::Table { id, columns } => table(world, &rows, total, *id, columns, grouped.as_deref())?,
        Shape::List { id, value } => list(world, &rows, *id, value.as_ref())?,
        Shape::Task => tasks(world, &rows, grouped.is_some()),
    };
    if total > MOST {
        out.push_str(&format!(
            "\n\n*The first {MOST} of {total} results. Add LIMIT or WHERE to choose which.*"
        ));
    }
    Ok(out)
}

/// What stands for a row: its note, or its group's key.
fn id_of(row: &Row, world: &World) -> String {
    match row.page {
        Some(i) => Link::to(i).text(world),
        None => row.get("key", world).text(world),
    }
}

fn table(
    world: &World,
    rows: &[Row],
    total: usize,
    id: bool,
    columns: &[Named],
    grouped: Option<&str>,
) -> Res<String> {
    let mut names = Vec::new();
    let mut cells: Vec<Vec<String>> = vec![Vec::new(); rows.len()];
    if id {
        names.push(format!("{} ({total})", grouped.unwrap_or("File")));
        for (r, line) in rows.iter().zip(&mut cells) {
            line.push(id_of(r, world));
        }
    }
    for c in columns {
        names.push(c.name.clone());
        for (v, line) in for_all(world, rows, &c.expr)?.iter().zip(&mut cells) {
            line.push(v.text(world));
        }
    }
    // A bar ends a cell, even the one inside a link.
    let row = |cells: &[String]| {
        let cells: Vec<String> = cells
            .iter()
            .map(|c| c.replace("\\|", "|").replace('|', "\\|").replace('\n', " "))
            .collect();
        format!("| {} |", cells.join(" | "))
    };
    let mut out = vec![row(&names), format!("|{}", " --- |".repeat(names.len()))];
    out.extend(cells.iter().map(|c| row(c)));
    Ok(out.join("\n"))
}

fn list(world: &World, rows: &[Row], id: bool, value: Option<&Expr>) -> Res<String> {
    let values = match value {
        Some(e) => for_all(world, rows, e)?,
        None => Vec::new(),
    };
    let mut out = Vec::new();
    for (k, r) in rows.iter().enumerate() {
        let name = id.then(|| id_of(r, world));
        match (name, values.get(k)) {
            (Some(n), None) => out.push(format!("- {n}")),
            (Some(n), Some(Value::List(l))) => {
                out.push(format!("- {n}:"));
                out.extend(l.iter().map(|v| format!("    - {}", v.text(world))));
            }
            (None, Some(Value::List(l))) => {
                out.push(format!(
                    "- {}",
                    l.iter().map(|v| v.text(world)).collect::<Vec<_>>().join(", ")
                ));
            }
            (Some(n), Some(v)) => out.push(format!("- {n}: {}", v.text(world))),
            (None, v) => out.push(format!("- {}", v.map(|v| v.text(world)).unwrap_or_default())),
        }
    }
    Ok(out.join("\n"))
}

fn tasks(world: &World, rows: &[Row], grouped: bool) -> String {
    let mut groups: Vec<(String, Vec<Rc<Task>>)> = Vec::new();
    if grouped {
        for r in rows {
            let of = r.get("rows", world).items();
            let tasks = of.iter().filter_map(|v| match v {
                Value::Row(r) => r.task.clone(),
                _ => None,
            });
            groups.push((id_of(r, world), tasks.collect()));
        }
    } else {
        // Under the note each is from, in the order the notes first come up.
        let mut at: std::collections::HashMap<usize, usize> = Default::default();
        for r in rows {
            let (Some(i), Some(t)) = (r.page, &r.task) else {
                continue;
            };
            let g = *at.entry(i).or_insert_with(|| {
                groups.push((id_of(r, world), Vec::new()));
                groups.len() - 1
            });
            groups[g].1.push(t.clone());
        }
    }
    fn write(t: &Rc<Task>, deep: usize, out: &mut Vec<String>) {
        let mark = match t.status {
            None => String::new(),
            Some(' ') => "[ ] ".into(),
            // Markdown knows only empty and ticked.
            Some(_) => "[x] ".into(),
        };
        out.push(format!("{}- {mark}{}", "    ".repeat(deep), t.text));
        for c in &t.children {
            write(c, deep + 1, out);
        }
    }
    let mut out = Vec::new();
    for (name, list) in &groups {
        // One already shown under the task it belongs to isn't said twice.
        let mut under = HashSet::new();
        for t in list {
            let mut all = Vec::new();
            t.walk(&mut all);
            under.extend(all[1..].iter().map(|c| (c.note, c.line)));
        }
        let mut lines = Vec::new();
        for t in list.iter().filter(|t| !under.contains(&(t.note, t.line))) {
            write(t, 0, &mut lines);
        }
        out.push(format!("**{name}**\n\n{}", lines.join("\n")));
    }
    out.join("\n\n")
}
