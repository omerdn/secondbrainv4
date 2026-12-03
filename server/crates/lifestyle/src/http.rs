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
//! | GET    | `/belongings` | 200 [`Belonging`]s by place, then name (T6.3.4) |
//! | POST   | `/belongings` | 201 [`Belonging`]; body [`CreateBelongingRequest`] |
//! | GET    | `/calories` | 200 [`CalorieLimit`]s with today's total (T6.3.3) |
//! | POST   | `/calories` | 201 [`CalorieLimit`]; body [`CreateCalorieLimitRequest`] |
//!
//! Progress and meals go through `/trackers/{id}/entries` (the furthest episode, page or lesson;
//! a meal's kcal with its name as the note),
//! renaming, sharing and deleting through `/items/{id}`, as is moving a belonging (its place is
//! the item's description).

use axum::extract::{FromRef, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use identity::IdentityService;
use identity::http::Authenticated;
use kernel::AppError;

use crate::belongings::{Belonging, Belongings, CreateBelongingRequest};
use crate::books::{Book, Books, CreateBookRequest};
use crate::calories::{CalorieLimit, Calories, CreateCalorieLimitRequest};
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

impl FromRef<Belongings> for IdentityService {
    fn from_ref(belongings: &Belongings) -> Self {
        belongings.identity.clone()
    }
}

/// The belongings routes; the app wraps them in the module gate.
pub fn belongings_router(belongings: Belongings) -> Router {
    Router::new()
        .route("/belongings", get(list_belongings).post(create_belonging))
        .with_state(belongings)
}

impl FromRef<Calories> for IdentityService {
    fn from_ref(calories: &Calories) -> Self {
        calories.identity.clone()
    }
}

/// The calories routes; the app wraps them in the module gate.
pub fn calories_router(calories: Calories) -> Router {
    Router::new()
        .route("/calories", get(list_limits).post(create_limit))
        .with_state(calories)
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

async fn list_limits(
    State(calories): State<Calories>,
    Authenticated(auth): Authenticated,
) -> Result<Json<Vec<CalorieLimit>>, AppError> {
    calories.list(auth.user_id.as_uuid()).await.map(Json)
}

async fn create_limit(
    State(calories): State<Calories>,
    Authenticated(auth): Authenticated,
    Json(request): Json<CreateCalorieLimitRequest>,
) -> Result<(StatusCode, Json<CalorieLimit>), AppError> {
    let limit = calories.create(auth.user_id.as_uuid(), request).await?;
    Ok((StatusCode::CREATED, Json(limit)))
}

async fn list_belongings(
    State(belongings): State<Belongings>,
    Authenticated(auth): Authenticated,
) -> Result<Json<Vec<Belonging>>, AppError> {
    belongings.list(auth.user_id.as_uuid()).await.map(Json)
}

async fn create_belonging(
    State(belongings): State<Belongings>,
    Authenticated(auth): Authenticated,
    Json(request): Json<CreateBelongingRequest>,
) -> Result<(StatusCode, Json<Belonging>), AppError> {
    let belonging = belongings.create(auth.user_id.as_uuid(), request).await?;
    Ok((StatusCode::CREATED, Json(belonging)))
}
