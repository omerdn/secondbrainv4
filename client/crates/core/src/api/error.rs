//! Why a request failed.

use std::fmt;
use std::time::Duration;

use contracts::error::{ErrorBody, ErrorCode, FieldError};
use reqwest::StatusCode;

/// The kinds of failure a screen can react to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The server's own answer. [`ErrorCode::Unknown`] is a code newer than this client.
    Server(ErrorCode),
    /// No (complete) answer: offline, server down, or it took too long. A change may or may not
    /// have been applied (`BP3`).
    Network,
    /// An answer that is not the API's: a proxy page, an empty 502, a body this client cannot read.
    Unexpected,
}

/// Every failed request ends in one of these. Nothing personal is in its `Debug` output: field
/// errors and the consent ticket are left out.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiError {
    /// What went wrong.
    pub failure: Failure,
    /// HTTP status, when there was an answer.
    pub status: Option<u16>,
    /// The server's explanation, in English; for developers. Screens choose their text by
    /// [`failure`](Self::failure).
    pub message: String,
    /// What is wrong with each field, with [`ErrorCode::ValidationFailed`].
    pub fields: Vec<FieldError>,
    /// How long the server asks to wait, with [`ErrorCode::RateLimited`].
    pub retry_after: Option<Duration>,
    /// Finishes the sign-in once the texts are accepted, with [`ErrorCode::ConsentRequired`] (HS5).
    pub consent_ticket: Option<String>,
}

impl ApiError {
    pub(crate) fn network() -> Self {
        Self::plain(Failure::Network, None, "no answer from the server")
    }

    pub(super) fn unexpected(status: StatusCode) -> Self {
        Self::plain(
            Failure::Unexpected,
            Some(status.as_u16()),
            "the answer is not the API's",
        )
    }

    fn plain(failure: Failure, status: Option<u16>, message: &str) -> Self {
        Self {
            failure,
            status,
            message: message.to_owned(),
            fields: Vec::new(),
            retry_after: None,
            consent_ticket: None,
        }
    }

    /// Reads the body of an answer that is not 2xx.
    pub(super) fn from_answer(
        status: StatusCode,
        retry_after: Option<Duration>,
        body: &[u8],
    ) -> Self {
        let mut error = match serde_json::from_slice::<ErrorBody>(body) {
            Ok(ErrorBody { error }) => Self {
                failure: Failure::Server(error.code),
                status: Some(status.as_u16()),
                message: error.message,
                fields: error.fields.map(|fields| fields.0).unwrap_or_default(),
                retry_after: None,
                consent_ticket: error.consent_ticket,
            },
            Err(_) => Self::unexpected(status),
        };
        error.retry_after = retry_after;
        error
    }

    /// The server's code, if it answered with one.
    pub fn code(&self) -> Option<ErrorCode> {
        match self.failure {
            Failure::Server(code) => Some(code),
            Failure::Network | Failure::Unexpected => None,
        }
    }

    /// The first error of a form field.
    pub fn field(&self, name: &str) -> Option<&FieldError> {
        self.fields.iter().find(|error| error.field == name)
    }

    /// Whether the same request may succeed a moment later. Only queries are repeated without the
    /// user asking.
    pub fn is_retryable(&self) -> bool {
        match self.failure {
            Failure::Network | Failure::Unexpected => true,
            Failure::Server(ErrorCode::Internal | ErrorCode::RateLimited) => true,
            Failure::Server(_) => self.is_server_side(),
        }
    }

    /// Whether the server certainly refused the change. Otherwise it may have been applied, or is
    /// being applied now: `conflict` is also the answer while the first attempt still runs.
    pub(crate) fn is_refusal(&self) -> bool {
        match self.failure {
            Failure::Network | Failure::Unexpected => false,
            Failure::Server(ErrorCode::Internal | ErrorCode::Conflict) => false,
            Failure::Server(_) => !self.is_server_side(),
        }
    }

    fn is_server_side(&self) -> bool {
        self.status.is_some_and(|status| status >= 500)
    }
}

impl fmt::Debug for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApiError")
            .field("failure", &self.failure)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.failure {
            Failure::Server(code) => write!(f, "the server answered {code:?}"),
            Failure::Network => f.write_str("no answer from the server"),
            Failure::Unexpected => f.write_str("unexpected answer"),
        }?;
        match self.status {
            Some(status) => write!(f, " (HTTP {status})"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for ApiError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(status: u16, body: &str) -> ApiError {
        ApiError::from_answer(StatusCode::from_u16(status).unwrap(), None, body.as_bytes())
    }

    fn coded(status: u16, code: &str) -> ApiError {
        answer(
            status,
            &format!(r#"{{"error":{{"code":"{code}","message":"m"}}}}"#),
        )
    }

    #[test]
    fn every_server_code_becomes_its_own_failure() {
        for (status, code, expected) in [
            (404, "not_found", ErrorCode::NotFound),
            (401, "unauthenticated", ErrorCode::Unauthenticated),
            (403, "forbidden", ErrorCode::Forbidden),
            (422, "validation_failed", ErrorCode::ValidationFailed),
            (409, "conflict", ErrorCode::Conflict),
            (403, "consent_required", ErrorCode::ConsentRequired),
            (429, "rate_limited", ErrorCode::RateLimited),
            (500, "internal", ErrorCode::Internal),
            (402, "from_the_future", ErrorCode::Unknown),
        ] {
            let error = coded(status, code);
            assert_eq!(error.code(), Some(expected));
            assert_eq!(error.status, Some(status));
        }
    }

    #[test]
    fn fields_and_the_ticket_are_kept_but_not_printed() {
        let error = answer(
            422,
            r#"{"error":{"code":"validation_failed","message":"ada is taken","consent_ticket":"t1cket",
                "fields":[{"field":"username","code":"taken","message":"ada is taken"}]}}"#,
        );
        assert_eq!(error.field("username").unwrap().message, "ada is taken");
        assert!(error.field("email").is_none());
        assert_eq!(error.consent_ticket.as_deref(), Some("t1cket"));
        let printed = format!("{error:?} {error}");
        assert!(!printed.contains("ada") && !printed.contains("t1cket"));
    }

    #[test]
    fn a_proxy_page_is_unexpected() {
        for body in ["", "<html>Bad gateway</html>", "{}"] {
            assert_eq!(answer(502, body).failure, Failure::Unexpected);
        }
    }

    #[test]
    fn only_final_answers_are_not_retried() {
        assert!(ApiError::network().is_retryable());
        assert!(answer(502, "").is_retryable());
        assert!(coded(500, "internal").is_retryable());
        assert!(coded(429, "rate_limited").is_retryable());
        assert!(coded(503, "from_the_future").is_retryable());
        assert!(!coded(404, "not_found").is_retryable());
        assert!(!coded(402, "from_the_future").is_retryable());
    }

    #[test]
    fn a_change_is_refused_only_when_that_is_certain() {
        assert!(coded(422, "validation_failed").is_refusal());
        assert!(coded(403, "forbidden").is_refusal());
        assert!(!coded(409, "conflict").is_refusal());
        assert!(!coded(500, "internal").is_refusal());
        assert!(!coded(503, "from_the_future").is_refusal());
        assert!(!answer(404, "<html>").is_refusal());
        assert!(!ApiError::network().is_refusal());
    }
}
