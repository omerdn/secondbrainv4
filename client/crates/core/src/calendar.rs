//! The calendar (PRD `C1`, T8.5.8): task dates, routine occurrences and goal ranges in day, week
//! and month views. Days are calendar dates: the server sends each as the date it is in its own
//! time zone, so only the user's today depends on the clock. Weeks start on Monday. Everything here
//! is pure, so the views only lay out what these return.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, Months, NaiveDate, TimeDelta, TimeZone, Utc};
use uuid::Uuid;

use crate::contracts::items::Item;
use crate::contracts::today::Calendar;
use crate::state::{Query, Topic};
use crate::tags::Filter;

/// The views, in the order of the switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    Day,
    Week,
    #[default]
    Month,
}

impl View {
    pub const ALL: [Self; 3] = [Self::Day, Self::Week, Self::Month];

    pub fn at(index: i32) -> Option<Self> {
        usize::try_from(index)
            .ok()
            .and_then(|index| Self::ALL.get(index).copied())
    }

    pub fn index(self) -> i32 {
        match self {
            Self::Day => 0,
            Self::Week => 1,
            Self::Month => 2,
        }
    }
}

/// The calendar of `from..=to`, refreshed when any object changes.
pub fn calendar(from: NaiveDate, to: NaiveDate) -> Query<Calendar> {
    Query::new("/calendar")
        .param("from", from.to_string())
        .param("to", to.to_string())
        .about(Topic::Items)
}

/// The user's day at `now` in `zone`: the device's zone in the app. Late in the evening in Istanbul
/// is already tomorrow in UTC, and a summer-time change does not move the day.
pub fn today_in<Zone: TimeZone>(now: DateTime<Utc>, zone: &Zone) -> NaiveDate {
    now.with_timezone(zone).date_naive()
}

fn add_days(day: NaiveDate, days: i64) -> NaiveDate {
    day.checked_add_signed(TimeDelta::days(days)).unwrap_or(day)
}

/// The Monday of `day`'s week.
pub fn start_of_week(day: NaiveDate) -> NaiveDate {
    add_days(day, -i64::from(day.weekday().num_days_from_monday()))
}

fn start_of_month(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap_or(day)
}

fn end_of_month(day: NaiveDate) -> NaiveDate {
    start_of_month(day)
        .checked_add_months(Months::new(1))
        .map_or(day, |next| add_days(next, -1))
}

/// The days a view shows around `anchor`, both ends included; a month is whole weeks, so at most
/// 42 days, within the server's 62.
pub fn range(view: View, anchor: NaiveDate) -> (NaiveDate, NaiveDate) {
    match view {
        View::Day => (anchor, anchor),
        View::Week => {
            let from = start_of_week(anchor);
            (from, add_days(from, 6))
        }
        View::Month => {
            let last = end_of_month(anchor);
            let to = add_days(last, 6 - i64::from(last.weekday().num_days_from_monday()));
            (start_of_week(start_of_month(anchor)), to)
        }
    }
}

/// The anchor one step back (`-1`) or forward (`1`); a month step lands on the 1st.
pub fn shift(view: View, anchor: NaiveDate, step: i32) -> NaiveDate {
    match view {
        View::Day => add_days(anchor, step.into()),
        View::Week => add_days(anchor, 7 * i64::from(step)),
        View::Month => {
            let first = start_of_month(anchor);
            let by = Months::new(step.unsigned_abs());
            let moved = if step < 0 {
                first.checked_sub_months(by)
            } else {
                first.checked_add_months(by)
            };
            moved.unwrap_or(first)
        }
    }
}

/// Every day of `from..=to`.
pub fn days(from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
    from.iter_days().take_while(|day| *day <= to).collect()
}

/// What a day holds, in the order a day lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryKind {
    TaskDue,
    TaskOn,
    TaskStart,
    Routine,
    GoalStart,
    GoalEnd,
}

impl EntryKind {
    /// What the item is: `task`, `routine` or `goal`.
    pub fn of(self) -> &'static str {
        match self {
            Self::TaskDue | Self::TaskOn | Self::TaskStart => "task",
            Self::Routine => "routine",
            Self::GoalStart | Self::GoalEnd => "goal",
        }
    }
}

/// One thing on one day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: EntryKind,
    pub id: Uuid,
    /// `task`, `routine` or `goal`, as the server named it.
    pub item_kind: String,
    pub title: String,
    /// A task whose subtasks are all done.
    pub done: bool,
}

impl Entry {
    fn new(kind: EntryKind, item: &Item, done: bool) -> Self {
        Self {
            kind,
            id: item.id,
            item_kind: item.kind.clone(),
            title: item.title.clone(),
            done,
        }
    }

    fn order(&self) -> (EntryKind, String, Uuid) {
        (self.kind, self.title.to_lowercase(), self.id)
    }
}

/// The entries of each day of `from..=to`: a routine on each occurrence, a task on its start and
/// due days (one entry when they are the same or one is missing), a goal on its first and last
/// day. What runs through a day without starting or ending is listed apart ([`running_on`]).
pub fn entries_by_day(
    calendar: &Calendar,
    from: NaiveDate,
    to: NaiveDate,
) -> BTreeMap<NaiveDate, Vec<Entry>> {
    let mut by_day: BTreeMap<NaiveDate, Vec<Entry>> = days(from, to)
        .into_iter()
        .map(|day| (day, Vec::new()))
        .collect();
    let mut add = |day: NaiveDate, entry: Entry| {
        if let Some(entries) = by_day.get_mut(&day) {
            entries.push(entry);
        }
    };
    for routine in &calendar.routines {
        for day in &routine.dates {
            add(*day, Entry::new(EntryKind::Routine, &routine.item, false));
        }
    }
    for task in &calendar.tasks {
        let entry = |kind| Entry::new(kind, &task.item, task.done);
        match (task.start_date, task.due_date) {
            (Some(start), Some(due)) if start != due => {
                add(start, entry(EntryKind::TaskStart));
                add(due, entry(EntryKind::TaskDue));
            }
            (_, Some(due)) => add(due, entry(EntryKind::TaskDue)),
            (Some(start), None) => add(start, entry(EntryKind::TaskOn)),
            (None, None) => {}
        }
    }
    for goal in &calendar.goals {
        add(
            goal.start_date,
            Entry::new(EntryKind::GoalStart, &goal.item, false),
        );
        if goal.end_date != goal.start_date {
            add(
                goal.end_date,
                Entry::new(EntryKind::GoalEnd, &goal.item, false),
            );
        }
    }
    for entries in by_day.values_mut() {
        entries.sort_by_cached_key(Entry::order);
    }
    by_day
}

/// A task or a goal that runs through a day or a range without starting or ending in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub id: Uuid,
    /// `task` or `goal`.
    pub item_kind: String,
    pub title: String,
    pub done: bool,
}

fn running(mut found: Vec<Running>) -> Vec<Running> {
    found.sort_by_cached_key(|running| {
        (
            running.item_kind.clone(),
            running.title.to_lowercase(),
            running.id,
        )
    });
    found
}

/// Tasks and goals that start before `from` and end after `to`: no day of the range shows them.
pub fn running_through(calendar: &Calendar, from: NaiveDate, to: NaiveDate) -> Vec<Running> {
    running(spans(calendar, |start, end| start < from && end > to))
}

/// Tasks and goals that started before `day` and end after it.
pub fn running_on(calendar: &Calendar, day: NaiveDate) -> Vec<Running> {
    running(spans(calendar, |start, end| start < day && day < end))
}

fn spans(calendar: &Calendar, holds: impl Fn(NaiveDate, NaiveDate) -> bool) -> Vec<Running> {
    let tasks = calendar.tasks.iter().filter_map(|task| {
        let (start, due) = (task.start_date?, task.due_date?);
        holds(start, due).then(|| Running {
            id: task.item.id,
            item_kind: task.item.kind.clone(),
            title: task.item.title.clone(),
            done: task.done,
        })
    });
    let goals = calendar
        .goals
        .iter()
        .filter(|goal| holds(goal.start_date, goal.end_date))
        .map(|goal| Running {
            id: goal.item.id,
            item_kind: goal.item.kind.clone(),
            title: goal.item.title.clone(),
            done: false,
        });
    tasks.chain(goals).collect()
}

/// The calendar narrowed by the tag filter (`E6`).
pub fn narrowed(calendar: &Calendar, filter: &Filter) -> Calendar {
    Calendar {
        from: calendar.from,
        to: calendar.to,
        tasks: calendar
            .tasks
            .iter()
            .filter(|task| filter.keeps(task.item.id))
            .cloned()
            .collect(),
        routines: calendar
            .routines
            .iter()
            .filter(|routine| filter.keeps(routine.item.id))
            .cloned()
            .collect(),
        goals: calendar
            .goals
            .iter()
            .filter(|goal| filter.keeps(goal.item.id))
            .cloned()
            .collect(),
    }
}
