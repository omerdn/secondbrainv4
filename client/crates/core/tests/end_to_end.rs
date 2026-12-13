//! Signing in against the real server (T8.2.8). Started by `scripts/end-to-end.sh`, which runs a
//! server with an empty database of its own.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use client_core::api::{Api, Change, Nothing, Platform, Submission};
use client_core::connection::{Connection, ConnectionState, Timing};
use client_core::contracts::error::ErrorCode;
use client_core::contracts::identity::{
    AuthResponse, ClientKind, CurrentUser, LegalAcceptance, LegalDocumentSummary, LoginRequest,
    RegisterRequest,
};
use client_core::session::{Session, SessionState, Token};
use tokio::time::timeout;

const EMAIL: &str = "ada@example.test";

/// Never anything but a server on this computer: the test creates an account.
fn origin() -> String {
    let origin = std::env::var("ROUTUNE_TEST_SERVER").expect("run scripts/end-to-end.sh");
    assert!(origin.starts_with("http://127.0.0.1:"), "{origin}");
    origin
}

fn login(password: &str) -> Change {
    Change::post("/auth/login").json(&LoginRequest {
        email: EMAIL.to_owned(),
        password: password.to_owned(),
        client: ClientKind::Native,
        device: Some("Test".to_owned()),
    })
}

#[tokio::test]
async fn an_account_is_created_signed_in_and_signed_out() {
    let api = Api::new(&origin(), Platform::MacOs, Session::new()).unwrap();
    let password = format!("{}", uuid::Uuid::new_v4());

    let legal: Vec<LegalDocumentSummary> = api.get("/legal", &[]).await.unwrap();
    let register = Change::post("/auth/register").json(&RegisterRequest {
        email: EMAIL.to_owned(),
        password: password.clone(),
        username: Some("ada".to_owned()),
        display_name: None,
        client: ClientKind::Native,
        device: None,
        accepted_legal: legal
            .iter()
            .map(|text| LegalAcceptance {
                kind: text.kind,
                version: text.version,
            })
            .collect(),
    });
    let _: AuthResponse = api.submit(&mut Submission::new(), register).await.unwrap();

    let wrong = login("not the password");
    let refused = api
        .submit::<AuthResponse>(&mut Submission::new(), wrong)
        .await
        .unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::Unauthenticated));
    assert_eq!(api.session().state(), SessionState::SignedOut);

    let answer: AuthResponse = api
        .submit(&mut Submission::new(), login(&password))
        .await
        .unwrap();
    let token = Token::new(answer.token.unwrap());
    api.session().sign_in(token.clone());
    let me: CurrentUser = api.get("/me", &[]).await.unwrap();
    assert_eq!(me.username, "ada");

    // The live channel accepts the same session.
    let connection = Connection::start(api.clone(), Timing::default());
    let mut state = connection.state();
    let online = state.wait_for(|state| *state == ConnectionState::Online);
    timeout(Duration::from_secs(10), online)
        .await
        .unwrap()
        .unwrap();
    drop(connection);

    let logout = Change::post("/auth/logout");
    let _: Nothing = api.submit(&mut Submission::new(), logout).await.unwrap();
    // The server has forgotten the token, not only this client.
    let refused = api.get::<CurrentUser>("/me", &[]).await.unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::Unauthenticated));
    assert_eq!(api.session().state(), SessionState::Ended);
}
