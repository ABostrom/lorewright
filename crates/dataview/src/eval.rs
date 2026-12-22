//! Working out an expression for one row.

use std::rc::Rc;

use crate::functions;
use crate::lang::Expr;
use crate::pages::{World, key};
use crate::value::{Date, Dur, Link, Row, Value};

impl Value {
    /// As a list: a list's items, nothing for null, else the one value.
    pub fn items(self) -> Vec<Value> {
        match self {
            Value::List(l) => l,
            Value::Null => Vec::new(),
            v => vec![v],
        }
    }

    pub fn get(&self, name: &str, world: &World) -> Value {
        let number = |n: i64| Value::Num(n as f64);
        match self {
            Value::Object(o) => {
                let k = key(name);
                let found = o.iter().find(|(n, _)| n == name || key(n) == k);
                found.map_or(Value::Null, |(_, v)| v.clone())
            }
            Value::Row(r) => r.get(name, world),
            Value::File(i) => world.file(*i, name),
            Value::Link(l) => l.note.map_or(Value::Null, |i| world.field(i, name)),
            Value::List(l) if name == "length" => number(l.len() as i64),
            // A field of a list is that field of each: `rows.file.link`.
            Value::List(l) => Value::List(l.iter().map(|v| v.get(name, world)).collect()),
            Value::Str(s) if name == "length" => number(s.chars().count() as i64),
            Value::Date(d) => {
                let (y, m, day) = d.parts();
                number(match name.to_lowercase().trim_end_matches('s') {
                    "year" => y,
                    "month" => m,
                    "day" => day,
                    "weekday" => d.weekday(),
                    "week" | "weekyear" => d.week(),
                    "hour" => d.secs / 3600,
                    "minute" => d.secs / 60 % 60,
                    "second" => d.secs % 60,
                    _ => return Value::Null,
                })
            }
            Value::Dur(d) => {
                let one = match name.to_lowercase().trim_end_matches('s') {
                    "year" => 31_536_000.0,
                    "month" => 2_592_000.0,
                    "week" => 604_800.0,
                    "day" => 86_400.0,
                    "hour" => 3600.0,
                    "minute" => 60.0,
                    "second" => 1.0,
                    _ => return Value::Null,
                };
                Value::Num(d.total() / one)
            }
            _ => Value::Null,
        }
    }
}

impl Row {
    pub fn get(&self, name: &str, world: &World) -> Value {
        let k = key(name);
        if let Some((_, v)) = self.extra.iter().find(|(n, _)| key(n) == k) {
            return v.clone();
        }
        if let Some(v) = self.task.as_ref().and_then(|t| t.get(name)) {
            return v;
        }
        self.page.map_or(Value::Null, |i| world.field(i, name))
    }
}

pub struct Env<'a> {
    pub world: &'a World<'a>,
    pub row: &'a Row,
    /// The names a `(x) => ...` gave.
    locals: Vec<(String, Value)>,
}

impl<'a> Env<'a> {
    pub fn new(world: &'a World<'a>, row: &'a Row) -> Env<'a> {
        Env {
            world,
            row,
            locals: Vec::new(),
        }
    }

    pub fn with(&self, names: &[String], values: &[Value]) -> Env<'a> {
        let mut locals = self.locals.clone();
        locals.extend(names.iter().cloned().zip(values.iter().cloned()));
        Env { locals, ..*self }
    }

    fn var(&self, name: &str) -> Value {
        if let Some((_, v)) = self.locals.iter().rev().find(|(n, _)| n == name) {
            return v.clone();
        }
        match (name, self.world.this) {
            ("this", Some(i)) => Value::Row(Rc::new(Row {
                page: Some(i),
                ..Default::default()
            })),
            ("this", None) => Value::Null,
            _ => self.row.get(name, self.world),
        }
    }

    pub fn eval(&self, e: &Expr) -> Result<Value, String> {
        Ok(match e {
            Expr::Null => Value::Null,
            Expr::Bool(b) => Value::Bool(*b),
            Expr::Num(n) => Value::Num(*n),
            Expr::Str(s) => Value::str(s),
            Expr::Link { inner, embed } => Value::Link(Link::read(inner, *embed, self.world)),
            Expr::Day(w) => Value::Date(named_day(w, self.world.now)),
            Expr::Date(d) => Value::Date(*d),
            Expr::Dur(d) => Value::Dur(*d),
            Expr::List(l) => Value::List(l.iter().map(|e| self.eval(e)).collect::<Result<_, _>>()?),
            Expr::Var(name) => self.var(name),
            Expr::Field(of, name) => self.eval(of)?.get(name, self.world),
            Expr::Index(of, at) => match (self.eval(of)?, self.eval(at)?) {
                (Value::List(l), Value::Num(n)) => {
                    let i = if n < 0.0 { n + l.len() as f64 } else { n };
                    let found = (i >= 0.0).then(|| l.get(i as usize)).flatten();
                    found.cloned().unwrap_or(Value::Null)
                }
                (Value::Str(s), Value::Num(n)) if n >= 0.0 => {
                    s.chars().nth(n as usize).map_or(Value::Null, Value::str)
                }
                (of, Value::Str(name)) => of.get(&name, self.world),
                _ => Value::Null,
            },
            Expr::Call(name, args) => functions::call(name, args, self)?,
            Expr::Lambda(..) => return Err("a (x) => ... belongs inside map(), filter() and the like".into()),
            Expr::Not(e) => Value::Bool(!self.eval(e)?.truthy()),
            Expr::Neg(e) => binary("-", Value::Num(0.0), self.eval(e)?, self.world)?,
            Expr::Binary("and", a, b) => Value::Bool(self.eval(a)?.truthy() && self.eval(b)?.truthy()),
            Expr::Binary("or", a, b) => Value::Bool(self.eval(a)?.truthy() || self.eval(b)?.truthy()),
            Expr::Binary(op, a, b) => binary(op, self.eval(a)?, self.eval(b)?, self.world)?,
        })
    }
}

fn named_day(word: &str, now: Date) -> Date {
    let today = now.day_only();
    let (y, m, _) = today.parts();
    let by = |days: i64| Date {
        days: today.days + days,
        ..today
    };
    let first = |y, m| Date::new(y, m, 1).unwrap_or(today);
    let before = |d: Date| Date {
        days: d.days - 1,
        ..d
    };
    match word {
        "now" => now,
        "tomorrow" => by(1),
        "yesterday" => by(-1),
        "sow" | "start-of-week" => by(1 - today.weekday()),
        "eow" | "end-of-week" => by(7 - today.weekday()),
        "som" | "start-of-month" => first(y, m),
        "eom" | "end-of-month" => before(first(y, m).add_months(1)),
        "soy" | "start-of-year" => first(y, 1),
        "eoy" | "end-of-year" => before(first(y + 1, 1)),
        _ => today,
    }
}

pub fn binary(op: &str, a: Value, b: Value, world: &World) -> Result<Value, String> {
    use Value::*;
    if matches!(op, "=" | "!=" | "<" | "<=" | ">" | ">=") {
        let o = a.order(&b, world);
        return Ok(Bool(match op {
            "=" => o.is_eq(),
            "!=" => o.is_ne(),
            "<" => o.is_lt(),
            "<=" => o.is_le(),
            ">" => o.is_gt(),
            _ => o.is_ge(),
        }));
    }
    Ok(match (op, a, b) {
        ("+", Num(a), Num(b)) => Num(a + b),
        ("-", Num(a), Num(b)) => Num(a - b),
        ("*", Num(a), Num(b)) => Num(a * b),
        ("/", Num(a), Num(b)) => {
            if b == 0.0 {
                Null
            } else {
                Num(a / b)
            }
        }
        ("%", Num(a), Num(b)) => {
            if b == 0.0 {
                Null
            } else {
                Num(a % b)
            }
        }
        ("+", Str(a), b) => Str(a + &b.words(world)),
        ("+", a, Str(b)) => Str(a.words(world) + &b),
        ("*", Str(s), Num(n)) | ("*", Num(n), Str(s)) => Str(s.repeat(n.clamp(0.0, 1000.0) as usize)),
        ("+", List(mut a), List(b)) => {
            a.extend(b);
            List(a)
        }
        ("+", Date(d), Dur(t)) | ("+", Dur(t), Date(d)) => Date(d.add(&t, 1)),
        ("-", Date(d), Dur(t)) => Date(d.add(&t, -1)),
        ("-", Date(a), Date(b)) => Dur(a.since(b)),
        ("+", Dur(a), Dur(b)) => Dur(a.plus(&b, 1)),
        ("-", Dur(a), Dur(b)) => Dur(a.plus(&b, -1)),
        ("-", Num(0.0), Dur(b)) => Dur(crate::value::Dur::default().plus(&b, -1)),
        ("*", Dur(d), Num(n)) | ("*", Num(n), Dur(d)) => Dur(scaled(&d, n)),
        ("/", Dur(d), Num(n)) if n != 0.0 => Dur(scaled(&d, 1.0 / n)),
        // A sum with nothing in it comes to nothing.
        (_, Null, _) | (_, _, Null) => Null,
        (op, a, b) => return Err(format!("“{op}” can't join a {} and a {}", a.kind(), b.kind())),
    })
}

fn scaled(d: &Dur, by: f64) -> Dur {
    let months = d.months as f64 * by;
    Dur {
        months: months as i64,
        secs: d.secs * by + months.fract() * 2_592_000.0,
        exact: d.exact.map(|e| e * by),
    }
}
