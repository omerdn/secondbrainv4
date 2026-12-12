//! Goal endpoints (T2.3.1) over HTTP, against Postgres 17: status codes, bodies and errors that
//! reveal nothing (V9). Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use access::{AccessConfig, AccessEngine, Relation, RelationTuple};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{TimeZone, Utc};
use db::testing::TestDb;
use goals::GoalsService;
use goals::http::{GoalsHttpState, router};
use http_body_util::BodyExt;
use identity::{EmailSettings, IdentityService};
use items::{ItemsAccessContext, ItemsService, NewItem};
use kernel::FixedClock;
use kernel::email::RecordingEmailSender;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

struct World {
    db: TestDb,
    items: ItemsService,
    goals: GoalsService,
    access: AccessEngine<ItemsAccessContext>,
    router: Router,
}

impl World {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let clock: kernel::SharedClock = Arc::new(FixedClock::new(
            Utc.with_ymd_and_hms(2026, 11, 26, 12, 0, 0).unwrap(),
        ));
        let access = AccessEngine::new(ItemsAccessContext, AccessConfig::default());
        let items = ItemsService::new(db.pool().clone(), clock.clone(), access.clone());
        let identity = IdentityService::new(
            db.pool().clone(),
            clock.clone(),
            EmailSettings {
                sender: Arc::new(RecordingEmailSender::default()),
                web_url: "https://app.test".into(),
            },
        );
        let goals = GoalsService::new(
            db.pool().clone(),
            clock,
            access.permissions(),
            items.clone(),
        );
        let router = identity::http::router(identity.clone()).merge(router(GoalsHttpState {
            goals: goals.clone(),
            identity,
        }));
        Self {
            db,
            items,
            goals,
            access,
            router,
        }
    }

    async fn send(
        &self,
        method: Method,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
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
        let response = self
            .router
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        (status, value)
    }

    async fn grant(&self, tuple: RelationTuple) {
        let mut tx = self.db.pool().begin().await.unwrap();
        self.access.grant(&mut tx, tuple).await.unwrap();
        tx.commit().await.unwrap();
    }

    async fn user(&self, email: &str) -> (Uuid, String) {
        let (status, body) = self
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
        assert_eq!(status, StatusCode::CREATED);
        (
            body["user"]["id"].as_str().unwrap().parse().unwrap(),
            body["token"].as_str().unwrap().to_owned(),
        )
    }
}

#[tokio::test]
async fn goals_are_created_read_moved_and_linked_over_http() {
    let w = World::new().await;
    let (ali, token) = w.user("ali@example.com").await;
    let (status, goal) = w
        .send(
            Method::POST,
            "/goals",
            Some(&token),
            Some(json!({"title": "Kitap", "start_date": "2026-12-01", "end_date": "2026-12-31"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(goal["start_date"], "2026-12-01");
    assert_eq!(goal["links"], json!([]));
    let id = goal["item"]["id"].as_str().unwrap().to_owned();

    let (status, read) = w
        .send(Method::GET, &format!("/goals/{id}"), Some(&token), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(read, goal);

    let (status, moved) = w
        .send(
            Method::PATCH,
            &format!("/goals/{id}"),
            Some(&token),
            Some(json!({"end_date": "2026-12-15"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved["end_date"], "2026-12-15");

    // D11: marked done, then open again.
    assert_eq!(moved["completed_at"], Value::Null);
    let completion = format!("/goals/{id}/completion");
    let (status, done) = w.send(Method::PUT, &completion, Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(done["completed_at"], "2026-11-26T12:00:00Z");
    let (status, open) = w
        .send(Method::DELETE, &completion, Some(&token), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(open["completed_at"], Value::Null);

    let task = w
        .items
        .create(
            ali,
            NewItem {
                kind: "task".into(),
                title: "Oku".into(),
                description: None,
            },
        )
        .await
        .unwrap()
        .id;
    let link = format!("/goals/{id}/links/{task}");
    let (status, linked) = w
        .send(
            Method::PUT,
            &link,
            Some(&token),
            Some(json!({"weight": "2.5"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    // An old client's weight is ignored and none is returned (D3).
    assert!(linked["links"][0].get("weight").is_none());
    assert_eq!(linked["links"][0]["contributes"], true);
    let (status, progress) = w
        .send(
            Method::GET,
            &format!("/goals/{id}/progress?today=2026-11-26"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(progress["today"], "2026-11-26");
    assert_eq!(progress["pace"], 1.0);
    assert_eq!(progress["items"][0]["not_started"], true);
    assert!(progress["items"][0].get("weight").is_none());
    let (status, unlinked) = w.send(Method::DELETE, &link, Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unlinked["links"], json!([]));
}

#[tokio::test]
async fn d1_a_missing_date_is_a_field_error() {
    let w = World::new().await;
    let (_, token) = w.user("ali@example.com").await;
    let (status, body) = w
        .send(
            Method::POST,
            "/goals",
            Some(&token),
            Some(json!({"title": "Kitap", "start_date": "2026-12-01"})),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["fields"][0]["field"], "end_date");
}

#[tokio::test]
async fn v9_errors_reveal_nothing_to_others() {
    let w = World::new().await;
    let (_, ali) = w.user("ali@example.com").await;
    let (_, ayse) = w.user("ayse@example.com").await;
    let (_, goal) = w
        .send(
            Method::POST,
            "/goals",
            Some(&ali),
            Some(json!({"title": "Gizli hedef", "start_date": "2026-12-01", "end_date": "2026-12-31"})),
        )
        .await;
    let id = goal["item"]["id"].as_str().unwrap().to_owned();
    let missing = Uuid::now_v7();
    for (method, uri, request) in [
        (Method::GET, format!("/goals/{id}"), None),
        (Method::GET, format!("/goals/{id}/progress"), None),
        (
            Method::PATCH,
            format!("/goals/{id}"),
            Some(json!({"end_date": "2026-12-20"})),
        ),
        (
            Method::PUT,
            format!("/goals/{id}/links/{missing}"),
            Some(json!({})),
        ),
        (Method::DELETE, format!("/goals/{id}/links/{missing}"), None),
        (Method::PUT, format!("/goals/{id}/completion"), None),
        (Method::DELETE, format!("/goals/{id}/completion"), None),
    ] {
        let (status, body) = w
            .send(method.clone(), &uri, Some(&ayse), request.clone())
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}");
        assert!(!body.to_string().contains("Gizli"));
        // The same answer as for a goal that does not exist at all.
        let unknown = uri.replace(&id, &Uuid::now_v7().to_string());
        let (other, _) = w.send(method, &unknown, Some(&ayse), request).await;
        assert_eq!(other, StatusCode::NOT_FOUND);
    }
    let (status, _) = w
        .send(Method::GET, &format!("/goals/{id}"), None, None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn d10_only_the_item_owner_answers_a_request_over_http() {
    let w = World::new().await;
    let (ali_id, ali) = w.user("ali@example.com").await;
    let (ayse_id, ayse) = w.user("ayse@example.com").await;
    let (cem_id, cem) = w.user("cem@example.com").await;
    let (_, goal) = w
        .send(
            Method::POST,
            "/goals",
            Some(&ali),
            Some(json!({"title": "Ortak", "start_date": "2026-12-01", "end_date": "2026-12-31"})),
        )
        .await;
    let goal: Uuid = goal["item"]["id"].as_str().unwrap().parse().unwrap();
    w.grant(RelationTuple::new(goal, Relation::Watcher, ayse_id))
        .await;
    let task = w
        .items
        .create(
            ayse_id,
            NewItem {
                kind: "task".into(),
                title: "Gizli görev".into(),
                description: None,
            },
        )
        .await
        .unwrap()
        .id;
    w.grant(RelationTuple::new(task, Relation::Watcher, ali_id))
        .await;
    let (status, _) = w
        .send(
            Method::PUT,
            &format!("/goals/{goal}/links/{task}"),
            Some(&ali),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    w.grant(RelationTuple::new(goal, Relation::Watcher, cem_id))
        .await;
    w.goals.request_access(goal, cem_id, ali_id).await.unwrap();
    let request: Uuid = sqlx::query_scalar("SELECT id FROM goal_access_requests")
        .fetch_one(w.db.pool())
        .await
        .unwrap();
    // Cem waits; his goal shows nothing of the task (V9).
    let (_, seen) = w
        .send(Method::GET, &format!("/goals/{goal}"), Some(&cem), None)
        .await;
    assert!(!seen.to_string().contains("Gizli") && !seen.to_string().contains(&task.to_string()));
    for token in [&cem, &ali] {
        let (status, _) = w
            .send(
                Method::POST,
                &format!("/goal-access-requests/{request}/accept"),
                Some(token),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let (status, _) = w
        .send(
            Method::POST,
            &format!("/goal-access-requests/{request}/decline"),
            Some(&ayse),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = w
        .send(
            Method::POST,
            &format!("/goal-access-requests/{request}/accept"),
            Some(&ayse),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
}
