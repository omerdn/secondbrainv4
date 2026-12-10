//! `PermissionService` and the access endpoints (T1.1.5, PRD V7, V9, V11) against a real
//! Postgres 17. Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::sync::Arc;

use access::http::{AccessHttpState, router};
use access::{
    AccessConfig, AccessContext, AccessEngine, DefaultAccessContext, ItemAttrs, Permission, Perms,
    PreviewItem, Reason, Relation as R, RelationTuple, RolePolicy, TeamVisibility,
};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use axum::response::Response;
use chrono::{TimeZone, Utc};
use db::PgPool;
use db::testing::TestDb;
use http_body_util::BodyExt;
use identity::{EmailSettings, IdentityService};
use kernel::email::RecordingEmailSender;
use kernel::{AppError, FixedClock};
use serde_json::{Value, json};
use sqlx::PgConnection;
use tower::ServiceExt;
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::now_v7()
}

fn t(object: Uuid, relation: R, subject: Uuid) -> RelationTuple {
    RelationTuple::new(object, relation, subject)
}

fn engine() -> AccessEngine<DefaultAccessContext> {
    AccessEngine::new(DefaultAccessContext, AccessConfig::default())
}

async fn setup(pool: &PgPool, tuples: &[RelationTuple]) {
    let engine = engine();
    let mut tx = pool.begin().await.unwrap();
    for tuple in tuples {
        engine.grant(&mut tx, *tuple).await.unwrap();
    }
    tx.commit().await.unwrap();
}

// --- service --------------------------------------------------------------------------------

#[tokio::test]
async fn check_require_and_list() {
    let db = TestDb::new().await;
    let (ali, ayse, can, task, task2) = (id(), id(), id(), id(), id());
    setup(
        db.pool(),
        &[
            t(task, R::Owner, ali),
            t(task, R::Watcher, ayse),
            t(task2, R::Owner, ayse),
        ],
    )
    .await;
    let perms = engine().permissions();
    let pool = db.pool();

    assert!(perms.check(pool, ali, task, Perms::DELETE).await.unwrap());
    assert!(perms.check(pool, ayse, task, Perms::VIEW).await.unwrap());
    assert!(!perms.check(pool, ayse, task, Perms::EDIT).await.unwrap());
    assert!(!perms.check(pool, can, task, Perms::VIEW).await.unwrap());

    perms.require(pool, ali, task, Perms::SHARE).await.unwrap();
    // Visible but not allowed: 403. Not visible at all: 404, existence not revealed (V9).
    assert!(matches!(
        perms.require(pool, ayse, task, Perms::EDIT).await,
        Err(AppError::Forbidden)
    ));
    assert!(matches!(
        perms.require(pool, can, task, Perms::VIEW).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        perms.require(pool, can, id(), Perms::VIEW).await,
        Err(AppError::NotFound)
    ));

    let mut both = vec![task, task2];
    both.sort();
    assert_eq!(
        perms
            .list_accessible(pool, ayse, Perms::VIEW)
            .await
            .unwrap(),
        both
    );
    assert_eq!(
        perms
            .list_accessible(pool, ayse, Perms::DELETE)
            .await
            .unwrap(),
        [task2]
    );
    assert!(
        perms
            .list_accessible(pool, can, Perms::VIEW)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn explain_lists_every_access_path() {
    // V11: Ayşe sees the page as a notebook member and through a link; Ali owns it.
    let db = TestDb::new().await;
    let (ali, ayse, notebook, page, task, team) = (id(), id(), id(), id(), id(), id());
    setup(
        db.pool(),
        &[
            t(notebook, R::Owner, ali),
            t(notebook, R::Editor, ayse),
            t(page, R::Owner, ali),
            t(page, R::InNotebook, notebook),
            t(team, R::TeamMember, ayse),
            t(task, R::OwnedBy, team),
            t(page, R::LinkedTo, task),
        ],
    )
    .await;
    let perms = engine().permissions();

    let ayse_view = perms.explain(db.pool(), ayse, page).await.unwrap().unwrap();
    assert_eq!(ayse_view.permissions, [Permission::View, Permission::Edit]);
    assert_eq!(
        ayse_view.reasons,
        [
            Reason::Notebook {
                notebook_id: notebook
            },
            Reason::Linked { item_id: task },
        ]
    );
    let team_view = perms.explain(db.pool(), ayse, task).await.unwrap().unwrap();
    assert!(matches!(team_view.reasons[..], [Reason::TeamRole { team_id, .. }] if team_id == team));
    let ali_view = perms.explain(db.pool(), ali, page).await.unwrap().unwrap();
    assert_eq!(ali_view.reasons[0], Reason::Owner);
    assert_eq!(ali_view.permissions.len(), 6);
    assert!(
        perms
            .explain(db.pool(), id(), page)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn preview_lists_new_viewers_without_writing() {
    // V7: "If you link this page, Ayşe and Mehmet will see it too."
    let db = TestDb::new().await;
    let (ali, ayse, mehmet, can, page, task, page2) = (id(), id(), id(), id(), id(), id(), id());
    setup(
        db.pool(),
        &[
            t(page, R::Owner, ali),
            t(page, R::Watcher, can),
            t(task, R::Owner, ali),
            t(task, R::Assignee, ayse),
            t(task, R::Watcher, mehmet),
            t(task, R::Watcher, can),
            t(page2, R::Owner, ali),
            t(page2, R::LinkedTo, page),
        ],
    )
    .await;
    let perms = engine().permissions();
    let mut conn = db.pool().acquire().await.unwrap();

    let link = t(page, R::LinkedTo, task);
    let preview = perms.preview(&mut conn, link).await.unwrap();
    let mut expected = vec![ayse, mehmet];
    expected.sort();
    // Can already sees the page; page2 (linked to page) gains the same people.
    let mut items: Vec<PreviewItem> = vec![
        PreviewItem {
            item_id: page,
            new_viewers: expected.clone(),
        },
        PreviewItem {
            item_id: page2,
            new_viewers: expected,
        },
    ];
    items.sort_by_key(|i| i.item_id);
    assert_eq!(preview, items);
    // Nothing was written.
    assert!(
        !perms
            .check(db.pool(), ayse, page, Perms::VIEW)
            .await
            .unwrap()
    );

    // "Adding Deniz to the task also shares its 1 linked page": only after the link exists.
    setup(db.pool(), &[link]).await;
    let deniz = id();
    let preview = perms
        .preview(&mut conn, t(task, R::Watcher, deniz))
        .await
        .unwrap();
    let gained: Vec<Uuid> = preview.iter().map(|i| i.item_id).collect();
    let mut expected = vec![task, page, page2];
    expected.sort();
    assert_eq!(gained, expected);
    assert!(preview.iter().all(|i| i.new_viewers == [deniz]));

    // An action that changes nothing previews nothing.
    assert!(perms.preview(&mut conn, link).await.unwrap().is_empty());
    assert!(
        perms
            .preview(&mut conn, t(task, R::Watcher, ayse))
            .await
            .unwrap()
            .is_empty()
    );
}

/// Item attributes as the `items` module would give them.
struct Attrs(HashMap<Uuid, ItemAttrs>);

impl AccessContext for Attrs {
    async fn item_attrs(
        &self,
        _conn: &mut PgConnection,
        items: &[Uuid],
    ) -> sqlx::Result<HashMap<Uuid, ItemAttrs>> {
        Ok(items
            .iter()
            .filter_map(|i| self.0.get(i).map(|a| (*i, *a)))
            .collect())
    }

    async fn team_policies(
        &self,
        _conn: &mut PgConnection,
        _teams: &[Uuid],
    ) -> sqlx::Result<HashMap<Uuid, RolePolicy>> {
        Ok(HashMap::new())
    }
}

#[tokio::test]
async fn preview_visibility_lists_who_a_wider_mode_lets_in() {
    // V7, V12: "If everyone in the team may see this task, Mehmet and Can will see it too."
    let db = TestDb::new().await;
    let (team, ali, ayse, mehmet, can) = (id(), id(), id(), id(), id());
    let (task, page) = (id(), id());
    let attrs = ItemAttrs {
        team_visibility: TeamVisibility::Assignees,
        created_by: Some(ali),
        ..ItemAttrs::default()
    };
    let engine = AccessEngine::new(
        Attrs(HashMap::from([(task, attrs)])),
        AccessConfig::default(),
    );
    let mut tx = db.pool().begin().await.unwrap();
    for tuple in [
        t(team, R::TeamMember, ali),
        t(team, R::TeamMember, ayse),
        t(team, R::TeamMember, mehmet),
        t(team, R::TeamGuest, can),
        t(task, R::OwnedBy, team),
        t(task, R::Assignee, ayse),
        t(page, R::Owner, ali),
        t(page, R::LinkedTo, task),
    ] {
        engine.grant(&mut tx, tuple).await.unwrap();
    }
    tx.commit().await.unwrap();
    let perms = engine.permissions();
    let mut conn = db.pool().acquire().await.unwrap();

    let preview = perms
        .preview_visibility(&mut conn, task, TeamVisibility::All)
        .await
        .unwrap();
    let mut gained = vec![mehmet, can];
    gained.sort();
    let mut expected = vec![
        PreviewItem {
            item_id: task,
            new_viewers: gained.clone(),
        },
        // The linked page shows its item's viewers (V3).
        PreviewItem {
            item_id: page,
            new_viewers: gained,
        },
    ];
    expected.sort_by_key(|i| i.item_id);
    assert_eq!(preview, expected);
    // Nothing was written.
    assert!(
        !perms
            .check(db.pool(), mehmet, task, Perms::VIEW)
            .await
            .unwrap()
    );
    // Narrowing, or keeping the mode, lets nobody in.
    assert!(
        perms
            .preview_visibility(&mut conn, task, TeamVisibility::Assignees)
            .await
            .unwrap()
            .is_empty()
    );
}

// --- endpoints ------------------------------------------------------------------------------

struct App {
    db: TestDb,
    router: Router,
    /// Items the labels pretend the caller cannot view, as the items module would (V9).
    hidden: Arc<std::sync::Mutex<Vec<Uuid>>>,
}

/// Labels every item the actor may view as `item` with its id as title; the others are left out,
/// as the items module does (V9).
struct ViewableLabels(sqlx::PgPool, Arc<std::sync::Mutex<Vec<Uuid>>>);

impl access::http::ItemLabels for ViewableLabels {
    fn labels<'a>(&'a self, actor: Uuid, ids: &'a [Uuid]) -> access::http::LabelsFuture<'a> {
        Box::pin(async move {
            let mut labels = std::collections::HashMap::new();
            for &item in ids {
                let viewable = engine()
                    .permissions()
                    .check(&self.0, actor, item, Perms::VIEW)
                    .await
                    .map_err(|err| kernel::AppError::Internal(Box::new(err)))?;
                if viewable && !self.1.lock().unwrap().contains(&item) {
                    labels.insert(
                        item,
                        access::http::ItemLabel {
                            kind: "item".into(),
                            title: item.to_string(),
                        },
                    );
                }
            }
            Ok(labels)
        })
    }
}

impl App {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let clock = FixedClock::new(Utc.with_ymd_and_hms(2026, 11, 22, 12, 0, 0).unwrap());
        let identity = IdentityService::new(
            db.pool().clone(),
            Arc::new(clock),
            EmailSettings {
                sender: Arc::new(RecordingEmailSender::default()),
                web_url: "https://app.test".into(),
            },
        );
        let hidden = Arc::new(std::sync::Mutex::new(Vec::new()));
        let router = identity::http::router(identity.clone()).merge(router(AccessHttpState {
            permissions: engine().permissions(),
            identity,
            pool: db.pool().clone(),
            labels: Arc::new(ViewableLabels(db.pool().clone(), hidden.clone())),
        }));
        Self { db, router, hidden }
    }

    async fn call(&self, method: Method, uri: &str, token: &str, body: Option<Value>) -> Response {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::AUTHORIZATION, format!("Bearer {token}"));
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

    /// Registers a native client; returns its user id and bearer token.
    async fn user(&self, email: &str) -> (Uuid, String) {
        let response = self
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/auth/register")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "email": email,
                            "password": "correct horse",
                            "display_name": "Test",
                            "client": "native",
                            "accepted_legal": identity::legal::current_acceptances(),
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let body = json_body(response).await;
        let user_id = body["user"]["id"].as_str().unwrap().parse().unwrap();
        (user_id, body["token"].as_str().unwrap().to_owned())
    }
}

async fn json_body(response: Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn explanation_endpoint() {
    let app = App::new().await;
    let (ali, ali_token) = app.user("ali@example.test").await;
    let (_, can_token) = app.user("can@example.test").await;
    let task = id();
    setup(app.db.pool(), &[t(task, R::Owner, ali)]).await;

    let uri = format!("/access/items/{task}/explanation");
    let response = app.call(Method::GET, &uri, &ali_token, None).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_body(response).await,
        json!({
            "permissions": ["view", "edit", "share", "link", "manage", "delete"],
            "reasons": [{ "kind": "owner" }],
        })
    );
    // Someone without access learns nothing (V9).
    let response = app.call(Method::GET, &uri, &can_token, None).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    // Unauthenticated.
    let response = app.call(Method::GET, &uri, "nope", None).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn preview_endpoint_checks_the_actors_rights() {
    let app = App::new().await;
    let (ali, ali_token) = app.user("ali@example.test").await;
    let (ayse, ayse_token) = app.user("ayse@example.test").await;
    let (page, task, secret) = (id(), id(), id());
    setup(
        app.db.pool(),
        &[
            t(page, R::Owner, ali),
            t(task, R::Owner, ali),
            t(task, R::Assignee, ayse),
            t(secret, R::Owner, ayse),
        ],
    )
    .await;

    let link = json!({ "action": "link", "page_id": page, "item_id": task });
    let response = app
        .call(Method::POST, "/access/preview", &ali_token, Some(link))
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    assert_eq!(
        body["items"],
        json!([{ "item_id": page, "kind": "item", "title": page.to_string(), "new_viewers": [ayse] }])
    );
    // V7: the dialog can name the person.
    assert_eq!(body["people"].as_array().unwrap().len(), 1);
    assert_eq!(body["people"][0]["id"], json!(ayse));
    assert!(body["people"][0]["display_name"].is_string());

    // V4: Ali cannot link to an item he cannot see (404, not revealed).
    let hidden = json!({ "action": "link", "page_id": page, "item_id": secret });
    let response = app
        .call(Method::POST, "/access/preview", &ali_token, Some(hidden))
        .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // V5: Ayşe sees the task but may not add members (403).
    let add =
        json!({ "action": "add_member", "item_id": task, "user_id": id(), "role": "watcher" });
    let response = app
        .call(
            Method::POST,
            "/access/preview",
            &ayse_token,
            Some(add.clone()),
        )
        .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let response = app
        .call(Method::POST, "/access/preview", &ali_token, Some(add))
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    // T7.7.4: the task itself is not listed; with nothing else to see, no warning is needed.
    assert_eq!(
        json_body(response).await,
        json!({ "items": [], "people": [] })
    );

    // A linked page the new member would see is listed by name. An id without an account has
    // no name to show; neither has a real stranger, whose name cannot be looked up this way (V1).
    setup(app.db.pool(), &[t(page, R::LinkedTo, task)]).await;
    let (stranger, _) = app.user("stranger@example.test").await;
    for someone in [id(), stranger] {
        let add = json!({
            "action": "add_member", "item_id": task, "user_id": someone, "role": "watcher"
        });
        let response = app
            .call(Method::POST, "/access/preview", &ali_token, Some(add))
            .await;
        let body = json_body(response).await;
        assert_eq!(
            body["items"],
            json!([{
                "item_id": page, "kind": "item", "title": page.to_string(),
                "new_viewers": [someone]
            }])
        );
        assert_eq!(body["people"][0]["id"], json!(someone));
        assert!(body["people"][0]["display_name"].is_null());
    }

    // V12: changing the mode needs MANAGE. Ayşe (assignee) may not; Ali (owner) may. A personal
    // item's mode changes nothing, so nobody is listed.
    let mode = json!({ "action": "set_visibility", "item_id": task, "visibility": "all" });
    let response = app
        .call(
            Method::POST,
            "/access/preview",
            &ayse_token,
            Some(mode.clone()),
        )
        .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let response = app
        .call(Method::POST, "/access/preview", &ali_token, Some(mode))
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_body(response).await,
        json!({ "items": [], "people": [] })
    );
    let hidden = json!({ "action": "set_visibility", "item_id": secret, "visibility": "all" });
    let response = app
        .call(Method::POST, "/access/preview", &ali_token, Some(hidden))
        .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

/// Y8, V7: moving a page into a shared notebook lists who gains it; moving it out lists who
/// loses it. The page's own members keep it either way (Y7). Only the owner's move changes
/// access; anyone else's previews nothing, and a stranger learns nothing (V9).
#[tokio::test]
async fn preview_endpoint_for_a_page_move_lists_who_gains_and_who_loses() {
    let app = App::new().await;
    let (ali, ali_token) = app.user("ali@example.test").await;
    let (ayse, ayse_token) = app.user("ayse@example.test").await;
    let (_, stranger_token) = app.user("stranger@example.test").await;
    let (carl, mehmet) = (id(), id());
    let (page, shared, private) = (id(), id(), id());
    setup(
        app.db.pool(),
        &[
            t(shared, R::Owner, ali),
            t(shared, R::Viewer, carl),
            t(shared, R::Editor, mehmet),
            t(private, R::Owner, ali),
            t(page, R::Owner, ali),
            t(page, R::Viewer, ayse),
            t(page, R::InNotebook, private),
        ],
    )
    .await;
    let mut both = vec![carl, mehmet];
    both.sort();

    let perms = engine().permissions();
    let mut conn = app.db.pool().acquire().await.unwrap();
    let (gained, lost) = perms
        .preview_move(&mut conn, page, private, shared)
        .await
        .unwrap();
    assert_eq!(
        gained,
        vec![PreviewItem {
            item_id: page,
            new_viewers: both.clone()
        }]
    );
    assert!(lost.is_empty());
    // Nothing was written.
    assert!(
        !perms
            .check(app.db.pool(), carl, page, Perms::VIEW)
            .await
            .unwrap()
    );

    let move_in = json!({ "action": "move_page", "page_id": page, "notebook_id": shared });
    let response = app
        .call(
            Method::POST,
            "/access/preview",
            &ali_token,
            Some(move_in.clone()),
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    assert_eq!(body["items"][0]["new_viewers"], json!(both));
    assert_eq!(body["people"].as_array().unwrap().len(), 2);
    assert!(body.get("losing").is_none());

    // Ayşe's move is only her placement: it opens nothing.
    let response = app
        .call(
            Method::POST,
            "/access/preview",
            &ayse_token,
            Some(move_in.clone()),
        )
        .await;
    assert_eq!(
        response.status(),
        StatusCode::NOT_FOUND,
        "she cannot see the notebook"
    );
    let mine = id();
    setup(app.db.pool(), &[t(mine, R::Owner, ayse)]).await;
    let response = app
        .call(
            Method::POST,
            "/access/preview",
            &ayse_token,
            Some(json!({ "action": "move_page", "page_id": page, "notebook_id": mine })),
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_body(response).await,
        json!({ "items": [], "people": [] })
    );
    // A stranger learns nothing about the page.
    let response = app
        .call(
            Method::POST,
            "/access/preview",
            &stranger_token,
            Some(move_in),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Once it is in the shared notebook, moving it out lists who would lose it; Ayşe stays.
    let engine = engine();
    let mut tx = app.db.pool().begin().await.unwrap();
    engine
        .grant(&mut tx, t(page, R::InNotebook, shared))
        .await
        .unwrap();
    engine
        .revoke(&mut tx, t(page, R::InNotebook, private))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let (gained, lost) = perms
        .preview_move(&mut conn, page, shared, private)
        .await
        .unwrap();
    assert!(gained.is_empty());
    assert_eq!(
        lost,
        vec![PreviewItem {
            item_id: page,
            new_viewers: both.clone()
        }]
    );
    let move_out = json!({ "action": "move_page", "page_id": page, "notebook_id": private });
    let body = json_body(
        app.call(Method::POST, "/access/preview", &ali_token, Some(move_out))
            .await,
    )
    .await;
    assert_eq!(body["items"], json!([]));
    assert_eq!(body["losing"][0]["item_id"], json!(page));
    assert_eq!(body["losing"][0]["new_viewers"], json!(both));
    assert_eq!(body["losing_people"].as_array().unwrap().len(), 2);
}

/// V3 (T7.7.38): linking a page tells the person linking who will see the page but not the
/// item; people who already see both, or gain both, are not listed.
#[tokio::test]
async fn link_preview_lists_who_sees_the_page_but_not_the_item() {
    let app = App::new().await;
    let (ali, ali_token) = app.user("ali@example.test").await;
    let (ayse, _) = app.user("ayse@example.test").await;
    let (can, _) = app.user("can@example.test").await;
    let (page, task, other, solo) = (id(), id(), id(), id());
    setup(
        app.db.pool(),
        &[
            t(page, R::Owner, ali),
            t(page, R::Watcher, ayse),
            t(page, R::Watcher, can),
            t(task, R::Owner, ali),
            t(task, R::Watcher, can),
            t(other, R::Owner, ali),
            t(solo, R::Owner, ali),
        ],
    )
    .await;
    let perms = engine().permissions();
    let mut conn = app.db.pool().acquire().await.unwrap();
    assert_eq!(
        perms
            .link_blind_viewers(&mut conn, page, task)
            .await
            .unwrap(),
        [ayse]
    );

    let link = json!({ "action": "link", "page_id": page, "item_id": task });
    let body = json_body(
        app.call(Method::POST, "/access/preview", &ali_token, Some(link))
            .await,
    )
    .await;
    assert_eq!(body["items"], json!([]));
    assert_eq!(body["not_seeing"].as_array().unwrap().len(), 1);
    assert_eq!(body["not_seeing"][0]["id"], json!(ayse));
    assert!(body["not_seeing"][0]["display_name"].is_string());

    // Nobody else sees either: nothing to tell.
    let lonely = json!({ "action": "link", "page_id": other, "item_id": solo });
    let body = json_body(
        app.call(Method::POST, "/access/preview", &ali_token, Some(lonely))
            .await,
    )
    .await;
    assert_eq!(body, json!({ "items": [], "people": [] }));
}

/// V7, V9 (T7.7.4): an item the caller cannot view is not named, nor listed at all.
#[tokio::test]
async fn preview_endpoint_never_names_what_the_caller_cannot_see() {
    let app = App::new().await;
    let (ali, ali_token) = app.user("ali@example.test").await;
    let (task, shown, hidden) = (id(), id(), id());
    setup(
        app.db.pool(),
        &[
            t(task, R::Owner, ali),
            t(shown, R::Owner, ali),
            t(shown, R::LinkedTo, task),
            t(hidden, R::Owner, ali),
            t(hidden, R::LinkedTo, task),
        ],
    )
    .await;
    app.hidden.lock().unwrap().push(hidden);
    let add =
        json!({ "action": "add_member", "item_id": task, "user_id": id(), "role": "watcher" });
    let body = json_body(
        app.call(Method::POST, "/access/preview", &ali_token, Some(add))
            .await,
    )
    .await;
    let listed: Vec<&str> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["item_id"].as_str().unwrap())
        .collect();
    assert_eq!(listed, [shown.to_string()]);
    assert!(!body.to_string().contains(&hidden.to_string()));
}

#[tokio::test]
async fn preview_endpoint_for_a_goal_link_warns_or_refuses_d8() {
    let app = App::new().await;
    let (ali, ali_token) = app.user("ali@example.test").await;
    let (ayse, ayse_token) = app.user("ayse@example.test").await;
    let (goal, task, hers) = (id(), id(), id());
    setup(
        app.db.pool(),
        &[
            t(goal, R::Owner, ali),
            t(goal, R::Watcher, ayse),
            t(task, R::Owner, ali),
            t(hers, R::Owner, ayse),
        ],
    )
    .await;
    // K1: Ayşe would start watching Ali's task through the goal (V7, D9).
    let k1 = json!({ "action": "goal_link", "goal_id": goal, "item_id": task });
    let response = app
        .call(
            Method::POST,
            "/access/preview",
            &ali_token,
            Some(k1.clone()),
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    assert_eq!(body["items"][0]["item_id"], json!(task));
    assert_eq!(body["items"][0]["new_viewers"], json!([ayse]));
    // A watcher of the goal may not link to it: 403, as the link itself.
    let response = app
        .call(Method::POST, "/access/preview", &ayse_token, Some(k1))
        .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    // Ali cannot see Ayşe's task: 404 (V9).
    let hidden = json!({ "action": "goal_link", "goal_id": goal, "item_id": hers });
    let response = app
        .call(
            Method::POST,
            "/access/preview",
            &ali_token,
            Some(hidden.clone()),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    // Once someone outside the goal sees it, a link is refused with the reason (UX2).
    setup(app.db.pool(), &[t(task, R::Watcher, id())]).await;
    let outside = json!({ "action": "goal_link", "goal_id": goal, "item_id": task });
    let response = app
        .call(Method::POST, "/access/preview", &ali_token, Some(outside))
        .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = json_body(response).await;
    assert_eq!(body["error"]["fields"][0]["field"], "item_id");
    assert_eq!(body["error"]["fields"][0]["code"], "outside_goal");
}
