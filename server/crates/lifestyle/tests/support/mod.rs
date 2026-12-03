//! The lifestyle test world: the module routes, the module switch, the item and tracker routes
//! over Postgres 17. Requires Docker (or `TEST_DATABASE_URL`).

#![allow(clippy::unwrap_used, clippy::expect_used, dead_code, unreachable_pub)]

use std::sync::Arc;

use access::{AccessConfig, AccessEngine};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use axum::response::Response;
use chrono::{DateTime, TimeZone, Utc};
use db::testing::TestDb;
use http_body_util::BodyExt;
use identity::{EmailSettings, IdentityService};
use items::{ItemsAccessContext, ItemsService, ModuleGate, ModuleRegistry};
use kernel::FixedClock;
use kernel::email::RecordingEmailSender;
use lifestyle::{
    BELONGINGS, BOOKS, Belongings, Books, CALORIES, Calories, ProgressItems, SERIES, Series,
};
use serde_json::{Value, json};
use tower::ServiceExt;
use tracking::TrackerEntries;
use uuid::Uuid;

pub fn start() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 3, 9, 0, 0).unwrap()
}

pub struct World {
    pub db: TestDb,
    pub clock: FixedClock,
    pub access: AccessEngine<ItemsAccessContext>,
    pub router: Router,
}

impl World {
    pub async fn new() -> Self {
        let db = TestDb::new().await;
        let clock = FixedClock::new(start());
        let shared: kernel::SharedClock = Arc::new(clock.clone());
        let access = AccessEngine::new(ItemsAccessContext, AccessConfig::default());
        let items = ItemsService::new(db.pool().clone(), shared.clone(), access.clone())
            .with_modules(ModuleRegistry::new(vec![SERIES, BOOKS, CALORIES, BELONGINGS]).unwrap());
        let identity = IdentityService::new(
            db.pool().clone(),
            shared.clone(),
            EmailSettings {
                sender: Arc::new(RecordingEmailSender::default()),
                web_url: "https://app.test".into(),
            },
        );
        let trackers = TrackerEntries::new(
            db.pool().clone(),
            shared.clone(),
            access.permissions(),
            items.clone(),
            identity.clone(),
        );
        let progress = ProgressItems {
            items: items.clone(),
            trackers: trackers.clone(),
            identity: identity.clone(),
        };
        let gate = |key: &'static str| {
            axum::middleware::from_fn_with_state(
                ModuleGate {
                    key,
                    items: items.clone(),
                    identity: identity.clone(),
                },
                items::modules::gate,
            )
        };
        let belongings = Belongings {
            items: progress.items.clone(),
            identity: progress.identity.clone(),
        };
        let calories = Calories {
            items: progress.items.clone(),
            trackers: progress.trackers.clone(),
            identity: progress.identity.clone(),
        };
        let modules = lifestyle::http::series_router(Series(progress.clone()))
            .layer(gate(SERIES.key))
            .merge(lifestyle::http::books_router(Books(progress)).layer(gate(BOOKS.key)))
            .merge(lifestyle::http::calories_router(calories).layer(gate(CALORIES.key)))
            .merge(lifestyle::http::belongings_router(belongings).layer(gate(BELONGINGS.key)));
        let router = identity::http::router(identity.clone())
            .merge(identity::http::profile_router(identity.clone()))
            .merge(items::http::router(items::http::ItemsHttpState {
                items,
                identity: identity.clone(),
            }))
            .merge(tracking::http::router(tracking::http::TrackingHttpState {
                entries: trackers,
                identity,
            }))
            .merge(modules);
        Self {
            db,
            clock,
            access,
            router,
        }
    }

    pub async fn user(&self, email: &str) -> (Uuid, String) {
        let response = self
            .send(
                Method::POST,
                "/auth/register",
                None,
                Some(json!({
                    "email": email,
                    "password": "correct horse",
                    "display_name": "Test",
                    "client": "native",
                    "accepted_legal": identity::legal::current_acceptances(),
                })),
            )
            .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let body = json_body(response).await;
        (
            body["user"]["id"].as_str().unwrap().parse().unwrap(),
            body["token"].as_str().unwrap().to_owned(),
        )
    }

    /// Signs in again, for after the clock has moved past the session's lifetime.
    pub async fn login(&self, email: &str) -> String {
        let response = self
            .send(
                Method::POST,
                "/auth/login",
                None,
                Some(json!({ "email": email, "password": "correct horse", "client": "native" })),
            )
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        json_body(response).await["token"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    pub async fn send(
        &self,
        method: Method,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Response {
        let mut request = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let body = match body {
            Some(json) => {
                request = request.header(header::CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };
        self.router
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap()
    }

    pub async fn call(&self, method: Method, uri: &str, token: &str, body: Option<Value>) -> Value {
        let response = self.send(method, uri, Some(token), body).await;
        assert!(
            response.status().is_success(),
            "{uri}: {}",
            response.status()
        );
        json_body(response).await
    }

    pub async fn status(&self, method: Method, uri: &str, token: &str, body: Option<Value>) -> u16 {
        self.send(method, uri, Some(token), body)
            .await
            .status()
            .as_u16()
    }

    pub async fn turn_on(&self, token: &str) {
        self.switch_on(token, "series").await;
    }

    pub async fn switch_on(&self, token: &str, module: &str) {
        self.call(
            Method::PUT,
            &format!("/modules/{module}"),
            token,
            Some(json!({ "enabled": true })),
        )
        .await;
    }
}

pub async fn json_body(response: Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    if bytes.is_empty() {
        return Value::Null;
    }
    serde_json::from_slice(&bytes).unwrap()
}
