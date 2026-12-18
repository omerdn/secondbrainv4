//! The Bugün screen (PRD `H1`–`H7`, T8.5.11): what it asks the server, and the small pure rules
//! of what it says.
//!
//! - The server works out the day (`GET /today`) for the device's calendar date: routines,
//!   overdue and upcoming tasks, running goals, forgotten items, the resume list and the open
//!   work session. The answer is about every object and about sessions, so any change refreshes it.
//! - The tag filter (`E6`) narrows every list; the session glance is no list and stays.
//! - The screen reads the day again when the date turns: [`until_next_day`] says when.

#[cfg(test)]
mod tests;

use std::time::Duration;

use chrono::{DateTime, Days, NaiveDate, TimeZone};

use crate::api::Change;
use crate::contracts::sessions::{Mode, State, TimerView};
use crate::contracts::today::{Today, UpdateHomePreferences};
use crate::state::{Mutation, Query, Topic};
use crate::tags::Filter;

/// The forgotten threshold is whole days between these (`H4`), as the server takes it.
pub const FORGOTTEN_DAYS: std::ops::RangeInclusive<i32> = 1..=365;

/// The day as the server sees it for the device's `day`.
pub fn today(day: NaiveDate) -> Query<Today> {
    Query::new("/today")
        .param("today", day.to_string())
        .about(Topic::Items)
        .about(Topic::Sessions)
}

/// Sets after how many untouched days an active object counts as forgotten (`H4`).
pub fn set_forgotten_days(days: i32) -> Mutation {
    Mutation::new(
        Change::put("/today/preferences").json(&UpdateHomePreferences {
            forgotten_days: days,
        }),
    )
    .affects([Topic::Items])
}

/// A threshold typed in the field: whole days in [`FORGOTTEN_DAYS`], or nothing.
pub fn parse_forgotten_days(text: &str) -> Option<i32> {
    let text = text.trim();
    if text.is_empty() || text.len() > 3 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse()
        .ok()
        .filter(|days| FORGOTTEN_DAYS.contains(days))
}

/// Every list kept to the items the tag filter lets through (`E6`).
pub fn narrowed(today: &Today, filter: &Filter) -> Today {
    Today {
        routines: kept(&today.routines, |routine| filter.keeps(routine.item.id)),
        overdue: kept(&today.overdue, |task| filter.keeps(task.item.id)),
        upcoming: kept(&today.upcoming, |task| filter.keeps(task.item.id)),
        goals: kept(&today.goals, |goal| filter.keeps(goal.item.id)),
        forgotten: kept(&today.forgotten, |item| filter.keeps(item.id)),
        resume: kept(&today.resume, |entry| filter.keeps(entry.item.id)),
        ..today.clone()
    }
}

fn kept<T: Clone>(list: &[T], keep: impl Fn(&T) -> bool) -> Vec<T> {
    list.iter().filter(|entry| keep(entry)).cloned().collect()
}

/// The greeting for the hour of the day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Greeting {
    /// 05:00 to 12:00.
    Morning,
    /// 12:00 to 18:00.
    Day,
    Evening,
}

pub fn greeting(hour: u32) -> Greeting {
    match hour {
        5..=11 => Greeting::Morning,
        12..=17 => Greeting::Day,
        _ => Greeting::Evening,
    }
}

/// The day's work: today's routines and the overdue tasks. A routine counts once complete; an
/// overdue task leaves the list when it is done, so it never counts as done here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

impl Progress {
    /// 0 to 1; a day without work is not "done".
    pub fn share(self) -> f32 {
        if self.total == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let share = self.done as f32 / self.total as f32;
        share
    }
}

pub fn progress(today: &Today) -> Progress {
    Progress {
        done: today
            .routines
            .iter()
            .filter(|routine| routine.day.complete)
            .count(),
        total: today.routines.len() + today.overdue.len(),
    }
}

/// What the line under the greeting says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Summary {
    /// Routines left and overdue tasks.
    Both {
        routines: usize,
        tasks: usize,
    },
    Routines(usize),
    Tasks(usize),
    /// Every routine of the day is complete and nothing is overdue.
    Done,
    /// Nothing planned.
    Empty,
}

pub fn summary(today: &Today) -> Summary {
    let routines = today
        .routines
        .iter()
        .filter(|routine| !routine.day.complete)
        .count();
    let tasks = today.overdue.len();
    match (routines, tasks) {
        (0, 0) if today.routines.is_empty() => Summary::Empty,
        (0, 0) => Summary::Done,
        (routines, 0) => Summary::Routines(routines),
        (0, tasks) => Summary::Tasks(tasks),
        (routines, tasks) => Summary::Both { routines, tasks },
    }
}

/// Days from `today` to `day`; negative in the past.
pub fn days_from(today: NaiveDate, day: NaiveDate) -> i64 {
    (day - today).num_days()
}

/// How long until the date turns where `now` is, and a second more so the new day has begun.
/// A day without a midnight (a time zone change at 00:00) turns at its first hour.
pub fn until_next_day<Zone: TimeZone>(now: &DateTime<Zone>) -> Duration {
    let zone = now.timezone();
    let Some(tomorrow) = now.date_naive().checked_add_days(Days::new(1)) else {
        return Duration::from_secs(3600);
    };
    let start = (0..24).find_map(|hour| {
        let time = tomorrow.and_hms_opt(hour, 0, 0)?;
        zone.from_local_datetime(&time).earliest()
    });
    let Some(start) = start else {
        return Duration::from_secs(3600);
    };
    let left = start
        .signed_duration_since(now)
        .to_std()
        .unwrap_or_default();
    left + Duration::from_secs(1)
}

/// What the open session is doing, for its glance (`H6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glance {
    Running(Mode),
    Paused(Mode),
    /// Stopped, or not started yet.
    Standing,
}

pub fn glance(timer: &TimerView) -> Glance {
    match (timer.state, timer.mode) {
        (State::Running, Some(mode)) => Glance::Running(mode),
        (State::Paused, Some(mode)) => Glance::Paused(mode),
        _ => Glance::Standing,
    }
}
