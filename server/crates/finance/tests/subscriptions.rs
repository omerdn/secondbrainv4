//! Subscriptions (T6.2.2, PRD M1, M2): renewal fees written to the budget once, reminders, and
//! what stops them, through the routes and the sweep, against Postgres 17. Requires Docker (or
//! `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use access::{Relation as R, RelationTuple};
use axum::http::Method;
use chrono::{TimeZone, Utc};
use serde_json::{Value, json};
use support::World;
use uuid::Uuid;

/// A user in Istanbul (UTC+3) with the budget module on and one category.
async fn setup(w: &World, email: &str) -> (Uuid, String, String) {
    let (id, token) = w.user(email).await;
    w.call(
        Method::PATCH,
        "/me",
        &token,
        Some(json!({ "timezone": "Europe/Istanbul" })),
    )
    .await;
    w.turn_on(&token).await;
    let category = w
        .call(
            Method::POST,
            "/budget/categories",
            &token,
            Some(json!({ "name": "Dijital", "monthly_limit": "1000" })),
        )
        .await;
    let category = category["tracker"]["item"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    (id, token, category)
}

async fn subscribe(w: &World, token: &str, body: Value) -> Value {
    w.call(Method::POST, "/budget/subscriptions", token, Some(body))
        .await
}

fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap()
}

async fn spent(w: &World, token: &str) -> Value {
    w.call(Method::GET, "/budget", token, None).await["total_spent"].clone()
}

async fn reminders(w: &World) -> Vec<Value> {
    sqlx::query_scalar(
        "SELECT payload FROM outbox WHERE event_type = 'finance.subscription_renewal_due'
         ORDER BY id",
    )
    .fetch_all(w.db.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn m2_a_fee_is_written_to_the_budget_once_on_each_renewal_day() {
    let w = World::new().await;
    const ALI: &str = "ali-sub@example.test";
    let (_, mut token, category) = setup(&w, ALI).await;
    // 3 December, 12:00 in Istanbul. The renewal on 1 December came before the subscription.
    let music = subscribe(
        &w,
        &token,
        json!({
            "name": "Müzik", "amount": "59.99", "every": "month",
            "first_renewal": "2026-11-05", "category_id": category,
        }),
    )
    .await;
    assert_eq!(music["next_renewal"], "2026-12-05");
    assert_eq!(music["item"]["kind"], "module:budget-subscription");
    assert_eq!(w.subscriptions.sweep().await.unwrap().charged, 0);

    // Just after midnight on 5 December in Istanbul (21:30 UTC the day before).
    w.clock.set(at(2026, 12, 4, 20, 59));
    assert_eq!(w.subscriptions.sweep().await.unwrap().charged, 0);
    w.clock.set(at(2026, 12, 4, 21, 30));
    assert_eq!(w.subscriptions.sweep().await.unwrap().charged, 1);
    assert_eq!(w.subscriptions.sweep().await.unwrap().charged, 0);
    // Overlapping sweeps write it once too.
    w.clock.set(at(2026, 12, 5, 8, 0));
    token = w.login(ALI).await;
    let (a, b) = tokio::join!(w.subscriptions.sweep(), w.subscriptions.sweep());
    assert_eq!(a.unwrap().charged + b.unwrap().charged, 0);
    assert_eq!(spent(&w, &token).await, "59.99");
    let entries = w
        .call(
            Method::GET,
            &format!("/trackers/{category}/entries"),
            &token,
            None,
        )
        .await;
    let entries = entries["items"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["local_date"], "2026-12-05");

    // The server was down on 5 January: two days later the fee is still written, on its day.
    w.clock.set(at(2027, 1, 7, 9, 0));
    token = w.login(ALI).await;
    assert_eq!(w.subscriptions.sweep().await.unwrap().charged, 1);
    assert_eq!(spent(&w, &token).await, "59.99");
    let entries = w
        .call(
            Method::GET,
            &format!("/trackers/{category}/entries"),
            &token,
            None,
        )
        .await;
    assert_eq!(entries["items"][0]["local_date"], "2027-01-05");
    // Longer than that, it is not written late.
    w.clock.set(at(2027, 2, 9, 9, 0));
    token = w.login(ALI).await;
    assert_eq!(w.subscriptions.sweep().await.unwrap().charged, 0);
    assert_eq!(spent(&w, &token).await, "0");

    // A yearly one renews on its day each year.
    w.clock.set(at(2027, 2, 10, 9, 0));
    token = w.login(ALI).await;
    subscribe(
        &w,
        &token,
        json!({
            "name": "Alan adı", "amount": "300", "every": "year",
            "first_renewal": "2027-02-11", "category_id": category,
        }),
    )
    .await;
    w.clock.set(at(2027, 2, 11, 9, 0));
    token = w.login(ALI).await;
    assert_eq!(w.subscriptions.sweep().await.unwrap().charged, 1);
    assert_eq!(spent(&w, &token).await, "300");
    w.clock.set(at(2027, 3, 11, 9, 0));
    token = w.login(ALI).await;
    let report = w.subscriptions.sweep().await.unwrap();
    // Only the monthly one renews on 5 March, already past.
    assert_eq!(report.charged, 0);

    let list = w
        .call(Method::GET, "/budget/subscriptions", &token, None)
        .await;
    let next: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["next_renewal"].as_str().unwrap())
        .collect();
    assert_eq!(next, ["2027-04-05", "2028-02-11"]);
}

#[tokio::test]
async fn m2_the_creator_is_reminded_once_before_a_renewal() {
    let w = World::new().await;
    let (ali, token, category) = setup(&w, "ali-sub-r@example.test").await;
    let created = subscribe(
        &w,
        &token,
        json!({
            "name": "Video", "amount": "149.90", "every": "month",
            "first_renewal": "2026-12-10", "category_id": category, "remind_days": 2,
        }),
    )
    .await;
    assert_eq!(created["remind_days"], 2);
    assert_eq!(w.subscriptions.sweep().await.unwrap().reminded, 0);
    // 8 December, 08:59 and 09:00 in Istanbul.
    w.clock.set(at(2026, 12, 8, 5, 59));
    assert_eq!(w.subscriptions.sweep().await.unwrap().reminded, 0);
    w.clock.set(at(2026, 12, 8, 6, 0));
    assert_eq!(w.subscriptions.sweep().await.unwrap().reminded, 1);
    w.clock.set(at(2026, 12, 9, 6, 0));
    assert_eq!(w.subscriptions.sweep().await.unwrap().reminded, 0);
    let sent = reminders(&w).await;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["user_id"], ali.to_string());
    assert_eq!(sent[0]["title"], "Video");
    assert_eq!(sent[0]["amount"], "149.9");
    assert_eq!(sent[0]["renewal_date"], "2026-12-10");
    // The charge on the day is separate from the reminder.
    w.clock.set(at(2026, 12, 10, 6, 0));
    let report = w.subscriptions.sweep().await.unwrap();
    assert_eq!((report.charged, report.reminded), (1, 0));
    // Next month's reminder.
    w.clock.set(at(2027, 1, 8, 6, 0));
    assert_eq!(w.subscriptions.sweep().await.unwrap().reminded, 1);
}

#[tokio::test]
async fn m1_a_cancelled_or_switched_off_subscription_writes_and_reminds_nothing() {
    let w = World::new().await;
    const ALI: &str = "ali-sub-c@example.test";
    let (_, mut token, category) = setup(&w, ALI).await;
    let body = |name: &str| {
        json!({
            "name": name, "amount": "10", "every": "month",
            "first_renewal": "2026-12-05", "category_id": category, "remind_days": 0,
        })
    };
    let archived = subscribe(&w, &token, body("Arşivlenen")).await;
    let trashed = subscribe(&w, &token, body("Silinen")).await;
    let id = |s: &Value| s["item"]["id"].as_str().unwrap().to_owned();
    w.call(
        Method::POST,
        &format!("/items/{}/archive", id(&archived)),
        &token,
        None,
    )
    .await;
    w.call(
        Method::DELETE,
        &format!("/items/{}", id(&trashed)),
        &token,
        None,
    )
    .await;
    w.clock.set(at(2026, 12, 5, 9, 0));
    let report = w.subscriptions.sweep().await.unwrap();
    assert_eq!((report.charged, report.reminded), (0, 0));

    // The module switched off: nothing is written or reminded until it is on again.
    token = w.login(ALI).await;
    subscribe(&w, &token, body("Kapalı")).await;
    w.call(
        Method::PUT,
        "/modules/budget",
        &token,
        Some(json!({ "enabled": false })),
    )
    .await;
    w.clock.set(at(2027, 1, 5, 9, 0));
    let report = w.subscriptions.sweep().await.unwrap();
    assert_eq!((report.charged, report.reminded), (0, 0));
    token = w.login(ALI).await;
    w.turn_on(&token).await;
    let report = w.subscriptions.sweep().await.unwrap();
    assert_eq!((report.charged, report.reminded), (1, 1));
    assert!(reminders(&w).await.iter().all(|r| r["title"] == "Kapalı"));
}

#[tokio::test]
async fn m2_subscription_requests_are_checked() {
    let w = World::new().await;
    let (_, token, category) = setup(&w, "ali-sub-v@example.test").await;
    let (ayse_id, ayse, _) = setup(&w, "ayse-sub-v@example.test").await;
    let body = |change: Value| {
        let mut body = json!({
            "name": "Müzik", "amount": "59.99", "every": "month",
            "first_renewal": "2026-12-05", "category_id": category,
        });
        for (key, value) in change.as_object().unwrap() {
            body[key] = value.clone();
        }
        body
    };
    for (change, status) in [
        (json!({ "name": " " }), 422),
        (json!({ "amount": "0" }), 422),
        (json!({ "amount": "1.23456" }), 422),
        (json!({ "remind_days": 31 }), 422),
        (json!({ "every": "week" }), 422),
        (json!({ "category_id": Uuid::now_v7() }), 404),
    ] {
        assert_eq!(
            w.status(
                Method::POST,
                "/budget/subscriptions",
                &token,
                Some(body(change))
            )
            .await,
            status
        );
    }
    // Only into a budget category.
    let other = subscribe(&w, &token, body(json!({}))).await;
    let other = other["item"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        w.status(
            Method::POST,
            "/budget/subscriptions",
            &token,
            Some(body(json!({ "category_id": other })))
        )
        .await,
        422
    );
    // Someone else's category: not found, or forbidden while only watching it.
    assert_eq!(
        w.status(
            Method::POST,
            "/budget/subscriptions",
            &ayse,
            Some(body(json!({})))
        )
        .await,
        404
    );
    let mut tx = w.db.pool().begin().await.unwrap();
    w.access
        .grant(
            &mut tx,
            RelationTuple::new(category.parse().unwrap(), R::Watcher, ayse_id),
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        w.status(
            Method::POST,
            "/budget/subscriptions",
            &ayse,
            Some(body(json!({})))
        )
        .await,
        403
    );
    // Ayşe does not see Ali's subscriptions, only his category.
    let listed = w
        .call(Method::GET, "/budget/subscriptions", &ayse, None)
        .await;
    assert_eq!(listed, json!([]));
}
