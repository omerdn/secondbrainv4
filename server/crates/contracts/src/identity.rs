//! Accounts, sign-in, sessions, profile and legal texts.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Id;

/// Marker for user ids.
pub enum User {}
/// Id of a user.
pub type UserId = Id<User>;

/// Marker for session ids.
pub enum Session {}
/// Id of a sign-in session.
pub type SessionId = Id<Session>;

/// How the client wants to receive the session token (ARCHITECTURE §15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ClientKind {
    /// Browser: the token is set as an `HttpOnly` cookie and never exposed to JavaScript.
    Web,
    /// Mobile or desktop app: the token is returned in the body and sent back as
    /// `Authorization: Bearer <token>`.
    Native,
}

/// `POST /auth/register`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RegisterRequest {
    /// Sign-in address. Unique regardless of letter case.
    pub email: String,
    /// At least 8, at most 128 characters.
    pub password: String,
    /// The username (AK6): 3–30 letters, digits, `.` or `_`, unique regardless of letter case
    /// and Turkish letters. Shown to other people as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub username: Option<String>,
    /// Older clients send a name instead of a username; a username is then made from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub display_name: Option<String>,
    /// See [`ClientKind`].
    pub client: ClientKind,
    /// Optional label for the session list, e.g. "iPhone".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<String>,
    /// The legal texts the user accepted: every current one is required (HS5, T4.3.3).
    #[serde(default)]
    pub accepted_legal: Vec<LegalAcceptance>,
}

/// `POST /auth/login`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LoginRequest {
    /// Sign-in address (any letter case).
    pub email: String,
    /// The password.
    pub password: String,
    /// See [`ClientKind`].
    pub client: ClientKind,
    /// Optional label for the session list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<String>,
}

/// `POST /auth/email/verify`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VerifyEmailRequest {
    /// Token from the verification link.
    pub token: String,
}

/// `POST /auth/password/forgot`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ForgotPasswordRequest {
    /// Address of the account.
    pub email: String,
}

/// `POST /auth/password/reset`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResetPasswordRequest {
    /// Token from the reset link.
    pub token: String,
    /// New password (same rules as at registration).
    pub password: String,
}

/// `POST /auth/password/change` (HS6): a new password for the signed-in user, proved with the
/// current one.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    /// New password (same rules as at registration).
    pub new_password: String,
}

/// `POST /auth/google/native`: the app ran the authorization code flow with PKCE itself.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GoogleNativeRequest {
    /// Authorization code returned to the app.
    pub code: String,
    /// PKCE verifier the app generated for this flow.
    pub code_verifier: String,
    /// Redirect URI used in the authorization request.
    pub redirect_uri: String,
    /// The platform client id (iOS or Android) used in the authorization request.
    pub client_id: String,
    /// Optional label for the session list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<String>,
}

/// `POST /auth/apple/native`: the iOS app's `ASAuthorizationAppleIDCredential`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AppleNativeRequest {
    /// `authorizationCode` from the credential.
    pub code: String,
    /// The app's bundle id.
    pub client_id: String,
    /// `fullName.givenName` (Apple sends it only on the first authorization).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub given_name: Option<String>,
    /// `fullName.familyName` (first authorization only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub family_name: Option<String>,
    /// Optional label for the session list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<String>,
}

/// How the user's dates are written and read (UX9, T7.7.10); day first by default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum DateFormat {
    #[default]
    #[serde(rename = "dd.mm.yyyy")]
    DayMonthYear,
    #[serde(rename = "yyyy.mm.dd")]
    YearMonthDayDots,
    #[serde(rename = "mm/dd/yyyy")]
    MonthDayYear,
    #[serde(rename = "yyyy-mm-dd")]
    Iso,
}

/// The signed-in user's own account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CurrentUser {
    /// User id.
    pub id: UserId,
    /// Sign-in address.
    pub email: String,
    /// The username, as written (AK6).
    pub username: String,
    /// Name shown to other people: the username, as there is no separate shown name (AK6). Kept
    /// for older clients until the column is dropped (T7.7.46).
    pub display_name: String,
    /// Avatar image URL, if set.
    pub avatar_url: Option<String>,
    /// IANA time zone, e.g. `Europe/Istanbul`.
    pub timezone: String,
    /// BCP 47 language tag, e.g. `tr`.
    pub locale: String,
    /// How dates are written (UX9).
    pub date_format: DateFormat,
    /// When the account was created.
    pub created_at: DateTime<Utc>,
    /// Whether the current address has been verified (T0.3.3).
    pub email_verified: bool,
}

/// Body of a successful register or login.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AuthResponse {
    /// The signed-in user.
    pub user: CurrentUser,
    /// The session token, only for [`ClientKind::Native`]. Web clients get a cookie instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub token: Option<String>,
    /// CSRF token for cookie-authenticated mutations, only for [`ClientKind::Web`] (send it as
    /// `X-CSRF-Token`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub csrf_token: Option<String>,
    /// When the session expires if it is not used. Each use extends it.
    pub expires_at: DateTime<Utc>,
}

/// One entry of `GET /auth/sessions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SessionInfo {
    /// Session id (for `DELETE /auth/sessions/{id}`).
    pub id: SessionId,
    /// Label given by the client at sign-in.
    pub device: Option<String>,
    /// Sign-in time.
    pub created_at: DateTime<Utc>,
    /// Last time the session was used (updated at most every few minutes).
    pub last_seen_at: DateTime<Utc>,
    /// Expiry if not used again.
    pub expires_at: DateTime<Utc>,
    /// Whether this is the session making the request.
    pub current: bool,
}

/// `PATCH /me`. Every field is optional; only the fields present are changed.
#[derive(Debug, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateProfileRequest {
    /// A new username (AK6 rules). The old one is held for its owner for 30 days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub username: Option<String>,
    /// Ignored: there is no separate shown name, others see the username (AK6, T7.7.47). Still
    /// accepted so that older clients that send it are not refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(skip)]
    pub display_name: Option<String>,
    /// `https` URL of an image hosted elsewhere. `null` or `""` removes the avatar.
    #[serde(
        default,
        deserialize_with = "crate::present",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional, type = "string | null")]
    pub avatar_url: Option<Option<String>>,
    /// IANA time zone, e.g. `Europe/Istanbul`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub timezone: Option<String>,
    /// BCP 47 language tag, e.g. `tr` or `en-US`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub locale: Option<String>,
    /// How dates are written (UX9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub date_format: Option<DateFormat>,
}

/// `GET /account/deletion` and the answer of a request or a cancel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AccountDeletion {
    /// When the user asked; `null` when no deletion is pending.
    #[ts(type = "string | null")]
    pub requested_at: Option<DateTime<Utc>>,
    /// When the account will be deleted; `null` when no deletion is pending.
    #[ts(type = "string | null")]
    pub deletes_at: Option<DateTime<Utc>>,
}

/// Body of `GET /auth/csrf`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CsrfResponse {
    /// Value for the `X-CSRF-Token` header of cookie-authenticated mutations.
    pub csrf_token: String,
}

/// A legal text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "LegalDocumentKind")]
pub enum LegalKind {
    Privacy,
    Kvkk,
    Terms,
}

/// `GET /legal`: a text in force, without its body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LegalDocumentSummary {
    pub kind: LegalKind,
    pub version: i32,
    pub title: String,
}

/// `GET /legal/{kind}`: a text in force (Markdown).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LegalDocument {
    pub kind: LegalKind,
    pub version: i32,
    pub title: String,
    pub body: String,
}

/// A text and version the user accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LegalAcceptance {
    pub kind: LegalKind,
    pub version: i32,
}

/// `POST /auth/consent`: finishes a held sign-in.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ConsentRequest {
    /// From the `consent_required` error.
    pub ticket: String,
    pub accepted: Vec<LegalAcceptance>,
    pub client: ClientKind,
}

impl DateFormat {
    /// The stored and serialized name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DayMonthYear => "dd.mm.yyyy",
            Self::YearMonthDayDots => "yyyy.mm.dd",
            Self::MonthDayYear => "mm/dd/yyyy",
            Self::Iso => "yyyy-mm-dd",
        }
    }

    /// The format with this name; the default for an unknown one.
    #[must_use]
    pub fn parse(name: &str) -> Self {
        match name {
            "yyyy.mm.dd" => Self::YearMonthDayDots,
            "mm/dd/yyyy" => Self::MonthDayYear,
            "yyyy-mm-dd" => Self::Iso,
            _ => Self::DayMonthYear,
        }
    }
}

impl LegalKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Privacy => "privacy",
            Self::Kvkk => "kvkk",
            Self::Terms => "terms",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        [Self::Privacy, Self::Kvkk, Self::Terms]
            .into_iter()
            .find(|kind| kind.as_str() == value)
    }
}
