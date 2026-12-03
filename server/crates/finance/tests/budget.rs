//! The budget module (T6.2.1, PRD M1, M2, K2) through its routes, the module switch and the
//! tracker routes, against Postgres 17. Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use access::{Relation as R, RelationTuple};
use axum::http::Method;
use chrono::{TimeZone, Utc};
use serde_json::json;
use support::World;
use uuid::Uuid;

#[tokio::test]
async fn k2_categories_track_the_months_spending_against_their_limits() {
    let w = World::new().await;
    let (_, token) = w.user("ali-budget@example.test").await;

    // Off: the routes are not there (M1).
    assert_eq!(w.status(Method::GET, "/budget", &token, None).await, 404);
    let market = json!({ "name": "Market", "monthly_limit": "3000" });
    assert_eq!(
        w.status(
            Method::POST,
            "/budget/categories",
            &token,
            Some(market.clone())
        )
        .await,
        404
    );

    w.turn_on(&token).await;
    let empty = w.call(Method::GET, "/budget", &token, None).await;
    assert_eq!(empty["categories"], json!([]));
    assert_eq!(empty["total_limit"], "0");

    let created = w
        .call(Method::POST, "/budget/categories", &token, Some(market))
        .await;
    assert_eq!(created["tracker"]["item"]["kind"], "module:budget");
    assert_eq!(created["tracker"]["unit"], "TL");
    assert_eq!(created["tracker"]["period"], json!({ "type": "month" }));
    assert_eq!(created["tracker"]["direction"], "limit");
    assert_eq!(created["month"]["remaining"], "3000");
    let market_id = created["tracker"]["item"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let fun = w
        .call(
            Method::POST,
            "/budget/categories",
            &token,
            Some(json!({ "name": "Eğlence", "monthly_limit": "500.50" })),
        )
        .await;
    let fun_id = fun["tracker"]["item"]["id"].as_str().unwrap().to_owned();

    w.spend(&token, &market_id, "1200").await;
    w.spend(&token, &market_id, "300.25").await;
    w.spend(&token, &fun_id, "600").await;

    let overview = w.call(Method::GET, "/budget", &token, None).await;
    let names: Vec<&str> = overview["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["tracker"]["item"]["title"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Eğlence", "Market"]);
    let market = &overview["categories"][1]["month"];
    assert_eq!(market["value"], "1500.25");
    assert_eq!(market["remaining"], "1499.75");
    assert_eq!(market["over_limit"], false);
    let fun = &overview["categories"][0]["month"];
    assert_eq!(fun["exceeded_by"], "99.5");
    assert_eq!(fun["over_limit"], true);
    assert_eq!(overview["total_limit"], "3500.5");
    assert_eq!(overview["total_spent"], "2100.25");
    assert_eq!(overview["total_remaining"], "1400.25");
    assert_eq!(overview["over_limit"], 1);

    // A new month starts from zero (K2).
    w.clock
        .set(Utc.with_ymd_and_hms(2027, 1, 1, 9, 0, 0).unwrap());
    let january = w.call(Method::GET, "/budget", &token, None).await;
    assert_eq!(january["total_spent"], "0");
    assert_eq!(january["over_limit"], 0);

    // The limit changes through the tracker; the category through its item.
    w.call(
        Method::PATCH,
        &format!("/trackers/{market_id}"),
        &token,
        Some(json!({ "target_value": "3500" })),
    )
    .await;
    let changed = w.call(Method::GET, "/budget", &token, None).await;
    assert_eq!(changed["categories"][1]["month"]["target_value"], "3500");
}

#[tokio::test]
async fn k2_category_requests_are_checked() {
    let w = World::new().await;
    let (_, token) = w.user("ali-budget-v@example.test").await;
    w.turn_on(&token).await;
    for body in [
        json!({ "name": " ", "monthly_limit": "100" }),
        json!({ "name": "Market", "monthly_limit": "0" }),
        json!({ "name": "Market", "monthly_limit": "-5" }),
    ] {
        assert_eq!(
            w.status(Method::POST, "/budget/categories", &token, Some(body))
                .await,
            422
        );
    }
}

#[tokio::test]
async fn m1_a_switched_off_budget_is_hidden_from_those_it_was_shared_with() {
    let w = World::new().await;
    let (_, ali) = w.user("ali-budget-s@example.test").await;
    let (ayse_id, ayse) = w.user("ayse-budget-s@example.test").await;
    w.turn_on(&ali).await;
    w.turn_on(&ayse).await;
    let created = w
        .call(
            Method::POST,
            "/budget/categories",
            &ali,
            Some(json!({ "name": "Ev", "monthly_limit": "10000" })),
        )
        .await;
    let id: Uuid = created["tracker"]["item"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let mut tx = w.db.pool().begin().await.unwrap();
    w.access
        .grant(&mut tx, RelationTuple::new(id, R::Watcher, ayse_id))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let seen = w.call(Method::GET, "/budget", &ayse, None).await;
    assert_eq!(seen["categories"].as_array().unwrap().len(), 1);

    // Ali turns the module off: Ayşe's budget no longer lists his category, nor its spending.
    w.call(
        Method::PUT,
        "/modules/budget",
        &ali,
        Some(json!({ "enabled": false })),
    )
    .await;
    let seen = w.call(Method::GET, "/budget", &ayse, None).await;
    assert_eq!(seen["categories"], json!([]));
    assert_eq!(
        w.status(Method::GET, &format!("/trackers/{id}/summary"), &ayse, None)
            .await,
        404
    );
}
