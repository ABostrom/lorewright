//! The query language: find notes by trait and field.
//!
//! ```text
//! Settlement && province == "[[Varne]]"
//! Character && house == "House Marlow" && age > 16
//! (Region || Feature) && !status == canon
//! Settlement.size >= town            # enums compare in their schema order
//! name contains "Rest" || aliases contains "Rest"
//! controlled_by in ["Fernbrook Empire", "Fellwarden"]
//! leadership                         # a bare field: it has a value
//! house == ""                        # it has none (`!= ""`: it has one)
//! ```
//!
//! A capitalised word on its own is a trait test (`Settlement`). `Trait.field` tests the trait and
//! the field together. A capitalised word before an operator is a field (`House == X` = `house`).
//! Links compare by the note they point at, ignoring case and display text, so `"[[Varne]]"`,
//! `[[Varne|the Varne]]` and `Varne` are all equal. A list field matches if any item does.
//! Pseudo-fields: `name`, `path`, `traits`, `body`, `links` (in the text), `links_to` (in the text
//! or any field). What needs more than the note itself is worked out first, by [`plan`]:
//!
//! ```text
//! owner.city == "[[Varne]]"          # a field of the note that `owner` links to
//! links_in > 20                      # how many notes link to it
//! linked_from == "[[Varne]]"         # the notes Varne links to
//! ```

use std::collections::HashSet;
use std::sync::Arc;

use crate::fm::list_items;
use crate::note::{Note, links, scalar};
use crate::types::Schema;
use crate::vault::{Target, Vault, closest};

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
    /// One of these notes, by path: a test that [`plan`] has worked out, and the query it was.
    Among {
        notes: Arc<HashSet<String>>,
        was: Box<Expr>,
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
            '.' if !in_value(&out) => {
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
                let value = in_value(&out);
                // An apostrophe inside a word is part of it: `Lark's Rest`, `Marcus’ Rest`.
                let inner = |k: usize| {
                    c[k].is_alphanumeric()
                        || c[k] == '_'
                        || c[k] == '-'
                        // `1.5`, `staff/lead`, `12:30` and `C++` are values, and no field has such a name.
                        || (value && matches!(c[k], '.' | '/' | ':' | '+'))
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
            _ if in_value(&out) => {
                return Err(format!(
                    "unexpected '{ch}': put a value with marks in it in quotes, \"like this\""
                ));
            }
            _ => return Err(format!("unexpected '{ch}'")),
        }
    }
    Ok(out)
}

/// Whether what comes next is (more of) a value: only words since the operator, bracket or comma.
fn in_value(before: &[Tok]) -> bool {
    let last = before.iter().rev().find(|t| !matches!(t, Tok::Ident(_)));
    matches!(last, Some(Tok::Op(_) | Tok::LBrack | Tok::Comma))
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
    /// A value: quoted, a `[[link]]`, or bare words (`House Marlow`), which run to the next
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
    /// A field's name of several words, before an operator (`due date == x`) or in quotes, as one word.
    fn joined(&mut self) -> Option<Tok> {
        let words = self.toks[self.pos.min(self.toks.len())..].iter();
        let words: Vec<&str> = (words.map_while(|t| match t {
            Tok::Ident(w) => Some(w.as_str()),
            _ => None,
        }))
        .collect();
        if words.len() > 1 && matches!(self.toks.get(self.pos + words.len()), Some(Tok::Op(_))) {
            let name = words.join(" ");
            self.pos += words.len();
            return Some(Tok::Ident(name));
        }
        match self.next() {
            Some(Tok::Str(s)) if !s.is_empty() && !s.starts_with("[[") => Some(Tok::Ident(s)),
            t => t,
        }
    }
    fn atom(&mut self) -> Result<Expr, String> {
        match self.joined() {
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
                    match self.joined() {
                        Some(Tok::Ident(f)) => (Some(first.clone()), field_name(&f)),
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
        let name = |f: &str| match f.contains(' ') {
            true => format!("\"{f}\""),
            false => f.to_string(),
        };
        match trait_ {
            Some(t) => format!("{}.{}", name(t), name(field)),
            None => name(field),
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
        Expr::Among { was, .. } => to_text(was),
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
        // Links find notes by name, so `[[Races/Korrin/Lowkin/Lowkin|Lowkin]]` is `[[Lowkin]]`.
        Some(l) => crate::note::folded(l.rsplit('/').next().unwrap_or(l).trim()),
        None => crate::note::folded(v.trim()),
    }
}

/// The field `name` inside a note's `field`, if it has it: `address.city`.
fn inner(note: &Note, field: &str, name: &str) -> Vec<(String, String)> {
    let own = note.meta.iter().find(|(k, _)| k.eq_ignore_ascii_case(field));
    let mut all = own.map(|(_, v)| crate::fm::nested(v)).unwrap_or_default();
    all.retain(|(k, _)| k.eq_ignore_ascii_case(name));
    all
}

pub fn values(note: &Note, field: &str) -> Vec<String> {
    match field {
        "name" => vec![note.stem.clone()],
        "path" => vec![note.rel.clone()],
        "traits" | "components" => note.traits.clone(),
        "body" => vec![note.body.clone()],
        "links" => links(&note.body),
        "links_to" if note.field(field).is_none() => {
            let fields = note.meta.iter().map(|(_, v)| v.as_str());
            fields.chain([note.body.as_str()]).flat_map(links).collect()
        }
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
    for c in &note.traits {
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
    let has_trait = |t: &str| note.traits.iter().any(|c| c.eq_ignore_ascii_case(t));
    match e {
        Expr::And(a, b) => matches(a, note, schema) && matches(b, note, schema),
        Expr::Or(a, b) => matches(a, note, schema) || matches(b, note, schema),
        Expr::Not(a) => !matches(a, note, schema),
        Expr::Trait(t) => has_trait(t),
        Expr::Among { notes, .. } => notes.contains(&note.rel),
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
                // Tags are whole words: `salt` finds `#salt` and `#salt/coarse`, not `#salted`.
                Op::Contains if field == "tags" || field == "tag" => {
                    let want = format!("/{}/", norm(&value[0]).trim_matches(['#', '/']));
                    any(&|v| format!("/{}/", norm(v)).contains(&want))
                }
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

/// The fields every note has that aren't in its frontmatter.
pub const PSEUDO: [&str; 11] = [
    "name",
    "path",
    "traits",
    "components",
    "tags",
    "tag",
    "links",
    "links_to",
    "body",
    "links_in",
    "linked_from",
];

/// A query made ready for a vault.
pub struct Plan {
    /// The query, with what needs the other notes worked out: for [`matches`].
    pub expr: Expr,
    /// What in it nothing in the vault answers to, most likely a slip: a trait, field or note that
    /// isn't there. Without a word on it, "no matches" reads as "there are none".
    pub doubts: Vec<String>,
}

/// Make a query ready for `vault`: tests on linked notes (`owner.city`, `links_in`,
/// `linked_from`) are worked out, and what looks like a slip is noted.
pub fn plan(e: Expr, vault: &Vault, schema: Option<&Schema>) -> Plan {
    let known = Known::of(vault, schema);
    let mut doubts = Vec::new();
    let expr = known.ready(e, &mut doubts);
    Plan { expr, doubts }
}

/// Whether [`plan`] has something to work out, and not only to look over.
pub fn needs_plan(e: &Expr) -> bool {
    match e {
        Expr::And(a, b) | Expr::Or(a, b) => needs_plan(a) || needs_plan(b),
        Expr::Not(a) => needs_plan(a),
        Expr::Trait(_) | Expr::Among { .. } => false,
        Expr::Has { field, trait_ } | Expr::Cmp { field, trait_, .. } => {
            trait_.is_some()
                || matches!(field.as_str(), "links_in" | "linked_from" | "links_to")
                || in_folder(e)
        }
    }
}

/// Whether a test names a note by its folder too, as one must where two notes share a name:
/// `owner == [[Old/Vel]]`.
fn in_folder(e: &Expr) -> bool {
    let Expr::Cmp { value, .. } = e else { return false };
    value.iter().any(|v| links(v).iter().any(|l| l.contains('/')))
}

/// How many other notes link to each note.
pub fn links_in(vault: &Vault) -> Vec<usize> {
    let mut count = vec![0; vault.notes.len()];
    let mut last = vec![usize::MAX; vault.notes.len()];
    for i in 0..vault.notes.len() {
        vault.each_linked(i, |to| {
            if to != i && last[to] != i {
                last[to] = i;
                count[to] += 1;
            }
        });
    }
    count
}

/// What a vault's notes and schema have, in lower case.
struct Known<'v> {
    vault: &'v Vault,
    schema: Option<&'v Schema>,
    traits: HashSet<String>,
    fields: HashSet<String>,
}

impl<'v> Known<'v> {
    fn of(vault: &'v Vault, schema: Option<&'v Schema>) -> Self {
        let mut traits: HashSet<String> = HashSet::new();
        let mut fields: HashSet<String> = HashSet::new();
        // Asked first whether it is there, so as not to make a string for every field of every note.
        let add = |set: &mut HashSet<String>, name: &str| {
            if !set.contains(name) {
                set.insert(name.to_lowercase());
            }
        };
        for n in &vault.notes {
            n.traits.iter().for_each(|t| add(&mut traits, t));
            n.meta.iter().for_each(|(k, _)| add(&mut fields, k));
        }
        for (name, t) in schema.iter().flat_map(|s| &s.traits) {
            add(&mut traits, name);
            t.fields.keys().for_each(|f| add(&mut fields, f));
        }
        let common = schema.iter().flat_map(|s| s.common.keys());
        common.for_each(|f| add(&mut fields, f));
        Known {
            vault,
            schema,
            traits,
            fields,
        }
    }

    fn ready(&self, e: Expr, doubts: &mut Vec<String>) -> Expr {
        let mut doubt = |d: String| {
            if !doubts.contains(&d) {
                doubts.push(d);
            }
        };
        let near = |want: &str, names: &HashSet<String>| match self.nearest(want, names) {
            Some(n) => format!(" (did you mean '{n}'?)"),
            None => String::new(),
        };
        match &e {
            Expr::And(..) | Expr::Or(..) | Expr::Not(_) => {
                return match e {
                    Expr::And(a, b) => {
                        Expr::And(self.ready(*a, doubts).into(), self.ready(*b, doubts).into())
                    }
                    Expr::Or(a, b) => Expr::Or(self.ready(*a, doubts).into(), self.ready(*b, doubts).into()),
                    Expr::Not(a) => Expr::Not(self.ready(*a, doubts).into()),
                    e => e,
                };
            }
            Expr::Among { .. } => return e,
            Expr::Trait(t) => {
                if !self.traits.contains(t) {
                    doubt(format!("no note has the trait '{t}'{}", near(t, &self.traits)));
                }
                return e;
            }
            Expr::Has { field, trait_: None } if self.traits.contains(field) => return e,
            Expr::Has { field, trait_ } | Expr::Cmp { field, trait_, .. } => {
                // `owner.city`, where `owner` is a field: the note it links to. A word that names a
                // trait too means both, as it does on its own, unless it has a capital.
                let first = trait_.as_ref().map(|t| t.to_lowercase());
                let is_trait = first.as_ref().is_some_and(|t| self.traits.contains(t));
                let small = trait_
                    .as_ref()
                    .is_some_and(|t| !t.starts_with(char::is_uppercase));
                let through = first
                    .as_ref()
                    .filter(|t| self.fields.contains(*t) && (small || !is_trait));
                if let Some(t) = &first
                    && through.is_none()
                    && !is_trait
                {
                    let all = self.traits.union(&self.fields).cloned().collect();
                    doubt(format!("there is no trait or field '{t}'{}", near(t, &all)));
                    return e;
                }
                let inside = |t: &&String| self.vault.notes.iter().any(|n| !inner(n, t, field).is_empty());
                let nested = first
                    .as_ref()
                    .filter(|t| self.fields.contains(*t))
                    .filter(inside)
                    .is_some();
                if !nested && !self.fields.contains(field) && !PSEUDO.contains(&field.as_str()) {
                    let bare = matches!(e, Expr::Has { trait_: None, .. });
                    let (what, all) = match bare {
                        true => (
                            "trait or field",
                            self.traits.union(&self.fields).cloned().collect(),
                        ),
                        false => ("field", self.fields.clone()),
                    };
                    doubt(format!("no note has the {what} '{field}'{}", near(field, &all)));
                    return e;
                }
                if let Expr::Cmp { op, value, .. } = &e {
                    for v in value {
                        if let Some(d) = self.odd_value(field, *op, v) {
                            doubt(d);
                        }
                    }
                }
                if let Some(t) = through {
                    return self.through(t, &e, is_trait);
                }
            }
        }
        match &e {
            Expr::Has { field, .. } | Expr::Cmp { field, .. } if !self.fields.contains(field) => {
                match field.as_str() {
                    "links_in" => self.by_count(e),
                    "linked_from" => self.linked_from(e),
                    "links_to" => self.links_to(e, None),
                    _ => e,
                }
            }
            Expr::Cmp { field, .. } if in_folder(&e) => {
                let field = field.clone();
                self.links_to(e, Some(&field))
            }
            _ => e,
        }
    }

    fn nearest(&self, want: &str, names: &HashSet<String>) -> Option<String> {
        let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
        names.sort_unstable();
        closest(want, names)
    }

    /// Why nothing can have this value in this field, when that is plain to see.
    fn odd_value(&self, field: &str, op: Op, value: &str) -> Option<String> {
        let want = norm(value);
        if want.is_empty() {
            return None;
        }
        if let Some(name) = links(value).first() {
            return match self.vault.resolve(name) {
                Some(_) => None,
                // One that is only linked to so far can still be asked about.
                None if self.any_value(field, |v| norm(v) == want) => None,
                None => Some(match self.vault.suggest(name) {
                    Some(s) => format!("there is no note '{name}' (did you mean '{s}'?)"),
                    None => format!("there is no note '{name}'"),
                }),
            };
        }
        if PSEUDO.contains(&field) {
            return None;
        }
        let of_kind = |test: &dyn Fn(&crate::types::Field) -> bool| {
            let mut traits = self.schema.iter().flat_map(|s| s.traits.values());
            traits.any(|t| t.fields.get(field).is_some_and(test))
        };
        let listed = of_kind(&|f| f.values.iter().any(|x| x.eq_ignore_ascii_case(&want)));
        match op {
            Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                let number = |v: &str| norm(v).parse::<f64>().is_ok();
                (!listed && !number(value) && self.any_value(field, number))
                    .then(|| format!("'{field}' holds numbers, and '{value}' isn't one"))
            }
            Op::Eq | Op::Ne | Op::In if !listed && !self.any_value(field, |v| norm(v) == want) => {
                let mut had: HashSet<String> = HashSet::new();
                self.any_value(field, |v| {
                    let v = scalar(v.trim());
                    had.insert(links(v).into_iter().next().unwrap_or_else(|| v.to_string()));
                    false
                });
                let traits = self.schema.iter().flat_map(|s| s.traits.values());
                let mut allowed: Vec<&str> = Vec::new();
                for v in traits.filter_map(|t| t.fields.get(field)).flat_map(|f| &f.values) {
                    if !allowed.contains(&v.as_str()) {
                        allowed.push(v);
                    }
                }
                had.extend(allowed.iter().map(|v| v.to_string()));
                let hint = match self.nearest(&want, &had) {
                    Some(near) => format!("did you mean '{near}'?"),
                    None if !allowed.is_empty() => format!("it can be {}", allowed.join(", ")),
                    None => return None,
                };
                Some(format!("no note has '{value}' in '{field}' ({hint})"))
            }
            _ => None,
        }
    }

    fn any_value(&self, field: &str, mut test: impl FnMut(&str) -> bool) -> bool {
        let mut notes = self.vault.notes.iter();
        notes.any(|n| values(n, field).iter().any(|v| test(v)))
    }

    /// The notes whose `field` links to one that passes the rest of the test; and, with `is_trait`,
    /// those that pass it as it stands.
    fn through(&self, field: &str, e: &Expr, is_trait: bool) -> Expr {
        let mut rest = e.clone();
        if let Expr::Has { trait_, .. } | Expr::Cmp { trait_, .. } = &mut rest {
            *trait_ = None;
        }
        // The linked note may be asked for its links in turn.
        let rest = self.ready(rest, &mut Vec::new());
        let passes: Vec<bool> = (self.vault.notes.iter())
            .map(|n| matches(&rest, n, self.schema))
            .collect();
        let name = match e {
            Expr::Has { field, .. } | Expr::Cmp { field, .. } => field.as_str(),
            _ => "",
        };
        self.among(e.clone(), |_, n| {
            // Fields inside the field itself: `address.city`.
            let own = inner(n, field, name);
            if !own.is_empty() {
                let own = Note::from_parts(n.rel.clone(), true, own, 1, String::new());
                return matches(&rest, &own, self.schema);
            }
            if is_trait && matches(e, n, self.schema) {
                return true;
            }
            let texts = values(n, field);
            texts
                .iter()
                .flat_map(|t| links(t))
                .any(|t| matches!(self.vault.resolve(&t), Some(Target::Note(j)) if passes[j]))
        })
    }

    fn by_count(&self, e: Expr) -> Expr {
        let count = links_in(self.vault);
        let (op, value) = match &e {
            Expr::Cmp { op, value, .. } => (*op, value.clone()),
            _ => (Op::Gt, vec!["0".to_string()]),
        };
        let wants: Vec<usize> = value.iter().filter_map(|v| norm(v).parse().ok()).collect();
        self.among(e, |i, _| {
            wants.iter().any(|w| match op {
                Op::Eq | Op::In | Op::Contains => count[i] == *w,
                Op::Ne => count[i] != *w,
                Op::Lt => count[i] < *w,
                Op::Le => count[i] <= *w,
                Op::Gt => count[i] > *w,
                Op::Ge => count[i] >= *w,
            })
        })
    }

    /// The notes that link to the ones named, in `field` or anywhere. As it is where a name is of no
    /// note yet, or the test isn't for a link.
    fn links_to(&self, e: Expr, field: Option<&str>) -> Expr {
        let Expr::Cmp { op, value, .. } = &e else { return e };
        let note = |v: &String| match self.vault.resolve(links(v).first()?) {
            Some(Target::Note(i)) => Some(i),
            _ => None,
        };
        let wanted: Option<Vec<usize>> = value.iter().map(note).collect();
        let (Some(wanted), Op::Eq | Op::Ne | Op::In | Op::Contains) = (wanted, *op) else {
            return e;
        };
        let not = *op == Op::Ne;
        self.among(e, |i, n| {
            let mut hit = false;
            match field {
                Some(f) => {
                    let own = n.meta.iter().find(|(k, _)| k.eq_ignore_ascii_case(f));
                    let text = own.map_or("", |(_, v)| v);
                    self.vault.each_linked_in(i, text, |j| hit |= wanted.contains(&j));
                }
                None => self.vault.each_linked(i, |j| hit |= wanted.contains(&j)),
            }
            hit != not
        })
    }

    fn linked_from(&self, e: Expr) -> Expr {
        let Expr::Cmp { op, value, .. } = &e else {
            let linked = self.vault.linked_to();
            return self.among(e, |i, _| linked[i]);
        };
        let mut to = vec![false; self.vault.notes.len()];
        for v in value {
            let v = scalar(v.trim());
            let name = links(v).first().cloned().unwrap_or_else(|| v.to_string());
            if let Some(Target::Note(i)) = self.vault.resolve(&name) {
                self.vault.each_linked(i, |j| to[j] |= j != i);
            }
        }
        let not = *op == Op::Ne;
        self.among(e, |i, _| to[i] != not)
    }

    fn among(&self, was: Expr, test: impl Fn(usize, &Note) -> bool) -> Expr {
        let notes = self.vault.notes.iter().enumerate();
        let notes = notes.filter(|(i, n)| test(*i, n)).map(|(_, n)| n.rel.clone());
        Expr::Among {
            notes: Arc::new(notes.collect()),
            was: Box::new(was),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_values_of_more_than_letters() {
        let mut v = Vault::empty();
        v.put_many([
            (
                "A.md",
                Some("---\ndue date: 12:30\nscore: -1.5\ntags: [staff/lead]\naddress:\n  city: Leeds\n---\n"),
            ),
            ("C++.md", Some("---\nscore: 2\ntags: [staff]\n---\n")),
        ]);
        for (q, want) in [
            ("\"due date\" == 12:30", "A"),
            ("due date == 12:30", "A"),
            ("\"due date\"", "A"),
            ("score < -1.2", "A"),
            ("score > -1.5 && score <= 2.0", "C++"),
            ("tags contains staff/lead", "A"),
            ("tags contains staff", "A C++"),
            ("name == C++", "C++"),
            ("address.city == Leeds", "A"),
            ("address.city", "A"),
        ] {
            let e = parse(q).unwrap();
            assert_eq!(parse(&to_text(&e)).unwrap(), e, "{q}");
            let p = plan(e, &v, None);
            assert!(p.doubts.is_empty(), "{q}: {:?}", p.doubts);
            let found = v.notes.iter().filter(|n| matches(&p.expr, n, None));
            assert_eq!(
                found.map(|n| n.stem.as_str()).collect::<Vec<_>>().join(" "),
                want,
                "{q}"
            );
        }
        assert!(parse("name == $x").unwrap_err().contains("in quotes"));
    }

    #[test]
    fn a_plan_follows_links_and_names_slips() {
        let mut v = Vault::empty();
        v.put_many([
            (
                "Mill.md",
                Some("---\ncomponents: [place]\nowner: \"[[Vey]]\"\nsize: 3\n---\nBy [[Ford]].\n"),
            ),
            (
                "Ford.md",
                Some("---\ncomponents: [place]\nowner: \"[[Odrin]]\"\n---\nBy [[Mill]].\n"),
            ),
            (
                "Vey.md",
                Some("---\ncomponents: [house]\nseat: \"[[Ford]]\"\n---\n"),
            ),
            (
                "Esk.md",
                Some("---\ncomponents: [person]\nhouse: \"[[Vey]]\"\n---\n"),
            ),
            (
                "Odrin.md",
                Some("---\ncomponents: [house]\n---\nOf [[Mill]], [[Mill]] and [[Ford]].\n"),
            ),
        ]);
        let ask = |q: &str| {
            let p = plan(parse(q).unwrap(), &v, None);
            let found = v.notes.iter().filter(|n| matches(&p.expr, n, None));
            (
                found.map(|n| n.stem.clone()).collect::<Vec<_>>().join(" "),
                p.doubts,
            )
        };
        let clean = |q: &str| {
            let (found, doubts) = ask(q);
            assert!(doubts.is_empty(), "{q}: {doubts:?}");
            found
        };
        assert_eq!(clean("owner.seat == [[Ford]]"), "Mill");
        assert_eq!(clean("owner.seat"), "Mill");
        assert_eq!(clean("place && !owner.seat"), "Ford");
        assert_eq!(
            clean("place.owner == Vey"),
            "Mill",
            "a trait before the dot is still one"
        );
        assert_eq!(
            clean("person && house.seat == Ford"),
            "Esk",
            "a field and a trait: both"
        );
        assert_eq!(clean("House.seat == Ford"), "Vey", "a capital: the trait");
        assert_eq!(clean("links_in >= 3"), "Ford");
        assert_eq!(clean("links_in == 2"), "Mill Vey", "each note counts once");
        assert_eq!(clean("linked_from == [[Odrin]]"), "Mill Ford");
        assert_eq!(clean("links_to == [[Ford]]"), "Mill Vey Odrin");
        assert_eq!(
            clean("links contains [[Ford]]"),
            "Mill Odrin",
            "in the text alone"
        );
        assert_eq!(clean("links_to == [[Mill]] && links_to == [[Ford]]"), "Odrin");

        for (q, said) in [
            (
                "place && ownr == [[Vey]]",
                "no note has the field 'ownr' (did you mean 'owner'?)",
            ),
            (
                "plase",
                "no note has the trait or field 'plase' (did you mean 'place'?)",
            ),
            ("Plase", "no note has the trait 'plase' (did you mean 'place'?)"),
            (
                "owner == [[Odrim]]",
                "there is no note 'Odrim' (did you mean 'Odrin'?)",
            ),
            (
                "owner == Odrim",
                "no note has 'Odrim' in 'owner' (did you mean 'Odrin'?)",
            ),
            (
                "ownr.seat == Ford",
                "there is no trait or field 'ownr' (did you mean 'owner'?)",
            ),
            ("size > big", "'size' holds numbers, and 'big' isn't one"),
        ] {
            assert_eq!(ask(q), (String::new(), vec![said.to_string()]), "{q}");
        }
        assert_eq!(
            to_text(&plan(parse("owner.seat == Ford").unwrap(), &v, None).expr),
            "owner.seat == Ford"
        );
    }

    #[test]
    fn a_tag_is_whole() {
        let has = |text: &str, q: &str| matches(&parse(q).unwrap(), &note(text), None);
        assert!(has("A #salt road.", "tags contains salt"));
        assert!(has("#salt/coarse", "tags contains salt"));
        assert!(has("#trade/salt/coarse", "tags contains salt"));
        assert!(!has("#salted", "tags contains salt"));
    }

    fn note(text: &str) -> Note {
        Note::parse("X/Zelford.md".into(), text)
    }

    #[test]
    fn queries() {
        let n = note(
            "---\ncomponents: [settlement]\nprovince: \"[[Varne|the Varne]]\"\nleadership:\n  - \"[[A]]\"\n  - \"[[B]]\"\nage: 30\nstatus: draft\n---\nSee [[Quen]].\n",
        );
        let q = |s: &str| matches(&parse(s).unwrap(), &n, None);
        assert!(q("Settlement"));
        assert!(!q("Character"));
        assert!(q("Settlement && province == \"[[Varne]]\""));
        assert!(q("province == varne"));
        assert!(q("Province == [[Varne]]"));
        assert!(q("leadership == B && age > 16"));
        assert!(!q("age > 31"));
        assert!(q("Settlement.age >= 30"));
        assert!(!q("Character.age >= 30"));
        assert!(q("leadership in [Z, A]"));
        assert!(q("name contains zel && !status == canon"));
        assert!(q("(Region || Settlement) && links contains quen"));
        assert!(q("leadership && !houses"));
        assert!(parse("Settlement &&").is_err());
    }

    #[test]
    fn bare_words_and_apostrophes() {
        let n = note(
            "---\ncomponents: [character]\nhouse: \"[[House Marlow]]\"\nlocation: \"[[Lark's Rest]]\"\n---\n",
        );
        let q = |s: &str| matches(&parse(s).unwrap(), &n, None);
        assert!(q("house == House Marlow"));
        assert!(q("Character && house == House Marlow && location == Lark's Rest"));
        assert!(q("house in [House Marlow, House Orrin]"));
        assert!(q("house in [[[House Marlow]], [[House Orrin]]]"));
        assert!(!q("house == House Orrin"));
        assert!(q("name == 'Zelford'"));
    }

    #[test]
    fn empty_string_means_no_value() {
        let n = note("---\ncomponents: [character]\nhouse: ''\nparents: []\nrace: \"[[Lowkin]]\"\n---\n");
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
            "Settlement && province == \"[[Varne]]\"",
            "(Region || Feature) && !status == canon",
            "Settlement.size >= town",
            "controlled_by in [\"Fernbrook Empire\", Fellwarden]",
            "!(a || b)",
        ] {
            let e = parse(q).unwrap();
            assert_eq!(parse(&to_text(&e)).unwrap(), e, "{q} -> {}", to_text(&e));
        }
        assert_eq!(
            to_text(&parse("house == House Marlow").unwrap()),
            "house == \"House Marlow\""
        );
    }
}
