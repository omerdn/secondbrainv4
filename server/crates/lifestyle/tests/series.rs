//! Series and films (T6.3.1, PRD M1, M3, AK5): adding them, progress as the last episode watched,
//! friends' progress side by side and what the module switch hides, through the routes, against
//! Postgres 17. Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use access::{Relation as R, RelationTuple};
use axum::http::Method;
use serde_json::{Value, json};
use support::World;

async fn add(w: &World, token: &str, body: Value) -> Value {
    w.call(Method::POST, "/series", token, Some(body)).await
}

async fn watched(w: &World, token: &str, show: &Value, episode: u32) {
    let id = show["tracker"]["item"]["id"].as_str().unwrap();
    w.call(
        Method::POST,
        &format!("/trackers/{id}/entries"),
        token,
        Some(json!({ "value": episode.to_string() })),
    )
    .await;
}

async fn list(w: &World, token: &str) -> Vec<Value> {
    w.call(Method::GET, "/series", token, None)
        .await
        .as_array()
        .unwrap()
        .clone()
}

#[tokio::test]
async fn m3_series_and_films_keep_the_last_episode_watched() {
    let w = World::new().await;
    let (_, token) = w.user("ali-series@example.test").await;
    w.turn_on(&token).await;
    let series = add(
        &w,
        &token,
        json!({ "name": "Uzay Yolu", "kind": "series", "episodes": 10 }),
    )
    .await;
    assert_eq!(series["kind"], "series");
    assert_eq!(series["tracker"]["item"]["kind"], "module:series");
    assert_eq!(series["tracker"]["unit"], "bölüm");
    assert_eq!(series["progress"]["target_value"], "10");
    assert_eq!(series["progress"]["value"], Value::Null);
    let film = add(&w, &token, json!({ "name": "Arka Bahçe", "kind": "film" })).await;
    assert_eq!(film["tracker"]["item"]["kind"], "module:series-film");
    assert_eq!(film["progress"]["target_value"], "1");

    // Going back to an earlier episode does not lose the furthest one.
    for episode in [3, 5, 4] {
        watched(&w, &token, &series, episode).await;
    }
    watched(&w, &token, &film, 1).await;
    let shows = list(&w, &token).await;
    let names: Vec<&str> = shows
        .iter()
        .map(|s| s["tracker"]["item"]["title"].as_str().unwrap())
        .collect();
    // Unfinished first.
    assert_eq!(names, ["Uzay Yolu", "Arka Bahçe"]);
    assert_eq!(shows[0]["progress"]["value"], "5");
    assert_eq!(shows[0]["progress"]["remaining"], "5");
    assert_eq!(shows[1]["progress"]["value"], "1");

    for (body, status) in [
        (json!({ "name": "X", "kind": "series" }), 422),
        (json!({ "name": "X", "kind": "series", "episodes": 0 }), 422),
        (
            json!({ "name": "X", "kind": "series", "episodes": 10_001 }),
            422,
        ),
        (json!({ "name": "X", "kind": "film", "episodes": 1 }), 422),
        (json!({ "name": " ", "kind": "film" }), 422),
        (json!({ "name": "X", "kind": "book" }), 422),
    ] {
        assert_eq!(
            w.status(Method::POST, "/series", &token, Some(body)).await,
            status
        );
    }
}

#[tokio::test]
async fn ak5_a_shared_series_shows_each_persons_progress_side_by_side() {
    let w = World::new().await;
    let (_, ali) = w.user("ali-series-s@example.test").await;
    let (ayse_id, ayse) = w.user("ayse-series-s@example.test").await;
    let (_, can) = w.user("can-series-s@example.test").await;
    for token in [&ali, &ayse, &can] {
        w.turn_on(token).await;
    }
    let series = add(
        &w,
        &ali,
        json!({ "name": "Ortak dizi", "kind": "series", "episodes": 8 }),
    )
    .await;
    // Not shared yet: nobody else sees it.
    assert!(list(&w, &ayse).await.is_empty());
    let id = series["tracker"]["item"]["id"].as_str().unwrap().to_owned();
    let mut tx = w.db.pool().begin().await.unwrap();
    w.access
        .grant(
            &mut tx,
            RelationTuple::new(id.parse().unwrap(), R::Assignee, ayse_id),
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();

    watched(&w, &ali, &series, 3).await;
    watched(&w, &ayse, &series, 6).await;
    watched(&w, &ayse, &series, 7).await;
    for token in [&ali, &ayse] {
        let shows = list(&w, token).await;
        assert_eq!(shows.len(), 1);
        let progress = &shows[0]["progress"];
        // The series' own value is the furthest anyone got; each person keeps theirs.
        assert_eq!(progress["value"], "7");
        let people: Vec<(String, String)> = progress["people"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p["user_id"].as_str().unwrap().to_owned(),
                    p["value"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        assert_eq!(people.len(), 2);
        assert!(people.contains(&(ayse_id.to_string(), "7".to_owned())));
        assert!(people.iter().any(|(_, value)| value == "3"));
    }
    // Someone it is not shared with sees nothing of it.
    assert!(list(&w, &can).await.is_empty());
    assert_eq!(
        w.status(Method::GET, &format!("/trackers/{id}"), &can, None)
            .await,
        404
    );
}

#[tokio::test]
async fn m1_series_are_hidden_while_the_module_is_off() {
    let w = World::new().await;
    let (ali_id, ali) = w.user("ali-series-m@example.test").await;
    let (ayse_id, ayse) = w.user("ayse-series-m@example.test").await;
    // Off by default.
    assert_eq!(w.status(Method::GET, "/series", &ali, None).await, 404);
    assert_eq!(
        w.status(
            Method::POST,
            "/series",
            &ali,
            Some(json!({ "name": "X", "kind": "film" }))
        )
        .await,
        404
    );
    w.turn_on(&ali).await;
    w.turn_on(&ayse).await;
    let film = add(&w, &ali, json!({ "name": "Film", "kind": "film" })).await;
    let id = film["tracker"]["item"]["id"].as_str().unwrap().to_owned();
    let mut tx = w.db.pool().begin().await.unwrap();
    w.access
        .grant(
            &mut tx,
            RelationTuple::new(id.parse().unwrap(), R::Assignee, ayse_id),
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(list(&w, &ayse).await.len(), 1);

    // The owner switches it off: their series is hidden from everyone, also from Ayşe.
    w.call(
        Method::PUT,
        "/modules/series",
        &ali,
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(w.status(Method::GET, "/series", &ali, None).await, 404);
    assert!(list(&w, &ayse).await.is_empty());
    assert_eq!(
        w.status(Method::GET, &format!("/trackers/{id}"), &ayse, None)
            .await,
        404
    );
    // Back on, it returns as it was.
    w.turn_on(&ali).await;
    let shows = list(&w, &ali).await;
    assert_eq!(shows.len(), 1);
    assert_eq!(
        shows[0]["tracker"]["item"]["owner"]["user_id"],
        ali_id.to_string()
    );
}
