//! The home screen, the calendar and the team dashboard.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::goals::{ActiveGoal, GoalSpan};
use crate::items::Item;
use crate::notebooks::StatusLine;
use crate::routines::{RoutineAdherence, RoutineOccurrences, RoutineToday};
use crate::sessions::TimerView;
use crate::tasks::{DatedTask, DueTask};

/// `GET /calendar` query: calendar days, both ends included.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CalendarQuery {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

/// What a range of calendar days holds (C1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Calendar {
    #[ts(type = "string")]
    pub from: NaiveDate,
    #[ts(type = "string")]
    pub to: NaiveDate,
    /// Tasks whose start or due date, or the days between, touch the range.
    pub tasks: Vec<DatedTask>,
    /// Routines with their occurrences in the range, as dates of their own time zone.
    pub routines: Vec<RoutineOccurrences>,
    /// Goals whose range overlaps it.
    pub goals: Vec<GoalSpan>,
}

/// `GET /teams/{id}/dashboard`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TeamDashboard {
    #[ts(type = "string")]
    pub today: NaiveDate,
    pub goals: Vec<ActiveGoal>,
    pub routines: Vec<RoutineAdherence>,
    /// Days the adherence covers.
    pub adherence_days: u32,
    pub overdue: Vec<DueTask>,
}

/// The user's Today settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HomePreferences {
    pub forgotten_days: i32,
}

/// `PUT /today/preferences` body.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct UpdateHomePreferences {
    pub forgotten_days: i32,
}

/// `GET /today` query.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct TodayQuery {
    /// The caller's local day; the server's UTC day when absent. Within a day of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub today: Option<NaiveDate>,
}

/// An item to pick up again, with the latest line of its process page (H5, S3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResumeItem {
    pub item: Item,
    pub line: Option<StatusLine>,
}

/// The open work session at a glance (H6); clients count the time from `server_time`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SessionGlance {
    pub id: Uuid,
    pub timer: TimerView,
    #[ts(type = "string")]
    pub server_time: DateTime<Utc>,
}

/// What the Today screen shows (H1–H6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Today {
    #[ts(type = "string")]
    pub today: NaiveDate,
    /// Routines scheduled today, each in its own time zone (H1).
    pub routines: Vec<RoutineToday>,
    /// Unfinished tasks due before today, oldest due first (H2).
    pub overdue: Vec<DueTask>,
    /// Unfinished tasks due today or in the next days (H2).
    pub upcoming: Vec<DueTask>,
    /// Goals running today, ending soonest first (H3).
    pub goals: Vec<ActiveGoal>,
    /// Active items untouched for `forgotten_days`, longest untouched first (H4).
    pub forgotten: Vec<Item>,
    pub forgotten_days: i32,
    /// Most recently touched items with their status lines (H5).
    pub resume: Vec<ResumeItem>,
    /// The open work session, if any (H6).
    pub session: Option<SessionGlance>,
}
