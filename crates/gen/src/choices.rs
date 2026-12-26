//! What a field of a draft could be instead: everything its picker may give, for someone to choose
//! from rather than roll.

use lorewright_core::note::Note;
use serde::{Deserialize, Serialize};
use toml::Value as T;

use crate::generate::{Start, name_picker};
use crate::pick::{has_roll, num, pick_case, rolled, rolled_from, unrolled, weights_of};
use crate::*;

/// A `range` this long or shorter is written out number by number.
const COUNTED: i64 = 40;

/// One value a field could have.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub value: String,
    /// How often it comes up beside the others.
    pub weight: f64,
}

/// What a field could be.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choices {
    pub field: String,
    /// Empty when nothing says what it may be (a name from a grammar, plain text).
    pub choices: Vec<Choice>,
    /// Whether it may have several of them.
    pub several: bool,
    /// Whether it holds links to notes.
    pub links: bool,
    /// The lowest and highest number, for one too long to write out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<[i64; 2]>,
    /// The odds it has a value, when it may be left empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chance: Option<f64>,
}

impl Choices {
    pub fn none(field: &str) -> Self {
        Choices {
            field: field.to_string(),
            ..Default::default()
        }
    }

    /// The lowest and highest, when it is a number that may be any between them.
    pub fn numbers(&self) -> Option<[i64; 2]> {
        let all: Option<Vec<i64>> = self.choices.iter().map(|c| c.value.parse().ok()).collect();
        let all = all.filter(|a| a.len() > 1 && a.windows(2).all(|two| two[0] + 1 == two[1]));
        self.range.or(all.map(|a| [a[0], a[a.len() - 1]]))
    }

    fn offer(&mut self, all: impl IntoIterator<Item = (String, f64)>) {
        for (value, weight) in all {
            let value = value.trim().to_string();
            // A weight of nothing is never rolled.
            if value.is_empty() || weight <= 0.0 {
                continue;
            }
            match self.choices.iter_mut().find(|c| c.value == value) {
                Some(c) => c.weight += weight,
                None => self.choices.push(Choice { value, weight }),
            }
        }
    }

    /// Text typed for this field as its values: split on `;`, and a bare name made a link where the field
    /// holds links.
    pub fn typed(&self, text: &str) -> Vec<String> {
        let values = text.split(';').map(str::trim).filter(|v| !v.is_empty());
        let linked = |v: &str| match self.links && !v.contains("[[") {
            true => format!("[[{v}]]"),
            false => v.to_string(),
        };
        values.map(linked).collect()
    }
}

impl Generator<'_, '_> {
    /// What `field` of `made`, a draft of this request, could be instead, going by the rest of the draft
    /// as it is.
    pub fn choices(&mut self, req: &Request, made: &Draft, field: &str) -> Result<Choices, String> {
        self.look_round(req);
        let Start {
            preset, src, pickers, ..
        } = self.start(req)?;
        let mut out = Choices::none(field);
        let picker = match field {
            "name" => name_picker(&preset),
            _ => pickers.into_iter().find(|(f, _)| f == field).map(|(_, p)| p),
        };
        let kind = (self.world.schema()).and_then(|s| {
            let own = preset.makes.iter().filter_map(|t| s.traits.get(t));
            own.filter_map(|t| t.fields.get(field)).next()
        });
        out.links = kind.is_some_and(|k| k.kind.contains("link"));
        if let Some(p) = &picker {
            out.chance = crate::options::odds(p);
            self.offered(p, made, src.as_ref(), &mut out)?;
        }
        // Nothing picks it (it was passed on, or is left to the user): its type may still say.
        if out.choices.is_empty()
            && out.range.is_none()
            && let Some(k) = kind
        {
            out.several = k.kind.starts_with("list");
            out.offer(k.values.iter().map(|v| (v.clone(), 1.0)));
            if out.links && !k.to.is_empty() {
                let mut notes = self.world.query(&k.to.join(" || "))?;
                // A word in a query also finds the notes with a field of that name.
                notes.retain(|n| k.to.iter().any(|t| n.is_a(t)));
                notes.sort_by_key(|n| n.stem.to_lowercase());
                out.offer(notes.iter().map(|n| (format!("[[{}]]", n.stem), 1.0)));
            }
        }
        Ok(out)
    }

    /// Add what a picker may give. Its `else` is offered too where it might be used.
    pub(crate) fn offered(
        &mut self,
        p: &T,
        d: &Draft,
        src: Option<&Note>,
        out: &mut Choices,
    ) -> Result<(), String> {
        let before = out.choices.len();
        let mut decided = false;
        self.offered_by(p, d, src, out, &mut decided)?;
        let may_fail = p.get("chance").and_then(num).is_some_and(|c| c < 1.0);
        let none = out.choices.len() == before && out.range.is_none();
        if let Some(e) = p.get("else")
            && (may_fail || (none && !decided))
        {
            self.offered(e, d, src, out)?;
        }
        Ok(())
    }

    fn offered_by(
        &mut self,
        p: &T,
        d: &Draft,
        src: Option<&Note>,
        out: &mut Choices,
        decided: &mut bool,
    ) -> Result<(), String> {
        let field = out.field.clone();
        let one = |v: String| [(v, 1.0)];
        match p {
            T::String(s) if matches!(s.as_str(), "ask" | "blank" | "") => return Ok(()),
            T::String(s) => {
                let all = vec![(s.clone(), 1.0)];
                out.offer(self.filled(all, 1.0, d, src, &field));
                return Ok(());
            }
            T::Array(_) => {
                out.offer(self.filled(weights_of(p), 1.0, d, src, &field));
                return Ok(());
            }
            T::Table(_) => {}
            other => {
                out.offer(one(other.to_string()));
                return Ok(());
            }
        }
        let text = |k: &str| p.get(k).and_then(T::as_str);
        let times = self.times(p, d, src);
        // `n = 2` or `n = [1, 3]`.
        let several = match p.get("n") {
            Some(T::Array(a)) => a.last().and_then(T::as_integer).unwrap_or(1) > 1,
            n => n.and_then(T::as_integer).unwrap_or(1) > 1,
        };
        if let (Some(on), Some(cases)) = (text("on"), p.get("cases").and_then(T::as_table)) {
            let vals = self.values_of(on, d, src);
            if let Some(c) = pick_case(cases, &vals) {
                *decided = true;
                self.offered(&c.clone(), d, src, out)?;
            }
        } else if p.get("range").is_some() {
            if let Some((lo, hi)) = self.bounds(p, d, src, &field)? {
                match hi - lo < COUNTED {
                    true => out.offer((lo..=hi).map(|n| (n.to_string(), 1.0))),
                    false => out.range = Some([lo, hi]),
                }
            }
        } else if let Some(v) = p.get("value") {
            match v {
                T::Array(_) => {
                    out.several = true;
                    out.offer(self.filled(weights_of(v), times, d, src, &field));
                }
                T::String(_) => out.offer(self.filled(weights_of(v), times, d, src, &field)),
                v => out.offer(one(v.to_string())),
            }
        } else if let Some(t) = p.get("table") {
            let all = self.allowed(p, weights_of(t), d, src);
            out.offer(self.filled(all, times, d, src, &field));
        } else if text("copy").is_some() {
            let mut whole = p.clone();
            if let T::Table(t) = &mut whole {
                // All there is to copy, and not the one it would choose.
                out.several |= t.remove("one").and_then(|v| v.as_bool()) != Some(true);
                t.retain(|k, _| k == "copy");
            }
            if let crate::generate::Picked::Values(v) = self.pick_one(&whole, d, src, &field)? {
                out.several &= v.len() > 1;
                out.offer(v.into_iter().map(|v| (v, 1.0)));
            }
        } else if let Some(q) = text("query") {
            out.several |= several;
            out.offer(self.found(p, q, d, src, &field)?);
        } else if let Some(l) = text("group") {
            // Whichever it is, it is one of the list's groups.
            let list = self.gens.lists.get(&l.to_lowercase());
            let list = list.ok_or_else(|| format!("no list called '{l}'"))?;
            out.offer(list.groups.keys().map(|g| (g.clone(), 1.0)));
        } else if text("cost").is_some() {
            if let crate::generate::Picked::Values(v) = self.pick_one(p, d, src, &field)? {
                out.offer(v.into_iter().map(|v| (v, 1.0)));
            }
        } else if let Some(t) = p.get("pick") {
            out.several |= several;
            let all = self.allowed(p, weights_of(t), d, src);
            out.offer(self.filled(all, times, d, src, &field));
        } else if let Some(l) = text("list") {
            out.several |= several;
            let (all, _) = self.listed(p, l, d, src, &field)?;
            let all = self.allowed(p, all, d, src);
            out.offer(self.filled(all, times, d, src, &field));
        }
        Ok(())
    }

    /// Entries as they would be written. One the field already holds keeps the numbers it was rolled
    /// with, and the others show the same ones each time they are asked for.
    fn filled(
        &self,
        all: Vec<(String, f64)>,
        times: f64,
        d: &Draft,
        src: Option<&Note>,
        field: &str,
    ) -> Vec<(String, f64)> {
        let fill = |text: &str| self.fill(text, d, src);
        let held = d.get(field).map(Vec::as_slice).unwrap_or_default();
        let one = |(entry, weight): (String, f64)| {
            if !has_roll(&entry) {
                return (fill(&entry), weight);
            }
            if let Some(v) = held.iter().find(|v| rolled_from(&entry, v, fill)) {
                return (v.clone(), weight);
            }
            let mut rng = Rng::new(pipeline::mix(0, &entry));
            (fill(&rolled(&entry, times, &mut rng)), weight)
        };
        all.into_iter().map(one).collect()
    }
}

impl List {
    /// Every entry with its weight, in the order the file has them. A number left to the dice shows as
    /// its range.
    pub fn choices(&self) -> Vec<Choice> {
        let weight = |v: &String| self.weights.get(v).copied().unwrap_or(1.0);
        let all = self.entries().into_iter().map(|(value, _)| Choice {
            weight: weight(&value),
            value: unrolled(&value),
        });
        all.collect()
    }

    /// `n` different entries by weight, one at most of each axis.
    pub fn roll(&self, rng: &mut Rng, n: usize) -> Vec<String> {
        let weight = |v: &String| self.weights.get(v).copied().unwrap_or(1.0);
        let all: Vec<(String, f64)> = (self.entries().into_iter().map(|(v, _)| v))
            .map(|v| (v.clone(), weight(&v)))
            .collect();
        let groups: Vec<Vec<String>> = self.axes.values().cloned().collect();
        let got = crate::generate::several(rng, &all, n, &groups);
        got.iter().map(|v| rolled(v, 1.0, rng)).collect()
    }
}
