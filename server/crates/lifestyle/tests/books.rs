//! Books and courses (T6.3.2, PRD M1, M3, AK5): adding them, progress as the furthest page or
//! lesson, sharing and the module's own switch, through the routes, against Postgres 17. Requires
//! Docker (or `TEST_DATABASE_URL`).

// Integration-test file: panics are the failure mechanism, including in helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use access::{Relation as R, RelationTuple};
use axum::http::Method;
use serde_json::{Value, json};
use support::World;

async fn add(w: &World, token: &str, body: Value) -> Value {
    w.call(Method::POST, "/books", token, Some(body)).await
}

async fn reached(w: &World, token: &str, book: &Value, part: u32) {
    let id = book["tracker"]["item"]["id"].as_str().unwrap();
    w.call(
        Method::POST,
        &format!("/trackers/{id}/entries"),
        token,
        Some(json!({ "value": part.to_string() })),
    )
    .await;
}

async fn list(w: &World, token: &str) -> Vec<Value> {
    w.call(Method::GET, "/books", token, None)
        .await
        .as_array()
        .unwrap()
        .clone()
}

#[tokio::test]
async fn m3_books_and_courses_keep_the_furthest_page_or_lesson() {
    let w = World::new().await;
    let (_, token) = w.user("ali-books@example.test").await;
    w.switch_on(&token, "books").await;
    let book = add(
        &w,
        &token,
        json!({ "name": "Suç ve Ceza", "kind": "book", "total": 320 }),
    )
    .await;
    assert_eq!(book["kind"], "book");
    assert_eq!(book["tracker"]["item"]["kind"], "module:books");
    assert_eq!(book["tracker"]["unit"], "sayfa");
    assert_eq!(book["progress"]["target_value"], "320");
    let course = add(
        &w,
        &token,
        json!({ "name": "Rust kursu", "kind": "course", "total": 12 }),
    )
    .await;
    assert_eq!(course["tracker"]["item"]["kind"], "module:books-course");
    assert_eq!(course["tracker"]["unit"], "ders");

    // Looking back at an earlier page does not lose the furthest one.
    for page in [40, 120, 80] {
        reached(&w, &token, &book, page).await;
    }
    reached(&w, &token, &course, 12).await;
    let books = list(&w, &token).await;
    let names: Vec<&str> = books
        .iter()
        .map(|b| b["tracker"]["item"]["title"].as_str().unwrap())
        .collect();
    // Unfinished first.
    assert_eq!(names, ["Suç ve Ceza", "Rust kursu"]);
    assert_eq!(books[0]["progress"]["value"], "120");
    assert_eq!(books[0]["progress"]["remaining"], "200");
    assert_eq!(books[1]["kind"], "course");
    assert_eq!(books[1]["progress"]["remaining"], "0");

    for body in [
        json!({ "name": "X", "kind": "book", "total": 0 }),
        json!({ "name": "X", "kind": "book", "total": 100_001 }),
        json!({ "name": "X", "kind": "book" }),
        json!({ "name": " ", "kind": "course", "total": 3 }),
        json!({ "name": "X", "kind": "film", "total": 3 }),
    ] {
        assert_eq!(
            w.status(Method::POST, "/books", &token, Some(body)).await,
            422
        );
    }
}

#[tokio::test]
async fn ak5_a_shared_book_shows_each_persons_page() {
    let w = World::new().await;
    let (_, ali) = w.user("ali-books-s@example.test").await;
    let (ayse_id, ayse) = w.user("ayse-books-s@example.test").await;
    let (_, can) = w.user("can-books-s@example.test").await;
    for token in [&ali, &ayse, &can] {
        w.switch_on(token, "books").await;
    }
    let book = add(
        &w,
        &ali,
        json!({ "name": "Ortak kitap", "kind": "book", "total": 200 }),
    )
    .await;
    assert!(list(&w, &ayse).await.is_empty());
    let id = book["tracker"]["item"]["id"].as_str().unwrap().to_owned();
    let mut tx = w.db.pool().begin().await.unwrap();
    w.access
        .grant(
            &mut tx,
            RelationTuple::new(id.parse().unwrap(), R::Assignee, ayse_id),
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
    reached(&w, &ali, &book, 50).await;
    reached(&w, &ayse, &book, 90).await;
    let shared = list(&w, &ayse).await;
    assert_eq!(shared.len(), 1);
    let mut values: Vec<&str> = shared[0]["progress"]["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["value"].as_str().unwrap())
        .collect();
    values.sort_unstable();
    assert_eq!(values, ["50", "90"]);
    assert!(list(&w, &can).await.is_empty());
}

#[tokio::test]
async fn m1_books_have_their_own_switch() {
    let w = World::new().await;
    let (_, token) = w.user("ali-books-m@example.test").await;
    // The series module on does not open books.
    w.turn_on(&token).await;
    assert_eq!(w.status(Method::GET, "/books", &token, None).await, 404);
    w.switch_on(&token, "books").await;
    add(
        &w,
        &token,
        json!({ "name": "Kitap", "kind": "book", "total": 10 }),
    )
    .await;
    assert_eq!(list(&w, &token).await.len(), 1);
    // Series and books do not mix.
    assert!(
        w.call(Method::GET, "/series", &token, None)
            .await
            .as_array()
            .unwrap()
            .is_empty()
    );
    w.call(
        Method::PUT,
        "/modules/books",
        &token,
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(w.status(Method::GET, "/books", &token, None).await, 404);
    w.switch_on(&token, "books").await;
    assert_eq!(list(&w, &token).await.len(), 1);
}
