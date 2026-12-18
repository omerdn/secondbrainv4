//! A +1 and taking it back (`R3`, `R4`, `R7`). The server counts and decides which days may change;
//! afterwards everything about the routine is asked for again.

use chrono::NaiveDate;
use client_core::api::{ApiError, Failure, Submission};
use client_core::contracts::error::ErrorCode;
use client_core::contracts::routines::{RoutineDay, TrackerAmount};
use client_core::i18n::Key;
use client_core::key;
use client_core::routine;
use client_core::state::Store;
use uuid::Uuid;

/// Adds one to `date` of `routine`, with what it writes to the linked trackers (`R14`).
pub(crate) async fn plus(
    store: &Store,
    submission: &mut Submission,
    routine: Uuid,
    date: NaiveDate,
    entries: Vec<TrackerAmount>,
) -> Result<RoutineDay, ApiError> {
    store
        .submit(submission, routine::plus(routine, date, entries))
        .await
}

/// Takes back the user's latest entry on `date`.
pub(crate) async fn undo(
    store: &Store,
    submission: &mut Submission,
    routine: Uuid,
    date: NaiveDate,
) -> Result<RoutineDay, ApiError> {
    store
        .submit(submission, routine::take_back(routine, date))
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
