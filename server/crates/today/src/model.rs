//! Today screen DTOs (PRD H1–H6).

use kernel::{AppError, FieldError, FieldErrorCode, ValidationErrors};

pub use contracts::today::{
    HomePreferences, ResumeItem, SessionGlance, Today, TodayQuery, UpdateHomePreferences,
};

/// Days without a touch after which an active item is forgotten, unless the user set it (H4).
pub const DEFAULT_FORGOTTEN_DAYS: i32 = 7;

/// A forgotten threshold in days, 1 to 365.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForgottenDays(i32);

impl ForgottenDays {
    /// # Errors
    /// [`AppError::Validation`] outside 1 to 365.
    pub fn new(days: i32) -> Result<Self, AppError> {
        if (1..=365).contains(&days) {
            Ok(Self(days))
        } else {
            Err(ValidationErrors::from(FieldError::new(
                "forgotten_days",
                FieldErrorCode::OutOfRange,
                "must be between 1 and 365",
            ))
            .into())
        }
    }

    #[must_use]
    pub const fn get(self) -> i32 {
        self.0
    }
}
