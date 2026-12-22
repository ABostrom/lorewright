//! Reading a query: `TABLE a, b FROM #tag WHERE c SORT d`.

use crate::value::{Date, Dur};

#[derive(Debug, Clone)]
pub struct Query {
    pub shape: Shape,
    pub source: Option<Source>,
    pub steps: Vec<Step>,
}

/// An expression, and the name its column goes by.
#[derive(Debug, Clone)]
pub struct Named {
    pub name: String,
    pub expr: Expr,
}

#[derive(Debug, Clone)]
pub enum Shape {
    Table { id: bool, columns: Vec<Named> },
    List { id: bool, value: Option<Expr> },
    Task,
}

#[derive(Debug, Clone)]
pub enum Step {
    Where(Expr),
    Sort(Vec<(Expr, bool)>),
    Group(Named),
    Flatten(Named),
    Limit(Expr),
}

#[derive(Debug, Clone)]
pub enum Source {
    Tag(String),
    Path(String),
    /// Notes that link to this one.
    To(String),
    /// Notes this one links to.
    From(String),
    Not(Box<Source>),
    And(Box<Source>, Box<Source>),
    Or(Box<Source>, Box<Source>),
}

#[derive(Debug, Clone)]
pub enum Expr {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Link {
        inner: String,
        embed: bool,
    },
    /// `today`, `sow`: read when the query runs.
    Day(String),
    Date(Date),
    Dur(Dur),
    List(Vec<Expr>),
    Var(String),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
    Lambda(Vec<String>, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
}

/// The words `date(...)` knows.
pub const DAYS: &[&str] = &[
    "today",
    "now",
    "tomorrow",
    "yesterday",
    "sow",
    "eow",
    "start-of-week",
    "end-of-week",
    "som",
    "eom",
    "start-of-month",
    "end-of-month",
    "soy",
    "eoy",
    "start-of-year",
    "end-of-year",
];

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Word(String),
    Tag(String),
    Link(String, bool),
    Sym(&'static str),
}

const SYMS: &[&str] = &[
    "=>", "==", "!=", "<=", ">=", "&&", "||", "=", "<", ">", "&", "|", "!", "+", "-", "*", "/", "%", "(",
    ")", "[", "]", ",", ".",
];

struct Lexed {
    tok: Tok,
    start: usize,
    end: usize,
}

fn is_word(c: char) -> bool {
    // Emoji can name fields too.
    c.is_alphanumeric() || matches!(c, '_' | '-') || (!c.is_ascii() && !c.is_whitespace())
}

fn lex(src: &str) -> Result<Vec<Lexed>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(c) = src[at..].chars().next() {
        let rest = &src[at..];
        let len;
        let line_start = src[..at].rsplit('\n').next().unwrap_or("").trim().is_empty();
        let tok = if c.is_whitespace() {
            at += c.len_utf8();
            continue;
        } else if line_start && rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
            continue;
        } else if c == '"' {
            let mut s = String::new();
            let mut it = rest.char_indices().skip(1);
            let end = loop {
                match it.next() {
                    None => return Err("a \" is never closed".into()),
                    Some((k, '"')) => break k + 1,
                    Some((_, '\\')) => match it.next() {
                        Some((_, e @ ('"' | '\\'))) => s.push(e),
                        Some((_, e)) => s.extend(['\\', e]),
                        None => return Err("a \" is never closed".into()),
                    },
                    Some((_, x)) => s.push(x),
                }
            };
            len = end;
            Tok::Str(s)
        } else if let Some(inner) = link_at(rest.strip_prefix('!').unwrap_or(rest)) {
            let embed = c == '!';
            len = inner.len() + 4 + usize::from(embed);
            Tok::Link(inner.to_string(), embed)
        } else if c == '#' {
            len = 1 + rest[1..]
                .find(|c: char| !(is_word(c) || c == '/'))
                .unwrap_or(rest.len() - 1);
            Tok::Tag(rest[1..len].to_string())
        } else if c.is_ascii_digit() {
            let b = rest.as_bytes();
            let mut n = b.iter().take_while(|b| b.is_ascii_digit()).count();
            if b.get(n) == Some(&b'.') && b.get(n + 1).is_some_and(u8::is_ascii_digit) {
                n += 1 + b[n + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
            }
            len = n;
            Tok::Num(
                rest[..n]
                    .parse()
                    .map_err(|_| format!("{} is not a number", &rest[..n]))?,
            )
        } else if c != '-' && is_word(c) {
            len = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            Tok::Word(rest[..len].to_string())
        } else if let Some(s) = SYMS.iter().find(|s| rest.starts_with(**s)) {
            len = s.len();
            Tok::Sym(s)
        } else {
            return Err(format!("“{c}” isn't something a query can hold here"));
        };
        out.push(Lexed {
            tok,
            start: at,
            end: at + len,
        });
        at += len;
    }
    Ok(out)
}

/// The inside of the `[[link]]` a text starts with. `[[1, 2], [3]]` is lists.
fn link_at(rest: &str) -> Option<&str> {
    let inner = rest.strip_prefix("[[")?;
    let end = inner.find(['[', ']'])?;
    inner[end..].starts_with("]]").then(|| &inner[..end])
}

struct Parser<'a> {
    src: &'a str,
    toks: Vec<Lexed>,
    pos: usize,
    depth: usize,
}

type Res<T> = Result<T, String>;

const COMMANDS: &[&str] = &["from", "where", "sort", "group", "flatten", "limit"];

pub fn query(src: &str) -> Res<Query> {
    let mut p = Parser::new(src)?;
    let first = p.next_word().unwrap_or_default().to_lowercase();
    let shape = match first.as_str() {
        "table" => {
            let id = !p.without_id()?;
            let mut columns = Vec::new();
            if !p.at_command() {
                loop {
                    columns.push(p.named()?);
                    if !p.sym(",") {
                        break;
                    }
                }
            }
            if !id && columns.is_empty() {
                return Err("TABLE WITHOUT ID needs at least one column".into());
            }
            Shape::Table { id, columns }
        }
        "list" => {
            let id = !p.without_id()?;
            let value = if p.at_command() { None } else { Some(p.expr()?) };
            if !id && value.is_none() {
                return Err("LIST WITHOUT ID needs something to list".into());
            }
            Shape::List { id, value }
        }
        "task" => Shape::Task,
        "calendar" => return Err("CALENDAR queries aren't supported here: use LIST or TABLE".into()),
        _ => return Err("a query starts with TABLE, LIST or TASK".into()),
    };
    let source = if p.keyword("from") {
        Some(p.source()?)
    } else {
        None
    };
    let mut steps = Vec::new();
    while p.pos < p.toks.len() {
        if p.keyword("where") {
            steps.push(Step::Where(p.expr()?));
        } else if p.keyword("sort") {
            let mut by = Vec::new();
            loop {
                let e = p.expr()?;
                let down = p.keyword("desc") || p.keyword("descending");
                if !down {
                    let _ = p.keyword("asc") || p.keyword("ascending");
                }
                by.push((e, down));
                if !p.sym(",") {
                    break;
                }
            }
            steps.push(Step::Sort(by));
        } else if p.keyword("group") {
            if !p.keyword("by") {
                return Err("GROUP should be followed by BY".into());
            }
            steps.push(Step::Group(p.named()?));
        } else if p.keyword("flatten") {
            steps.push(Step::Flatten(p.named()?));
        } else if p.keyword("limit") {
            steps.push(Step::Limit(p.expr()?));
        } else if p.keyword("from") {
            return Err("FROM goes straight after the columns, and only once".into());
        } else {
            return Err(format!("“{}” doesn't fit here", p.shown()));
        }
    }
    Ok(Query { shape, source, steps })
}

/// One expression on its own, as an inline query holds.
pub fn expression(src: &str) -> Res<Expr> {
    let mut p = Parser::new(src)?;
    let e = p.expr()?;
    if p.pos < p.toks.len() {
        return Err(format!("“{}” doesn't fit here", p.shown()));
    }
    Ok(e)
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Res<Parser<'a>> {
        Ok(Parser {
            src,
            toks: lex(src)?,
            pos: 0,
            depth: 0,
        })
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|t| &t.tok)
    }

    /// The next piece as written, for messages.
    fn shown(&self) -> &str {
        self.toks
            .get(self.pos)
            .map_or("the end", |t| &self.src[t.start..t.end])
    }

    fn next_word(&mut self) -> Option<String> {
        let Some(Tok::Word(w)) = self.peek() else {
            return None;
        };
        let w = w.clone();
        self.pos += 1;
        Some(w)
    }

    fn is_keyword(&self, k: &str) -> bool {
        matches!(self.peek(), Some(Tok::Word(w)) if w.eq_ignore_ascii_case(k))
    }

    fn keyword(&mut self, k: &str) -> bool {
        let hit = self.is_keyword(k);
        self.pos += usize::from(hit);
        hit
    }

    fn at_command(&self) -> bool {
        self.pos >= self.toks.len() || COMMANDS.iter().any(|k| self.is_keyword(k))
    }

    fn sym(&mut self, s: &str) -> bool {
        let hit = matches!(self.peek(), Some(Tok::Sym(x)) if *x == s);
        self.pos += usize::from(hit);
        hit
    }

    fn need(&mut self, s: &str) -> Res<()> {
        if self.sym(s) {
            Ok(())
        } else {
            Err(format!("expected “{s}” before {}", self.shown()))
        }
    }

    fn without_id(&mut self) -> Res<bool> {
        if !self.keyword("without") {
            return Ok(false);
        }
        if self.keyword("id") {
            Ok(true)
        } else {
            Err("WITHOUT should be followed by ID".into())
        }
    }

    fn named(&mut self) -> Res<Named> {
        let from = self.toks.get(self.pos).map_or(0, |t| t.start);
        let expr = self.expr()?;
        let to = self.toks[self.pos - 1].end;
        let mut name = self.src[from..to]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if self.keyword("as") {
            name = match self.toks.get(self.pos).map(|t| &t.tok) {
                Some(Tok::Str(s) | Tok::Word(s)) => s.clone(),
                _ => return Err("AS should be followed by a name".into()),
            };
            self.pos += 1;
        }
        Ok(Named { name, expr })
    }

    fn deeper(&mut self) -> Res<()> {
        self.depth += 1;
        if self.depth > 100 {
            return Err("the query is nested too deeply".into());
        }
        Ok(())
    }

    /// AND and OR weigh the same and are read from the left, as Dataview does.
    fn source(&mut self) -> Res<Source> {
        let mut left = self.source_one()?;
        loop {
            if self.keyword("and") || self.sym("&&") || self.sym("&") {
                left = Source::And(Box::new(left), Box::new(self.source_one()?));
            } else if self.keyword("or") || self.sym("||") || self.sym("|") {
                left = Source::Or(Box::new(left), Box::new(self.source_one()?));
            } else {
                return Ok(left);
            }
        }
    }

    fn source_one(&mut self) -> Res<Source> {
        self.deeper()?;
        let out = if self.sym("-") || self.sym("!") {
            Source::Not(Box::new(self.source_one()?))
        } else if self.sym("(") {
            let s = self.source()?;
            self.need(")")?;
            s
        } else if self.keyword("outgoing") {
            self.need("(")?;
            let Some(Tok::Link(l, _)) = self.peek().cloned() else {
                return Err("outgoing(...) needs a [[link]]".into());
            };
            self.pos += 1;
            self.need(")")?;
            Source::From(l)
        } else if self.is_keyword("csv") {
            return Err("reading from a CSV file isn't supported here".into());
        } else {
            let s = match self.peek().cloned() {
                Some(Tok::Tag(t)) => Source::Tag(t),
                Some(Tok::Str(s)) => Source::Path(s),
                Some(Tok::Link(l, _)) => Source::To(l),
                _ => {
                    return Err(format!(
                        "FROM needs a #tag, a \"folder\" or a [[link]], not {}",
                        self.shown()
                    ));
                }
            };
            self.pos += 1;
            s
        };
        self.depth -= 1;
        Ok(out)
    }

    fn expr(&mut self) -> Res<Expr> {
        self.deeper()?;
        let mut left = self.compare()?;
        loop {
            let op = if self.keyword("and") || self.sym("&&") || self.sym("&") {
                "and"
            } else if self.keyword("or") || self.sym("||") || self.sym("|") {
                "or"
            } else {
                self.depth -= 1;
                return Ok(left);
            };
            left = Expr::Binary(op, Box::new(left), Box::new(self.compare()?));
        }
    }

    fn level(&mut self, ops: &[&'static str], below: fn(&mut Self) -> Res<Expr>) -> Res<Expr> {
        let mut left = below(self)?;
        while let Some(op) = ops.iter().find(|o| self.sym(o)) {
            let op = if *op == "==" { "=" } else { op };
            left = Expr::Binary(op, Box::new(left), Box::new(below(self)?));
        }
        Ok(left)
    }

    fn compare(&mut self) -> Res<Expr> {
        self.level(&["==", "!=", "<=", ">=", "=", "<", ">"], Self::sum)
    }

    fn sum(&mut self) -> Res<Expr> {
        self.level(&["+", "-"], Self::product)
    }

    fn product(&mut self) -> Res<Expr> {
        self.level(&["*", "/", "%"], Self::unary)
    }

    fn unary(&mut self) -> Res<Expr> {
        self.deeper()?;
        let out = if self.sym("!") {
            Expr::Not(Box::new(self.unary()?))
        } else if self.sym("-") {
            Expr::Neg(Box::new(self.unary()?))
        } else {
            self.postfix()?
        };
        self.depth -= 1;
        Ok(out)
    }

    fn postfix(&mut self) -> Res<Expr> {
        let mut e = self.atom()?;
        loop {
            if self.sym(".") {
                let name = self
                    .next_word()
                    .ok_or_else(|| format!("a field's name should follow the dot, not {}", self.shown()))?;
                e = Expr::Field(Box::new(e), name);
            } else if self.sym("[") {
                let i = self.expr()?;
                self.need("]")?;
                e = Expr::Index(Box::new(e), Box::new(i));
            } else {
                return Ok(e);
            }
        }
    }

    /// `(a, b) =>` ahead, as the names it gives.
    fn lambda(&mut self) -> Option<Vec<String>> {
        let start = self.pos;
        let mut names = Vec::new();
        if self.sym("(") {
            while let Some(w) = self.next_word() {
                names.push(w);
                if !self.sym(",") {
                    break;
                }
            }
            if self.sym(")") && self.sym("=>") {
                return Some(names);
            }
        }
        self.pos = start;
        None
    }

    fn args(&mut self, close: &str) -> Res<Vec<Expr>> {
        let mut out = Vec::new();
        if self.sym(close) {
            return Ok(out);
        }
        loop {
            out.push(self.expr()?);
            if !self.sym(",") {
                self.need(close)?;
                return Ok(out);
            }
        }
    }

    fn atom(&mut self) -> Res<Expr> {
        if let Some(names) = self.lambda() {
            return Ok(Expr::Lambda(names, Box::new(self.expr()?)));
        }
        if self.sym("(") {
            let e = self.expr()?;
            self.need(")")?;
            return Ok(e);
        }
        if self.sym("[") {
            return Ok(Expr::List(self.args("]")?));
        }
        let Some(tok) = self.peek().cloned() else {
            return Err("the query stops short: something should follow".into());
        };
        self.pos += 1;
        Ok(match tok {
            Tok::Num(n) => Expr::Num(n),
            Tok::Str(s) => Expr::Str(s),
            Tok::Tag(t) => Expr::Str(format!("#{t}")),
            Tok::Link(inner, embed) => Expr::Link { inner, embed },
            Tok::Word(w) if self.sym("(") => self.call(w.to_lowercase())?,
            Tok::Word(w) => match w.to_lowercase().as_str() {
                "true" => Expr::Bool(true),
                "false" => Expr::Bool(false),
                "null" => Expr::Null,
                _ => Expr::Var(w),
            },
            Tok::Sym(_) => {
                self.pos -= 1;
                return Err(format!("“{}” doesn't fit here", self.shown()));
            }
        })
    }

    /// A call, just past its `(`. `date(2026-12-22)`, `date(today)` and `dur(2 days)` hold a date
    /// or a length of time as plain words.
    fn call(&mut self, name: String) -> Res<Expr> {
        if name == "date" || name == "dur" {
            let close = (self.pos..self.toks.len()).find(|&k| self.toks[k].tok == Tok::Sym(")"));
            if let Some(close) = close {
                let raw = self.src[self.toks[self.pos - 1].end..self.toks[close].start].trim();
                let found = if name == "dur" {
                    Dur::read(raw).map(Expr::Dur)
                } else if DAYS.contains(&raw.to_lowercase().as_str()) {
                    Some(Expr::Day(raw.to_lowercase()))
                } else {
                    Date::read(raw).map(Expr::Date)
                };
                if let Some(e) = found {
                    self.pos = close + 1;
                    return Ok(e);
                }
            }
        }
        if !crate::functions::NAMES.contains(&name.as_str()) {
            return Err(format!("the function {name}() isn't supported here"));
        }
        Ok(Expr::Call(name, self.args(")")?))
    }
}

/// Whether an expression asks the vault anything, or is only a sum on paper.
pub fn reads(e: &Expr) -> bool {
    match e {
        Expr::Var(_) | Expr::Call(..) | Expr::Day(_) | Expr::Link { .. } => true,
        Expr::Field(a, _) | Expr::Not(a) | Expr::Neg(a) | Expr::Lambda(_, a) => reads(a),
        Expr::Index(a, b) | Expr::Binary(_, a, b) => reads(a) || reads(b),
        Expr::List(l) => l.iter().any(reads),
        Expr::Null | Expr::Bool(_) | Expr::Num(_) | Expr::Str(_) | Expr::Date(_) | Expr::Dur(_) => false,
    }
}
