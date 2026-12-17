//! A +1 and taking it back (`R3`, `R4`, `R7`). The server counts and decides which days may change;
//! afterwards everything about the routine is asked for again.

use chrono::NaiveDate;
use client_core::api::{ApiError, Change, Failure, Submission};
use client_core::contracts::error::ErrorCode;
use client_core::contracts::routines::{CompleteRoutineRequest, RoutineDay, TrackerAmount};
use client_core::i18n::Key;
use client_core::key;
use client_core::state::{Mutation, Store, Topic};
use uuid::Uuid;

/// Adds one to `date` of `routine`, with what it writes to the linked trackers (`R14`).
pub(crate) async fn plus(
    store: &Store,
    submission: &mut Submission,
    routine: Uuid,
    date: NaiveDate,
    entries: Vec<TrackerAmount>,
) -> Result<RoutineDay, ApiError> {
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
    let change = Change::post(format!("/routines/{routine}/completions")).json(&body);
    store
        .submit(submission, Mutation::new(change).affects(topics))
        .await
}

/// Takes back the user's latest entry on `date`.
pub(crate) async fn undo(
    store: &Store,
    submission: &mut Submission,
    routine: Uuid,
    date: NaiveDate,
) -> Result<RoutineDay, ApiError> {
    let change =
        Change::delete(format!("/routines/{routine}/completions")).query("date", date.to_string());
    store
        .submit(
            submission,
            // Undoing deletes the tracker entries too (`R14`).
            Mutation::new(change).affects([
                Topic::Item(routine),
                Topic::Items,
                Topic::kind("tracker"),
            ]),
        )
        .await
}

/// What to say when a mark was refused: a day too far back (`R7`), no right, or anything else.
pub(crate) fn problem(error: &ApiError) -> Key {
    match error.failure {
        Failure::Server(ErrorCode::ValidationFailed) => key!("routines.tooOld"),
        Failure::Server(ErrorCode::Forbidden) => key!("tasks.notAllowed"),
        _ => key!("routines.markFailed"),
    }
}
