//! Dataview's functions. One missing here is refused when the query is read, by name.

use regex::Regex;

use crate::eval::Env;
use crate::lang::Expr;
use crate::value::{Date, Dur, Link, Value, number};

pub const NAMES: &[&str] = &[
    "all",
    "any",
    "average",
    "ceil",
    "choice",
    "contains",
    "containsword",
    "date",
    "dateformat",
    "default",
    "display",
    "dur",
    "durationformat",
    "econtains",
    "elink",
    "endswith",
    "filter",
    "firstvalue",
    "flat",
    "floor",
    "icontains",
    "join",
    "ldefault",
    "length",
    "link",
    "list",
    "array",
    "lower",
    "map",
    "max",
    "maxby",
    "min",
    "minby",
    "none",
    "nonnull",
    "number",
    "object",
    "padleft",
    "padright",
    "product",
    "reduce",
    "regexmatch",
    "regexreplace",
    "regextest",
    "replace",
    "reverse",
    "round",
    "slice",
    "sort",
    "split",
    "startswith",
    "string",
    "striptime",
    "substring",
    "sum",
    "trunc",
    "truncate",
    "typeof",
    "unique",
    "upper",
];

type Res = Result<Value, String>;

fn regex(pattern: &str) -> Result<Regex, String> {
    Regex::new(pattern).map_err(|_| format!("the pattern “{pattern}” can't be used here"))
}

/// A list's items one by one, or the value itself.
fn each(v: Value, f: &dyn Fn(Value) -> Res) -> Res {
    match v {
        Value::List(l) => Ok(Value::List(
            l.into_iter().map(|x| each(x, f)).collect::<Result<_, _>>()?,
        )),
        Value::Null => Ok(Value::Null),
        v => f(v),
    }
}

fn contains(env: &Env, hay: &Value, needle: &Value, case: bool, inside: bool) -> bool {
    let low = |s: &str| if case { s.to_string() } else { s.to_lowercase() };
    match (hay, needle) {
        (Value::List(l), _) => l.iter().any(|x| contains(env, x, needle, case, inside)),
        (Value::Str(a), Value::Str(b)) if inside => low(a).contains(&low(b)),
        (Value::Str(a), Value::Str(b)) => low(a) == low(b),
        (Value::Object(o), Value::Str(k)) => o.iter().any(|(n, _)| n == k),
        _ => hay.same(needle, env.world),
    }
}

pub fn call(name: &str, args: &[Expr], env: &Env) -> Res {
    // These look at their arguments themselves.
    match (name, args) {
        (
            "filter" | "map" | "any" | "all" | "none" | "minby" | "maxby",
            [list, Expr::Lambda(names, body)],
        ) => {
            let list = env.eval(list)?;
            if matches!(list, Value::Null) {
                return Ok(Value::Null);
            }
            let list = list.items();
            let ask = |v: &Value| env.with(names, std::slice::from_ref(v)).eval(body);
            if name == "map" {
                return Ok(Value::List(list.iter().map(ask).collect::<Result<_, _>>()?));
            }
            let said: Vec<Value> = list.iter().map(ask).collect::<Result<_, _>>()?;
            return Ok(match name {
                "filter" => {
                    let kept = list.into_iter().zip(said).filter(|(_, s)| s.truthy());
                    Value::List(kept.map(|(v, _)| v).collect())
                }
                "any" => Value::Bool(said.iter().any(Value::truthy)),
                "all" => Value::Bool(said.iter().all(Value::truthy)),
                "none" => Value::Bool(!said.iter().any(Value::truthy)),
                _ => {
                    let pairs = list
                        .into_iter()
                        .zip(said)
                        .filter(|(_, s)| !matches!(s, Value::Null));
                    let best = if name == "minby" {
                        pairs.min_by(|a, b| a.1.order(&b.1, env.world))
                    } else {
                        pairs.max_by(|a, b| a.1.order(&b.1, env.world))
                    };
                    best.map_or(Value::Null, |(v, _)| v)
                }
            });
        }
        ("sort", [list, Expr::Lambda(names, body)]) => {
            let mut keyed = Vec::new();
            for v in env.eval(list)?.items() {
                keyed.push((env.with(names, std::slice::from_ref(&v)).eval(body)?, v));
            }
            keyed.sort_by(|a, b| a.0.order(&b.0, env.world));
            return Ok(Value::List(keyed.into_iter().map(|(_, v)| v).collect()));
        }
        ("reduce", [list, Expr::Lambda(names, body)]) => {
            let mut it = env.eval(list)?.items().into_iter();
            let Some(mut so_far) = it.next() else {
                return Ok(Value::Null);
            };
            for v in it {
                so_far = env.with(names, &[so_far, v]).eval(body)?;
            }
            return Ok(so_far);
        }
        ("choice", [test, yes, no]) => {
            return env.eval(if env.eval(test)?.truthy() { yes } else { no });
        }
        _ => {}
    }
    let mut a: Vec<Value> = args.iter().map(|e| env.eval(e)).collect::<Result<_, _>>()?;
    let count = a.len();
    let wrong = || format!("{name}() can't be used with {count} of these");
    let world = env.world;
    let math = |v: Value, f: fn(f64) -> f64| {
        each(v, &|v| match v {
            Value::Num(n) => Ok(Value::Num(f(n))),
            v => Err(format!("{name}() needs a number, not a {}", v.kind())),
        })
    };
    let text = |v: Value, f: &dyn Fn(&str) -> Value| each(v, &|v| Ok(f(&v.words(world))));
    // Several arguments, or one list of them.
    let spread = |mut a: Vec<Value>| match a.as_slice() {
        [Value::List(_)] => a.remove(0).items(),
        _ => a,
    };
    let said = |v: &Value| match v {
        Value::Null => String::new(),
        v => v.words(world),
    };
    let whole = |v: &Value| match v {
        Value::Num(n) => Ok(*n as i64),
        v => Err(format!("{name}() needs a number, not a {}", v.kind())),
    };
    if a.is_empty() && !matches!(name, "list" | "array" | "object" | "min" | "max" | "nonnull") {
        return Err(format!("{name}() needs something in its brackets"));
    }
    Ok(match (name, count) {
        ("list" | "array", 1) if matches!(a[0], Value::List(_)) => a.remove(0),
        ("list" | "array", _) => Value::List(a),
        ("object", _) if count.is_multiple_of(2) => {
            Value::Object(a.chunks(2).map(|p| (p[0].words(world), p[1].clone())).collect())
        }
        ("string" | "display", 1) => Value::Str(said(&a[0])),
        ("typeof", 1) => Value::str(a[0].kind()),
        ("number", 1) => each(a.remove(0), &|v| {
            Ok(match v {
                Value::Num(n) => Value::Num(n),
                Value::Str(s) => {
                    let from = s.find(|c: char| c.is_ascii_digit());
                    let found = from.and_then(|f| {
                        let end = s[f..]
                            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                            .map_or(s.len(), |e| f + e);
                        let n: f64 = s[f..end].trim_end_matches('.').parse().ok()?;
                        Some(if s[..f].ends_with('-') { -n } else { n })
                    });
                    found.map_or(Value::Null, Value::Num)
                }
                _ => Value::Null,
            })
        })?,
        ("date", 1) => each(a.remove(0), &|v| {
            Ok(match v {
                Value::Date(d) => Value::Date(d),
                Value::Link(l) => {
                    let name = l.shown.clone().unwrap_or(match l.note {
                        Some(i) => world.vault.notes[i].stem.clone(),
                        None => l.target.clone(),
                    });
                    Date::read(&name).map_or(Value::Null, Value::Date)
                }
                Value::Str(s) => Date::read(&s).map_or(Value::Null, Value::Date),
                _ => Value::Null,
            })
        })?,
        ("dur", 1) => each(a.remove(0), &|v| {
            Ok(match v {
                Value::Dur(d) => Value::Dur(d),
                Value::Str(s) => Dur::read(&s).map_or(Value::Null, Value::Dur),
                _ => Value::Null,
            })
        })?,
        ("striptime", 1) => each(a.remove(0), &|v| {
            Ok(match v {
                Value::Date(d) => Value::Date(d.day_only()),
                v => v,
            })
        })?,
        ("dateformat", 2) => {
            let pattern = said(&a[1]);
            each(a.remove(0), &|v| match v {
                Value::Date(d) => Ok(Value::Str(d.format(&pattern))),
                v => Err(format!("dateformat() needs a date, not a {}", v.kind())),
            })?
        }
        ("durationformat", 2) => {
            let pattern = said(&a[1]);
            each(a.remove(0), &|v| match v {
                Value::Dur(d) => Ok(Value::Str(length_format(&d, &pattern))),
                v => Err(format!("durationformat() needs a duration, not a {}", v.kind())),
            })?
        }
        ("link" | "elink", 1 | 2) => {
            let shown = a.get(1).map(said);
            each(a.remove(0), &|v| {
                if name == "elink" {
                    let url = v.words(world);
                    let shown = shown.clone().unwrap_or_else(|| url.clone());
                    return Ok(Value::Str(format!("[{shown}]({url})")));
                }
                let mut l = match v {
                    Value::Link(l) => l,
                    v => Link::read(&v.words(world), false, world),
                };
                l.shown = shown.clone().or(l.shown);
                Ok(Value::Link(l))
            })?
        }
        ("round", 1) => math(a.remove(0), f64::round)?,
        ("round", 2) => {
            let places = whole(&a[1])?.clamp(0, 12) as i32;
            each(a.remove(0), &|v| match v {
                Value::Num(n) => {
                    let by = 10f64.powi(places);
                    Ok(Value::Num((n * by).round() / by))
                }
                v => Err(format!("round() needs a number, not a {}", v.kind())),
            })?
        }
        ("trunc", 1) => math(a.remove(0), f64::trunc)?,
        ("floor", 1) => math(a.remove(0), f64::floor)?,
        ("ceil", 1) => math(a.remove(0), f64::ceil)?,
        ("min" | "max", _) => {
            let all = spread(a).into_iter().filter(|v| !matches!(v, Value::Null));
            let best = if name == "min" {
                all.min_by(|x, y| x.order(y, world))
            } else {
                all.max_by(|x, y| x.order(y, world))
            };
            best.unwrap_or(Value::Null)
        }
        ("sum" | "product" | "average", 1) => {
            if matches!(a[0], Value::Null) {
                return Ok(Value::Null);
            }
            let list = a.remove(0).items();
            let n = list.len();
            let op = if name == "product" { "*" } else { "+" };
            let mut it = list.into_iter();
            let Some(mut total) = it.next() else {
                return Ok(Value::Null);
            };
            for v in it {
                total = crate::eval::binary(op, total, v, world)?;
            }
            if name == "average" {
                total = crate::eval::binary("/", total, Value::Num(n as f64), world)?;
            }
            total
        }
        ("contains", 2) => Value::Bool(contains(env, &a[0], &a[1], true, true)),
        ("icontains", 2) => Value::Bool(contains(env, &a[0], &a[1], false, true)),
        ("econtains", 2) => Value::Bool(contains(env, &a[0], &a[1], true, false)),
        ("containsword", 2) => {
            let want = said(&a[1]).to_lowercase();
            let has = |s: &str| {
                s.to_lowercase()
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| w == want)
            };
            text(a.remove(0), &|s| Value::Bool(has(s)))?
        }
        ("any", _) => Value::Bool(spread(a).iter().any(Value::truthy)),
        ("all", _) => Value::Bool(spread(a).iter().all(Value::truthy)),
        ("none", _) => Value::Bool(!spread(a).iter().any(Value::truthy)),
        ("nonnull", _) => Value::List(
            spread(a)
                .into_iter()
                .filter(|v| !matches!(v, Value::Null))
                .collect(),
        ),
        ("firstvalue", 1) => {
            let first = a
                .remove(0)
                .items()
                .into_iter()
                .find(|v| !matches!(v, Value::Null));
            first.unwrap_or(Value::Null)
        }
        ("sort", 1) => {
            let mut l = a.remove(0).items();
            l.sort_by(|x, y| x.order(y, world));
            Value::List(l)
        }
        ("reverse", 1) => match a.remove(0) {
            Value::Str(s) => Value::Str(s.chars().rev().collect()),
            v => {
                let mut l = v.items();
                l.reverse();
                Value::List(l)
            }
        },
        ("unique", 1) => {
            let mut out: Vec<Value> = Vec::new();
            for v in a.remove(0).items() {
                if !out.iter().any(|o| o.same(&v, world)) {
                    out.push(v);
                }
            }
            Value::List(out)
        }
        ("length", 1) => Value::Num(match &a[0] {
            Value::Null => 0,
            Value::List(l) => l.len(),
            Value::Str(s) => s.chars().count(),
            Value::Object(o) => o.len(),
            v => return Err(format!("length() can't measure a {}", v.kind())),
        } as f64),
        ("join", 1 | 2) => {
            let by = a.get(1).map_or(", ".into(), said);
            Value::Str(a.remove(0).items().iter().map(said).collect::<Vec<_>>().join(&by))
        }
        ("flat", 1 | 2) => {
            fn flat(l: Vec<Value>, deep: i64, out: &mut Vec<Value>) {
                for v in l {
                    match v {
                        Value::List(l) if deep > 0 => flat(l, deep - 1, out),
                        v => out.push(v),
                    }
                }
            }
            let deep = a.get(1).map_or(Ok(1), whole)?;
            let mut out = Vec::new();
            flat(a.remove(0).items(), deep, &mut out);
            Value::List(out)
        }
        ("slice", 1..=3) => {
            let l = a[0].clone().items();
            let (from, to) = span(
                l.len(),
                a.get(1).map(whole).transpose()?,
                a.get(2).map(whole).transpose()?,
            );
            Value::List(l[from..to].to_vec())
        }
        ("substring", 2 | 3) => {
            let (from, to) = (whole(&a[1])?.max(0), a.get(2).map(whole).transpose()?);
            text(a.remove(0), &|s| {
                let c: Vec<char> = s.chars().collect();
                let (from, to) = span(c.len(), Some(from), to.map(|t| t.max(0)));
                Value::Str(c[from..to].iter().collect())
            })?
        }
        ("regextest" | "regexmatch", 2) => {
            let p = said(&a[0]);
            let p = regex(&if name == "regexmatch" {
                format!("^(?:{p})$")
            } else {
                p
            })?;
            match a.remove(1) {
                Value::Null => Value::Bool(false),
                v => text(v, &|s| Value::Bool(p.is_match(s)))?,
            }
        }
        ("regexreplace", 3) => {
            let (p, with) = (regex(&said(&a[1]))?, said(&a[2]));
            text(a.remove(0), &|s| {
                Value::Str(p.replace_all(s, with.as_str()).into_owned())
            })?
        }
        ("replace", 3) => {
            let (what, with) = (said(&a[1]), said(&a[2]));
            text(a.remove(0), &|s| Value::Str(s.replace(&what, &with)))?
        }
        ("lower", 1) => text(a.remove(0), &|s| Value::Str(s.to_lowercase()))?,
        ("upper", 1) => text(a.remove(0), &|s| Value::Str(s.to_uppercase()))?,
        ("split", 2 | 3) => {
            let by = regex(&said(&a[1]))?;
            let most = a
                .get(2)
                .map(whole)
                .transpose()?
                .map_or(usize::MAX, |n| n.max(0) as usize);
            text(a.remove(0), &|s| {
                Value::List(by.split(s).take(most).map(Value::str).collect())
            })?
        }
        ("startswith" | "endswith", 2) => {
            let want = said(&a[1]);
            text(a.remove(0), &|s| {
                Value::Bool(if name == "startswith" {
                    s.starts_with(&want)
                } else {
                    s.ends_with(&want)
                })
            })?
        }
        ("padleft" | "padright", 2 | 3) => {
            let (to, with) = (
                whole(&a[1])?.clamp(0, 1000) as usize,
                a.get(2).map_or(" ".into(), said),
            );
            text(a.remove(0), &|s| {
                let pad = with.repeat(to.saturating_sub(s.chars().count()));
                Value::Str(if name == "padleft" {
                    pad + s
                } else {
                    format!("{s}{pad}")
                })
            })?
        }
        ("truncate", 2 | 3) => {
            let (to, end) = (whole(&a[1])?.max(0) as usize, a.get(2).map_or("...".into(), said));
            text(a.remove(0), &|s| {
                if s.chars().count() <= to {
                    return Value::str(s);
                }
                let keep = to.saturating_sub(end.chars().count());
                Value::Str(s.chars().take(keep).collect::<String>() + &end)
            })?
        }
        ("default", 2) => {
            let other = a.remove(1);
            let or = |v| {
                if matches!(v, Value::Null) {
                    other.clone()
                } else {
                    v
                }
            };
            match a.remove(0) {
                Value::List(l) => Value::List(l.into_iter().map(or).collect()),
                v => or(v),
            }
        }
        ("ldefault", 2) => match a.remove(0) {
            Value::Null => a.remove(0),
            v => v,
        },
        _ => return Err(wrong()),
    })
}

/// Where a slice starts and ends; a number below zero counts from the end.
fn span(len: usize, from: Option<i64>, to: Option<i64>) -> (usize, usize) {
    let at = |n: i64| {
        let n = if n < 0 { n + len as i64 } else { n };
        n.clamp(0, len as i64) as usize
    };
    let from = from.map_or(0, at);
    (from, to.map_or(len, at).max(from))
}

/// `d 'days' h 'hours'`: each unit takes what the bigger ones named leave.
fn length_format(d: &Dur, pattern: &str) -> String {
    let c: Vec<char> = pattern.chars().collect();
    // The letters outside quotes.
    let mut quoted = false;
    let named: Vec<char> = c
        .iter()
        .filter(|&&x| {
            quoted ^= x == '\'';
            !quoted && x != '\''
        })
        .copied()
        .collect();
    let mut left = d.total();
    let mut counts = Vec::new();
    for (unit, secs) in [
        ('y', 31_536_000.0),
        ('M', 2_592_000.0),
        ('w', 604_800.0),
        ('d', 86_400.0),
        ('h', 3600.0),
        ('m', 60.0),
        ('s', 1.0),
    ] {
        if named.contains(&unit) {
            let n = (left / secs).trunc();
            left -= n * secs;
            counts.push((unit, n));
        }
    }
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\'' {
            let end = (i + 1..c.len()).find(|&k| c[k] == '\'').unwrap_or(c.len());
            out.extend(&c[i + 1..end]);
            i = end + 1;
            continue;
        }
        let run = c[i..].iter().take_while(|x| **x == c[i]).count();
        match counts.iter().find(|(u, _)| *u == c[i]) {
            Some((_, n)) => out.push_str(&format!("{:0>run$}", number(*n))),
            None => out.extend(&c[i..i + run]),
        }
        i += run;
    }
    out
}
