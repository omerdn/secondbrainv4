//! What the charts draw (T8.3.6): the shade of a heat map day (PRD `R8`), the state of a day in the
//! week strip (`R15`), the days of a year's grid, and the height of a bar (`K3`). Pure functions; the
//! components in `crates/ui/slint/components/charts.slint` only draw what they are given.

use chrono::{Datelike, Days, NaiveDate};

/// How many weeks a year's heat map shows, the current one included.
pub const YEAR_WEEKS: u32 = 53;

/// The shade of a heat map day. Days without an occurrence have their own shape (`Off`), a full day
/// a mark of its own, so the states are not told apart by color alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeatLevel {
    /// No occurrence was planned.
    Off,
    /// Planned, nothing done.
    None,
    /// Less than a third done.
    Low,
    /// Less than two thirds done.
    Middle,
    /// More, but not all.
    High,
    /// All done.
    Full,
}

/// The share of the day's target that was done, from 0 to 1 (`R4`: partial days count).
pub fn share(done: u32, target: u32) -> f32 {
    if target == 0 {
        return if done > 0 { 1.0 } else { 0.0 };
    }
    (f64::from(done) / f64::from(target)).min(1.0) as f32
}

/// The square gets darker with the day's share (`R8`); a full day is always the darkest.
pub fn heat_level(scheduled: bool, done: u32, target: u32) -> HeatLevel {
    if !scheduled {
        return HeatLevel::Off;
    }
    let share = share(done, target);
    if share >= 1.0 {
        HeatLevel::Full
    } else if share <= 0.0 {
        HeatLevel::None
    } else if share < 1.0 / 3.0 {
        HeatLevel::Low
    } else if share < 2.0 / 3.0 {
        HeatLevel::Middle
    } else {
        HeatLevel::High
    }
}

/// A day of the last seven (`R15`): each has its own shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripState {
    /// A check.
    Full,
    /// A box filled as far as was done.
    Partial,
    /// An empty box.
    Missed,
    /// A dash: no occurrence that day.
    Off,
}

/// The state of a day in the week strip.
pub fn strip_state(scheduled: bool, done: u32, target: u32) -> StripState {
    match heat_level(scheduled, done, target) {
        HeatLevel::Off => StripState::Off,
        HeatLevel::Full => StripState::Full,
        HeatLevel::None => StripState::Missed,
        HeatLevel::Low | HeatLevel::Middle | HeatLevel::High => StripState::Partial,
    }
}

/// The days of a heat map: columns of seven, Monday first, from `first` to `today`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    /// A Monday.
    pub first: NaiveDate,
    /// `today` included; the rest of the last column stays empty.
    pub days: u32,
}

impl Grid {
    /// `weeks` columns ending with the week of `today`.
    pub fn ending(today: NaiveDate, weeks: u32) -> Self {
        let monday = today - Days::new(u64::from(today.weekday().num_days_from_monday()));
        let first = monday - Days::new(7 * u64::from(weeks.max(1) - 1));
        let days = u32::try_from((today - first).num_days() + 1).unwrap_or(u32::MAX);
        Self { first, days }
    }

    /// A year: [`YEAR_WEEKS`] columns.
    pub fn year(today: NaiveDate) -> Self {
        Self::ending(today, YEAR_WEEKS)
    }

    /// The day at `index`, in the order the cells are given.
    pub fn day(self, index: u32) -> Option<NaiveDate> {
        (index < self.days).then(|| self.first + Days::new(u64::from(index)))
    }

    /// The columns where a month begins, with the month (1–12), for the labels above. A month whose
    /// first day is not in the grid gets no label; nor does the first column if the month starts
    /// fewer than two weeks later, so labels do not run into each other.
    pub fn months(self) -> Vec<(u32, u32)> {
        let mut marks = Vec::new();
        for index in 0..self.days {
            let Some(day) = self.day(index) else { break };
            if day.day() == 1 {
                marks.push((index / 7, day.month()));
            }
        }
        if let (Some(&(first, _)), Some(start)) = (marks.first(), self.day(0))
            && first >= 2
        {
            marks.insert(0, (0, start.month()));
        }
        marks
    }
}

/// How high each bar is, from 0 to 1 of the highest value; `None` stays a day without a value.
/// Values below zero count as zero.
pub fn bar_shares(values: &[Option<f64>]) -> Vec<Option<f32>> {
    let highest = values.iter().flatten().copied().fold(0.0_f64, f64::max);
    values
        .iter()
        .map(|value| {
            value.map(|value| {
                if highest > 0.0 && value > 0.0 {
                    (value / highest).min(1.0) as f32
                } else {
                    0.0
                }
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
