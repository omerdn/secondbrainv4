//! Changing the username and the password in Settings (PRD AK6, HS6, T7.7.14) against a real
//! Postgres 17. Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use axum::response::Response;
use chrono::{Duration, TimeZone, Utc};
use db::testing::TestDb;
use http_body_util::BodyExt;
use identity::{EmailSettings, IdentityService};
use kernel::FixedClock;
use kernel::email::RecordingEmailSender;
use serde_json::{Value, json};
use tower::ServiceExt;

struct App {
    _db: TestDb,
    clock: Arc<FixedClock>,
    router: Router,
}

impl App {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let clock = Arc::new(FixedClock::new(
            Utc.with_ymd_and_hms(2026, 12, 6, 12, 0, 0).unwrap(),
        ));
        let service = IdentityService::new(
            db.pool().clone(),
            clock.clone(),
            EmailSettings {
                sender: Arc::new(RecordingEmailSender::default()),
                web_url: "https://app.test".into(),
            },
        );
        let router =
            identity::http::router(service.clone()).merge(identity::http::profile_router(service));
        Self {
            _db: db,
            clock,
            router,
        }
    }

    async fn call(&self, method: Method, uri: &str, token: Option<&str>, body: Value) -> Response {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(token) = token {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        self.router
            .clone()
            .oneshot(request.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap()
    }

    /// Registers `username` with a native client and returns its bearer token.
    async fn register(&self, email: &str, username: &str) -> Response {
        self.call(
            Method::POST,
            "/auth/register",
            None,
            json!({
                "email": email,
                "password": "correct horse",
                "username": username,
                "client": "native",
                "accepted_legal": identity::legal::current_acceptances(),
            }),
        )
        .await
    }

    async fn token(&self, email: &str, username: &str) -> String {
        let response = self.register(email, username).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        token_of(response).await
    }

    async fn login(&self, email: &str, password: &str) -> Response {
        self.call(
            Method::POST,
            "/auth/login",
            None,
            json!({ "email": email, "password": password, "client": "native" }),
        )
        .await
    }

    async fn rename(&self, token: &str, username: &str) -> Response {
        self.call(
            Method::PATCH,
            "/me",
            Some(token),
            json!({ "username": username }),
        )
        .await
    }

    async fn me(&self, token: &str) -> StatusCode {
        self.call(Method::GET, "/me", Some(token), Value::Null)
            .await
            .status()
    }

    async fn change_password(&self, token: &str, current: &str, new: &str) -> Response {
        self.call(
            Method::POST,
            "/auth/password/change",
            Some(token),
            json!({ "current_password": current, "new_password": new }),
        )
        .await
    }
}

async fn json_body(response: Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

async fn token_of(response: Response) -> String {
    json_body(response).await["token"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn field_error(response: Response) -> (String, String) {
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = json_body(response).await;
    let field = &body["error"]["fields"][0];
    (
        field["field"].as_str().unwrap().to_owned(),
        field["code"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test]
async fn hs6_a_new_username_is_also_the_shown_name() {
    let app = App::new().await;
    let token = app.token("ada@example.test", "Ada").await;
    let response = app.rename(&token, " Ada.Lovelace ").await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    assert_eq!(body["username"], "Ada.Lovelace");
    assert_eq!(body["display_name"], "Ada.Lovelace");

    let (field, code) = field_error(app.rename(&token, "a b").await).await;
    assert_eq!((field.as_str(), code.as_str()), ("username", "invalid"));
}

#[tokio::test]
async fn ak6_a_name_in_use_cannot_be_taken_in_other_letters() {
    let app = App::new().await;
    app.token("cagri@example.test", "Çağrı").await;
    let token = app.token("ada@example.test", "Ada").await;
    let (field, code) = field_error(app.rename(&token, "CAGRI").await).await;
    assert_eq!((field.as_str(), code.as_str()), ("username", "taken"));
}

#[tokio::test]
async fn ak6_a_released_name_is_held_for_30_days() {
    let app = App::new().await;
    let ada = app.token("ada@example.test", "Ada").await;
    let bob = app.token("bob@example.test", "Bob").await;
    let response = app.rename(&ada, "Ada.L").await;
    assert_eq!(response.status(), StatusCode::OK);

    // Nobody else gets "Ada" for 30 days, in any letters, by renaming or by signing up.
    let (_, code) = field_error(app.rename(&bob, "ADA").await).await;
    assert_eq!(code, "taken");
    let (_, code) = field_error(app.register("new@example.test", "ada").await).await;
    assert_eq!(code, "taken");

    app.clock.advance(Duration::days(30) - Duration::seconds(1));
    let (_, code) = field_error(app.rename(&bob, "Ada").await).await;
    assert_eq!(code, "taken");

    app.clock.advance(Duration::seconds(1));
    let response = app.rename(&bob, "Ada").await;
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn ak6_the_owner_may_take_their_released_name_back() {
    let app = App::new().await;
    let ada = app.token("ada@example.test", "Ada").await;
    assert_eq!(app.rename(&ada, "Ada.L").await.status(), StatusCode::OK);
    let response = app.rename(&ada, "ada").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json_body(response).await["username"], "ada");
}

#[tokio::test]
async fn ak6_changing_only_the_letter_case_releases_nothing() {
    let app = App::new().await;
    let ada = app.token("ada@example.test", "ada").await;
    let bob = app.token("bob@example.test", "Bob").await;
    assert_eq!(app.rename(&ada, "ADA").await.status(), StatusCode::OK);
    assert_eq!(app.rename(&ada, "Ada").await.status(), StatusCode::OK);
    // "Ada" is still Ada's, not held, and Bob can take a name nobody released.
    assert_eq!(app.rename(&bob, "Bob.B").await.status(), StatusCode::OK);
    let (_, code) = field_error(app.rename(&bob, "ada").await).await;
    assert_eq!(code, "taken");
}

#[tokio::test]
async fn hs6_a_new_password_ends_the_other_sessions() {
    let app = App::new().await;
    let here = app.token("ada@example.test", "Ada").await;
    let elsewhere = token_of(app.login("ada@example.test", "correct horse").await).await;

    let response = app
        .change_password(&here, "correct horse", "battery staple")
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(app.me(&here).await, StatusCode::OK, "this session stays");
    assert_eq!(app.me(&elsewhere).await, StatusCode::UNAUTHORIZED);

    assert_eq!(
        app.login("ada@example.test", "correct horse")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.login("ada@example.test", "battery staple")
            .await
            .status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn hs6_the_password_is_not_changed_without_the_current_one() {
    let app = App::new().await;
    let here = app.token("ada@example.test", "Ada").await;
    let elsewhere = token_of(app.login("ada@example.test", "correct horse").await).await;

    let (field, code) = field_error(
        app.change_password(&here, "wrong one", "battery staple")
            .await,
    )
    .await;
    assert_eq!(
        (field.as_str(), code.as_str()),
        ("current_password", "invalid")
    );
    let (field, _) = field_error(app.change_password(&here, "correct horse", "short").await).await;
    assert_eq!(field, "new_password");

    assert_eq!(app.me(&elsewhere).await, StatusCode::OK);
    assert_eq!(
        app.login("ada@example.test", "correct horse")
            .await
            .status(),
        StatusCode::OK
    );
    let anonymous = app
        .call(
            Method::POST,
            "/auth/password/change",
            None,
            json!({ "current_password": "correct horse", "new_password": "battery staple" }),
        )
        .await;
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
}
