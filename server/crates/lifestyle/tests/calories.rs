//! Calories (T6.3.3, PRD M1, M3, K2): a daily limit, meals summed by the day and going over it,
//! through the routes, against Postgres 17. Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use axum::http::Method;
use chrono::Duration;
use serde_json::{Value, json};
use support::World;

async fn ate(w: &World, token: &str, limit: &Value, kcal: &str, meal: &str) {
    let id = limit["tracker"]["item"]["id"].as_str().unwrap();
    w.call(
        Method::POST,
        &format!("/trackers/{id}/entries"),
        token,
        Some(json!({ "value": kcal, "note": meal })),
    )
    .await;
}

async fn today(w: &World, token: &str) -> Value {
    w.call(Method::GET, "/calories", token, None).await[0]["today"].clone()
}

#[tokio::test]
async fn k2_meals_are_summed_by_the_day_against_the_limit() {
    const ALI: &str = "ali-kcal@example.test";
    let w = World::new().await;
    let (_, token) = w.user(ALI).await;
    w.switch_on(&token, "calories").await;
    let limit = w
        .call(
            Method::POST,
            "/calories",
            &token,
            Some(json!({ "name": "Kalori", "daily_limit": 2000 })),
        )
        .await;
    assert_eq!(limit["tracker"]["item"]["kind"], "module:calories");
    assert_eq!(limit["tracker"]["unit"], "kcal");
    assert_eq!(limit["tracker"]["period"]["type"], "day");
    assert_eq!(limit["today"]["target_value"], "2000");

    ate(&w, &token, &limit, "600", "Kahvaltı").await;
    let day = today(&w, &token).await;
    assert_eq!(day["value"], "600");
    assert_eq!(day["remaining"], "1400");
    assert_eq!(day["over_limit"], false);
    ate(&w, &token, &limit, "1500", "Akşam yemeği").await;
    let day = today(&w, &token).await;
    assert_eq!(day["value"], "2100");
    assert_eq!(day["over_limit"], true);
    assert_eq!(day["exceeded_by"], "100");

    // The meal's name is kept with it.
    let id = limit["tracker"]["item"]["id"].as_str().unwrap();
    let entries = w
        .call(
            Method::GET,
            &format!("/trackers/{id}/entries"),
            &token,
            None,
        )
        .await;
    let notes: Vec<&str> = entries["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["note"].as_str().unwrap())
        .collect();
    assert!(notes.contains(&"Kahvaltı") && notes.contains(&"Akşam yemeği"));

    // A new day starts from zero.
    w.clock.advance(Duration::days(1));
    let token = w.login(ALI).await;
    let day = today(&w, &token).await;
    assert_eq!(day["value"], "0");
    assert_eq!(day["over_limit"], false);
    assert_eq!(day["remaining"], "2000");
}

#[tokio::test]
async fn m1_calorie_limits_are_checked_and_have_their_own_switch() {
    let w = World::new().await;
    let (_, token) = w.user("ali-kcal-m@example.test").await;
    assert_eq!(w.status(Method::GET, "/calories", &token, None).await, 404);
    w.switch_on(&token, "calories").await;
    for body in [
        json!({ "name": "Kalori", "daily_limit": 0 }),
        json!({ "name": "Kalori", "daily_limit": 20_001 }),
        json!({ "name": " ", "daily_limit": 2000 }),
        json!({ "name": "Kalori" }),
    ] {
        assert_eq!(
            w.status(Method::POST, "/calories", &token, Some(body))
                .await,
            422
        );
    }
    w.call(
        Method::POST,
        "/calories",
        &token,
        Some(json!({ "name": "Kalori", "daily_limit": 1800 })),
    )
    .await;
    // Others do not see it.
    let (_, ayse) = w.user("ayse-kcal-m@example.test").await;
    w.switch_on(&ayse, "calories").await;
    assert_eq!(
        w.call(Method::GET, "/calories", &ayse, None).await,
        json!([])
    );
    w.call(
        Method::PUT,
        "/modules/calories",
        &token,
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(w.status(Method::GET, "/calories", &token, None).await, 404);
}
