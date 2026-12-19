//! The query language: find notes by trait and field.
//!
//! ```text
//! Settlement && province == "[[Vasir]]"
//! Character && house == "House Medani" && age > 16
//! (Region || Feature) && !status == canon
//! Settlement.size >= town            # enums compare in their schema order
//! name contains "Rest" || aliases contains "Rest"
//! controlled_by in ["Firebrand Empire", "Flamebound"]
//! leadership                         # a bare field: it has a value
//! house == ""                        # it has none (`!= ""`: it has one)
//! ```
//!
//! A capitalised word on its own is a trait test (`Settlement`). `Trait.field` tests the trait and
//! the field together. A capitalised word before an operator is a field (`House == X` = `house`).
//! Links compare by the note they point at, ignoring case and display text, so `"[[Vasir]]"`,
//! `[[Vasir|the Vasir]]` and `Vasir` are all equal. A list field matches if any item does.
//! Pseudo-fields: `name`, `path`, `traits`, `body`, `links`.

use crate::fm::list_items;
use crate::note::{Note, links, scalar};
use crate::types::Schema;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Trait(String),
    Has {
        field: String,
        trait_: Option<String>,
    },
    Cmp {
        field: String,
        trait_: Option<String>,
        op: Op,
        value: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Contains,
    In,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Op(Op),
    And,
    Or,
    Not,
    LParen,
    RParen,
    LBrack,
    RBrack,
    Comma,
    Dot,
}

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < c.len() {
        let ch = c[i];
        let next = c.get(i + 1).copied().unwrap_or('\0');
        match ch {
            ' ' | '\t' | '\n' | '\r' => i += 1,
            '#' => break,
            '&' if next == '&' => {
                out.push(Tok::And);
                i += 2;
            }
            '|' if next == '|' => {
                out.push(Tok::Or);
                i += 2;
            }
            '!' if next == '=' => {
                out.push(Tok::Op(Op::Ne));
                i += 2;
            }
            '!' => {
                out.push(Tok::Not);
                i += 1;
            }
            '=' => {
                out.push(Tok::Op(Op::Eq));
                i += if next == '=' { 2 } else { 1 };
            }
            '<' | '>' => {
                let op = match (ch, next == '=') {
                    ('<', true) => Op::Le,
                    ('<', false) => Op::Lt,
                    (_, true) => Op::Ge,
                    _ => Op::Gt,
                };
                out.push(Tok::Op(op));
                i += if next == '=' { 2 } else { 1 };
            }
            '(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            // `[[link]]`, but `[[[a]], [[b]]]` opens a list first.
            '[' if next == '[' && c.get(i + 2) != Some(&'[') => {
                let start = i;
                while i < c.len() && !(c[i] == ']' && c.get(i + 1) == Some(&']')) {
                    i += 1;
                }
                i = (i + 2).min(c.len());
                out.push(Tok::Str(c[start..i].iter().collect()));
            }
            '[' => {
                out.push(Tok::LBrack);
                i += 1;
            }
            ']' => {
                out.push(Tok::RBrack);
                i += 1;
            }
            ',' => {
                out.push(Tok::Comma);
                i += 1;
            }
            '.' => {
                out.push(Tok::Dot);
                i += 1;
            }
            '"' | '\'' => {
                let q = ch;
                i += 1;
                let start = i;
                while i < c.len() && c[i] != q {
                    i += 1;
                }
                if i >= c.len() {
                    return Err(format!("unclosed {q} quote"));
                }
                out.push(Tok::Str(c[start..i].iter().collect()));
                i += 1;
            }
            _ if ch.is_alphanumeric() || ch == '_' || ch == '-' => {
                let start = i;
                // An apostrophe inside a word is part of it: `Lion's Rest`, `Magnus’ Rest`.
                let inner = |k: usize| {
                    c[k].is_alphanumeric()
                        || c[k] == '_'
                        || c[k] == '-'
                        || (matches!(c[k], '\'' | '’') && c.get(k + 1).is_some_and(|n| n.is_alphanumeric()))
                };
                while i < c.len() && inner(i) {
                    i += 1;
                }
                let w: String = c[start..i].iter().collect();
                match w.as_str() {
                    "and" | "AND" => out.push(Tok::And),
                    "or" | "OR" => out.push(Tok::Or),
                    "not" | "NOT" => out.push(Tok::Not),
                    "contains" => out.push(Tok::Op(Op::Contains)),
                    "in" => out.push(Tok::Op(Op::In)),
                    _ => out.push(Tok::Ident(w)),
                }
            }
            _ => return Err(format!("unexpected '{ch}'")),
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

fn field_name(s: &str) -> String {
    s.to_lowercase()
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += 1;
        t
    }
    fn or(&mut self) -> Result<Expr, String> {
        let mut e = self.and()?;
        while self.peek() == Some(&Tok::Or) {
            self.pos += 1;
            e = Expr::Or(Box::new(e), Box::new(self.and()?));
        }
        Ok(e)
    }
    fn and(&mut self) -> Result<Expr, String> {
        let mut e = self.not()?;
        while self.peek() == Some(&Tok::And) {
            self.pos += 1;
            e = Expr::And(Box::new(e), Box::new(self.not()?));
        }
        Ok(e)
    }
    fn not(&mut self) -> Result<Expr, String> {
        if self.peek() == Some(&Tok::Not) {
            self.pos += 1;
            return Ok(Expr::Not(Box::new(self.not()?)));
        }
        self.atom()
    }
    /// A value: quoted, a `[[link]]`, or bare words (`House Medani`), which run to the next
    /// operator, bracket or comma.
    fn value(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Tok::Str(s)) => Ok(s),
            Some(Tok::Ident(s)) => {
                let mut words = s;
                while let Some(Tok::Ident(w)) = self.peek() {
                    words.push(' ');
                    words.push_str(w);
                    self.pos += 1;
                }
                Ok(words)
            }
            None => Err("a value is missing at the end".into()),
            Some(t) => Err(format!("expected a value, found {}", t.shown())),
        }
    }
    fn atom(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Tok::LParen) => {
                let e = self.or()?;
                match self.next() {
                    Some(Tok::RParen) => Ok(e),
                    t => Err(format!("a ')' is missing{}", found(&t))),
                }
            }
            Some(Tok::Ident(first)) => {
                let (trait_, field) = if self.peek() == Some(&Tok::Dot) {
                    self.pos += 1;
                    match self.next() {
                        Some(Tok::Ident(f)) => (Some(first.to_lowercase()), field_name(&f)),
                        t => Err(format!("a field name should follow '.'{}", found(&t)))?,
                    }
                } else {
                    (None, first.clone())
                };
                match self.peek() {
                    Some(Tok::Op(op)) => {
                        let op = *op;
                        self.pos += 1;
                        let value = if op == Op::In {
                            if self.next() != Some(Tok::LBrack) {
                                return Err("'in' needs a list: in [a, b]".into());
                            }
                            let mut vs = Vec::new();
                            loop {
                                if self.peek() == Some(&Tok::RBrack) {
                                    self.pos += 1;
                                    break;
                                }
                                vs.push(self.value()?);
                                match self.next() {
                                    Some(Tok::Comma) => {}
                                    Some(Tok::RBrack) => break,
                                    t => return Err(format!("expected ',' or ']'{}", found(&t))),
                                }
                            }
                            vs
                        } else {
                            vec![self.value()?]
                        };
                        Ok(Expr::Cmp {
                            field: field_name(&field),
                            trait_,
                            op,
                            value,
                        })
                    }
                    _ if trait_.is_some() => Ok(Expr::Has { field, trait_ }),
                    _ if first.starts_with(char::is_uppercase) => Ok(Expr::Trait(first.to_lowercase())),
                    _ => Ok(Expr::Has {
                        field: field_name(&field),
                        trait_: None,
                    }),
                }
            }
            None => Err("the query stops short: something should follow".into()),
            Some(t) => Err(format!("{} can't start a test here", t.shown())),
        }
    }
}

impl Tok {
    /// The token as typed, for messages.
    fn shown(&self) -> String {
        match self {
            Tok::Ident(w) => format!("“{w}”"),
            Tok::Str(s) if s.starts_with("[[") => s.clone(),
            Tok::Str(s) => format!("\"{s}\""),
            Tok::Op(op) => format!("“{}”", op.text()),
            Tok::And => "“&&”".into(),
            Tok::Or => "“||”".into(),
            Tok::Not => "“!”".into(),
            Tok::LParen => "“(”".into(),
            Tok::RParen => "“)”".into(),
            Tok::LBrack => "“[”".into(),
            Tok::RBrack => "“]”".into(),
            Tok::Comma => "“,”".into(),
            Tok::Dot => "“.”".into(),
        }
    }
}

/// ", found X" for a message, or "" at the end of the query.
fn found(t: &Option<Tok>) -> String {
    match t {
        Some(t) => format!(", found {}", t.shown()),
        None => String::new(),
    }
}

impl Op {
    pub fn text(self) -> &'static str {
        match self {
            Op::Eq => "==",
            Op::Ne => "!=",
            Op::Lt => "<",
            Op::Le => "<=",
            Op::Gt => ">",
            Op::Ge => ">=",
            Op::Contains => "contains",
            Op::In => "in",
        }
    }
}

pub fn parse(src: &str) -> Result<Expr, String> {
    let toks = lex(src)?;
    if toks.is_empty() {
        return Err("empty query".into());
    }
    let mut p = Parser { toks, pos: 0 };
    let e = p.or()?;
    if p.pos < p.toks.len() {
        let t = p.toks[p.pos].shown();
        return Err(match p.toks[p.pos] {
            Tok::RParen => "a “)” has no “(” to close".into(),
            _ => format!("{t} doesn't fit here: join tests with && or ||"),
        });
    }
    Ok(e)
}

/// A value written back into a query: bare when it is one plain word or a number, else quoted.
pub fn quote_value(v: &str) -> String {
    let plain = !v.is_empty()
        && v.chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.')
        && !matches!(v, "and" | "or" | "not" | "contains" | "in" | "AND" | "OR" | "NOT");
    if plain {
        v.to_string()
    } else if v.contains('"') {
        format!("'{v}'")
    } else {
        format!("\"{v}\"")
    }
}

/// The expression written as a query again. Brackets go only where the meaning needs them.
pub fn to_text(e: &Expr) -> String {
    fn side(e: &Expr, inside_and: bool) -> String {
        match e {
            Expr::Or(..) if inside_and => format!("({})", to_text(e)),
            _ => to_text(e),
        }
    }
    fn head(field: &str, trait_: &Option<String>) -> String {
        match trait_ {
            Some(t) => {
                let mut c = t.chars();
                let t: String = c
                    .next()
                    .map(|f| f.to_uppercase().chain(c).collect())
                    .unwrap_or_default();
                format!("{t}.{field}")
            }
            None => field.to_string(),
        }
    }
    match e {
        Expr::And(a, b) => format!("{} && {}", side(a, true), side(b, true)),
        Expr::Or(a, b) => format!("{} || {}", to_text(a), to_text(b)),
        Expr::Not(a) => match **a {
            Expr::And(..) | Expr::Or(..) => format!("!({})", to_text(a)),
            _ => format!("!{}", to_text(a)),
        },
        Expr::Trait(t) => {
            let mut c = t.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        }
        Expr::Has { field, trait_ } => head(field, trait_),
        Expr::Cmp {
            field,
            trait_,
            op,
            value,
        } => {
            let v = if *op == Op::In {
                format!(
                    "[{}]",
                    value
                        .iter()
                        .map(|v| quote_value(v))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            } else {
                quote_value(value.first().map(String::as_str).unwrap_or(""))
            };
            format!("{} {} {v}", head(field, trait_), op.text())
        }
    }
}

/// The tests joined by `&&` at the top of the expression, in order.
pub fn conjuncts(e: Expr) -> Vec<Expr> {
    match e {
        Expr::And(a, b) => {
            let mut v = conjuncts(*a);
            v.extend(conjuncts(*b));
            v
        }
        e => vec![e],
    }
}

/// The tests joined by `||` at the top of the expression, in order.
pub fn alternatives(e: &Expr) -> Vec<&Expr> {
    match e {
        Expr::Or(a, b) => {
            let mut v = alternatives(a);
            v.extend(alternatives(b));
            v
        }
        e => vec![e],
    }
}

/// What a value means for comparison: a link's target, else the text, lower-cased.
pub fn norm(v: &str) -> String {
    let v = scalar(v.trim());
    match links(v).first() {
        // Links find notes by name, so `[[Races/Kyojin/Leonin/Leonin|Leonin]]` is `[[Leonin]]`.
        Some(l) => l.rsplit('/').next().unwrap_or(l).trim().to_lowercase(),
        None => v.trim().to_lowercase(),
    }
}

pub fn values(note: &Note, field: &str) -> Vec<String> {
    match field {
        "name" => vec![note.stem.clone()],
        "path" => vec![note.rel.clone()],
        "traits" | "components" => note.components.clone(),
        "body" => vec![note.body.clone()],
        "links" => links(&note.body),
        "tags" | "tag" => note.tags(),
        _ => note
            .meta
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(field))
            .map(|(_, v)| list_items(v))
            .unwrap_or_default(),
    }
}

fn enum_rank(schema: Option<&Schema>, note: &Note, field: &str, v: &str) -> Option<usize> {
    let schema = schema?;
    for c in &note.components {
        if let Some(f) = schema.traits.get(c).and_then(|t| t.fields.get(field))
            && !f.values.is_empty()
        {
            return f.values.iter().position(|x| x.eq_ignore_ascii_case(v));
        }
    }
    None
}

fn compare(
    schema: Option<&Schema>,
    note: &Note,
    field: &str,
    a: &str,
    b: &str,
) -> Option<std::cmp::Ordering> {
    if let (Some(x), Some(y)) = (
        enum_rank(schema, note, field, a),
        enum_rank(schema, note, field, b),
    ) {
        return Some(x.cmp(&y));
    }
    let (a, b) = (norm(a), norm(b));
    if let (Ok(x), Ok(y)) = (a.parse::<f64>(), b.parse::<f64>()) {
        return x.partial_cmp(&y);
    }
    Some(a.cmp(&b))
}

pub fn matches(e: &Expr, note: &Note, schema: Option<&Schema>) -> bool {
    let has_trait = |t: &str| note.components.iter().any(|c| c.eq_ignore_ascii_case(t));
    match e {
        Expr::And(a, b) => matches(a, note, schema) && matches(b, note, schema),
        Expr::Or(a, b) => matches(a, note, schema) || matches(b, note, schema),
        Expr::Not(a) => !matches(a, note, schema),
        Expr::Trait(t) => has_trait(t),
        Expr::Has { field, trait_ } => {
            // A bare lower-case word is a trait test too: `character` finds characters.
            (trait_.is_none() && has_trait(field))
                || (trait_.as_deref().is_none_or(has_trait)
                    && values(note, field).iter().any(|v| !norm(v).is_empty()))
        }
        Expr::Cmp {
            field,
            trait_,
            op,
            value,
        } => {
            if !trait_.as_deref().is_none_or(has_trait) {
                return false;
            }
            let vals = values(note, field);
            use std::cmp::Ordering::*;
            let any = |f: &dyn Fn(&str) -> bool| vals.iter().any(|v| f(v));
            match op {
                // A tag takes in its nested tags: `tags == place` finds `place/ruin`.
                Op::Eq if field == "tags" || field == "tag" => {
                    let want = norm(&value[0]);
                    any(&|v| {
                        let v = norm(v);
                        v == want || v.strip_prefix(want.as_str()).is_some_and(|r| r.starts_with('/'))
                    })
                }
                // `field == ""` is "has no value" and `field != ""` "has one", as a reader expects:
                // an empty list or a missing key counts as empty too.
                Op::Eq if norm(&value[0]).is_empty() => !any(&|v| !norm(v).is_empty()),
                Op::Ne if norm(&value[0]).is_empty() => any(&|v| !norm(v).is_empty()),
                Op::Eq => any(&|v| norm(v) == norm(&value[0])),
                Op::Ne => !any(&|v| norm(v) == norm(&value[0])),
                Op::Contains => {
                    let want = norm(&value[0]);
                    any(&|v| v.to_lowercase().contains(&want) || norm(v).contains(&want))
                }
                Op::In => any(&|v| value.iter().any(|w| norm(v) == norm(w))),
                Op::Lt => any(&|v| compare(schema, note, field, v, &value[0]) == Some(Less)),
                Op::Le => any(&|v| compare(schema, note, field, v, &value[0]) != Some(Greater)),
                Op::Gt => any(&|v| compare(schema, note, field, v, &value[0]) == Some(Greater)),
                Op::Ge => any(&|v| compare(schema, note, field, v, &value[0]) != Some(Less)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(text: &str) -> Note {
        Note::parse("X/Zahirah.md".into(), text)
    }

    #[test]
    fn queries() {
        let n = note(
            "---\ncomponents: [settlement]\nprovince: \"[[Vasir|the Vasir]]\"\nleadership:\n  - \"[[A]]\"\n  - \"[[B]]\"\nage: 30\nstatus: draft\n---\nSee [[Qeth]].\n",
        );
        let q = |s: &str| matches(&parse(s).unwrap(), &n, None);
        assert!(q("Settlement"));
        assert!(!q("Character"));
        assert!(q("Settlement && province == \"[[Vasir]]\""));
        assert!(q("province == vasir"));
        assert!(q("Province == [[Vasir]]"));
        assert!(q("leadership == B && age > 16"));
        assert!(!q("age > 31"));
        assert!(q("Settlement.age >= 30"));
        assert!(!q("Character.age >= 30"));
        assert!(q("leadership in [Z, A]"));
        assert!(q("name contains zah && !status == canon"));
        assert!(q("(Region || Settlement) && links contains qeth"));
        assert!(q("leadership && !houses"));
        assert!(parse("Settlement &&").is_err());
    }

    #[test]
    fn bare_words_and_apostrophes() {
        let n = note(
            "---\ncomponents: [character]\nhouse: \"[[House Medani]]\"\nlocation: \"[[Lion's Rest]]\"\n---\n",
        );
        let q = |s: &str| matches(&parse(s).unwrap(), &n, None);
        assert!(q("house == House Medani"));
        assert!(q("Character && house == House Medani && location == Lion's Rest"));
        assert!(q("house in [House Medani, House Orien]"));
        assert!(q("house in [[[House Medani]], [[House Orien]]]"));
        assert!(!q("house == House Orien"));
        assert!(q("name == 'Zahirah'"));
    }

    #[test]
    fn empty_string_means_no_value() {
        let n = note("---\ncomponents: [character]\nhouse: ''\nparents: []\nrace: \"[[Leonin]]\"\n---\n");
        let q = |s: &str| matches(&parse(s).unwrap(), &n, None);
        assert!(q("house == \"\""));
        assert!(q("parents == ''"));
        assert!(q("spouse == ''"), "a missing key has no value");
        assert!(!q("parents != ''"));
        assert!(q("race != ''"));
        assert!(!q("race == ''"));
    }

    #[test]
    fn messages_read_like_words() {
        assert_eq!(
            parse("Settlement &&").unwrap_err(),
            "the query stops short: something should follow"
        );
        assert!(parse("age >").unwrap_err().contains("value is missing"));
        assert!(parse("(Settlement").unwrap_err().contains("')' is missing"));
        assert!(!parse("Settlement Character").unwrap_err().contains("Ident"));
    }

    #[test]
    fn written_back() {
        for q in [
            "Settlement && province == \"[[Vasir]]\"",
            "(Region || Feature) && !status == canon",
            "Settlement.size >= town",
            "controlled_by in [\"Firebrand Empire\", Flamebound]",
            "!(a || b)",
        ] {
            let e = parse(q).unwrap();
            assert_eq!(parse(&to_text(&e)).unwrap(), e, "{q} -> {}", to_text(&e));
        }
        assert_eq!(
            to_text(&parse("house == House Medani").unwrap()),
            "house == \"House Medani\""
        );
    }
}
