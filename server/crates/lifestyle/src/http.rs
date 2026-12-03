//! Lifestyle endpoints. Mount each module's router inside `idempotency::protect` and behind
//! `items::modules::gate` with its manifest ([`crate::SERIES`], [`crate::BOOKS`]): they answer
//! 404 while the module is off (M1).
//!
//! | Method | Path | Response |
//! |---|---|---|
//! | GET    | `/series` | 200 [`Show`]s: visible series and films, unfinished first (T6.3.1) |
//! | POST   | `/series` | 201 [`Show`]; body [`CreateShowRequest`] |
//! | GET    | `/books` | 200 [`Book`]s: visible books and courses, unfinished first (T6.3.2) |
//! | POST   | `/books` | 201 [`Book`]; body [`CreateBookRequest`] |
//!
//! Progress goes through `/trackers/{id}/entries` (the furthest episode, page or lesson),
//! renaming, sharing and deleting through `/items/{id}`.

use axum::extract::{FromRef, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use identity::IdentityService;
use identity::http::Authenticated;
use kernel::AppError;

use crate::books::{Book, Books, CreateBookRequest};
use crate::series::{CreateShowRequest, Series, Show};

impl FromRef<Series> for IdentityService {
    fn from_ref(series: &Series) -> Self {
        series.0.identity.clone()
    }
}

impl FromRef<Books> for IdentityService {
    fn from_ref(books: &Books) -> Self {
        books.0.identity.clone()
    }
}

/// The series routes; the app wraps them in the module gate.
pub fn series_router(series: Series) -> Router {
    Router::new()
        .route("/series", get(list_shows).post(create_show))
        .with_state(series)
}

/// The books routes; the app wraps them in the module gate.
pub fn books_router(books: Books) -> Router {
    Router::new()
        .route("/books", get(list_books).post(create_book))
        .with_state(books)
}

async fn list_shows(
    State(series): State<Series>,
    Authenticated(auth): Authenticated,
) -> Result<Json<Vec<Show>>, AppError> {
    series.list(auth.user_id.as_uuid()).await.map(Json)
}

async fn create_show(
    State(series): State<Series>,
    Authenticated(auth): Authenticated,
    Json(request): Json<CreateShowRequest>,
) -> Result<(StatusCode, Json<Show>), AppError> {
    let show = series.create(auth.user_id.as_uuid(), request).await?;
    Ok((StatusCode::CREATED, Json(show)))
}

async fn list_books(
    State(books): State<Books>,
    Authenticated(auth): Authenticated,
) -> Result<Json<Vec<Book>>, AppError> {
    books.list(auth.user_id.as_uuid()).await.map(Json)
}

async fn create_book(
    State(books): State<Books>,
    Authenticated(auth): Authenticated,
    Json(request): Json<CreateBookRequest>,
) -> Result<(StatusCode, Json<Book>), AppError> {
    let book = books.create(auth.user_id.as_uuid(), request).await?;
    Ok((StatusCode::CREATED, Json(book)))
}
