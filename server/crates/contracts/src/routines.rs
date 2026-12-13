//! Routines: plan, occurrences, rotation, completions, streak.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::items::{Item, TeamPlacementRequest};
use crate::tracking::Aggregation;

/// `POST /routines/{id}/completions` body.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompleteRoutineRequest {
    /// The routine's local day; today when absent. At most 3 days back (R7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub date: Option<NaiveDate>,
    /// How many to add; 1 when absent (R3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub count: Option<i32>,
    /// Amounts for the routine's linked trackers (R14); a tracker left out gets nothing
    /// ("Kaydetme").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub entries: Option<Vec<TrackerAmount>>,
}

/// `DELETE /routines/{id}/completions` query.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct UndoCompletionQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<NaiveDate>,
}

/// `GET /routines/{id}/completions` query: local days, both ends included.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct RoutineDaysQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<NaiveDate>,
}

/// One local day of a routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineDay {
    #[ts(type = "string")]
    pub date: NaiveDate,
    /// Whether the plan has an occurrence on this day.
    pub scheduled: bool,
    pub target: i32,
    /// What was done; partial days count (R4), and it can pass the target.
    pub done: i32,
    /// `done` reached `target` on a scheduled day.
    pub complete: bool,
}

/// What one person did on one day of a shared routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "RoutinePersonDay")]
pub struct PersonDay {
    #[ts(type = "string")]
    pub date: NaiveDate,
    pub user_id: Uuid,
    pub done: i32,
}

/// `GET /routines/{id}/completions/people`: who did what in a range (R5, R6, T3.3.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "RoutinePeopleDays")]
pub struct PeopleDays {
    /// The people responsible for the routine (the owner when nobody is assigned).
    pub responsible: Vec<Uuid>,
    /// Days someone did something, oldest first; within a day, ordered by person.
    pub days: Vec<PersonDay>,
}

/// How a shared routine's day is completed (R5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "RoutineCompletionMode")]
pub enum CompletionMode {
    #[default]
    Pool,
    Individual,
}

impl CompletionMode {
    /// The name on the wire and in the database.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pool => "pool",
            Self::Individual => "individual",
        }
    }

    /// The value with this name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pool" => Some(Self::Pool),
            "individual" => Some(Self::Individual),
            _ => None,
        }
    }
}

/// `PUT /routines/{id}/trackers` body: the trackers the routine writes to from now on.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetRoutineTrackersRequest {
    pub tracker_ids: Vec<Uuid>,
}

/// A tracker the routine writes to, as the caller sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LinkedTracker {
    pub item: Item,
    pub unit: String,
    pub aggregation: Aggregation,
    /// The caller's latest value on it, offered again when they complete the routine (R14).
    #[serde(with = "rust_decimal::serde::str_option")]
    #[ts(type = "string | null")]
    pub last_value: Option<Decimal>,
}

/// An amount for one linked tracker in `POST /routines/{id}/completions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrackerAmount {
    pub tracker_id: Uuid,
    #[serde(with = "rust_decimal::serde::str")]
    #[ts(type = "string")]
    pub value: Decimal,
}

/// `POST /routines` body.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateRoutineRequest {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// IANA time zone; the routine's days end in this zone (R2).
    pub timezone: String,
    /// One RRULE per line (R1).
    pub rrule: String,
    /// 1 when absent (R3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub daily_target: Option<i32>,
    /// Today in the routine's zone when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub start_date: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub end_date: Option<NaiveDate>,
    /// `HH:MM` local times (R13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reminder_times: Option<Vec<String>>,
    /// How a shared routine's day is completed; a shared pool when absent (R5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub completion_mode: Option<CompletionMode>,
    /// Who is responsible rotates between the members (R6); fixed assignees when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rotation: Option<RoutineRotation>,
    /// The team that owns it, with its visibility and people (V12, TK4, T5.1.8); personal
    /// when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<TeamPlacementRequest>,
}

/// `PATCH /routines/{id}` body: only the fields present change, and a `null` end date clears it.
/// The title and description belong to the item (`PATCH /items/{id}`); the plan and daily target
/// change through `POST /routines/{id}/plan` (R11).
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateRoutineRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub timezone: Option<String>,
    #[serde(
        default,
        deserialize_with = "crate::present",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional, type = "string | null")]
    pub end_date: Option<Option<NaiveDate>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reminder_times: Option<Vec<String>>,
    /// R5; past days are read under the new mode too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub completion_mode: Option<CompletionMode>,
    /// R6; `null` goes back to fixed assignees and drops the swaps.
    #[serde(
        default,
        deserialize_with = "crate::present",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional = nullable, as = "Option<RoutineRotation>")]
    pub rotation: Option<Option<RoutineRotation>>,
    /// The turn order: current members, each once. Members left out join at the end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rotation_order: Option<Vec<Uuid>>,
}

/// `POST /routines/{id}/plan` body: opens a new plan version (R11).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChangePlanRequest {
    /// One RRULE per line (R1).
    pub rrule: String,
    /// The current target when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub daily_target: Option<i32>,
    /// Today (or the routine's first day, if later) when absent. Never in the past (R11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub valid_from: Option<NaiveDate>,
}

/// One plan version as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "RoutinePlanVersion")]
pub struct PlanVersionView {
    pub id: Uuid,
    pub rrule: String,
    pub daily_target: i32,
    #[ts(type = "string")]
    pub valid_from: NaiveDate,
    #[ts(type = "string | null")]
    pub valid_to: Option<NaiveDate>,
}

/// A routine as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "Routine")]
pub struct RoutineView {
    pub item: Item,
    pub timezone: String,
    /// The target of the version in force today (the latest one if none is).
    pub daily_target: i32,
    #[ts(type = "string")]
    pub start_date: NaiveDate,
    #[ts(type = "string | null")]
    pub end_date: Option<NaiveDate>,
    /// `HH:MM` local times, in order.
    pub reminder_times: Vec<String>,
    pub completion_mode: CompletionMode,
    /// `null` for fixed assignees (R6).
    pub rotation: Option<RoutineRotation>,
    /// Plan history, oldest first (R11).
    pub versions: Vec<PlanVersionView>,
}

/// When a shared routine's responsible person changes (R6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RoutineRotation {
    /// The next person takes the next occurrence.
    EveryOccurrence,
    /// Everyone keeps all occurrences of their calendar week (Monday first).
    Weekly,
}

impl RoutineRotation {
    /// The name on the wire and in the database.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EveryOccurrence => "every_occurrence",
            Self::Weekly => "weekly",
        }
    }

    /// The value with this name.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "every_occurrence" => Some(Self::EveryOccurrence),
            "weekly" => Some(Self::Weekly),
            _ => None,
        }
    }
}

/// `GET /routines/{id}/rotation` query; the next four weeks from today when absent.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, TS)]
#[ts(export, rename = "RoutineRotationQuery")]
pub struct RotationQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub from: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub to: Option<NaiveDate>,
}

/// `POST /routines/{id}/rotation/swaps` body: the people on the two occurrences trade places.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[ts(export, rename = "RoutineSwapRequest")]
pub struct SwapRequest {
    #[ts(type = "string")]
    pub first: NaiveDate,
    #[ts(type = "string")]
    pub second: NaiveDate,
}

/// One occurrence and who is responsible for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "RoutineAssignment")]
pub struct AssignmentView {
    #[ts(type = "string")]
    pub date: NaiveDate,
    pub user_id: Uuid,
}

/// A routine's rotation over a range of days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "RoutineRotationSchedule")]
pub struct RotationView {
    pub rotation: RoutineRotation,
    /// The people taking turns, first turn first.
    pub members: Vec<Uuid>,
    /// The occurrences in the range, in order, with their responsible person.
    pub assignments: Vec<AssignmentView>,
}

/// `GET /routines/{id}/streak` response.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineStreak {
    /// Consecutive fully completed occurrences up to today (R9).
    pub current: u32,
    /// Today has an occurrence that is not complete yet; it does not break the streak until the
    /// day ends.
    pub today_pending: bool,
}

/// A routine with today's occurrence (H1); it is marked with the completion endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineToday {
    pub item: Item,
    pub timezone: String,
    /// Today in the routine's time zone.
    pub day: RoutineDay,
}

/// A routine's occurrences in a calendar range (PRD C1), as dates of its own time zone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineOccurrences {
    pub item: Item,
    pub timezone: String,
    #[ts(type = "Array<string>")]
    pub dates: Vec<NaiveDate>,
}

/// How well a team kept a routine lately (PRD TK6, T5.2.7): scheduled days of the window and
/// how many of them were complete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineAdherence {
    pub item: Item,
    /// Days of the window with an occurrence.
    pub scheduled: i32,
    /// Of those, days whose target was reached.
    pub complete: i32,
}
