#![allow(clippy::unwrap_used)]

use std::time::Duration;

use proptest::prelude::*;
use reqwest::StatusCode;
use serde_json::json;

use super::*;

fn refused(status: u16, body: serde_json::Value, retry: Option<u64>) -> ApiError {
    ApiError::from_answer(
        StatusCode::from_u16(status).unwrap(),
        retry.map(Duration::from_secs),
        body.to_string().as_bytes(),
    )
}

fn error(code: &str) -> serde_json::Value {
    json!({ "error": { "code": code, "message": "m" } })
}

fn fields(list: serde_json::Value) -> serde_json::Value {
    json!({ "error": { "code": "validation_failed", "message": "m", "fields": list } })
}

#[test]
fn ak6_usernames_follow_the_servers_rules() {
    assert_eq!(check_username("ada"), None);
    assert_eq!(check_username("çağrı.öz_1"), None);
    assert_eq!(check_username("  "), Some(Problem::Required));
    assert_eq!(check_username("ad a"), Some(Problem::UsernameChars));
    assert_eq!(check_username("ada!"), Some(Problem::UsernameChars));
    assert_eq!(check_username("ab"), Some(Problem::UsernameShort));
    assert_eq!(check_username(&"a".repeat(31)), Some(Problem::UsernameLong));
    assert_eq!(check_username(&"ş".repeat(30)), None);
}

#[test]
fn e_mail_and_password_checks() {
    assert_eq!(check_email(" ada@example.com "), None);
    for wrong in [
        "ada",
        "ada@",
        "@example.com",
        "ada@example",
        "a da@example.com",
        "a@b@c.d",
        "ada@example.",
    ] {
        assert_eq!(check_email(wrong), Some(Problem::Email), "{wrong}");
    }
    assert_eq!(check_email(""), Some(Problem::Required));
    assert_eq!(check_new_password("1234567"), Some(Problem::PasswordShort));
    assert_eq!(check_new_password("12345678"), None);
    assert_eq!(
        check_new_password(&"x".repeat(129)),
        Some(Problem::PasswordLong)
    );
    // An old password is only required.
    assert!(check_login("ada@example.com", "1").is_empty());
    assert_eq!(
        check_reset("12345678", "12345679"),
        vec![(Field::Confirm, Problem::Mismatch)]
    );
    assert_eq!(
        check_register("", "x", "1"),
        vec![
            (Field::Username, Problem::Required),
            (Field::Email, Problem::Email),
            (Field::Password, Problem::PasswordShort)
        ]
    );
}

#[test]
fn a_refused_sign_in_does_not_say_whether_the_account_exists() {
    assert_eq!(
        explain(&refused(401, error("unauthenticated"), None), Form::Login),
        Refusal::Form(Notice::BadCredentials)
    );
    assert_eq!(
        explain(&refused(401, error("unauthenticated"), None), Form::Other),
        Refusal::Form(Notice::Generic)
    );
}

#[test]
fn refusals_reach_their_fields() {
    let body = fields(json!([
        { "field": "username", "code": "taken", "message": "m" },
        { "field": "password", "code": "too_short", "message": "m" }
    ]));
    assert_eq!(
        explain(&refused(422, body, None), Form::Register),
        Refusal::Fields(vec![
            (Field::Username, Problem::UsernameTaken),
            (Field::Password, Problem::PasswordShort)
        ])
    );
    assert_eq!(
        explain(&refused(409, error("conflict"), None), Form::Register),
        Refusal::Fields(vec![(Field::Email, Problem::EmailTaken)])
    );
    let token = fields(json!([{ "field": "token", "code": "invalid", "message": "m" }]));
    assert_eq!(
        explain(&refused(422, token.clone(), None), Form::Link),
        Refusal::Form(Notice::LinkInvalid)
    );
    assert_eq!(
        explain(&refused(422, token, None), Form::Other),
        Refusal::Form(Notice::Generic)
    );
}

#[test]
fn hs5_a_sign_in_without_the_current_texts_carries_its_ticket() {
    let body = json!({ "error": {
        "code": "consent_required", "message": "m", "consent_ticket": "t1"
    } });
    assert_eq!(
        explain(&refused(403, body, None), Form::Login),
        Refusal::Consent("t1".into())
    );
}

#[test]
fn waiting_and_no_answer() {
    assert_eq!(
        explain(&refused(429, error("rate_limited"), Some(30)), Form::Login),
        Refusal::Form(Notice::RateLimited(Some(30)))
    );
    assert_eq!(
        explain(&ApiError::network(), Form::Login),
        Refusal::Form(Notice::Network)
    );
    assert_eq!(
        explain(&refused(500, error("internal"), None), Form::Login),
        Refusal::Form(Notice::Generic)
    );
}

#[test]
fn account_links_from_e_mails() {
    assert_eq!(
        Link::parse("routune://verify-email?token=abc"),
        Some(Link::VerifyEmail("abc".into()))
    );
    assert_eq!(
        Link::parse("ROUTUNE://reset-password/?x=1&token=t-2#top"),
        Some(Link::ResetPassword("t-2".into()))
    );
    assert_eq!(
        Link::parse("routune://reset-password"),
        Some(Link::ResetPassword(String::new()))
    );
    assert_eq!(Link::parse("routune://tasks"), None);
    assert_eq!(
        Link::parse("https://app.routune.dev/verify-email?token=a"),
        None
    );
    assert_eq!(
        format!("{:?}", Link::VerifyEmail("secret".into())),
        "VerifyEmail(…)"
    );
}

proptest! {
    #[test]
    fn checks_never_panic(text in ".{0,300}") {
        let _ = check_email(&text);
        let _ = check_username(&text);
        let _ = check_new_password(&text);
        let _ = Link::parse(&text);
        let _ = Link::parse(&format!("routune://{text}"));
    }
}
