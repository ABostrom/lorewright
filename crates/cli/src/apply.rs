//! `lorewright apply`: many changes from a file, as one.

use std::collections::BTreeMap;
use std::process::ExitCode;

use serde_json::Value as Json;

use crate::change::{change, targets};
use crate::{Ctx, Res};

#[derive(Default)]
pub struct Step {
    pub op: String,
    pub fields: BTreeMap<String, Json>,
}

impl Step {
    fn s(&self, k: &str) -> Res<String> {
        match self.fields.get(k) {
            Some(Json::String(s)) => Ok(s.clone()),
            Some(v) => Ok(v.to_string()),
            None => Err(format!("{}: missing \"{k}\"", self.op)),
        }
    }
    fn opt(&self, k: &str) -> Option<String> {
        self.s(k).ok()
    }
    fn list(&self, k: &str) -> Vec<String> {
        match self.fields.get(k) {
            Some(Json::Array(a)) => a
                .iter()
                .map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))
                .collect(),
            Some(Json::String(s)) => vec![s.clone()],
            Some(Json::Null) | None => vec![],
            Some(v) => vec![v.to_string()],
        }
    }
}

pub fn cmd_apply(cx: &Ctx, file: &str) -> Res<ExitCode> {
    let text = match file {
        "-" => cx.given.0.clone(),
        _ => std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?,
    };
    let mut steps = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let v: Json = serde_json::from_str(line).map_err(|e| format!("line {}: {e}", i + 1))?;
        let Json::Object(map) = v else {
            return Err(format!("line {}: want an object", i + 1));
        };
        let mut step = Step::default();
        for (k, v) in map {
            if k == "op" {
                step.op = v.as_str().unwrap_or_default().to_string();
            } else {
                step.fields.insert(k, v);
            }
        }
        steps.push((i + 1, step));
    }
    change(cx, &format!("apply {} step(s)", steps.len()), |ops| {
        for (line, st) in &steps {
            let at = |e: String| format!("line {line} ({}): {e}", st.op);
            let names = targets(ops, st.opt("note").as_deref(), st.opt("where").as_deref());
            match st.op.as_str() {
                "set" => {
                    let f = st.s("field").map_err(at)?;
                    for n in names.map_err(at)? {
                        ops.set(&n, &f, st.list("values")).map_err(at)?;
                    }
                }
                "add" | "remove" => {
                    let f = st.s("field").map_err(at)?;
                    for n in names.map_err(at)? {
                        if st.op == "add" {
                            ops.add(&n, &f, &st.list("items")).map_err(at)?;
                        } else {
                            ops.remove(&n, &f, &st.list("items")).map_err(at)?;
                        }
                    }
                }
                "rename" => {
                    let alias = matches!(st.fields.get("alias"), Some(Json::Bool(true)));
                    ops.rename(&st.s("note").map_err(at)?, &st.s("to").map_err(at)?, alias)
                        .map_err(at)?;
                }
                "move" => {
                    let folder = st.s("folder").map_err(at)?;
                    ops.move_all(names.map_err(at)?, &folder).map_err(at)?;
                }
                "new" => {
                    let mut fields = Vec::new();
                    if let Some(Json::Object(m)) = st.fields.get("set") {
                        for (k, v) in m {
                            let vals = match v {
                                Json::Array(a) => a
                                    .iter()
                                    .map(|x| x.as_str().unwrap_or_default().to_string())
                                    .collect(),
                                Json::String(s) if s.is_empty() => vec![],
                                Json::String(s) => vec![s.clone()],
                                other => vec![other.to_string()],
                            };
                            fields.push((k.clone(), vals));
                        }
                    }
                    let note = ops
                        .create(
                            &st.list("traits"),
                            &st.s("name").map_err(at)?,
                            &st.opt("in").unwrap_or_default(),
                            &fields,
                        )
                        .map_err(at)?;
                    if !matches!(st.fields.get("all_fields"), Some(Json::Bool(true))) {
                        let given: Vec<&str> = fields.iter().map(|(field, _)| field.as_str()).collect();
                        ops.drop_unset(&note, &given).map_err(at)?;
                    }
                }
                "write" => {
                    let mode = if matches!(st.fields.get("append"), Some(Json::Bool(true))) {
                        lorewright_core::ops::Write::Append
                    } else {
                        lorewright_core::ops::Write::Replace
                    };
                    let section = st.opt("section");
                    if section.is_none()
                        && mode == lorewright_core::ops::Write::Replace
                        && !matches!(st.fields.get("whole"), Some(Json::Bool(true)))
                    {
                        return Err(at("say \"section\", \"append\": true or \"whole\": true".into()));
                    }
                    for n in names.map_err(at)? {
                        ops.write_text(&n, section.as_deref(), &st.s("text").map_err(at)?, mode)
                            .map_err(at)?;
                    }
                }
                "retype" => {
                    for n in names.map_err(at)? {
                        ops.retype(&n, &st.list("add"), &st.list("drop")).map_err(at)?;
                    }
                }
                other => {
                    return Err(at(format!(
                        "unknown op '{other}' (set, add, remove, rename, move, new, retype, write)"
                    )));
                }
            }
        }
        Ok(())
    })
}
