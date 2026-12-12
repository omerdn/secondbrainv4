//! Error responses. The body is the same for every endpoint:
//!
//! ```json
//! { "error": { "code": "validation_failed", "message": "validation failed",
//!              "fields": [{ "field": "title", "code": "required", "message": "must not be blank" }] } }
//! ```

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Machine-readable error code sent to clients (`error.code`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ErrorCode {
    /// See [`AppError::NotFound`].
    NotFound,
    /// See [`AppError::Unauthenticated`].
    Unauthenticated,
    /// See [`AppError::Forbidden`].
    Forbidden,
    /// See [`AppError::Validation`].
    ValidationFailed,
    /// See [`AppError::Conflict`].
    Conflict,
    /// See [`AppError::ConsentRequired`].
    ConsentRequired,
    /// See [`AppError::RateLimited`].
    RateLimited,
    /// See [`AppError::Internal`].
    Internal,
    /// Sent by a newer server; only ever read.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// Wire format of an error response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ErrorBody {
    /// The error payload.
    pub error: ErrorPayload,
}

/// Inner error object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ErrorPayload {
    /// See [`AppError::code`].
    pub code: ErrorCode,
    /// Human-readable message. Generic for internal errors.
    pub message: String,
    /// Field errors, only for `validation_failed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fields: Option<FieldErrors>,
    /// With `consent_required`: the ticket for `POST /auth/consent`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub consent_ticket: Option<String>,
}

/// A collection of field errors.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(export, rename = "ValidationErrors", as = "Vec<FieldError>")]
pub struct FieldErrors(pub Vec<FieldError>);

/// Machine-readable reason a field is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FieldErrorCode {
    /// Missing or blank.
    Required,
    /// Shorter than allowed.
    TooShort,
    /// Longer than allowed.
    TooLong,
    /// Outside the allowed numeric range.
    OutOfRange,
    /// Malformed (e.g. not a valid id, date or cursor).
    Invalid,
    /// Already used by someone else (e.g. a username, AK6).
    Taken,
    /// D8: only the goal's owner and assignees link items to it.
    NotGoalManager,
    /// D8: someone who can see the item is not on the goal.
    OutsideGoal,
    /// D8: the item is someone else's, or shared, and its members are not the goal's.
    MembersDiffer,
    /// Sent by a newer server; only ever read.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// One invalid field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FieldError {
    /// Field name as sent by the client (e.g. `title`, `subtasks[2].title`).
    pub field: String,
    /// Machine-readable code for clients to localise.
    pub code: FieldErrorCode,
    /// Developer-facing English description.
    pub message: String,
}

impl FieldError {
    /// Creates a field error.
    pub fn new(field: impl Into<String>, code: FieldErrorCode, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            code,
            message: message.into(),
        }
    }
}
