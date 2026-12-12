//! Goal DTOs and validation (PRD D1-D3). Every linked item weighs the same (D3), so links
//! carry no weight.

use chrono::{DateTime, NaiveDate, Utc};
use items::Item;
use kernel::{AppError, FieldError, FieldErrorCode, ValidationErrors};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Item kinds whose progress feeds the goal (D2). A linked page is shown but never counts.
pub const CONTRIBUTING_KINDS: [&str; 3] = ["task", "routine", "tracker"];
/// Item kinds that can be linked to a goal (D2).
pub const LINKABLE_KINDS: [&str; 4] = ["task", "routine", "tracker", "page"];

/// `POST /goals` body. Both dates are required (D1); they are optional here only so a missing
/// one is reported as a field error rather than a malformed body.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct CreateGoalRequest {
    pub title: String,
    #[serde(default)]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(default)]
    #[ts(type = "string")]
    pub start_date: Option<NaiveDate>,
    #[serde(default)]
    #[ts(type = "string")]
    pub end_date: Option<NaiveDate>,
    /// The team that owns it, with its visibility and people (V12, TK4, T5.1.8); personal
    /// when absent.
    #[serde(default)]
    #[ts(optional)]
    pub team: Option<items::TeamPlacementRequest>,
}

/// `PATCH /goals/{id}` body: only the dates present change; they can never be cleared (D1). The
/// title and description belong to the item (`PATCH /items/{id}`).
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[ts(export)]
pub struct UpdateGoalRequest {
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub start_date: Option<NaiveDate>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub end_date: Option<NaiveDate>,
}

/// An item linked to a goal as the API returns it. Items the caller cannot see are never
/// listed (V9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct GoalLink {
    pub item: Item,
    /// Whether the item's progress counts towards the goal: false for pages (D2).
    pub contributes: bool,
}

/// A goal as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Goal {
    pub item: Item,
    #[ts(type = "string")]
    pub start_date: NaiveDate,
    #[ts(type = "string")]
    pub end_date: NaiveDate,
    /// When it was marked done by hand (D11); `null` while it is open.
    #[ts(type = "string | null")]
    pub completed_at: Option<DateTime<Utc>>,
    /// Linked items the caller can see, oldest link first.
    pub links: Vec<GoalLink>,
    /// People on the goal who wait for the owner of one of `links` (D10).
    pub pending_access: Vec<crate::access_requests::PendingAccess>,
}

pub(crate) fn invalid(field: &str, code: FieldErrorCode, message: &str) -> AppError {
    let mut errors = ValidationErrors::new();
    errors.push(FieldError::new(field, code, message));
    match errors.into_result() {
        Err(err) => err,
        Ok(()) => AppError::NotFound,
    }
}

/// Both dates, start first (D1).
///
/// # Errors
/// [`AppError::Validation`] for a missing date or an end before the start.
pub fn check_dates(
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
) -> Result<(NaiveDate, NaiveDate), AppError> {
    let mut errors = ValidationErrors::new();
    if start.is_none() {
        errors.push(FieldError::new(
            "start_date",
            FieldErrorCode::Required,
            "a goal needs a start date",
        ));
    }
    if end.is_none() {
        errors.push(FieldError::new(
            "end_date",
            FieldErrorCode::Required,
            "a goal needs an end date",
        ));
    }
    errors.into_result()?;
    match (start, end) {
        (Some(start), Some(end)) if (end - start).num_days() >= tracking::MAX_RANGE_DAYS => {
            Err(invalid(
                "end_date",
                FieldErrorCode::OutOfRange,
                "a goal can last at most 20 years",
            ))
        }
        (Some(start), Some(end)) if start <= end => Ok((start, end)),
        (Some(_), Some(_)) => Err(invalid(
            "end_date",
            FieldErrorCode::Invalid,
            "must not be before the start date",
        )),
        _ => Err(AppError::NotFound),
    }
}

/// Whether an item of `kind` feeds the goal's progress (D2).
#[must_use]
pub fn contributes(kind: &str) -> bool {
    CONTRIBUTING_KINDS.contains(&kind)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
    }

    #[test]
    fn d1_both_dates_are_required() {
        assert!(matches!(
            check_dates(None, Some(day(2))),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            check_dates(Some(day(1)), None),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            check_dates(None, None),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            check_dates(Some(day(2)), Some(day(1))),
            Err(AppError::Validation(_))
        ));
        assert_eq!(
            check_dates(Some(day(1)), Some(day(1))).unwrap(),
            (day(1), day(1))
        );
        let far = day(1) + chrono::Days::new(7_305);
        assert!(matches!(
            check_dates(Some(day(1)), Some(far)),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn d2_pages_are_linked_but_never_count() {
        for kind in ["task", "routine", "tracker"] {
            assert!(contributes(kind));
        }
        assert!(!contributes("page"));
        assert!(LINKABLE_KINDS.contains(&"page"));
        assert!(!LINKABLE_KINDS.contains(&"goal"));
    }

    proptest! {
        #[test]
        fn d1_any_ordered_pair_is_accepted(a in 0_u64..2_000, b in 0_u64..2_000) {
            let base = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
            let (x, y) = (base + chrono::Days::new(a), base + chrono::Days::new(b));
            prop_assert_eq!(check_dates(Some(x), Some(y)).is_ok(), x <= y);
        }
    }
}
