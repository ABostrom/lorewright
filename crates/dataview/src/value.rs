//! What a query works with: numbers, text, dates, links, lists; how they compare and how they read.

use std::cmp::Ordering;
use std::rc::Rc;

use crate::pages::{Task, World};

#[derive(Debug, Clone)]
pub enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Date(Date),
    Dur(Dur),
    Link(Link),
    List(Vec<Value>),
    Object(Vec<(String, Value)>),
    /// One of the things a query runs over: `rows` holds them after `GROUP BY`.
    Row(Rc<Row>),
    /// A page's `file`.
    File(usize),
}

/// A page, a task on a page, or a group; and the names `GROUP BY` and `FLATTEN` gave it.
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub page: Option<usize>,
    pub task: Option<Rc<Task>>,
    pub extra: Vec<(String, Value)>,
}

#[derive(Debug, Clone)]
pub struct Link {
    /// The name or path as written, without its heading.
    pub target: String,
    /// The note it leads to, when there is one.
    pub note: Option<usize>,
    /// What follows the `#`.
    pub part: Option<String>,
    pub shown: Option<String>,
    pub embed: bool,
}

impl Link {
    /// A link from the text between `[[` and `]]`.
    pub fn read(inner: &str, embed: bool, world: &World) -> Link {
        let (target, shown) = match inner.split_once('|') {
            Some((t, s)) => (t.trim_end_matches('\\'), Some(s.trim().to_string())),
            None => (inner, None),
        };
        let (name, part) = match target.split_once('#') {
            Some((n, p)) => (n.trim(), Some(p.trim().to_string())),
            None => (target.trim(), None),
        };
        // `[[]]` and `[[#Part]]` are the note the query is in.
        let note = if name.is_empty() {
            world.this
        } else {
            world.find(name)
        };
        Link {
            target: name.to_string(),
            note,
            part: part.filter(|p| !p.is_empty()),
            shown: shown.filter(|s| !s.is_empty()),
            embed,
        }
    }

    pub fn to(note: usize) -> Link {
        Link {
            target: String::new(),
            note: Some(note),
            part: None,
            shown: None,
            embed: false,
        }
    }

    fn path(&self, world: &World) -> String {
        match self.note {
            Some(i) => world.vault.notes[i].rel.clone(),
            None => self.target.clone(),
        }
    }

    /// As Markdown.
    pub fn text(&self, world: &World) -> String {
        let name = match self.note {
            Some(i) => world.name_for(i),
            None => self.target.clone(),
        };
        let mut out = String::from(if self.embed { "![[" } else { "[[" });
        out.push_str(&name);
        if let Some(p) = &self.part {
            out.push('#');
            out.push_str(p);
        }
        // A link by path still reads as the note's name.
        let last = name.rsplit('/').next().unwrap_or(&name);
        let own = match &self.part {
            Some(p) => Some(format!("{last} > {}", p.trim_start_matches('^'))),
            None if last != name => Some(last.to_string()),
            None => None,
        };
        if let Some(s) = self.shown.clone().or(own) {
            out.push('|');
            out.push_str(&s);
        }
        out + "]]"
    }
}

impl Value {
    pub fn str(s: impl Into<String>) -> Value {
        Value::Str(s.into())
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Num(_) => "number",
            Value::Str(_) => "string",
            Value::Date(_) => "date",
            Value::Dur(_) => "duration",
            Value::Link(_) => "link",
            Value::List(_) => "array",
            Value::Object(_) | Value::Row(_) | Value::File(_) => "object",
        }
    }

    pub fn truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Num(n) => *n != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::List(l) => !l.is_empty(),
            Value::Object(o) => !o.is_empty(),
            Value::Dur(d) => d.total() != 0.0,
            Value::Link(l) => l.note.is_some() || !l.target.is_empty(),
            Value::Date(_) | Value::Row(_) | Value::File(_) => true,
        }
    }

    pub fn same(&self, other: &Value, world: &World) -> bool {
        self.order(other, world) == Ordering::Equal
    }

    /// Any two values have an order: nothing first, then by kind.
    pub fn order(&self, other: &Value, world: &World) -> Ordering {
        use Value::*;
        let words = |a: &str, b: &str| a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b));
        match (self, other) {
            (Null, Null) => Ordering::Equal,
            (Null, _) => Ordering::Less,
            (_, Null) => Ordering::Greater,
            (Bool(a), Bool(b)) => a.cmp(b),
            (Num(a), Num(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
            (Str(a), Str(b)) => words(a, b),
            (Date(a), Date(b)) => (a.days, a.secs).cmp(&(b.days, b.secs)),
            (Dur(a), Dur(b)) => a.total().total_cmp(&b.total()),
            (Link(a), Link(b)) => {
                if a.note.is_some() && a.note == b.note {
                    a.part.cmp(&b.part)
                } else {
                    words(&a.path(world), &b.path(world)).then_with(|| a.part.cmp(&b.part))
                }
            }
            (List(a), List(b)) => a
                .iter()
                .zip(b)
                .map(|(x, y)| x.order(y, world))
                .find(|o| o.is_ne())
                .unwrap_or_else(|| a.len().cmp(&b.len())),
            (Row(a), Row(b)) => {
                let line = |r: &crate::value::Row| r.task.as_ref().map(|t| t.line);
                (a.page, line(a))
                    .cmp(&(b.page, line(b)))
                    .then_with(|| a.extra.len().cmp(&b.extra.len()))
            }
            (File(a), File(b)) => a.cmp(b),
            (Object(a), Object(b)) => a
                .iter()
                .zip(b)
                .map(|(x, y)| x.0.cmp(&y.0).then_with(|| x.1.order(&y.1, world)))
                .find(|o| o.is_ne())
                .unwrap_or_else(|| a.len().cmp(&b.len())),
            _ => self.kind().cmp(other.kind()),
        }
    }

    /// As words to work with: text is left exactly as it is.
    pub fn words(&self, world: &World) -> String {
        match self {
            Value::Str(s) => s.clone(),
            v => v.text(world),
        }
    }

    /// As Markdown, on one line.
    pub fn text(&self, world: &World) -> String {
        match self {
            Value::Null => "-".into(),
            Value::Bool(b) => b.to_string(),
            Value::Num(n) => number(*n),
            Value::Str(s) => s
                .split('\n')
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(" ")
                .trim()
                .into(),
            Value::Date(d) if d.time => d.format("h:mm a - MMMM dd, yyyy"),
            Value::Date(d) => d.format("MMMM dd, yyyy"),
            Value::Dur(d) => d.text(),
            Value::Link(l) => l.text(world),
            Value::List(l) => l.iter().map(|v| v.text(world)).collect::<Vec<_>>().join(", "),
            Value::Object(o) => o
                .iter()
                .map(|(k, v)| format!("{k}: {}", v.text(world)))
                .collect::<Vec<_>>()
                .join(", "),
            Value::Row(r) => match (&r.task, r.page) {
                (Some(t), _) => t.text.clone(),
                (_, Some(i)) => Link::to(i).text(world),
                _ => r.extra.first().map_or("-".into(), |(_, v)| v.text(world)),
            },
            Value::File(i) => Link::to(*i).text(world),
        }
    }
}

/// A number without a tail of rounding noise.
pub fn number(n: f64) -> String {
    let r = (n * 1e9).round() / 1e9;
    if r.is_finite() {
        format!("{}", r + 0.0)
    } else {
        format!("{n}")
    }
}

pub const DAY: i64 = 86_400;

/// A day, and a time on it when one was given.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Date {
    /// Days from 1 January 1970.
    pub days: i64,
    pub secs: i64,
    pub time: bool,
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

fn month_days(y: i64, m: i64) -> i64 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    pub fn new(y: i64, m: i64, d: i64) -> Option<Date> {
        if !(1..=12).contains(&m) || d < 1 || d > month_days(y, m) {
            return None;
        }
        let y2 = if m <= 2 { y - 1 } else { y };
        let era = y2.div_euclid(400);
        let yoe = y2 - era * 400;
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        Some(Date {
            days: era * 146_097 + doe - 719_468,
            secs: 0,
            time: false,
        })
    }

    /// Seconds from 1970, as a day and a time.
    pub fn from_unix(secs: i64) -> Date {
        Date {
            days: secs.div_euclid(DAY),
            secs: secs.rem_euclid(DAY),
            time: true,
        }
    }

    pub fn day_only(self) -> Date {
        Date {
            secs: 0,
            time: false,
            ..self
        }
    }

    /// Year, month, day.
    pub fn parts(&self) -> (i64, i64, i64) {
        let z = self.days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        (y, m, doy - (153 * mp + 2) / 5 + 1)
    }

    /// 1 for Monday to 7.
    pub fn weekday(&self) -> i64 {
        (self.days + 3).rem_euclid(7) + 1
    }

    /// The ISO week of the year.
    pub fn week(&self) -> i64 {
        let thursday = Date {
            days: self.days + 4 - self.weekday(),
            ..*self
        };
        let first = Date::new(thursday.parts().0, 1, 1).map_or(0, |d| d.days);
        (thursday.days - first) / 7 + 1
    }

    /// `2026-12-22`, `2026-12`, or with a time: `2026-12-22T18:30`.
    pub fn read(s: &str) -> Option<Date> {
        let s = s.trim();
        let (day, time) = match s.split_once('T') {
            Some((d, t)) => (d, Some(t)),
            None => (s, None),
        };
        let mut p = day.split('-');
        let part = |p: Option<&str>, len: usize| {
            let t = p?;
            (t.len() == len && t.bytes().all(|b| b.is_ascii_digit())).then(|| t.parse::<i64>().ok())?
        };
        let (y, m) = (part(p.next(), 4)?, part(p.next(), 2)?);
        let d = match p.next() {
            None => 1,
            some => part(some, 2)?,
        };
        if p.next().is_some() {
            return None;
        }
        let mut date = Date::new(y, m, d)?;
        if let Some(t) = time {
            // The time's own zone, if it says one, is left out: it is shown as written.
            let t = t.trim_end_matches('Z');
            let t = t.split(['+', '-']).next().unwrap_or(t);
            let mut it = t.split(':');
            let h = part(it.next(), 2)?;
            let mi = it.next().map_or(Some(0), |m| part(Some(m), 2))?;
            let s = it.next().map_or(Some(0), |s| part(s.split('.').next(), 2))?;
            if h > 23 || mi > 59 || s > 59 {
                return None;
            }
            date.secs = h * 3600 + mi * 60 + s;
            date.time = true;
        }
        Some(date)
    }

    pub fn add_months(self, n: i64) -> Date {
        let (y, m, d) = self.parts();
        let total = y * 12 + m - 1 + n;
        let (y, m) = (total.div_euclid(12), total.rem_euclid(12) + 1);
        let day = Date::new(y, m, d.min(month_days(y, m))).unwrap_or(self);
        Date {
            secs: self.secs,
            time: self.time,
            ..day
        }
    }

    pub fn add(self, d: &Dur, sign: i64) -> Date {
        let moved = self.add_months(d.months * sign);
        let at = moved.days * DAY + moved.secs + (d.secs * sign as f64) as i64;
        let out = Date::from_unix(at);
        Date {
            time: self.time || out.secs != 0,
            ..out
        }
    }

    /// The time from `other` to this day, in whole months and what is left.
    pub fn since(self, other: Date) -> Dur {
        let at = |d: Date| d.days * DAY + d.secs;
        let exact = at(self) - at(other);
        if exact < 0 {
            let d = other.since(self);
            return Dur {
                months: -d.months,
                secs: -d.secs,
                exact: Some(exact as f64),
            };
        }
        let (a, b) = (other.parts(), self.parts());
        let mut months = (b.0 - a.0) * 12 + b.1 - a.1;
        while months > 0 && at(other.add_months(months)) > at(self) {
            months -= 1;
        }
        Dur {
            months,
            secs: (at(self) - at(other.add_months(months))) as f64,
            exact: Some(exact as f64),
        }
    }

    /// The date written to a pattern of letters: `yyyy-MM-dd`, `d MMMM yyyy`, `HH:mm`.
    pub fn format(&self, pattern: &str) -> String {
        let (y, m, d) = self.parts();
        let (h, mi, s) = (self.secs / 3600, self.secs / 60 % 60, self.secs % 60);
        let h12 = if h % 12 == 0 { 12 } else { h % 12 };
        let c: Vec<char> = pattern.chars().collect();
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
            let (month, weekday) = (MONTHS[(m - 1) as usize], WEEKDAYS[(self.weekday() - 1) as usize]);
            let pad = |n: i64| {
                if run >= 2 {
                    format!("{n:02}")
                } else {
                    n.to_string()
                }
            };
            match (c[i], run) {
                ('y', 2) => out.push_str(&format!("{:02}", y.rem_euclid(100))),
                ('y', 4) => out.push_str(&format!("{y:04}")),
                ('y', _) => out.push_str(&y.to_string()),
                ('M' | 'L', 1 | 2) => out.push_str(&pad(m)),
                ('M' | 'L', 3) => out.push_str(&month[..3]),
                ('M' | 'L', _) => out.push_str(month),
                ('d', _) => out.push_str(&pad(d)),
                ('E' | 'c', 1) => out.push_str(&self.weekday().to_string()),
                ('E' | 'c', 3) => out.push_str(&weekday[..3]),
                ('E' | 'c', _) => out.push_str(weekday),
                ('H', _) => out.push_str(&pad(h)),
                ('h', _) => out.push_str(&pad(h12)),
                ('m', _) => out.push_str(&pad(mi)),
                ('s', _) => out.push_str(&pad(s)),
                ('a', _) => out.push_str(if h < 12 { "AM" } else { "PM" }),
                ('W', _) => out.push_str(&pad(self.week())),
                ('q', _) => out.push_str(&((m + 2) / 3).to_string()),
                (x, n) => out.extend(std::iter::repeat_n(x, n)),
            }
            i += run;
        }
        out
    }
}

/// A length of time. Months are kept apart: how long one is depends on where it starts.
#[derive(Debug, Clone, Copy, Default)]
pub struct Dur {
    pub months: i64,
    pub secs: f64,
    /// Its length in seconds, when it came from two dates.
    pub exact: Option<f64>,
}

impl Dur {
    pub fn total(&self) -> f64 {
        self.exact
            .unwrap_or((self.months / 12 * 365 + self.months % 12 * 30) as f64 * DAY as f64 + self.secs)
    }

    /// `1 year, 2 days`, `3h`, `2 weeks 1 day`.
    pub fn read(s: &str) -> Option<Dur> {
        let mut out = Dur::default();
        let mut rest = s.trim();
        if rest.is_empty() {
            return None;
        }
        while !rest.is_empty() {
            let n = rest.find(|c: char| !(c.is_ascii_digit() || c == '.'))?;
            let count: f64 = rest[..n].parse().ok()?;
            rest = rest[n..].trim_start();
            let w = rest.find(|c: char| !c.is_alphabetic()).unwrap_or(rest.len());
            let day = DAY as f64;
            match &rest[..w].to_lowercase()[..] {
                "y" | "yr" | "yrs" | "year" | "years" => out.months += (count * 12.0) as i64,
                "mo" | "month" | "months" => out.months += count as i64,
                "w" | "wk" | "wks" | "week" | "weeks" => out.secs += count * 7.0 * day,
                "d" | "day" | "days" => out.secs += count * day,
                "h" | "hr" | "hrs" | "hour" | "hours" => out.secs += count * 3600.0,
                "m" | "min" | "mins" | "minute" | "minutes" => out.secs += count * 60.0,
                "s" | "sec" | "secs" | "second" | "seconds" => out.secs += count,
                _ => return None,
            }
            rest = rest[w..].trim_start_matches([',', ' ', '\t', '\n']);
        }
        Some(out)
    }

    pub fn plus(&self, o: &Dur, sign: i64) -> Dur {
        Dur {
            months: self.months + sign * o.months,
            secs: self.secs + sign as f64 * o.secs,
            exact: match (self.exact, o.exact) {
                (None, None) => None,
                _ => Some(self.total() + sign as f64 * o.total()),
            },
        }
    }

    pub fn text(&self) -> String {
        let secs = self.secs.round() as i64;
        let parts = [
            (self.months / 12, "year"),
            (self.months % 12, "month"),
            (secs / DAY, "day"),
            (secs % DAY / 3600, "hour"),
            (secs % 3600 / 60, "minute"),
            (secs % 60, "second"),
        ];
        let said: Vec<String> = parts
            .iter()
            .filter(|(n, _)| *n != 0)
            .map(|(n, w)| format!("{n} {w}{}", if n.abs() == 1 { "" } else { "s" }))
            .collect();
        if said.is_empty() {
            "0 seconds".into()
        } else {
            said.join(", ")
        }
    }
}
