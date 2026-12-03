//! Belongings (T6.3.4, PRD M1, M3): where things are, moving them and who sees them, through the
//! routes, against Postgres 17. Requires Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use axum::http::Method;
use serde_json::{Value, json};
use support::World;

async fn put(w: &World, token: &str, name: &str, place: &str) -> Value {
    w.call(
        Method::POST,
        "/belongings",
        token,
        Some(json!({ "name": name, "place": place })),
    )
    .await
}

async fn list(w: &World, token: &str) -> Vec<(String, String)> {
    w.call(Method::GET, "/belongings", token, None)
        .await
        .as_array()
        .unwrap()
        .iter()
        .map(|b| {
            (
                b["item"]["title"].as_str().unwrap().to_owned(),
                b["place"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[tokio::test]
async fn m3_belongings_are_listed_by_place_and_can_be_moved() {
    let w = World::new().await;
    let (_, token) = w.user("ali-things@example.test").await;
    w.switch_on(&token, "belongings").await;
    let passport = put(&w, &token, "Pasaport", "  Yatak odası, çekmece ").await;
    assert_eq!(passport["item"]["kind"], "module:belongings");
    assert_eq!(passport["place"], "Yatak odası, çekmece");
    put(&w, &token, "Yedek anahtar", "Antre, dolap").await;
    put(&w, &token, "Garanti belgeleri", "Yatak odası, çekmece").await;
    assert_eq!(
        list(&w, &token).await,
        [
            ("Yedek anahtar".to_owned(), "Antre, dolap".to_owned()),
            (
                "Garanti belgeleri".to_owned(),
                "Yatak odası, çekmece".to_owned()
            ),
            ("Pasaport".to_owned(), "Yatak odası, çekmece".to_owned()),
        ]
    );

    // Moving it is changing its place.
    let id = passport["item"]["id"].as_str().unwrap();
    w.call(
        Method::PATCH,
        &format!("/items/{id}"),
        &token,
        Some(json!({ "description": "Çalışma odası, kasa" })),
    )
    .await;
    assert!(
        list(&w, &token)
            .await
            .contains(&("Pasaport".to_owned(), "Çalışma odası, kasa".to_owned()))
    );

    for body in [
        json!({ "name": "X", "place": " " }),
        json!({ "name": "X", "place": "ç".repeat(201) }),
        json!({ "name": " ", "place": "Antre" }),
        json!({ "name": "X" }),
    ] {
        assert_eq!(
            w.status(Method::POST, "/belongings", &token, Some(body))
                .await,
            422
        );
    }
}

#[tokio::test]
async fn m1_belongings_are_private_and_have_their_own_switch() {
    let w = World::new().await;
    let (_, ali) = w.user("ali-things-m@example.test").await;
    let (_, ayse) = w.user("ayse-things-m@example.test").await;
    assert_eq!(w.status(Method::GET, "/belongings", &ali, None).await, 404);
    w.switch_on(&ali, "belongings").await;
    w.switch_on(&ayse, "belongings").await;
    let passport = put(&w, &ali, "Pasaport", "Çekmece").await;
    // Someone else sees neither the thing nor where it is.
    assert!(list(&w, &ayse).await.is_empty());
    let id = passport["item"]["id"].as_str().unwrap();
    assert_eq!(
        w.status(Method::GET, &format!("/items/{id}"), &ayse, None)
            .await,
        404
    );
    // Switched off, it is gone for the owner too, and back when switched on.
    w.call(
        Method::PUT,
        "/modules/belongings",
        &ali,
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(w.status(Method::GET, "/belongings", &ali, None).await, 404);
    assert_eq!(
        w.status(Method::GET, &format!("/items/{id}"), &ali, None)
            .await,
        404
    );
    w.switch_on(&ali, "belongings").await;
    assert_eq!(list(&w, &ali).await.len(), 1);
}
