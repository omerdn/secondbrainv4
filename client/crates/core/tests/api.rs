//! What really goes over the wire (T8.2.3): requests are answered by a scripted local server.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use client_core::api::{Api, Change, Failure, Nothing, Platform, Submission};
use client_core::contracts::error::ErrorCode;
use client_core::contracts::identity::{ClientKind, ForgotPasswordRequest, LoginRequest};
use client_core::session::{Session, SessionState, Token};
use client_testing::server::{HANG_UP, answer, refusal, serve};
use serde_json::{Value, json};

fn api(origin: &str) -> Api {
    Api::new(origin, Platform::MacOs, Session::new()).unwrap()
}

#[tokio::test]
async fn reading_sends_the_session_and_who_is_asking() {
    let (origin, received) = serve(&[answer(200, r#"{"a":1}"#), answer(200, "{}")]).await;
    let api = api(&origin);
    let _: Value = api.get("/client/policy", &[]).await.unwrap();
    api.session().sign_in(Token::new("tok"));
    let _: Value = api.get("/search", &[("q", "a b")]).await.unwrap();

    let received = received.lock().unwrap();
    let agent = format!("Routune/{} (macos)", client_core::VERSION);
    assert_eq!(received[0].header("user-agent"), Some(agent.as_str()));
    assert_eq!(received[0].header("authorization"), None);
    assert!(received[1].0.starts_with("GET /search?q=a+b HTTP/1.1"));
    assert_eq!(received[1].header("authorization"), Some("Bearer tok"));
    assert_eq!(received[1].header("idempotency-key"), None);
}

#[tokio::test]
async fn every_change_carries_a_key() {
    let ok = answer(204, "");
    let (origin, received) = serve(&[ok.clone(), ok.clone(), ok.clone(), ok]).await;
    let api = api(&origin);
    let mut submission = Submission::new();
    let body = ForgotPasswordRequest {
        email: "ada@example.test".to_owned(),
    };
    for change in [
        Change::post("/x").json(&body),
        Change::put("/x").json(&body),
        Change::patch("/x").json(&body),
        Change::delete("/x"),
    ] {
        let _: Nothing = api.submit(&mut submission, change).await.unwrap();
    }
    let received = received.lock().unwrap();
    let mut keys: Vec<_> = received
        .iter()
        .map(|r| r.header("idempotency-key").expect("key").to_owned())
        .collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 4);
    assert_eq!(received[0].body(), r#"{"email":"ada@example.test"}"#);
    assert_eq!(received[0].header("content-type"), Some("application/json"));
    assert_eq!(received[3].body(), "");
}

/// BP3: the first attempt may have been applied, so the repeat must be recognisable.
#[tokio::test]
async fn sending_again_after_a_failure_uses_the_same_key() {
    let (origin, received) = serve(&[
        HANG_UP.to_owned(),
        refusal(500, "internal"),
        refusal(409, "conflict"),
        refusal(422, "validation_failed"),
        answer(200, "{}"),
        answer(200, "{}"),
    ])
    .await;
    let api = api(&origin);
    let mut submission = Submission::new();
    let mut failures = Vec::new();
    for _ in 0..6 {
        let change = Change::post("/tasks").json(&json!({ "title": "t" }));
        let result: Result<Value, _> = api.submit(&mut submission, change).await;
        failures.push(result.err().map(|error| error.failure));
    }
    assert_eq!(
        failures,
        [
            Some(Failure::Network),
            Some(Failure::Server(ErrorCode::Internal)),
            Some(Failure::Server(ErrorCode::Conflict)),
            Some(Failure::Server(ErrorCode::ValidationFailed)),
            None,
            None
        ]
    );
    let received = received.lock().unwrap();
    let key = |i: usize| received[i].header("idempotency-key").unwrap();
    assert!(key(0) == key(1) && key(1) == key(2) && key(2) == key(3));
    // Refused for certain, and applied: what follows is a new operation.
    assert_ne!(key(3), key(4));
    assert_ne!(key(4), key(5));
}

#[tokio::test]
async fn a_refused_token_ends_the_session_for_everyone() {
    let (origin, _) = serve(&[
        refusal(403, "forbidden"),
        refusal(401, "unauthenticated"),
        refusal(401, "unauthenticated"),
    ])
    .await;
    let api = api(&origin);
    let mut shell = api.session().subscribe();

    api.session().sign_in(Token::new("tok"));
    shell.changed().await.unwrap();
    assert!(api.get::<Value>("/teams/1", &[]).await.is_err());
    assert_eq!(api.session().state(), SessionState::SignedIn);

    assert!(api.clone().get::<Value>("/me", &[]).await.is_err());
    shell.changed().await.unwrap();
    assert_eq!(*shell.borrow_and_update(), SessionState::Ended);
    assert_eq!(api.session().token(), None);

    // A wrong password is also a 401, but there is no session to end.
    let login = LoginRequest {
        email: "ada@example.test".to_owned(),
        password: "wrong".to_owned(),
        client: ClientKind::Native,
        device: None,
    };
    let change = Change::post("/auth/login").json(&login);
    let result: Result<Value, _> = api.submit(&mut Submission::new(), change).await;
    assert_eq!(result.unwrap_err().code(), Some(ErrorCode::Unauthenticated));
    assert!(!shell.has_changed().unwrap());
}

#[tokio::test]
async fn answers_that_are_not_the_apis_are_errors() {
    let limited = refusal(429, "rate_limited").replacen("\r\n", "\r\nretry-after: 7\r\n", 1);
    let moved = "HTTP/1.1 302 X\r\nlocation: http://127.0.0.1:1/\r\ncontent-length: 0\r\n\r\n";
    let (origin, _) = serve(&[limited, answer(200, "<html>"), moved.to_owned()]).await;
    let api = api(&origin);
    let error = api.get::<Value>("/x", &[]).await.unwrap_err();
    assert_eq!(error.retry_after.unwrap().as_secs(), 7);
    for status in [200, 302] {
        let error = api.get::<Value>("/x", &[]).await.unwrap_err();
        assert_eq!(error.failure, Failure::Unexpected);
        assert_eq!(error.status, Some(status));
    }
    // Nobody listens any more.
    let error = api.get::<Value>("/x", &[]).await.unwrap_err();
    assert_eq!((error.failure, error.status), (Failure::Network, None));
}
