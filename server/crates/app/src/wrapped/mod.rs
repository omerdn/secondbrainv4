//! Wrapped: the visual summary of the finished week, month and year (PRD OZ2–OZ6, T7.3.1).
//!
//! The period is read with the weekly summary's own reader ([`WeeklySummaries::read`]) and
//! summarized with its own [`crate::weekly::summarize`] (OZ3: one calculation for both). On top
//! of that come the completed tasks and the longest streak of the period. Everything is read
//! through the modules' services **as the user**, so only what they see counts (V1–V12). The
//! shareable image is drawn on the device (OZ6); `own` tells it which titles it may show (OZ4).

pub mod http;

use std::collections::HashSet;

use chrono::{DateTime, Datelike, Days, Months, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use items::{ActivityFilter, ActivityKind};
use kernel::{AppError, PageRequest};
use notifications::WeeklySummary;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::weekly::{PeriodReading, WeeklySummaries, previous_week, timezone};

/// Which finished period a Wrapped covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WrappedPeriod {
    Week,
    Month,
    Year,
}

/// The query of `GET /wrapped`.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct WrappedQuery {
    pub period: WrappedPeriod,
}

/// The Wrapped of a finished period (OZ2, OZ3).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Wrapped {
    pub period: WrappedPeriod,
    #[ts(type = "string")]
    pub start: NaiveDate,
    #[ts(type = "string")]
    pub end: NaiveDate,
    /// Tasks the user completed in the period, each counted once.
    pub tasks_completed: u32,
    /// Routine days completed, out of the scheduled ones.
    pub routine_days_done: u32,
    pub routine_days_scheduled: u32,
    /// The longest run of completed occurrences within the period, over all routines.
    pub longest_streak: u32,
    /// The routine of that run.
    pub longest_streak_routine: Option<Uuid>,
    /// Routines, goals and Work Session time, computed exactly like the weekly summary.
    pub summary: WeeklySummary,
    /// Items above the user owns personally: only their titles may go on the image (OZ4).
    pub own: Vec<Uuid>,
    /// Nothing happened: no card is shown.
    pub empty: bool,
}

/// The last finished `period` before `now`, in the user's time zone `tz` (inclusive dates).
#[must_use]
pub fn previous_period(
    now: DateTime<Utc>,
    tz: Tz,
    period: WrappedPeriod,
) -> (NaiveDate, NaiveDate) {
    let today = now.with_timezone(&tz).date_naive();
    match period {
        WrappedPeriod::Week => previous_week(now, tz),
        WrappedPeriod::Month => {
            let this_month = today.with_day(1).unwrap_or(today);
            let start = this_month
                .checked_sub_months(Months::new(1))
                .unwrap_or(this_month);
            (start, this_month.pred_opt().unwrap_or(this_month))
        }
        WrappedPeriod::Year => {
            let year = today.year() - 1;
            let start = NaiveDate::from_ymd_opt(year, 1, 1).unwrap_or(today);
            let end = NaiveDate::from_ymd_opt(year, 12, 31).unwrap_or(today);
            (start, end)
        }
    }
}

/// The UTC moment local midnight of `date` begins in `tz` (the earliest one around DST).
#[must_use]
pub fn day_start(date: NaiveDate, tz: Tz) -> DateTime<Utc> {
    let local = date.and_time(NaiveTime::MIN);
    tz.from_local_datetime(&local)
        .earliest()
        // A zone that skips midnight: the first moment of the day is an hour later.
        .or_else(|| {
            tz.from_local_datetime(&(local + chrono::Duration::hours(1)))
                .earliest()
        })
        .map_or_else(|| Utc.from_utc_datetime(&local), |t| t.with_timezone(&Utc))
}

/// The longest run of completed scheduled days in `days` (by date). Days without an
/// occurrence do not break a run, a missed occurrence does (R9).
#[must_use]
pub fn longest_run(days: &[routines::RoutineDay]) -> u32 {
    let mut sorted: Vec<&routines::RoutineDay> = days.iter().filter(|d| d.scheduled).collect();
    sorted.sort_by_key(|d| d.date);
    let (mut best, mut run) = (0u32, 0u32);
    for day in sorted {
        if day.complete {
            run = run.saturating_add(1);
            best = best.max(run);
        } else {
            run = 0;
        }
    }
    best
}

/// The Wrapped of a reading (OZ2, OZ3). Pure: no clock, no I/O.
#[must_use]
pub fn wrap(period: WrappedPeriod, reading: &PeriodReading, completed_tasks: &[Uuid]) -> Wrapped {
    let mut summary = reading.summarize();
    // A reminder of what is untouched belongs to the weekly e-mail, not to a celebration.
    summary.forgotten.clear();
    let (start, end) = reading.range;
    let in_range = |date: NaiveDate| date >= start && date <= end;
    let mut longest = (0u32, None);
    for routine in &reading.routines {
        let days: Vec<routines::RoutineDay> = routine
            .days
            .iter()
            .filter(|d| in_range(d.date))
            .cloned()
            .collect();
        let run = longest_run(&days);
        if run > longest.0 {
            longest = (run, Some(routine.id));
        }
    }
    let routine_days_done = summary.routines.iter().map(|r| r.done_days).sum();
    let routine_days_scheduled = summary.routines.iter().map(|r| r.scheduled_days).sum();
    let tasks: HashSet<Uuid> = completed_tasks.iter().copied().collect();
    let tasks_completed = u32::try_from(tasks.len()).unwrap_or(u32::MAX);
    let empty = tasks_completed == 0
        && routine_days_done == 0
        && summary.work_minutes == 0
        && summary.goals.iter().all(|g| g.actual_percent == 0);
    let shown: HashSet<Uuid> = summary
        .routines
        .iter()
        .map(|r| r.routine_id)
        .chain(summary.goals.iter().map(|g| g.goal_id))
        .chain(summary.sessions.iter().filter_map(|s| s.item_id))
        .collect();
    let mut own: Vec<Uuid> = reading
        .own
        .iter()
        .copied()
        .filter(|id| shown.contains(id))
        .collect();
    own.sort_unstable();
    own.dedup();
    Wrapped {
        period,
        start,
        end,
        tasks_completed,
        routine_days_done,
        routine_days_scheduled,
        longest_streak: longest.0,
        longest_streak_routine: longest.1,
        summary,
        own,
        empty,
    }
}

/// Builds Wrapped for the user, reading through [`WeeklySummaries`].
#[derive(Clone)]
pub struct WrappedService {
    pub summaries: WeeklySummaries,
}

impl WrappedService {
    /// The Wrapped of the last finished `period` for `user`.
    ///
    /// # Errors
    /// [`AppError::Internal`]; [`AppError::Unauthenticated`] once the user is gone.
    pub async fn wrapped(&self, user: Uuid, period: WrappedPeriod) -> Result<Wrapped, AppError> {
        let s = &self.summaries;
        let profile = s
            .identity
            .current_user(identity::UserId::from_uuid(user))
            .await?;
        let tz = timezone(&profile.timezone);
        let range = previous_period(s.clock.now(), tz, period);
        let reading = s.read(user, range).await?;
        let completed = self.completed_tasks(user, range, tz).await?;
        Ok(wrap(period, &reading, &completed))
    }

    /// Tasks the user completed in `range`, among the items they still see (V9).
    async fn completed_tasks(
        &self,
        user: Uuid,
        (start, end): (NaiveDate, NaiveDate),
        tz: Tz,
    ) -> Result<Vec<Uuid>, AppError> {
        let until = day_start(end.checked_add_days(Days::new(1)).unwrap_or(end), tz);
        let filter = ActivityFilter {
            team_ids: None,
            people: Some(vec![user]),
            kinds: Some(vec![ActivityKind::Completed]),
            since: Some(day_start(start, tz)),
            until: Some(until),
        };
        let mut page = PageRequest {
            limit: kernel::pagination::MAX_LIMIT,
            cursor: None,
        };
        let mut tasks = Vec::new();
        loop {
            let found = self
                .summaries
                .items
                .filtered_activity(user, &filter, &page)
                .await?;
            tasks.extend(
                found
                    .items
                    .iter()
                    .filter(|a| a.item_kind == "task")
                    .map(|a| a.item_id),
            );
            match found.next_cursor {
                Some(cursor) => page.cursor = Some(cursor),
                None => break,
            }
        }
        Ok(tasks)
    }
}

#[cfg(test)]
mod tests;
