//! The calendar (PRD C1, T2.7.3): task dates, routine occurrences and goal ranges in a range of
//! calendar days, from the modules that own them (ADR-0007). Only what the caller can view.

use chrono::NaiveDate;
use kernel::{AppError, FieldError, FieldErrorCode, ValidationErrors};
use uuid::Uuid;

pub use contracts::today::{Calendar, CalendarQuery};

use crate::service::TodayService;

/// Longest range one request covers: a month view with the weeks around it.
pub const MAX_CALENDAR_DAYS: i64 = 62;
/// Most entries of one kind in a range.
pub const CALENDAR_LIMIT: usize = 500;

/// # Errors
/// [`AppError::Validation`] for `to` before `from` or a range over [`MAX_CALENDAR_DAYS`].
pub fn check_range(from: NaiveDate, to: NaiveDate) -> Result<(), AppError> {
    let days = (to - from).num_days();
    if (0..MAX_CALENDAR_DAYS).contains(&days) {
        Ok(())
    } else {
        Err(ValidationErrors::from(FieldError::new(
            "to",
            FieldErrorCode::OutOfRange,
            format!("must be on or after `from`, at most {MAX_CALENDAR_DAYS} days"),
        ))
        .into())
    }
}

impl TodayService {
    /// The calendar of `from..=to` for `actor` (C1).
    ///
    /// # Errors
    /// [`AppError::Validation`] for a bad range, or [`AppError::Internal`].
    pub async fn calendar(
        &self,
        actor: Uuid,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Calendar, AppError> {
        check_range(from, to)?;
        let limit = i64::try_from(CALENDAR_LIMIT).unwrap_or(i64::MAX);
        Ok(Calendar {
            from,
            to,
            tasks: self.tasks.dated(actor, from, to, limit).await?,
            routines: self
                .routines
                .occurrences(actor, from, to, CALENDAR_LIMIT)
                .await?,
            goals: self
                .goals
                .overlapping(actor, from, to, CALENDAR_LIMIT)
                .await?,
        })
    }
}
