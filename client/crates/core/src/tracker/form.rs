//! The new tracker form (`K1`, `K5`, `T1`): one screen. A preset sets the direction and the
//! aggregation; the period, the target and the unit are written like a sentence, "Her hafta en az
//! 3 kez". What each field needs is checked here, and what is sent is built here.

use chrono::NaiveDate;
use rust_decimal::Decimal;

use super::{PeriodKind, Preset, create_request, parse_amount};
use crate::contracts::tracking::{Aggregation, CreateTrackerRequest, Direction, Period};

/// A field of the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Title,
    Unit,
    Target,
    RangeStart,
    RangeEnd,
}

/// What is wrong with a field, said next to it (`UX2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Required,
    InvalidNumber,
    Positive,
    InvalidDay,
    EndBeforeStart,
}

/// What the form holds; what is typed stays as it was typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub description: String,
    pub unit: String,
    pub target: String,
    pub period: PeriodKind,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
    pub direction: Direction,
    pub aggregation: Aggregation,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            unit: String::new(),
            target: String::new(),
            period: PeriodKind::Month,
            start: None,
            end: None,
            direction: Direction::Increase,
            aggregation: Aggregation::Sum,
        }
    }
}

impl Draft {
    /// The preset the settings are, or none after a change under "Gelişmiş".
    pub fn preset(&self) -> Option<Preset> {
        Preset::of(self.direction, self.aggregation)
    }

    /// Takes a preset. A count is in "kez" (`count_unit`) unless a unit was written.
    pub fn choose(&mut self, preset: Preset, count_unit: &str) {
        (self.direction, self.aggregation) = preset.settings();
        if preset == Preset::Count && self.unit.trim().is_empty() {
            count_unit.clone_into(&mut self.unit);
        }
    }

    /// The target as typed, if it is a number.
    pub fn target(&self) -> Option<Decimal> {
        parse_amount(&self.target)
    }

    /// The period, if its dates are there.
    pub fn period(&self) -> Option<Period> {
        Some(match self.period {
            PeriodKind::Day => Period::Day,
            PeriodKind::Week => Period::Week,
            PeriodKind::Month => Period::Month,
            PeriodKind::Total => Period::Total,
            PeriodKind::Range => Period::Range {
                start: self.start?,
                end: self.end?,
            },
        })
    }

    /// What is wrong, field by field.
    pub fn check(&self) -> Vec<(Field, Problem)> {
        let mut problems = Vec::new();
        if self.title.trim().is_empty() {
            problems.push((Field::Title, Problem::Required));
        }
        if self.unit.trim().is_empty() {
            problems.push((Field::Unit, Problem::Required));
        }
        if self.target.trim().is_empty() {
            problems.push((Field::Target, Problem::Required));
        } else {
            match self.target() {
                None => problems.push((Field::Target, Problem::InvalidNumber)),
                Some(target) if target <= Decimal::ZERO => {
                    problems.push((Field::Target, Problem::Positive));
                }
                Some(_) => {}
            }
        }
        if self.period == PeriodKind::Range {
            if self.start.is_none() {
                problems.push((Field::RangeStart, Problem::InvalidDay));
            }
            match (self.start, self.end) {
                (_, None) => problems.push((Field::RangeEnd, Problem::InvalidDay)),
                (Some(start), Some(end)) if end < start => {
                    problems.push((Field::RangeEnd, Problem::EndBeforeStart));
                }
                _ => {}
            }
        }
        problems
    }

    /// What `POST /trackers` sends; only once [`Draft::check`] finds nothing.
    pub fn request(&self) -> Option<CreateTrackerRequest> {
        if !self.check().is_empty() {
            return None;
        }
        Some(create_request(
            &self.title,
            &self.description,
            &self.unit,
            self.target()?,
            self.period()?,
            self.direction,
            self.aggregation,
        ))
    }
}
