//! The Routines screen and a routine's detail (T8.5.3, PRD `R3`–`R5`, `R7`–`R10`, `R15`): what to
//! read, the plan in words, the last seven days, which days may be marked and who did what on a
//! shared routine. No Slint here.
//!
//! A routine's days are in its own time zone, which only the server knows how to read: its
//! answer without a range ends with the routine's today, and every other day is counted from it.
//! Counts, streaks and limits all come from the server (`R4`, `R5`, `R7`, `R9`).
//!
//! [`form`] is for creating a routine and changing its plan, [`turns`] for how a shared one is
//! completed and for the linked trackers (T8.5.4).

pub mod form;
pub mod turns;

use chrono::{Days, NaiveDate};
use uuid::Uuid;

use crate::api::Change;
use crate::contracts::items::{Item, ItemFilter, ItemMembers};
use crate::contracts::page::Page;
use crate::contracts::routines::{
    CompleteRoutineRequest, CompletionMode, PeopleDays, PlanVersionView, RoutineDay,
    RoutineRotation, RoutineStreak, RoutineView, TrackerAmount,
};
use crate::state::{Mutation, Query, Topic};

/// Adds one to `date` of `routine`, with what it writes to the linked trackers (`R3`, `R4`,
/// `R14`); the server answers the day as it now stands.
pub fn plus(routine: Uuid, date: NaiveDate, entries: Vec<TrackerAmount>) -> Mutation {
    let mut topics = vec![Topic::Item(routine), Topic::Items];
    if !entries.is_empty() {
        topics.push(Topic::kind("tracker"));
        topics.extend(entries.iter().map(|entry| Topic::Item(entry.tracker_id)));
    }
    let body = CompleteRoutineRequest {
        date: Some(date),
        count: None,
        // A tracker left out gets nothing ("Kaydetme").
        entries: (!entries.is_empty()).then_some(entries),
    };
    Mutation::new(Change::post(format!("/routines/{routine}/completions")).json(&body))
        .affects(topics)
}

/// Takes back the user's latest entry on `date` (`R7`), with its tracker entries (`R14`).
pub fn take_back(routine: Uuid, date: NaiveDate) -> Mutation {
    let change =
        Change::delete(format!("/routines/{routine}/completions")).query("date", date.to_string());
    Mutation::new(change).affects([Topic::Item(routine), Topic::Items, Topic::kind("tracker")])
}

/// Days on a card's strip, today included (`R15`).
pub const STRIP_DAYS: usize = 7;
/// How many days back a day may be marked (`R7`). Only to offer the button: the server decides.
pub const BACKDATE_DAYS: u64 = 3;
/// Weeks of the detail's heat map, the current one included (`R8`).
pub const HEAT_WEEKS: u32 = 15;

/// The user's routines, newest first as the server lists them.
pub fn routines() -> Query<Page<Item>> {
    let filter = ItemFilter {
        kinds: Some(vec!["routine".to_owned()]),
        ..ItemFilter::default()
    };
    Query::new("/items/filter")
        .param("filter", serde_json::to_string(&filter).unwrap_or_default())
        .param("limit", "200")
        .about(Topic::kind("routine"))
}

/// A routine with its plan.
pub fn routine(id: Uuid) -> Query<RoutineView> {
    Query::new(format!("/routines/{id}")).about(Topic::Item(id))
}

/// The last 30 days, ending with the routine's today.
pub fn recent(id: Uuid) -> Query<Vec<RoutineDay>> {
    Query::new(format!("/routines/{id}/completions")).about(Topic::Item(id))
}

/// The days from `from` to `to`, both included.
pub fn days(id: Uuid, from: NaiveDate, to: NaiveDate) -> Query<Vec<RoutineDay>> {
    Query::new(format!("/routines/{id}/completions"))
        .param("from", from.to_string())
        .param("to", to.to_string())
        .about(Topic::Item(id))
}

/// The current streak (`R9`, `R10`).
pub fn streak(id: Uuid) -> Query<RoutineStreak> {
    Query::new(format!("/routines/{id}/streak")).about(Topic::Item(id))
}

/// Who did what from `from` to `to` (`R5`).
pub fn people(id: Uuid, from: NaiveDate, to: NaiveDate) -> Query<PeopleDays> {
    Query::new(format!("/routines/{id}/completions/people"))
        .param("from", from.to_string())
        .param("to", to.to_string())
        .about(Topic::Item(id))
}

/// The routine's members: more than one makes it shared.
pub fn members(id: Uuid) -> Query<ItemMembers> {
    Query::new(format!("/items/{id}/members")).about(Topic::Item(id))
}

/// The routine's today: the last day of [`recent`].
pub fn today_of(days: &[RoutineDay]) -> Option<RoutineDay> {
    days.last().copied()
}

/// The strip's days, oldest first, ending with today (`R15`).
pub fn strip(days: &[RoutineDay]) -> &[RoutineDay] {
    &days[days.len().saturating_sub(STRIP_DAYS)..]
}

/// Whether `date` may be marked on `today`: up to [`BACKDATE_DAYS`] back, never ahead (`R7`).
pub fn may_mark(date: NaiveDate, today: NaiveDate) -> bool {
    date <= today && today.checked_sub_days(Days::new(BACKDATE_DAYS)) <= Some(date)
}

/// The routine takes marks: it is not archived or deleted.
pub fn is_live(item: &Item) -> bool {
    item.archived_at.is_none() && item.deleted_at.is_none()
}

/// The plan in force on `today`, or the last one.
pub fn current_plan(versions: &[PlanVersionView], today: NaiveDate) -> Option<&PlanVersionView> {
    versions
        .iter()
        .find(|version| {
            version.valid_from <= today && version.valid_to.is_none_or(|to| today <= to)
        })
        .or_else(|| versions.last())
}

/// What the page says about today across the routines planned for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodayState {
    /// Nothing is planned today.
    None,
    NotStarted,
    /// `done` of `total` are complete.
    Partly {
        done: usize,
        total: usize,
    },
    AllDone,
}

/// The day's state from each routine's today.
pub fn today_state(todays: &[RoutineDay]) -> TodayState {
    let planned: Vec<&RoutineDay> = todays.iter().filter(|day| day.scheduled).collect();
    let total = planned.len();
    let done = planned.iter().filter(|day| day.complete).count();
    if total == 0 {
        TodayState::None
    } else if done == total {
        TodayState::AllDone
    } else if planned.iter().any(|day| day.done > 0) {
        TodayState::Partly { done, total }
    } else {
        TodayState::NotStarted
    }
}

/// A +1 that turned `before` into `after` finished the day.
pub fn finished_the_day(before: &RoutineDay, after: &RoutineDay) -> bool {
    before.date == after.date && !before.complete && after.complete
}

// ---- The plan in words (`R1`) ----

/// How often a rule repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// One RRULE line as the routine form writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub frequency: Frequency,
    pub interval: u32,
    /// Monday is 0.
    pub weekdays: Vec<u32>,
    /// Below zero counts from the month's end.
    pub month_days: Vec<i32>,
    pub months: Vec<u32>,
}

const WEEKDAY_CODES: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

fn rule(line: &str) -> Option<Rule> {
    let mut frequency = None;
    let mut rule = Rule {
        frequency: Frequency::Daily,
        interval: 1,
        weekdays: Vec::new(),
        month_days: Vec::new(),
        months: Vec::new(),
    };
    for part in line.split(';') {
        let (key, value) = part.split_once('=')?;
        let list = value.split(',').filter(|value| !value.is_empty());
        match key {
            "FREQ" => {
                frequency = Some(match value {
                    "DAILY" => Frequency::Daily,
                    "WEEKLY" => Frequency::Weekly,
                    "MONTHLY" => Frequency::Monthly,
                    "YEARLY" => Frequency::Yearly,
                    _ => return None,
                });
            }
            "INTERVAL" => rule.interval = value.parse().ok().filter(|interval| *interval >= 1)?,
            "BYDAY" => {
                rule.weekdays = list
                    .map(|code| {
                        WEEKDAY_CODES
                            .iter()
                            .position(|known| *known == code)
                            .and_then(|at| u32::try_from(at).ok())
                    })
                    .collect::<Option<_>>()?;
            }
            "BYMONTHDAY" => {
                rule.month_days = list.map(|day| day.parse().ok()).collect::<Option<_>>()?
            }
            "BYMONTH" => {
                rule.months = list
                    .map(|month| month.parse().ok())
                    .collect::<Option<_>>()?
            }
            _ => return None,
        }
    }
    rule.frequency = frequency?;
    Some(rule)
}

/// One rule per non-blank line; `None` if a line is not one the routine form writes.
pub fn parse_rules(rrule: &str) -> Option<Vec<Rule>> {
    let rules: Vec<Rule> = rrule
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(rule)
        .collect::<Option<_>>()?;
    (!rules.is_empty()).then_some(rules)
}

/// A plan as it is said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Every `n` days.
    Daily(u32),
    /// Every `n` weeks on these weekdays, Monday 0.
    Weekly(u32, Vec<u32>),
    /// Every `n` months on these days; below zero is the month's last day.
    Monthly(u32, Vec<i32>),
    /// Every `n` years on these (month, day)s.
    Yearly(u32, Vec<(u32, i32)>),
    /// Rules that do not fit one sentence.
    Custom,
}

/// The plan of `rrule`, for one sentence.
pub fn plan(rrule: &str) -> Plan {
    let Some(rules) = parse_rules(rrule) else {
        return Plan::Custom;
    };
    let first = &rules[0];
    let same = rules
        .iter()
        .all(|rule| rule.frequency == first.frequency && rule.interval == first.interval);
    if !same || (first.frequency != Frequency::Yearly && rules.len() > 1) {
        return Plan::Custom;
    }
    match first.frequency {
        Frequency::Daily => Plan::Daily(first.interval),
        Frequency::Weekly => Plan::Weekly(first.interval, first.weekdays.clone()),
        Frequency::Monthly => Plan::Monthly(first.interval, first.month_days.clone()),
        Frequency::Yearly => Plan::Yearly(
            first.interval,
            rules
                .iter()
                .flat_map(|rule| {
                    rule.months
                        .iter()
                        .flat_map(|month| rule.month_days.iter().map(move |day| (*month, *day)))
                })
                .collect(),
        ),
    }
}

// ---- Shared routines (`R5`) ----

/// How a shared routine's day is completed, as one choice: turns are a pool with a rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completion {
    /// One counter, whoever does it.
    Pool,
    /// Everyone their own target.
    Individual,
    /// In turns (`R6`).
    Turns,
}

pub fn completion(mode: CompletionMode, rotation: Option<RoutineRotation>) -> Completion {
    match (mode, rotation) {
        (CompletionMode::Individual, _) => Completion::Individual,
        (CompletionMode::Pool, None) => Completion::Pool,
        (CompletionMode::Pool, Some(_)) => Completion::Turns,
    }
}

/// The Turkish distributive suffix of a whole number: "3'er", "2'şer", "6'şar".
pub fn distributive_tr(number: u32) -> String {
    const UNITS: [&str; 10] = ["", "er", "şer", "er", "er", "er", "şar", "şer", "er", "ar"];
    const TENS: [&str; 10] = ["", "ar", "şer", "ar", "ar", "şer", "ar", "er", "er", "ar"];
    let suffix = if !number.is_multiple_of(10) {
        UNITS[(number % 10) as usize]
    } else if !number.is_multiple_of(100) {
        TENS[((number % 100) / 10) as usize]
    } else {
        "er"
    };
    format!("{number}'{suffix}")
}

/// One person on one day of a shared routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub user: Uuid,
    pub done: i32,
    /// One of the routine's responsible people.
    pub responsible: bool,
}

/// Who did what on `date` (`R5`): every responsible person, even with nothing done, then anyone
/// else who added something; each group in `order`, the others after.
pub fn lines_on(days: &PeopleDays, date: NaiveDate, order: &[Uuid]) -> Vec<Line> {
    let done_by = |user: Uuid| {
        days.days
            .iter()
            .filter(|day| day.date == date && day.user_id == user)
            .map(|day| day.done)
            .sum::<i32>()
    };
    let rank = |user: &Uuid| {
        order
            .iter()
            .position(|known| known == user)
            .unwrap_or(order.len())
    };
    let mut responsible = days.responsible.clone();
    responsible.sort_by_key(|user| (rank(user), *user));
    let mut others: Vec<Uuid> = days
        .days
        .iter()
        .filter(|day| day.date == date && !days.responsible.contains(&day.user_id))
        .map(|day| day.user_id)
        .collect();
    others.sort_by_key(|user| (rank(user), *user));
    others.dedup();
    responsible
        .into_iter()
        .map(|user| (user, true))
        .chain(others.into_iter().map(|user| (user, false)))
        .map(|(user, responsible)| Line {
            user,
            done: done_by(user),
            responsible,
        })
        .collect()
}

#[cfg(test)]
mod tests;
