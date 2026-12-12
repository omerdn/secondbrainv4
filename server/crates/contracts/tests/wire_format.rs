//! The JSON of every type here is a contract with installed clients (T8.2.2). Each sample is the
//! literal text on the wire: it must be read, and written back exactly the same.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fmt::Debug;

use contracts::client::{ClientPolicy, Health};
use contracts::error::{ErrorBody, ErrorCode, FieldErrorCode};
use contracts::identity::{
    AccountDeletion, AppleNativeRequest, AuthResponse, ChangePasswordRequest, ConsentRequest,
    CsrfResponse, CurrentUser, DateFormat, ForgotPasswordRequest, GoogleNativeRequest,
    LegalDocument, LegalDocumentSummary, LegalKind, LoginRequest, RegisterRequest,
    ResetPasswordRequest, SessionInfo, UpdateProfileRequest, VerifyEmailRequest,
};
use contracts::page::{Page, PageParams};
use contracts::ws::{ClientMessage, ServerMessage, UnsubscribeReason};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const ID: &str = "01936d3c-7a8e-7cc1-9a3b-2f4e5d6c7b8a";
const TIME: &str = "2026-11-21T12:00:00Z";

/// Reads the sample as `T` and expects the same JSON back.
#[track_caller]
fn same<T: Serialize + DeserializeOwned + Debug>(sample: Value) {
    let value: T = serde_json::from_value(sample.clone()).expect("the sample is readable");
    assert_eq!(serde_json::to_value(&value).unwrap(), sample, "{value:?}");
}

fn user() -> Value {
    json!({
        "id": ID, "email": "ada@example.test", "username": "ada", "display_name": "ada",
        "avatar_url": null, "timezone": "Europe/Istanbul", "locale": "tr",
        "date_format": "dd.mm.yyyy", "created_at": TIME, "email_verified": true
    })
}

#[test]
fn errors() {
    same::<ErrorBody>(json!({ "error": { "code": "not_found", "message": "not found" } }));
    same::<ErrorBody>(json!({ "error": {
        "code": "validation_failed", "message": "validation failed",
        "fields": [{ "field": "title", "code": "required", "message": "must not be blank" }]
    }}));
    same::<ErrorBody>(json!({ "error": {
        "code": "consent_required", "message": "consent required", "consent_ticket": "t"
    }}));
    for code in [
        "not_found",
        "unauthenticated",
        "forbidden",
        "validation_failed",
        "conflict",
        "consent_required",
        "rate_limited",
        "internal",
    ] {
        same::<ErrorCode>(json!(code));
    }
    for code in [
        "required",
        "too_short",
        "too_long",
        "out_of_range",
        "invalid",
        "taken",
        "not_goal_manager",
        "outside_goal",
        "members_differ",
    ] {
        same::<FieldErrorCode>(json!(code));
    }
}

#[test]
fn pages() {
    same::<Page<u32>>(json!({ "items": [1, 2], "next_cursor": "WzFd" }));
    same::<Page<u32>>(json!({ "items": [], "next_cursor": null }));
    same::<PageParams>(json!({}));
    same::<PageParams>(json!({ "limit": 20, "cursor": "WzFd" }));
}

#[test]
fn client_checks() {
    same::<Health>(json!({ "status": "ok" }));
    let none = json!({ "min_version": null, "download_url": null });
    same::<ClientPolicy>(json!({
        "ios": none, "android": none,
        "desktop": { "min_version": "1.2.0", "download_url": "https://example.test" }
    }));
}

#[test]
fn sign_in_requests() {
    same::<RegisterRequest>(json!({
        "email": "a@example.test", "password": "p", "username": "ada", "client": "native",
        "device": "Mac", "accepted_legal": [{ "kind": "kvkk", "version": 1 }]
    }));
    same::<LoginRequest>(json!({ "email": "a@example.test", "password": "p", "client": "web" }));
    same::<VerifyEmailRequest>(json!({ "token": "t" }));
    same::<ForgotPasswordRequest>(json!({ "email": "a@example.test" }));
    same::<ResetPasswordRequest>(json!({ "token": "t", "password": "p" }));
    same::<ChangePasswordRequest>(json!({ "current_password": "p", "new_password": "q" }));
    same::<GoogleNativeRequest>(json!({
        "code": "c", "code_verifier": "v", "redirect_uri": "r", "client_id": "i"
    }));
    same::<AppleNativeRequest>(json!({ "code": "c", "client_id": "i", "given_name": "Ada" }));
    same::<ConsentRequest>(json!({
        "ticket": "t", "accepted": [{ "kind": "terms", "version": 2 }], "client": "native"
    }));
}

#[test]
fn account_responses() {
    same::<CurrentUser>(user());
    same::<AuthResponse>(json!({ "user": user(), "token": "t", "expires_at": TIME }));
    same::<AuthResponse>(json!({ "user": user(), "csrf_token": "c", "expires_at": TIME }));
    same::<CsrfResponse>(json!({ "csrf_token": "c" }));
    same::<SessionInfo>(json!({
        "id": ID, "device": null, "created_at": TIME, "last_seen_at": TIME, "expires_at": TIME,
        "current": true
    }));
    same::<AccountDeletion>(json!({ "requested_at": null, "deletes_at": null }));
    same::<AccountDeletion>(json!({ "requested_at": TIME, "deletes_at": TIME }));
    same::<LegalDocumentSummary>(json!({ "kind": "privacy", "version": 1, "title": "t" }));
    same::<LegalDocument>(json!({ "kind": "terms", "version": 1, "title": "t", "body": "b" }));
    for format in ["dd.mm.yyyy", "yyyy.mm.dd", "mm/dd/yyyy", "yyyy-mm-dd"] {
        same::<DateFormat>(json!(format));
        assert_eq!(DateFormat::parse(format).as_str(), format);
    }
    for kind in ["privacy", "kvkk", "terms"] {
        same::<LegalKind>(json!(kind));
        assert_eq!(LegalKind::parse(kind).map(LegalKind::as_str), Some(kind));
    }
}

/// `null` clears a field and must not be lost on the way; an absent field stays absent.
#[test]
fn profile_changes_tell_null_from_absent() {
    same::<UpdateProfileRequest>(json!({}));
    same::<UpdateProfileRequest>(json!({ "avatar_url": null }));
    same::<UpdateProfileRequest>(json!({ "avatar_url": "https://example.test/a.png" }));
    same::<UpdateProfileRequest>(json!({
        "username": "ada", "timezone": "Europe/Istanbul", "locale": "tr",
        "date_format": "yyyy-mm-dd"
    }));
}

#[test]
fn live_channel() {
    same::<ClientMessage>(json!({ "type": "subscribe", "channel": "user:x" }));
    same::<ClientMessage>(json!({ "type": "unsubscribe", "channel": "user:x" }));
    same::<ClientMessage>(json!({ "type": "ping" }));
    same::<ServerMessage>(json!({
        "type": "hello", "server_time": TIME, "heartbeat_secs": 30, "idle_timeout_secs": 90
    }));
    same::<ServerMessage>(json!({ "type": "pong", "server_time": TIME }));
    same::<ServerMessage>(json!({ "type": "subscribed", "channel": "user:x" }));
    same::<ServerMessage>(json!({ "type": "unsubscribed", "channel": "user:x" }));
    same::<ServerMessage>(
        json!({ "type": "unsubscribed", "channel": "item:x", "reason": "access_revoked" }),
    );
    same::<ServerMessage>(json!({
        "type": "event", "channel": "item:x",
        "event": { "name": "item.changed", "data": { "item_id": ID } }
    }));
    for code in ["bad_request", "forbidden", "too_many_subscriptions"] {
        same::<ServerMessage>(
            json!({ "type": "error", "code": code, "message": "m", "channel": "x" }),
        );
    }
}

/// An installed client may be older than the server.
#[test]
fn what_a_newer_server_adds_is_survived() {
    let read = |sample: Value| serde_json::from_value::<ServerMessage>(sample).unwrap();
    assert_eq!(
        read(json!({ "type": "presence", "channel": "item:x", "users": [1] })),
        ServerMessage::Unknown
    );
    assert_eq!(
        read(json!({ "type": "unsubscribed", "channel": "x", "reason": "server_busy" })),
        ServerMessage::Unsubscribed {
            channel: "x".to_owned(),
            reason: Some(UnsubscribeReason::Unknown)
        }
    );
    let error: ErrorBody = serde_json::from_value(json!({ "error": {
        "code": "payment_required", "message": "m", "hint": "new field",
        "fields": [{ "field": "f", "code": "too_blue", "message": "m" }]
    }}))
    .unwrap();
    assert_eq!(error.error.code, ErrorCode::Unknown);
    assert_eq!(
        error.error.fields.unwrap().0[0].code,
        FieldErrorCode::Unknown
    );
}
