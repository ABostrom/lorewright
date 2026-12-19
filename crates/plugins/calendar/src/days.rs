//! Day maths on a vault's calendar: which day a date is, what weekday, which festivals, how the
//! moons stand, and adding or counting days. Every year has the calendar's months, so a year is
//! as long as its months added up (no leap days).
//!
//! A day is counted on the absolute year count the timeline uses; ages that number their own years
//! only change how a date is written ([`Days::text`]).

use lorewright_timeline::{Age, Calendar, Festival, Moon, world};

/// One day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day {
    /// The year on the absolute count.
    pub year: i64,
    /// Month index, from 0.
    pub month: usize,
    /// Day of the month, from 1.
    pub day: u32,
}

/// How a moon stands on a day.
#[derive(Debug, Clone, PartialEq)]
pub struct Phase {
    /// 0 new, 0.5 full, back to 1.
    pub at: f64,
    pub name: &'static str,
}

/// Units for [`Days::add`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Day,
    Week,
    Month,
    Year,
}

impl Unit {
    pub fn parse(s: &str) -> Option<Unit> {
        match s.trim().to_lowercase().trim_end_matches('s') {
            "day" | "d" => Some(Unit::Day),
            "week" | "w" => Some(Unit::Week),
            "month" | "m" => Some(Unit::Month),
            "year" | "y" => Some(Unit::Year),
            _ => None,
        }
    }
}

/// A calendar, ready for day maths. Needs months: [`Days::new`] says why not otherwise.
pub struct Days<'a> {
    pub cal: &'a Calendar,
    year_len: i64,
    /// Ordinal days of each moon's chosen full day.
    full: Vec<i64>,
}

impl<'a> Days<'a> {
    /// `full_days` gives, for each moon, the day it was full (from its `full` date), if known.
    pub fn new(cal: &'a Calendar, full_days: Vec<Option<Day>>) -> Result<Days<'a>, String> {
        if cal.months.is_empty() || cal.months.iter().all(|m| m.days == 0) {
            return Err(
                "the calendar has no months: add [[month]] entries to .lorewright/calendar.toml".into(),
            );
        }
        let mut d = Days {
            cal,
            year_len: cal.year_days() as i64,
            full: Vec::new(),
        };
        d.full = (0..cal.moons.len())
            .map(|k| {
                full_days
                    .get(k)
                    .copied()
                    .flatten()
                    .map(|x| d.ordinal(x))
                    .unwrap_or(0)
            })
            .collect();
        Ok(d)
    }

    pub fn year_len(&self) -> i64 {
        self.year_len
    }

    fn before(&self, month: usize) -> i64 {
        self.cal.months[..month.min(self.cal.months.len())]
            .iter()
            .map(|m| m.days as i64)
            .sum()
    }

    /// Days since the first day of year 0 (negative before it).
    pub fn ordinal(&self, d: Day) -> i64 {
        d.year * self.year_len + self.before(d.month) + d.day as i64 - 1
    }

    /// The day `n` days after the first day of year 0.
    pub fn from_ordinal(&self, n: i64) -> Day {
        let year = n.div_euclid(self.year_len);
        let mut left = n.rem_euclid(self.year_len);
        for (m, mo) in self.cal.months.iter().enumerate() {
            if left < mo.days as i64 {
                return Day {
                    year,
                    month: m,
                    day: left as u32 + 1,
                };
            }
            left -= mo.days as i64;
        }
        Day {
            year,
            month: self.cal.months.len() - 1,
            day: self.cal.months.last().map(|m| m.days).unwrap_or(1),
        }
    }

    /// The day a year number with a fraction falls on (the timeline's way of holding a date).
    pub fn from_years(&self, y: f64) -> Day {
        let year = y.floor();
        let n = ((y - year) * self.year_len as f64).round() as i64;
        self.from_ordinal(year as i64 * self.year_len + n.min(self.year_len - 1))
    }

    /// The day as a year with a fraction, for the timeline.
    pub fn to_years(&self, d: Day) -> f64 {
        d.year as f64 + (self.before(d.month) + d.day as i64 - 1) as f64 / self.year_len as f64
    }

    /// The day in the world's words: `2A 450 Thaw 3`.
    pub fn text(&self, ages: &[Age], d: Day) -> String {
        format!(
            "{} {} {}",
            world(ages, &[], d.year as f64),
            self.cal.months[d.month].name,
            d.day
        )
    }

    /// Its weekday, when the calendar has weeks.
    pub fn weekday(&self, d: Day) -> Option<&'a str> {
        let w = &self.cal.weekdays;
        if w.is_empty() {
            return None;
        }
        let first = w
            .iter()
            .position(|x| x.eq_ignore_ascii_case(&self.cal.first_weekday))
            .unwrap_or(0) as i64;
        Some(&w[(self.ordinal(d) + first).rem_euclid(w.len() as i64) as usize])
    }

    /// Its day of the year, from 1.
    pub fn day_of_year(&self, d: Day) -> i64 {
        self.before(d.month) + d.day as i64
    }

    pub fn festivals(&self, d: Day) -> Vec<&'a Festival> {
        let month = &self.cal.months[d.month].name;
        self.cal
            .festivals
            .iter()
            .filter(|f| f.month.eq_ignore_ascii_case(month) && f.day == d.day)
            .collect()
    }

    /// How each moon stands on the day.
    pub fn moons(&self, d: Day) -> Vec<(&'a Moon, Phase)> {
        let n = self.ordinal(d);
        self.cal
            .moons
            .iter()
            .zip(&self.full)
            .filter(|(m, _)| m.cycle > 0.0)
            .map(|(m, &full)| {
                // Full is half way round from new.
                let at = (((n - full) as f64 / m.cycle) + 0.5).rem_euclid(1.0);
                (
                    m,
                    Phase {
                        at,
                        name: phase_name(at),
                    },
                )
            })
            .collect()
    }

    /// `n` units after `d` (before, when negative). A month or year step keeps the day of the
    /// month, or the month's last day when it is shorter.
    pub fn add(&self, d: Day, n: i64, unit: Unit) -> Day {
        match unit {
            Unit::Day => self.from_ordinal(self.ordinal(d) + n),
            Unit::Week => {
                let w = self.cal.weekdays.len().max(1) as i64;
                self.from_ordinal(self.ordinal(d) + n * w)
            }
            Unit::Month | Unit::Year => {
                let months = self.cal.months.len() as i64;
                let step = if unit == Unit::Month { n } else { n * months };
                let total = d.year * months + d.month as i64 + step;
                let (year, month) = (total.div_euclid(months), total.rem_euclid(months) as usize);
                let day = d.day.min(self.cal.months[month].days.max(1));
                Day { year, month, day }
            }
        }
    }

    /// Days from `a` to `b` (negative when `b` comes first).
    pub fn between(&self, a: Day, b: Day) -> i64 {
        self.ordinal(b) - self.ordinal(a)
    }
}

/// The usual eight names for where a moon is in its cycle (0 new, 0.5 full).
pub fn phase_name(at: f64) -> &'static str {
    const NAMES: [&str; 8] = [
        "new",
        "waxing crescent",
        "first quarter",
        "waxing gibbous",
        "full",
        "waning gibbous",
        "last quarter",
        "waning crescent",
    ];
    NAMES[((at * 8.0 + 0.5).floor() as usize) % 8]
}

/// A small picture of the phase, for a calendar cell: filled where the moon is lit, so it reads on
/// a dark page as well as a light one (emoji moons draw a new moon as a solid disc in many fonts).
/// Lit on the right while waxing, on the left while waning.
pub fn phase_glyph(at: f64) -> &'static str {
    const G: [&str; 8] = ["○", "◔", "◑", "◕", "●", "◕", "◐", "◔"];
    G[((at * 8.0 + 0.5).floor() as usize) % 8]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cal() -> Calendar {
        Calendar::from_text(
            r#"
weekdays = ["One", "Two", "Three", "Four", "Five"]
first_weekday = "Three"
[[month]]
name = "Frost"
days = 30
[[month]]
name = "Thaw"
days = 31
[[month]]
name = "Short"
days = 10
[[festival]]
name = "Lantern Night"
month = "Thaw"
day = 31
[[moon]]
name = "Pale"
cycle = 20
"#,
        )
        .unwrap()
    }

    #[test]
    fn ordinals_round_trip() {
        let c = cal();
        let d = Days::new(&c, vec![None]).unwrap();
        assert_eq!(d.year_len(), 71);
        for n in [-200i64, -1, 0, 1, 29, 30, 60, 61, 70, 71, 500] {
            assert_eq!(d.ordinal(d.from_ordinal(n)), n, "{n}");
        }
        let x = Day {
            year: 3,
            month: 1,
            day: 31,
        };
        assert_eq!(d.from_years(d.to_years(x)), x);
        assert_eq!(d.day_of_year(x), 61);
    }

    #[test]
    fn weekdays_festivals_moons() {
        let c = cal();
        let d = Days::new(&c, vec![None]).unwrap();
        let first = Day {
            year: 0,
            month: 0,
            day: 1,
        };
        assert_eq!(d.weekday(first), Some("Three"));
        assert_eq!(
            d.weekday(Day {
                year: 0,
                month: 0,
                day: 3
            }),
            Some("Five")
        );
        assert_eq!(
            d.weekday(Day {
                year: 0,
                month: 0,
                day: 4
            }),
            Some("One")
        );
        assert_eq!(d.weekday(d.from_ordinal(-1)), Some("Two"));
        assert_eq!(
            d.festivals(Day {
                year: 9,
                month: 1,
                day: 31
            })[0]
                .name,
            "Lantern Night"
        );
        assert_eq!(d.moons(first)[0].1.name, "full");
        assert_eq!(d.moons(d.from_ordinal(10))[0].1.name, "new");
        assert_eq!(d.moons(d.from_ordinal(15))[0].1.name, "first quarter");
    }

    #[test]
    fn adding_and_counting() {
        let c = cal();
        let d = Days::new(&c, vec![None]).unwrap();
        let x = Day {
            year: 5,
            month: 1,
            day: 31,
        };
        assert_eq!(
            d.add(x, 1, Unit::Month),
            Day {
                year: 5,
                month: 2,
                day: 10
            }
        );
        assert_eq!(
            d.add(x, 2, Unit::Month),
            Day {
                year: 6,
                month: 0,
                day: 30
            }
        );
        assert_eq!(
            d.add(x, -1, Unit::Year),
            Day {
                year: 4,
                month: 1,
                day: 31
            }
        );
        assert_eq!(
            d.add(x, 1, Unit::Day),
            Day {
                year: 5,
                month: 2,
                day: 1
            }
        );
        assert_eq!(d.add(x, 2, Unit::Week), d.add(x, 10, Unit::Day));
        assert_eq!(d.between(x, d.add(x, 100, Unit::Day)), 100);
        assert!(Days::new(&Calendar::default(), vec![]).is_err());
    }
}
