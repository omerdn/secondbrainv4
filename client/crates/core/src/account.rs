//! The account forms without a window (PRD `HS1`, `HS5`, `AK6`, T8.4.2): what is checked before a
//! request, what a refusal means for the form, and the account links from e-mails.
//!
//! The checks mirror the server's rules (identity `username.rs`, `password.rs`) so most mistakes
//! show before a request; the server stays the authority and its field errors come out the same
//! way. Nothing here says whether an account exists: a refused sign-in is "e-mail or password is
//! wrong", and a reset request always ends in "if there is an account, we sent a link".

use contracts::error::{ErrorCode, FieldErrorCode};

use crate::api::{ApiError, Failure};

pub const MIN_PASSWORD_CHARS: usize = 8;
pub const MAX_PASSWORD_CHARS: usize = 128;
pub const MAX_EMAIL_CHARS: usize = 254;
pub const MIN_USERNAME_CHARS: usize = 3;
pub const MAX_USERNAME_CHARS: usize = 30;

/// The Turkish letters a username may have besides ASCII letters, digits, `.` and `_` (`AK6`).
const TURKISH: &str = "çğıöşüÇĞİÖŞÜ";

/// A field of an account form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Username,
    Email,
    Password,
    /// The new password again.
    Confirm,
}

/// What is wrong with a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Required,
    Email,
    PasswordShort,
    PasswordLong,
    TooLong,
    Mismatch,
    Invalid,
    UsernameChars,
    UsernameShort,
    UsernameLong,
    UsernameTaken,
    EmailTaken,
}

/// What went wrong with the form as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// The same answer for an unknown address and a wrong password.
    BadCredentials,
    /// Too many tries; wait this many seconds, when the server says.
    RateLimited(Option<u64>),
    Network,
    /// The link of the e-mail is used, expired or broken.
    LinkInvalid,
    Generic,
}

/// Why the server refused a form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Fields(Vec<(Field, Problem)>),
    Form(Notice),
    /// The current legal texts are not accepted yet; accepting them with this ticket finishes the
    /// sign-in (`HS5`).
    Consent(String),
}

/// Which form was sent: the same answer means different things.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Login,
    Register,
    /// A form that carries a link's token: verification or a new password.
    Link,
    Other,
}

fn chars(value: &str) -> usize {
    value.chars().count()
}

/// Deliberately loose: one `@` with text on both sides and a dot in the domain.
pub fn check_email(value: &str) -> Option<Problem> {
    let email = value.trim();
    if email.is_empty() {
        return Some(Problem::Required);
    }
    if chars(email) > MAX_EMAIL_CHARS {
        return Some(Problem::TooLong);
    }
    let shaped = email.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && !domain.contains('@')
            && domain
                .split_once('.')
                .is_some_and(|(name, rest)| !name.is_empty() && !rest.is_empty())
            && !domain.ends_with('.')
    }) && !email.chars().any(char::is_whitespace);
    (!shaped).then_some(Problem::Email)
}

/// A password being chosen. A password being used is only checked for being there: old accounts
/// may have one from before today's rules.
pub fn check_new_password(value: &str) -> Option<Problem> {
    if value.is_empty() {
        Some(Problem::Required)
    } else if chars(value) < MIN_PASSWORD_CHARS {
        Some(Problem::PasswordShort)
    } else if chars(value) > MAX_PASSWORD_CHARS {
        Some(Problem::PasswordLong)
    } else {
        None
    }
}

/// The username rules (`AK6`); whether it is free only the server knows.
pub fn check_username(value: &str) -> Option<Problem> {
    let name = value.trim();
    let allowed =
        |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '_' || TURKISH.contains(c);
    if name.is_empty() {
        Some(Problem::Required)
    } else if !name.chars().all(allowed) {
        Some(Problem::UsernameChars)
    } else if chars(name) < MIN_USERNAME_CHARS {
        Some(Problem::UsernameShort)
    } else if chars(name) > MAX_USERNAME_CHARS {
        Some(Problem::UsernameLong)
    } else {
        None
    }
}

fn found(checks: impl IntoIterator<Item = (Field, Option<Problem>)>) -> Vec<(Field, Problem)> {
    checks
        .into_iter()
        .filter_map(|(field, problem)| problem.map(|problem| (field, problem)))
        .collect()
}

pub fn check_login(email: &str, password: &str) -> Vec<(Field, Problem)> {
    found([
        (Field::Email, check_email(email)),
        (
            Field::Password,
            password.is_empty().then_some(Problem::Required),
        ),
    ])
}

pub fn check_register(username: &str, email: &str, password: &str) -> Vec<(Field, Problem)> {
    found([
        (Field::Username, check_username(username)),
        (Field::Email, check_email(email)),
        (Field::Password, check_new_password(password)),
    ])
}

pub fn check_forgot(email: &str) -> Vec<(Field, Problem)> {
    found([(Field::Email, check_email(email))])
}

pub fn check_reset(password: &str, confirm: &str) -> Vec<(Field, Problem)> {
    let problem = check_new_password(password);
    let mismatch = problem.is_none() && password != confirm;
    found([
        (Field::Password, problem),
        (Field::Confirm, mismatch.then_some(Problem::Mismatch)),
    ])
}

fn field_problem(field: Field, code: FieldErrorCode) -> Problem {
    match (field, code) {
        (_, FieldErrorCode::Required) => Problem::Required,
        (Field::Username, FieldErrorCode::Taken) => Problem::UsernameTaken,
        (Field::Username, FieldErrorCode::TooShort) => Problem::UsernameShort,
        (Field::Username, FieldErrorCode::TooLong) => Problem::UsernameLong,
        (Field::Username, FieldErrorCode::Invalid) => Problem::UsernameChars,
        (Field::Password | Field::Confirm, FieldErrorCode::TooShort) => Problem::PasswordShort,
        (Field::Password | Field::Confirm, FieldErrorCode::TooLong) => Problem::PasswordLong,
        (Field::Email, FieldErrorCode::Invalid) => Problem::Email,
        (_, FieldErrorCode::TooLong) => Problem::TooLong,
        _ => Problem::Invalid,
    }
}

/// What a failed request means for `form`.
pub fn explain(error: &ApiError, form: Form) -> Refusal {
    let code = match error.failure {
        Failure::Server(code) => code,
        Failure::Network => return Refusal::Form(Notice::Network),
        Failure::Unexpected => return Refusal::Form(Notice::Generic),
    };
    match code {
        ErrorCode::ConsentRequired => match &error.consent_ticket {
            Some(ticket) => Refusal::Consent(ticket.clone()),
            None => Refusal::Form(Notice::Generic),
        },
        ErrorCode::RateLimited => Refusal::Form(Notice::RateLimited(
            error.retry_after.map(|wait| wait.as_secs().max(1)),
        )),
        ErrorCode::Unauthenticated if form == Form::Login => Refusal::Form(Notice::BadCredentials),
        ErrorCode::Conflict if form == Form::Register => {
            Refusal::Fields(vec![(Field::Email, Problem::EmailTaken)])
        }
        ErrorCode::ValidationFailed if form == Form::Link && error.field("token").is_some() => {
            Refusal::Form(Notice::LinkInvalid)
        }
        ErrorCode::ValidationFailed => {
            let fields = found(
                [
                    ("username", Field::Username),
                    ("email", Field::Email),
                    ("password", Field::Password),
                ]
                .map(|(name, field)| {
                    let problem = error
                        .field(name)
                        .map(|found| field_problem(field, found.code));
                    (field, problem)
                }),
            );
            if fields.is_empty() {
                Refusal::Form(Notice::Generic)
            } else {
                Refusal::Fields(fields)
            }
        }
        _ => Refusal::Form(Notice::Generic),
    }
}

/// A link from an account e-mail, opened in the app.
#[derive(Clone, PartialEq, Eq)]
pub enum Link {
    /// `routune://verify-email?token=…`
    VerifyEmail(String),
    /// `routune://reset-password?token=…`
    ResetPassword(String),
}

impl std::fmt::Debug for Link {
    // The token opens the account; it stays out of logs.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::VerifyEmail(_) => f.write_str("VerifyEmail(…)"),
            Self::ResetPassword(_) => f.write_str("ResetPassword(…)"),
        }
    }
}

impl Link {
    /// The link in `address`; also one without a token, which the form then calls broken.
    pub fn parse(address: &str) -> Option<Self> {
        let scheme = crate::route::SCHEME;
        let head = address.get(..scheme.len())?;
        if !head.eq_ignore_ascii_case(scheme) {
            return None;
        }
        let rest = &address[scheme.len()..];
        let rest = rest.split('#').next().unwrap_or_default();
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let token = query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(name, _)| *name == "token")
            .map(|(_, value)| value.to_owned())
            .unwrap_or_default();
        match path.trim_end_matches('/').to_ascii_lowercase().as_str() {
            "verify-email" => Some(Self::VerifyEmail(token)),
            "reset-password" => Some(Self::ResetPassword(token)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
