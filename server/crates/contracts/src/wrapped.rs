//! The yearly and monthly look back.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::notifications::WeeklySummary;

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
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WrappedQuery {
    pub period: WrappedPeriod,
}

/// The Wrapped of a finished period (OZ2, OZ3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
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
