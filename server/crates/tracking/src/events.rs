//! Domain events published by `tracking` (outbox, ADR-0007).

use chrono::{DateTime, NaiveDate, Utc};
use kernel::DomainEvent;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// An entry was added with a note (T3). Published in the entry's transaction; `notebooks` adds
/// the note to the item's process page as a dated line and links it back with
/// [`crate::TrackerEntries::link_note`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryNoted {
    pub entry_id: Uuid,
    pub item_id: Uuid,
    pub user_id: Uuid,
    pub local_date: NaiveDate,
    pub note: String,
}

impl DomainEvent for EntryNoted {
    const EVENT_TYPE: &'static str = "tracking.entry_noted";
}

/// An amount to write to a tracker linked to a routine (R14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutineEntryValue {
    pub tracker_id: Uuid,
    #[serde(with = "rust_decimal::serde::str")]
    pub value: Decimal,
}

/// Someone completed a routine and gave amounts for its linked trackers (R14). Published by
/// `routines` in the completion's transaction; `tracking` writes one entry per tracker, carrying
/// `completion_id` (the routine's own entry), so a repeated delivery writes nothing new.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutineCompletionLogged {
    pub routine_id: Uuid,
    pub completion_id: Uuid,
    pub user_id: Uuid,
    /// The completed day: a back-dated completion writes entries on that day (R7).
    pub local_date: NaiveDate,
    pub occurred_at: DateTime<Utc>,
    pub values: Vec<RoutineEntryValue>,
}

impl DomainEvent for RoutineCompletionLogged {
    const EVENT_TYPE: &'static str = "routine.completion_logged";
}

/// A routine completion was taken back (R14); the entries written for it are deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutineCompletionUndone {
    pub routine_id: Uuid,
    pub completion_id: Uuid,
}

impl DomainEvent for RoutineCompletionUndone {
    const EVENT_TYPE: &'static str = "routine.completion_undone";
}
